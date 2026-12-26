//! Changes the volume of the computer so that Windows shows its own volume bar.
//!
//! Windows has no public call for the bar; it appears for the volume keys only, and those change the
//! volume in steps of about two. So the volume is brought close to the goal, the last bit is left to
//! the key, and then the exact value is set. The volume never goes past the goal by more than that
//! step, and where the key has no effect the exact value is set all the same.

use hub_actions::{ActionError, AudioOp};
use std::time::Duration;

const KEY_STEP: i32 = 2;
/// How long Windows usually needs at most to act on a key.
const PATIENCE: Duration = Duration::from_millis(100);
const LOOK: Duration = Duration::from_millis(5);
/// A key that Windows acts on later than that must not spoil the result.
const LATE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VolumeKey {
    Up,
    Down,
    Mute,
}

pub(crate) trait Speaker {
    /// 0.0 to 1.0.
    fn level(&mut self) -> Result<f32, ActionError>;
    fn set_level(&mut self, level: f32) -> Result<(), ActionError>;
    fn muted(&mut self) -> Result<bool, ActionError>;
    fn set_muted(&mut self, muted: bool) -> Result<(), ActionError>;
    /// Presses and releases a key. `false` when it was not pressed.
    fn press(&mut self, key: VolumeKey) -> bool;
    fn wait(&mut self, time: Duration);
}

pub(crate) fn percent(level: f32) -> i32 {
    (level * 100.0).round() as i32
}

fn scalar(percent: i32) -> f32 {
    percent.clamp(0, 100) as f32 / 100.0
}

/// Returns what to tell, and whether the keys had an effect; `None` when none was tried.
pub(crate) fn change(
    speaker: &mut impl Speaker,
    op: &AudioOp,
    use_keys: bool,
) -> Result<(String, Option<bool>), ActionError> {
    let was_muted = speaker.muted()?;
    let (goal, step) = match op {
        AudioOp::ToggleMute => return toggle_mute(speaker, was_muted, use_keys),
        AudioOp::SetPercent(goal) => (i32::from(*goal).min(100), false),
        AudioOp::StepPercent(by) => {
            let now = percent(speaker.level()?);
            ((now + i32::from(*by)).clamp(0, 100), true)
        }
        AudioOp::SwitchDefaultOutput(_) | AudioOp::SwapDefaultOutput(..) => {
            return Err(ActionError::ExecutionFailed(
                "unexpected output switch in volume handler".into(),
            ))
        }
    };
    let mut answered = None;
    // The volume keys can end the mute, which nobody asked for.
    if use_keys && !was_muted {
        let now = percent(speaker.level()?);
        if now == goal {
            // At the end of the scale the key shows the bar and changes nothing.
            match goal {
                100 if step => drop(speaker.press(VolumeKey::Up)),
                0 if step => drop(speaker.press(VolumeKey::Down)),
                _ => (),
            }
        } else {
            let (key, near) = if goal > now {
                (VolumeKey::Up, now.max(goal - KEY_STEP))
            } else {
                (VolumeKey::Down, now.min(goal + KEY_STEP))
            };
            if near != now {
                speaker.set_level(scalar(near))?;
            }
            let before = speaker.level()?;
            if speaker.press(key) {
                answered = Some(wait_until(speaker, |s| {
                    Ok((s.level()? - before).abs() > 0.004)
                })?);
            }
        }
    }
    speaker.set_level(scalar(goal))?;
    if answered == Some(false) {
        speaker.wait(LATE);
        if percent(speaker.level()?) != goal {
            speaker.set_level(scalar(goal))?;
        }
    }
    if speaker.muted()? != was_muted {
        speaker.set_muted(was_muted)?;
    }
    let text = if was_muted {
        "電腦音量 {0}%（目前靜音）"
    } else {
        "電腦音量 {0}%"
    };
    Ok((hub_lang::fill(text, &[&goal]), answered))
}

fn toggle_mute(
    speaker: &mut impl Speaker,
    was_muted: bool,
    use_keys: bool,
) -> Result<(String, Option<bool>), ActionError> {
    let mut answered = None;
    if use_keys && speaker.press(VolumeKey::Mute) {
        answered = Some(wait_until(speaker, |s| Ok(s.muted()? != was_muted))?);
    }
    if answered != Some(true) {
        speaker.set_muted(!was_muted)?;
    }
    if answered == Some(false) {
        speaker.wait(LATE);
        if speaker.muted()? == was_muted {
            speaker.set_muted(!was_muted)?;
        }
    }
    let text = if was_muted {
        "電腦的聲音恢復了"
    } else {
        "電腦靜音了"
    };
    Ok((hub_lang::tr(text).into(), answered))
}

fn wait_until<S: Speaker>(
    speaker: &mut S,
    mut done: impl FnMut(&mut S) -> Result<bool, ActionError>,
) -> Result<bool, ActionError> {
    for _ in 0..PATIENCE.as_millis() / LOOK.as_millis() {
        if done(speaker)? {
            return Ok(true);
        }
        speaker.wait(LOOK);
    }
    done(speaker)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer whose volume keys work like those of Windows, some time after they are pressed.
    #[derive(Default)]
    struct Fake {
        level: i32,
        muted: bool,
        /// Milliseconds until a key has its effect.
        delay: u64,
        /// The keys do nothing at all.
        deaf: bool,
        /// A modifier is held, so no key may be pressed.
        busy: bool,
        waiting: Vec<(u64, VolumeKey)>,
        time: u64,
        pressed: Vec<VolumeKey>,
        heard: Vec<i32>,
    }
    impl Fake {
        fn at(level: i32) -> Self {
            Self {
                level,
                delay: 12,
                ..Self::default()
            }
        }
        fn change(&mut self, op: AudioOp) -> (String, Option<bool>) {
            let result = change(self, &op, true).unwrap();
            // Whatever is still on its way.
            self.wait(Duration::from_secs(1));
            result
        }
        fn note(&mut self) {
            self.heard.push(self.level);
        }
    }
    impl Speaker for Fake {
        fn level(&mut self) -> Result<f32, ActionError> {
            Ok(self.level as f32 / 100.0)
        }
        fn set_level(&mut self, level: f32) -> Result<(), ActionError> {
            self.level = percent(level);
            self.note();
            Ok(())
        }
        fn muted(&mut self) -> Result<bool, ActionError> {
            Ok(self.muted)
        }
        fn set_muted(&mut self, muted: bool) -> Result<(), ActionError> {
            self.muted = muted;
            Ok(())
        }
        fn press(&mut self, key: VolumeKey) -> bool {
            if !self.busy {
                self.pressed.push(key);
                self.waiting.push((self.time + self.delay, key));
            }
            !self.busy
        }
        fn wait(&mut self, time: Duration) {
            self.time += time.as_millis() as u64;
            let now = self.time;
            let (due, later) = std::mem::take(&mut self.waiting)
                .into_iter()
                .partition::<Vec<_>, _>(|(at, _)| *at <= now);
            self.waiting = later;
            for (_, key) in due {
                if self.deaf {
                    continue;
                }
                match key {
                    VolumeKey::Mute => self.muted = !self.muted,
                    key => {
                        self.muted = false;
                        let by = if key == VolumeKey::Up { 2 } else { -2 };
                        self.level = (self.level + by).clamp(0, 100);
                        self.note();
                    }
                }
            }
        }
    }

    #[test]
    fn every_change_shows_the_bar_and_ends_exactly_without_a_jump() {
        for from in 0..=100 {
            for by in [-100, -10, -5, -3, -2, -1, 1, 2, 3, 5, 10, 100] {
                let mut pc = Fake::at(from);
                let goal = (from + i32::from(by)).clamp(0, 100);
                let (text, _) = pc.change(AudioOp::StepPercent(by));
                assert_eq!((pc.level, pc.muted), (goal, false), "{from} {by}");
                assert_eq!(text, format!("電腦音量 {goal}%"));
                let key = if by > 0 {
                    VolumeKey::Up
                } else {
                    VolumeKey::Down
                };
                assert_eq!(pc.pressed, [key], "one key and only one");
                // Never the wrong way, and at most one point past the goal on the way there.
                let (low, high) = (from.min(goal - 1), from.max(goal + 1));
                assert!(pc.heard.iter().all(|l| (low..=high).contains(l)));
            }
        }
        let mut pc = Fake::at(20);
        assert_eq!(pc.change(AudioOp::SetPercent(75)).0, "電腦音量 75%");
        assert_eq!((pc.level, pc.pressed.len()), (75, 1));
        // Setting what is set already makes no sound jump.
        pc.pressed.clear();
        pc.change(AudioOp::SetPercent(75));
        assert_eq!((pc.level, pc.pressed.len()), (75, 0));
    }

    #[test]
    fn quick_turns_add_up() {
        let mut pc = Fake::at(50);
        for _ in 0..6 {
            change(&mut pc, &AudioOp::StepPercent(5), true).unwrap();
        }
        assert_eq!(pc.level, 80);
        for _ in 0..12 {
            change(&mut pc, &AudioOp::StepPercent(-5), true).unwrap();
        }
        pc.wait(Duration::from_secs(1));
        assert_eq!((pc.level, pc.muted), (20, false));
    }

    #[test]
    fn late_missing_or_impossible_keys_do_not_change_the_result() {
        // Later than the first wait, but before the second look.
        let mut pc = Fake::at(40);
        pc.delay = 180;
        assert_eq!(pc.change(AudioOp::StepPercent(5)).1, Some(false));
        assert_eq!(pc.level, 45);
        let mut pc = Fake::at(40);
        pc.deaf = true;
        assert_eq!(pc.change(AudioOp::StepPercent(-5)).1, Some(false));
        assert_eq!(pc.level, 35);
        assert_eq!(pc.change(AudioOp::ToggleMute).1, Some(false));
        assert!(pc.muted);
        let mut pc = Fake::at(40);
        pc.busy = true;
        assert_eq!(pc.change(AudioOp::StepPercent(5)).1, None);
        assert_eq!((pc.level, pc.pressed.len()), (45, 0));
        change(&mut pc, &AudioOp::StepPercent(5), false).unwrap();
        assert_eq!((pc.level, pc.pressed.len()), (50, 0));
    }

    #[test]
    fn mute_is_switched_once_and_stays_when_the_volume_changes() {
        let mut pc = Fake::at(30);
        assert_eq!(pc.change(AudioOp::ToggleMute).0, "電腦靜音了");
        assert!(pc.muted);
        assert_eq!(pc.pressed, [VolumeKey::Mute]);
        let (text, answered) = pc.change(AudioOp::StepPercent(5));
        assert_eq!((&*text, answered), ("電腦音量 35%（目前靜音）", None));
        assert!(pc.muted && pc.level == 35 && pc.pressed.len() == 1);
        assert_eq!(pc.change(AudioOp::ToggleMute).0, "電腦的聲音恢復了");
        assert!(!pc.muted);
        pc.delay = 180;
        pc.change(AudioOp::ToggleMute);
        assert!(pc.muted, "a late key does not end it again");
    }
}
