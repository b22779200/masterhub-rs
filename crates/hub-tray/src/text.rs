//! Every word the user sees, in the language of the state.

use crate::StatusSummary;
use hub_lang::{fill_in, tr_in};

pub(crate) struct Words {
    pub open_console: &'static str,
    pub switch_profile: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub quit: &'static str,
    pub official_software: &'static str,
    pub shutting_down: &'static str,
}

/// `language`: a code of `hub-lang`; empty for Traditional Chinese.
pub(crate) fn words(language: &str) -> Words {
    Words {
        open_console: tr_in(language, "開啟控制台"),
        switch_profile: tr_in(language, "切換設定檔"),
        pause: tr_in(language, "暫停控制"),
        resume: tr_in(language, "恢復控制"),
        quit: tr_in(language, "完全結束"),
        official_software: tr_in(language, "官方軟體也在執行，按鍵可能會重複反應"),
        shutting_down: tr_in(language, "正在結束…"),
    }
}

pub(crate) fn status(summary: &StatusSummary) -> String {
    let count = summary.modules_detected;
    let text = match (summary.paused, count) {
        _ if summary.is_shutting_down => return words(summary.language).shutting_down.to_string(),
        (true, 0) => "已暫停，還沒找到模組",
        (true, _) => "已暫停，找到 {0} 個模組",
        (false, 0) => "還沒找到模組，請檢查連接線",
        (false, _) => "運作中，找到 {0} 個模組",
    };
    fill_in(summary.language, text, &[&count])
}

pub(crate) fn tooltip(summary: &StatusSummary) -> String {
    let mut text = format!("masterhub-rs: {}", status(summary));
    if summary.official_software_running && !summary.is_shutting_down {
        text += tr_in(summary.language, "，官方軟體也在執行");
    }
    text
}

/// `number` counts from 1.
pub(crate) fn unnamed_profile(language: &str, number: usize) -> String {
    fill_in(language, "未命名設定檔 {0}", &[&number])
}

pub(crate) fn more_profiles(language: &str, count: usize) -> String {
    fill_in(language, "還有 {0} 個，請到控制台選擇", &[&count])
}
