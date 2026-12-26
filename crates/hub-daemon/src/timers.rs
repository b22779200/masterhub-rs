//! Countdown and Pomodoro timer state machine with light-flash alerts when time is up.
//!
//! Uses only standard `DeviceCommand` lights via `lights.rs` — never writes permanent memory.

use hub_actions::TimerMode;
use hub_hal::ModuleModel;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const POMODORO_BREAK_SECONDS: u32 = 5 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TimerKey {
    pub model: ModuleModel,
    pub control_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerPhase {
    Running,
    Paused,
    Flashing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PomodoroStage {
    Focus,
    Break,
}

#[derive(Debug, Clone)]
struct Entry {
    mode: TimerMode,
    focus_seconds: u32,
    flash_seconds: u8,
    stage: PomodoroStage,
    phase: TimerPhase,
    remaining_ms: u64,
    last_tick: Instant,
    flash_until: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct TimerEngine {
    entries: HashMap<TimerKey, Entry>,
}

pub type SharedTimers = Arc<Mutex<TimerEngine>>;

impl TimerEngine {
    /// Toggles a timer bound to a key:
    /// - Idle -> starts countdown
    /// - Running -> pauses
    /// - Paused -> resumes
    /// - Flashing -> acknowledges alert and resets (or advances Pomodoro stage)
    pub fn toggle(
        &mut self,
        key: TimerKey,
        seconds: u32,
        mode: TimerMode,
        flash_seconds: u8,
        now: Instant,
    ) -> String {
        let focus_seconds = seconds.clamp(5, 24 * 3600);
        let flash_seconds = flash_seconds.clamp(1, 30);

        if let Some(entry) = self.entries.get_mut(&key) {
            match entry.phase {
                TimerPhase::Flashing => {
                    self.entries.remove(&key);
                    return hub_lang::tr("計時提醒已關閉").to_string();
                }
                TimerPhase::Running => {
                    entry.advance(now);
                    if entry.phase == TimerPhase::Running {
                        entry.phase = TimerPhase::Paused;
                        return entry.tell("計時已暫停（{0}）", "計時已暫停（剩餘 {0}）");
                    }
                    self.entries.remove(&key);
                    return hub_lang::tr("計時提醒已關閉").to_string();
                }
                TimerPhase::Paused => {
                    entry.phase = TimerPhase::Running;
                    entry.last_tick = now;
                    return entry.tell("計時繼續（{0}）", "計時繼續（剩餘 {0}）");
                }
            }
        }

        let remaining_ms = match mode {
            TimerMode::Stopwatch => 0,
            _ => u64::from(focus_seconds) * 1000,
        };
        self.entries.insert(
            key,
            Entry {
                mode,
                focus_seconds,
                flash_seconds,
                stage: PomodoroStage::Focus,
                phase: TimerPhase::Running,
                remaining_ms,
                last_tick: now,
                flash_until: None,
            },
        );
        if mode == TimerMode::Stopwatch {
            return hub_lang::tr("碼表開始了").to_string();
        }
        let label = match mode {
            TimerMode::Countdown | TimerMode::Stopwatch => "倒數計時已開始（{0}）",
            TimerMode::Pomodoro => "番茄鐘專注已開始（{0}）",
        };
        hub_lang::fill(label, &[&format_mmss(remaining_ms)])
    }

    pub fn reset(&mut self, key: &TimerKey) {
        self.entries.remove(key);
    }

    /// Advances all running/flashing timers to `now`.
    pub fn tick(&mut self, now: Instant) {
        let mut finished = Vec::new();
        for (key, entry) in &mut self.entries {
            entry.advance(now);
            if entry.phase == TimerPhase::Flashing
                && entry.flash_until.is_some_and(|until| now >= until)
            {
                match (entry.mode, entry.stage) {
                    (TimerMode::Pomodoro, PomodoroStage::Focus) => {
                        entry.stage = PomodoroStage::Break;
                        entry.phase = TimerPhase::Running;
                        entry.remaining_ms = u64::from(POMODORO_BREAK_SECONDS) * 1000;
                        entry.last_tick = now;
                        entry.flash_until = None;
                    }
                    _ => finished.push(key.clone()),
                }
            }
        }
        for key in finished {
            self.entries.remove(&key);
        }
    }

    /// Returns a flashing alert RGB colour whenever any timer is currently alerting.
    pub fn flash_color(&self, now: Instant) -> Option<[u8; 3]> {
        let any_flashing = self
            .entries
            .values()
            .find(|e| e.phase == TimerPhase::Flashing)?;
        let elapsed_ms = any_flashing
            .flash_until
            .map(|until| until.saturating_duration_since(now).as_millis())
            .unwrap_or(0);
        let bright = (elapsed_ms / 350).is_multiple_of(2);
        Some(if bright { [255, 48, 24] } else { [32, 8, 0] })
    }

    /// Returns remaining label (`MM:SS` or `時間到`) for a control if it has an active timer.
    pub fn badge_for(&self, model: &ModuleModel, index: u8) -> Option<(String, bool)> {
        let key = TimerKey {
            model: model.clone(),
            control_index: index,
        };
        let entry = self.entries.get(&key)?;
        let alerting = entry.phase == TimerPhase::Flashing;
        let text = if alerting {
            hub_lang::tr("時間到").to_string()
        } else {
            entry.shown()
        };
        Some((text, alerting))
    }

    /// Returns `(mm_ss, phase_str, alerting)` for live hardware key rendering.
    pub fn active_display(
        &self,
        model: &ModuleModel,
        index: u8,
    ) -> Option<(String, &'static str, bool)> {
        let key = TimerKey {
            model: model.clone(),
            control_index: index,
        };
        let entry = self.entries.get(&key)?;
        let phase = match entry.phase {
            TimerPhase::Running if entry.mode == TimerMode::Stopwatch => "counting",
            TimerPhase::Running => "running",
            TimerPhase::Paused => "paused",
            TimerPhase::Flashing => "flashing",
        };
        let alerting = entry.phase == TimerPhase::Flashing;
        let text = if alerting {
            "00:00".to_string()
        } else {
            entry.shown()
        };
        Some((text, phase, alerting))
    }

    pub fn has_active(&self) -> bool {
        !self.entries.is_empty()
    }

    pub fn snapshot(&mut self, now: Instant) -> Value {
        self.tick(now);
        let items: Vec<Value> = self
            .entries
            .iter()
            .map(|(key, entry)| {
                json!({
                    "model": key.model.as_code(),
                    "control_index": key.control_index,
                    "mode": match entry.mode {
                        TimerMode::Countdown => "countdown",
                        TimerMode::Pomodoro => "pomodoro",
                        TimerMode::Stopwatch => "stopwatch",
                    },
                    "stage": match entry.stage {
                        PomodoroStage::Focus => "focus",
                        PomodoroStage::Break => "break",
                    },
                    "phase": match entry.phase {
                        TimerPhase::Running => "running",
                        TimerPhase::Paused => "paused",
                        TimerPhase::Flashing => "flashing",
                    },
                    "remaining_seconds": entry.remaining_ms.div_ceil(1000),
                    "display": if entry.phase == TimerPhase::Flashing {
                        hub_lang::tr("時間到").to_string()
                    } else {
                        entry.shown()
                    },
                    "focus_seconds": entry.focus_seconds,
                })
            })
            .collect();
        json!({
            "timers": items,
            "flashing": self.flash_color(now).is_some(),
        })
    }
}

impl Entry {
    fn shown(&self) -> String {
        match self.mode {
            // A second counts once it is over, not from its beginning.
            TimerMode::Stopwatch => format_mmss(self.remaining_ms / 1000 * 1000),
            _ => format_mmss(self.remaining_ms),
        }
    }
    fn tell(&self, shown: &'static str, left: &'static str) -> String {
        let text = match self.mode {
            TimerMode::Stopwatch => shown,
            _ => left,
        };
        hub_lang::fill(text, &[&self.shown()])
    }
    fn advance(&mut self, now: Instant) {
        if self.phase != TimerPhase::Running {
            return;
        }
        let elapsed = now.saturating_duration_since(self.last_tick).as_millis() as u64;
        self.last_tick = now;
        if self.mode == TimerMode::Stopwatch {
            self.remaining_ms = (self.remaining_ms + elapsed).min(99 * 3_600_000);
            return;
        }
        if elapsed >= self.remaining_ms {
            self.remaining_ms = 0;
            self.phase = TimerPhase::Flashing;
            self.flash_until = Some(now + Duration::from_secs(u64::from(self.flash_seconds)));
        } else {
            self.remaining_ms -= elapsed;
        }
    }
}

pub fn format_mmss(ms: u64) -> String {
    let total = ms.div_ceil(1000);
    let mins = total / 60;
    let secs = total % 60;
    // More has no room on a key.
    if mins >= 100 {
        return format!("{}:{:02}", mins / 60, mins % 60);
    }
    format!("{mins:02}:{secs:02}")
}

pub fn lock_timers(timers: &SharedTimers) -> std::sync::MutexGuard<'_, TimerEngine> {
    timers.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_ticks_flashes_and_clears() {
        let mut engine = TimerEngine::default();
        let key = TimerKey {
            model: ModuleModel::M4315,
            control_index: 0,
        };
        let t0 = Instant::now();
        engine.toggle(key.clone(), 10, TimerMode::Countdown, 4, t0);
        engine.tick(t0 + Duration::from_secs(6));
        assert_eq!(
            engine.badge_for(&ModuleModel::M4315, 0),
            Some(("00:04".to_string(), false))
        );
        assert!(engine.flash_color(t0 + Duration::from_secs(6)).is_none());

        engine.tick(t0 + Duration::from_secs(10));
        assert_eq!(
            engine.badge_for(&ModuleModel::M4315, 0),
            Some(("時間到".to_string(), true))
        );
        assert!(engine.flash_color(t0 + Duration::from_secs(10)).is_some());

        engine.tick(t0 + Duration::from_secs(15));
        assert!(engine.badge_for(&ModuleModel::M4315, 0).is_none());
    }

    #[test]
    fn a_stopwatch_counts_up_and_can_be_stopped() {
        let mut engine = TimerEngine::default();
        let key = TimerKey {
            model: ModuleModel::M4315,
            control_index: 1,
        };
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let press = |engine: &mut TimerEngine, ms| {
            engine.toggle(key.clone(), 5, TimerMode::Stopwatch, 5, at(ms))
        };
        let shown = |engine: &TimerEngine| engine.active_display(&ModuleModel::M4315, 1).unwrap();
        press(&mut engine, 0);
        engine.tick(at(61_900));
        assert_eq!(shown(&engine), ("01:01".into(), "counting", false));
        assert_eq!(press(&mut engine, 62_000), "計時已暫停（01:02）");
        engine.tick(at(90_000));
        assert_eq!(shown(&engine), ("01:02".into(), "paused", false));
        press(&mut engine, 90_000);
        engine.tick(at(90_000 + 7_200_000));
        assert_eq!(shown(&engine).0, "2:01");
        assert!(engine.flash_color(at(9_000_000)).is_none());
        engine.reset(&key);
        assert!(!engine.has_active());
    }

    #[test]
    fn pomodoro_transitions_from_focus_to_break_after_flashing() {
        let mut engine = TimerEngine::default();
        let key = TimerKey {
            model: ModuleModel::M4315,
            control_index: 2,
        };
        let t0 = Instant::now();
        engine.toggle(key, 5, TimerMode::Pomodoro, 2, t0);
        engine.tick(t0 + Duration::from_secs(5));
        assert!(engine.flash_color(t0 + Duration::from_secs(5)).is_some());

        engine.tick(t0 + Duration::from_secs(8));
        assert_eq!(
            engine.badge_for(&ModuleModel::M4315, 2),
            Some(("05:00".to_string(), false))
        );
    }
}
