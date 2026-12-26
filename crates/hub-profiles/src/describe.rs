//! Plain words for what a key does and where it is.

use crate::text::{plain, LocalizedText};
use hub_flow::{Binding, Gesture};
use hub_hal::ModuleModel;
use hub_integrations::{
    DiscordAction, IntegrationAction, ObsAction, StreamlabsAction, TwitchAction, Visibility,
    VoiceMode,
};
use std::fmt::Display;

type Words = (&'static str, &'static str);

/// Name of the module, name of one control and number of controls. Same names as the control
/// panel in `app/`, same numbers as `validate_config` in `hub-daemon`.
fn controls(model: &ModuleModel) -> Option<(Words, Words, u8)> {
    match model {
        ModuleModel::M4315 => Some((("15 鍵面板", "15-key pad"), ("按鍵", "key"), 15)),
        ModuleModel::M003K => Some((("3 旋鈕", "3 knobs"), ("旋鈕", "knob"), 3)),
        ModuleModel::M032LE => Some((("雙滾輪", "Dual roller"), ("滾輪", "roller"), 2)),
        ModuleModel::M131E => Some((("螢幕旋鈕", "Screen dial"), ("旋鈕", "dial"), 1)),
        ModuleModel::M005S => Some((("5 推桿", "5 faders"), ("推桿", "fader"), 5)),
        ModuleModel::M0064 | ModuleModel::Unknown(_) => None,
    }
}

pub(crate) fn control_exists(binding: &Binding) -> bool {
    controls(&binding.model).is_some_and(|(_, _, count)| binding.control_index < count)
        && (binding.gesture).is_none_or(|gesture| gesture.exists_on(&binding.model))
}

/// For example `15 鍵面板的按鍵 3`. Counted from 1, as people do.
pub(crate) fn position(binding: &Binding) -> LocalizedText {
    let number = u16::from(binding.control_index) + 1;
    match controls(&binding.model) {
        Some((module, control, _)) => {
            let roller = binding.model == ModuleModel::M032LE;
            let (zh, en) = match binding.gesture {
                None => ("", ""),
                Some(Gesture::Increase) if roller => ("（往上滾）", ", rolled up"),
                Some(Gesture::Decrease) if roller => ("（往下滾）", ", rolled down"),
                Some(Gesture::Increase) => ("（右轉）", ", turned right"),
                Some(Gesture::Decrease) => ("（左轉）", ", turned left"),
                Some(Gesture::Press) => ("（按下）", ", pressed"),
                Some(Gesture::LongPress) => ("（長按）", ", long press"),
                Some(Gesture::DoublePress) => ("（連按兩下）", ", double press"),
                Some(Gesture::HoldIncrease) => ("（按住右轉）", ", held and turned right"),
                Some(Gesture::HoldDecrease) => ("（按住左轉）", ", held and turned left"),
            };
            LocalizedText::each(|tongue| {
                let word = |(zh, en): Words| tongue.say(zh, en, &[]);
                let values: [&dyn Display; 3] = [&word(module), &word(control), &number];
                let mut text = tongue.say("{0}的{1} {2}", "{0}, {1} {2}", &values);
                if !zh.is_empty() {
                    text += &word((zh, en));
                }
                if binding.mode > 0 {
                    let mode = binding.mode + 1;
                    text += &tongue.say("（第 {0} 種用途）", ", use {0}", &[&mode]);
                }
                text
            })
        }
        None => {
            let model = plain(binding.model.as_code());
            LocalizedText::each(|tongue| {
                let en = "Module \"{0}\", control {1}";
                tongue.say("模組「{0}」的控制項 {1}", en, &[&model, &number])
            })
        }
    }
}

/// What the action does, and what it does it to.
pub(crate) fn integration(action: &IntegrationAction) -> (Words, String) {
    match action {
        IntegrationAction::Obs(action) => obs(action),
        IntegrationAction::Discord(action) => discord(action),
        IntegrationAction::Streamlabs(action) => streamlabs(action),
        IntegrationAction::Twitch(action) => twitch(action),
    }
}

fn obs(action: &ObsAction) -> (Words, String) {
    let none = String::new;
    match action {
        ObsAction::SetProgramScene { scene } => {
            (("OBS：切換場景", "OBS: switches the scene"), scene.clone())
        }
        ObsAction::SetPreviewScene { scene } => (
            ("OBS：切換預覽場景", "OBS: switches the preview scene"),
            scene.clone(),
        ),
        ObsAction::TriggerTransition => (
            ("OBS：播出預覽畫面", "OBS: puts the preview on air"),
            none(),
        ),
        ObsAction::StartStream => (("OBS：開始直播", "OBS: starts streaming"), none()),
        ObsAction::StopStream => (("OBS：停止直播", "OBS: stops streaming"), none()),
        ObsAction::ToggleStream => (
            ("OBS：開始或停止直播", "OBS: starts or stops streaming"),
            none(),
        ),
        ObsAction::StartRecord => (("OBS：開始錄影", "OBS: starts recording"), none()),
        ObsAction::StopRecord => (("OBS：停止錄影", "OBS: stops recording"), none()),
        ObsAction::ToggleRecord => (
            ("OBS：開始或停止錄影", "OBS: starts or stops recording"),
            none(),
        ),
        ObsAction::PauseRecord => (("OBS：暫停錄影", "OBS: pauses recording"), none()),
        ObsAction::ResumeRecord => (("OBS：繼續錄影", "OBS: resumes recording"), none()),
        ObsAction::ToggleRecordPause => (
            ("OBS：暫停或繼續錄影", "OBS: pauses or resumes recording"),
            none(),
        ),
        ObsAction::StartReplayBuffer => (
            ("OBS：啟動重播緩衝", "OBS: starts the replay buffer"),
            none(),
        ),
        ObsAction::StopReplayBuffer => (
            ("OBS：停止重播緩衝", "OBS: stops the replay buffer"),
            none(),
        ),
        ObsAction::ToggleReplayBuffer => (
            (
                "OBS：啟動或停止重播緩衝",
                "OBS: starts or stops the replay buffer",
            ),
            none(),
        ),
        ObsAction::SaveReplayBuffer => (("OBS：儲存重播片段", "OBS: saves the replay"), none()),
        ObsAction::StartVirtualCam => (
            ("OBS：啟動虛擬攝影機", "OBS: starts the virtual camera"),
            none(),
        ),
        ObsAction::StopVirtualCam => (
            ("OBS：停止虛擬攝影機", "OBS: stops the virtual camera"),
            none(),
        ),
        ObsAction::ToggleVirtualCam => (
            (
                "OBS：啟動或停止虛擬攝影機",
                "OBS: starts or stops the virtual camera",
            ),
            none(),
        ),
        ObsAction::ToggleInputMute { input } => (
            ("OBS：切換音源靜音", "OBS: mutes or unmutes a source"),
            input.clone(),
        ),
        ObsAction::SetInputMute { input, muted: true } => {
            (("OBS：將音源靜音", "OBS: mutes a source"), input.clone())
        }
        ObsAction::SetInputMute {
            input,
            muted: false,
        } => (
            ("OBS：取消音源靜音", "OBS: unmutes a source"),
            input.clone(),
        ),
        ObsAction::SetInputVolume { input, db } => (
            ("OBS：設定音源音量", "OBS: sets the volume of a source"),
            format!("{input} = {db} dB"),
        ),
        ObsAction::AdjustInputVolume { input, delta_db } => (
            ("OBS：調整音源音量", "OBS: changes the volume of a source"),
            format!("{input} {delta_db:+} dB"),
        ),
        ObsAction::SetSceneItemVisibility {
            scene,
            source,
            visibility,
        } => (
            match visibility {
                Visibility::Show => ("OBS：顯示來源", "OBS: shows a source"),
                Visibility::Hide => ("OBS：隱藏來源", "OBS: hides a source"),
                Visibility::Toggle => ("OBS：顯示或隱藏來源", "OBS: shows or hides a source"),
            },
            format!("{scene} / {source}"),
        ),
        ObsAction::TriggerHotkeyByName { name } => (
            ("OBS：觸發 OBS 快捷鍵", "OBS: triggers an OBS hotkey"),
            name.clone(),
        ),
        ObsAction::TriggerHotkeyByKeys { key_id, modifiers } => {
            let mut keys = String::new();
            for (held, name) in [
                (modifiers.control, "Ctrl+"),
                (modifiers.shift, "Shift+"),
                (modifiers.alt, "Alt+"),
                (modifiers.command, "Cmd+"),
            ] {
                if held {
                    keys.push_str(name);
                }
            }
            (
                ("OBS：觸發 OBS 快捷鍵", "OBS: triggers an OBS hotkey"),
                keys + key_id,
            )
        }
    }
}

fn discord(action: &DiscordAction) -> (Words, String) {
    match action {
        DiscordAction::ToggleMute => (
            (
                "Discord：切換麥克風靜音",
                "Discord: mutes or unmutes the microphone",
            ),
            String::new(),
        ),
        DiscordAction::SetMute { muted: true } => (
            ("Discord：將麥克風靜音", "Discord: mutes the microphone"),
            String::new(),
        ),
        DiscordAction::SetMute { muted: false } => (
            ("Discord：開啟麥克風", "Discord: turns the microphone on"),
            String::new(),
        ),
        DiscordAction::ToggleDeafen => (
            ("Discord：切換拒聽", "Discord: deafens or undeafens"),
            String::new(),
        ),
        DiscordAction::SetDeafen { deafened: true } => {
            (("Discord：開啟拒聽", "Discord: deafens"), String::new())
        }
        DiscordAction::SetDeafen { deafened: false } => {
            (("Discord：取消拒聽", "Discord: undeafens"), String::new())
        }
        DiscordAction::SelectVoiceChannel { channel_id } => (
            ("Discord：加入語音頻道", "Discord: joins a voice channel"),
            channel_id.clone(),
        ),
        DiscordAction::LeaveVoiceChannel => (
            ("Discord：離開語音頻道", "Discord: leaves the voice channel"),
            String::new(),
        ),
        DiscordAction::ToggleVoiceMode => (
            (
                "Discord：切換按鍵發話或語音感應",
                "Discord: switches between push-to-talk and voice activity",
            ),
            String::new(),
        ),
        DiscordAction::SetVoiceMode {
            mode: VoiceMode::PushToTalk,
        } => (
            ("Discord：改用按鍵發話", "Discord: turns push-to-talk on"),
            String::new(),
        ),
        DiscordAction::SetVoiceMode {
            mode: VoiceMode::VoiceActivity,
        } => (
            ("Discord：改用語音感應", "Discord: turns voice activity on"),
            String::new(),
        ),
        DiscordAction::SetInputVolume { percent } => (
            (
                "Discord：設定麥克風音量",
                "Discord: sets the microphone volume",
            ),
            format!("{percent}%"),
        ),
        DiscordAction::SetOutputVolume { percent } => (
            ("Discord：設定輸出音量", "Discord: sets the output volume"),
            format!("{percent}%"),
        ),
    }
}

fn streamlabs(action: &StreamlabsAction) -> (Words, String) {
    match action {
        StreamlabsAction::SwitchScene { scene } => (
            ("Streamlabs：切換場景", "Streamlabs: switches the scene"),
            scene.clone(),
        ),
        StreamlabsAction::ToggleStream => (
            (
                "Streamlabs：開始或停止直播",
                "Streamlabs: starts or stops streaming",
            ),
            String::new(),
        ),
        StreamlabsAction::ToggleRecord => (
            (
                "Streamlabs：開始或停止錄影",
                "Streamlabs: starts or stops recording",
            ),
            String::new(),
        ),
        StreamlabsAction::ToggleSourceMute { source } => (
            (
                "Streamlabs：切換音源靜音",
                "Streamlabs: mutes or unmutes a source",
            ),
            source.clone(),
        ),
        StreamlabsAction::SetSourceVolume { source, percent } => (
            (
                "Streamlabs：設定音源音量",
                "Streamlabs: sets the volume of a source",
            ),
            format!("{source} = {percent}%"),
        ),
    }
}

fn twitch(action: &TwitchAction) -> (Words, String) {
    match action {
        TwitchAction::CreateMarker { description } => (
            ("Twitch：建立直播標記", "Twitch: creates a stream marker"),
            description.clone(),
        ),
        TwitchAction::CreateClip => (
            ("Twitch：建立剪輯", "Twitch: creates a clip"),
            String::new(),
        ),
        TwitchAction::SendChatMessage { message } => (
            (
                "Twitch：用您的帳號發送聊天訊息",
                "Twitch: sends a chat message from your account",
            ),
            message.clone(),
        ),
        TwitchAction::RunAd { seconds } => (
            ("Twitch：播放廣告", "Twitch: runs an ad"),
            format!("{seconds} s"),
        ),
        TwitchAction::SnoozeNextAd => (
            ("Twitch：延後下一段廣告", "Twitch: snoozes the next ad"),
            String::new(),
        ),
    }
}
