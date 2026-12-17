use regex::Regex;
use serde::Deserialize;
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

pub const DEFAULT: &str = include_str!("../config.example.toml");

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub display: Display,
    pub diagnostics: Diagnostics,
    pub tools: BTreeMap<String, bool>,
    pub logging: Logging,
    pub colors: BTreeMap<String, u8>,
    pub rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub enabled: bool,
    pub theme: String,
    pub color: String,
    pub show_time: bool,
    pub show_summary: bool,
    pub show_progress: bool,
    pub show_icons: bool,
    pub preserve_unknown: bool,
}
impl Default for General {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: "minimal".into(),
            color: "auto".into(),
            show_time: true,
            show_summary: true,
            show_progress: true,
            show_icons: false,
            preserve_unknown: true,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Display {
    pub shorten_paths: bool,
    pub collapse_flags: bool,
    pub hide_directory_messages: bool,
    pub hide_internal_commands: bool,
    pub align_columns: bool,
    pub hyperlinks: bool,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            shorten_paths: true,
            collapse_flags: true,
            hide_directory_messages: true,
            hide_internal_commands: true,
            align_columns: true,
            hyperlinks: false,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Diagnostics {
    pub label: bool,
}
impl Default for Diagnostics {
    fn default() -> Self {
        Self { label: true }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Logging {
    pub enabled: bool,
    pub max_files: usize,
    pub max_bytes: u64,
}
impl Default for Logging {
    fn default() -> Self {
        Self {
            enabled: false,
            max_files: 10,
            max_bytes: 4194304,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub label: String,
    #[serde(deserialize_with = "read_pattern")]
    pub pattern: Regex,
}
fn read_pattern<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Regex, D::Error> {
    let s = String::deserialize(d)?;
    if !s.starts_with('^') || s.len() > 4096 {
        return Err(serde::de::Error::custom("规则须以 ^ 开头，最长 4096 字节"));
    }
    let re = Regex::new(&s).map_err(serde::de::Error::custom)?;
    if re.captures_len() < 2 {
        return Err(serde::de::Error::custom("规则需要显示内容捕获组"));
    }
    Ok(re)
}

impl Config {
    pub fn parse(data: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(data).map_err(|e| e.to_string())?;
        if !matches!(
            c.general.theme.as_str(),
            "minimal" | "kernel" | "cargo" | "monochrome" | "catppuccin" | "custom"
        ) {
            return Err(format!("未知主题 {}", c.general.theme));
        }
        if !matches!(c.general.color.as_str(), "auto" | "always" | "never") {
            return Err("color 须为 auto/always/never".into());
        }
        if !c.general.preserve_unknown {
            return Err("为保护原始输出，preserve_unknown 须为 true".into());
        }
        if !(1..=100).contains(&c.logging.max_files)
            || !(1..=67108864).contains(&c.logging.max_bytes)
        {
            return Err("日志文件数应为 1..100，单文件字节数为 1..67108864".into());
        }
        if c.rules.len() > 64
            || c.rules.iter().any(|r| {
                r.label.is_empty()
                    || r.label.len() > 8
                    || !r
                        .label
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            })
        {
            return Err("最多 64 条规则，标签应为 1..8 个大写英文字母或数字".into());
        }
        Ok(c)
    }
    pub fn load() -> Result<Self, String> {
        let path = config_dir().join("config.toml");
        match fs::read_to_string(&path) {
            Ok(data) => Self::parse(&data).map_err(|s| format!("{} — {s}", path.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{} — {e}", path.display())),
        }
    }
    pub fn enabled_for(&self, name: &str) -> bool {
        let key = match name {
            "g++" | "c++" => "gxx",
            "cc" => "gcc",
            "clang++" => "clangxx",
            "gmake" => "make",
            s => s,
        };
        self.tools.get(key).copied().unwrap_or(true)
    }
}
pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/nonexistent-buildlens-home"))
}
pub fn config_root() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
}
pub fn config_dir() -> PathBuf {
    config_root().join("buildlens")
}
pub fn log_dir() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/state"))
        .join("buildlens/logs")
}
