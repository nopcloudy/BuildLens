use crate::config::Config;

pub fn label(cfg: &Config, tag: &str, color: bool, cols: u16) -> String {
    let theme = cfg.general.theme.as_str();
    let width = if cfg.display.align_columns && cols >= 40 {
        9
    } else {
        0
    };
    let text = match theme {
        "kernel" => format!("{tag:>width$}"),
        "cargo" => format!(
            "{:>width$}",
            format!("[{tag}]"),
            width = if width == 0 { 0 } else { width + 2 }
        ),
        _ => format!("{tag:<width$}"),
    };
    let icon = if cfg.general.show_icons {
        match tag {
            "ERROR" | "FATAL" | "FAILED" => "× ",
            "WARNING" => "! ",
            "SUCCESS" => "✓ ",
            _ => "· ",
        }
    } else {
        ""
    };
    format!("  {} ", paint(cfg, tag, &format!("{icon}{text}"), color))
}

pub fn paint(cfg: &Config, tag: &str, text: &str, color: bool) -> String {
    let theme = cfg.general.theme.as_str();
    if !color || theme == "monochrome" || tag == "INPUT" {
        return text.to_owned();
    }
    let (basic, pastel) = match tag {
        "INCLUDE" => (34, 111),
        "DEFINE" => (35, 183),
        "LIB" => (36, 79),
        "OUTPUT" => (32, 151),
        "OPTION" => (36, 116),
        "WARNFLAG" | "AUX" => (90, 246),
        "CC" | "CXX" | "CPP" | "AS" | "DUMP" => (34, 111),
        "LINK" | "LD" | "AR" => (36, 79),
        "RTL" | "ELAB" | "SYNTH" | "SIM" | "LINT" => (36, 116),
        "GEN" | "CONFIG" | "CHECK" => (35, 183),
        "WARNING" => (33, 222),
        "ERROR" | "FATAL" | "FAILED" => (31, 210),
        "RUN" | "SUCCESS" | "TEST" => (32, 151),
        "TIME" | "NOTE" | "INFO" => (90, 246),
        _ => (34, 147),
    };
    let code = match theme {
        "catppuccin" => format!("38;5;{pastel}"),
        "custom" if cfg.colors.contains_key(tag) => format!("38;5;{}", cfg.colors[tag]),
        "minimal" if matches!(tag, "LINK" | "LD" | "AR") => "38;5;37".into(),
        _ => basic.to_string(),
    };
    format!("\x1b[{code}m{text}\x1b[0m")
}
