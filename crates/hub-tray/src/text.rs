//! Every word the user sees, side by side in both languages.

use crate::StatusSummary;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    TraditionalChinese,
    English,
}

use Language::{English, TraditionalChinese};

pub(crate) struct Words {
    pub open_console: &'static str,
    pub switch_profile: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub quit: &'static str,
    pub official_software: &'static str,
    pub shutting_down: &'static str,
}

pub(crate) fn words(language: Language) -> &'static Words {
    match language {
        TraditionalChinese => &Words {
            open_console: "開啟控制台",
            switch_profile: "切換設定檔",
            pause: "暫停控制",
            resume: "恢復控制",
            quit: "結束",
            official_software: "官方軟體也在執行，按鍵可能會重複反應",
            shutting_down: "正在結束…",
        },
        English => &Words {
            open_console: "Open control panel",
            switch_profile: "Switch profile",
            pause: "Pause control",
            resume: "Resume control",
            quit: "Quit",
            official_software: "The official software is also running, so keys may act twice",
            shutting_down: "Closing…",
        },
    }
}

pub(crate) fn status(summary: &StatusSummary) -> String {
    let count = summary.modules_detected;
    match (summary.language, summary.paused, count) {
        (language, ..) if summary.is_shutting_down => words(language).shutting_down.to_string(),
        (TraditionalChinese, true, 0) => "已暫停，還沒找到模組".to_string(),
        (TraditionalChinese, true, _) => format!("已暫停，找到 {count} 個模組"),
        (TraditionalChinese, false, 0) => "還沒找到模組，請檢查連接線".to_string(),
        (TraditionalChinese, false, _) => format!("運作中，找到 {count} 個模組"),
        (English, true, 0) => "Paused, no modules found yet".to_string(),
        (English, true, 1) => "Paused, 1 module found".to_string(),
        (English, true, _) => format!("Paused, {count} modules found"),
        (English, false, 0) => "No modules found yet, please check the cable".to_string(),
        (English, false, 1) => "Running, 1 module found".to_string(),
        (English, false, _) => format!("Running, {count} modules found"),
    }
}

pub(crate) fn tooltip(summary: &StatusSummary) -> String {
    let mut text = format!("masterhub-rs: {}", status(summary));
    if summary.official_software_running && !summary.is_shutting_down {
        text += match summary.language {
            TraditionalChinese => "，官方軟體也在執行",
            English => ", official software also running",
        };
    }
    text
}

/// `number` counts from 1.
pub(crate) fn unnamed_profile(language: Language, number: usize) -> String {
    match language {
        TraditionalChinese => format!("未命名設定檔 {number}"),
        English => format!("Unnamed profile {number}"),
    }
}

pub(crate) fn more_profiles(language: Language, count: usize) -> String {
    match language {
        TraditionalChinese => format!("還有 {count} 個，請到控制台選擇"),
        English => format!("{count} more in the control panel"),
    }
}
