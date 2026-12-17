pub mod command;
mod diagnostic;
mod progress;
pub mod toolchains;
use crate::{config::Config, event::Event};
use std::borrow::Cow;

pub fn plain(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let s = std::str::from_utf8(bytes).ok()?;
    if s.contains('\0') {
        return None;
    }
    if !s.contains('\x1b') {
        return Some(Cow::Borrowed(s));
    }
    Some(Cow::Owned(
        String::from_utf8(strip_ansi_escapes::strip(bytes)).ok()?,
    ))
}

pub fn parse(raw: &[u8], cfg: &Config, compiler_stream: bool, run_target: bool) -> Event {
    let Some(plain) = plain(raw) else {
        return Event::Raw;
    };
    let text = plain.trim_end_matches(['\r', '\n']);
    let s = text.trim_start();
    if s.is_empty() || s.contains('\r') {
        return Event::Raw;
    }
    if let Some(level) =
        diagnostic::classify(s, compiler_stream).or_else(|| toolchains::diagnostic(s))
    {
        return Event::Diagnostic {
            level,
            message: text.to_owned(),
        };
    }
    if s.starts_with("make") || s.starts_with("gmake") {
        if s.contains(": Entering directory ")
            || s.contains(": Leaving directory ")
            || s.contains(": 进入目录")
            || s.contains(": 离开目录")
        {
            return Event::Directory;
        }
        if s.contains(": *** Waiting for unfinished jobs") {
            return Event::Raw;
        }
    }
    if let Some(event) = progress::parse(s).or_else(|| progress::secondary(s)) {
        return event;
    }
    if let Some(rest) = s.strip_prefix("+ ")
        && let Some((label, path)) = rest.split_once(" -> ")
        && matches!(
            label,
            "CC" | "CXX" | "AS" | "AR" | "LD" | "LINK" | "GEN" | "RTL" | "ELAB" | "SYNTH"
        )
    {
        return Event::action(label, path);
    }
    // Never collapse a source excerpt, diagnostic continuation, or shell fragment.
    if text.starts_with(char::is_whitespace) && !s.starts_with('[') {
        return Event::Raw;
    }
    if let Some(args) = command::split(s) {
        let tool = command::tool_name(&args[0]);
        if !cfg.enabled_for(tool) {
            return Event::Raw;
        }
        let action = command::parse(&args);
        if action != Event::Raw {
            return action;
        }
        if run_target
            && args[0].contains('/')
            && std::env::current_dir().is_ok_and(|root| {
                root != std::path::Path::new("/")
                    && std::fs::canonicalize(&args[0]).is_ok_and(|p| p.starts_with(root))
            })
            && std::fs::metadata(&args[0]).is_ok_and(|m| {
                use std::os::unix::fs::PermissionsExt;
                m.is_file() && m.permissions().mode() & 0o111 != 0
            })
        {
            return Event::Launch(args[0].clone());
        }
    }
    for rule in &cfg.rules {
        if let Some(cap) = rule.pattern.captures(s)
            && let Some(body) = cap.get(1)
        {
            return Event::action(&rule.label, body.as_str());
        }
    }
    Event::Raw
}
