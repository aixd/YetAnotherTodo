use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, Serialize, Debug, PartialEq, Eq)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "en")]
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    List,
    AddTask,
    Undock,
    Placeholder,
    RetryEntry,
    LanguageLabel,
    SettingsSaveFailed,
    Shortcut,
    ShortcutHint,
    Active,
    Inactive,
    Delay,
    InvalidDelay,
    SaveTasks,
    Retry,
    Empty,
    Waiting,
    InvalidShortcut,
    ShortcutInUse,
    ShortcutUnavailable,
    ShortcutReleaseFailed,
    ShortcutRollbackFailed,
}

impl Language {
    pub fn text(self, key: Text) -> &'static str {
        use Text::*;
        let (zh, en) = match key {
            List => ("待办事项", "Tasks"),
            AddTask => ("添加任务", "Add task"),
            Undock => ("取消吸附", "Undock"),
            Placeholder => ("连续按两次回车添加任务", "Press Enter twice to add a task"),
            RetryEntry => (
                "保存失败，点击箭头重试",
                "Save failed. Click the arrow to retry.",
            ),
            LanguageLabel => ("界面语言", "Language"),
            SettingsSaveFailed => (
                "无法保存设置，请重试。",
                "Could not save settings. Try again.",
            ),
            Shortcut => ("添加任务的全局快捷键", "Global add-task shortcut"),
            ShortcutHint => (
                "例如 Ctrl+Alt+T，留空可停用。",
                "For example, Ctrl+Alt+T. Leave blank to disable.",
            ),
            Active => ("已启用", "Active"),
            Inactive => ("未启用全局快捷键", "Global shortcut off"),
            Delay => (
                "完成后移除任务的延迟（秒）",
                "Remove completed tasks after (seconds)",
            ),
            InvalidDelay => (
                "请输入大于零的整数秒数。",
                "Enter a positive whole number of seconds.",
            ),
            SaveTasks => ("任务保存失败", "Could not save tasks"),
            Retry => ("重试保存", "Retry save"),
            Empty => (
                "暂无任务，按 Ctrl+N 添加",
                "No tasks yet. Press Ctrl+N to add one.",
            ),
            Waiting => (
                "等待保存，取消勾选即可保留。",
                "Waiting for save. Uncheck to keep.",
            ),
            InvalidShortcut => (
                "快捷键需包含 Ctrl、Alt 或 Super 和一个按键。",
                "Include Ctrl, Alt or Super and one key.",
            ),
            ShortcutInUse => (
                "无法注册快捷键，请换一个组合。",
                "Cannot register this shortcut. Try another combination.",
            ),
            ShortcutUnavailable => (
                "系统全局快捷键不可用。",
                "Global shortcuts are unavailable.",
            ),
            ShortcutReleaseFailed => (
                "无法停用原快捷键。",
                "Could not release the previous shortcut.",
            ),
            ShortcutRollbackFailed => (
                "保存失败，原快捷键未恢复，请重试。",
                "Save failed. Could not restore shortcut. Try again.",
            ),
        };
        match self {
            Self::Chinese => zh,
            Self::English => en,
        }
    }

    pub fn countdown(self, seconds: u64) -> String {
        match self {
            Self::Chinese => format!("{seconds} 秒后移除，取消勾选即可保留。"),
            Self::English => format!("Removing in {seconds}s. Uncheck to keep."),
        }
    }

    pub fn delay(self, seconds: u32) -> String {
        match self {
            Self::Chinese => format!("当前为 {seconds} 秒，仅对之后完成的任务生效。"),
            Self::English => format!("Currently {seconds}s. Applies to future completions."),
        }
    }
}
