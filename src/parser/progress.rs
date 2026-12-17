use crate::event::Event;
use regex::Regex;
use std::sync::LazyLock;
static PROGRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\[\s*\d+(?:/\d+|%)\])\s+(.+)$").unwrap());

pub fn parse(s: &str) -> Option<Event> {
    if let Some(c) = PROGRESS.captures(s) {
        let body = &c[2];
        let mut event = if let Some(action) = cmake(body) {
            action
        } else if let Some(args) = super::command::split(body) {
            super::command::parse(&args)
        } else {
            Event::Raw
        };
        if let Event::Action { progress, .. } = &mut event {
            *progress = Some(c[1].to_owned());
            return Some(event);
        }
        // Ninja also prints arbitrary descriptions. Do not invent a stage for those.
        return Some(Event::Raw);
    }
    cmake(s)
}
fn cmake(s: &str) -> Option<Event> {
    if let Some(event) = super::toolchains::status(s) {
        return Some(event);
    }
    for (prefix, label) in [
        ("Building CXX object ", "CXX"),
        ("Building C object ", "CC"),
        ("Building ASM object ", "AS"),
        ("Linking CXX static library ", "AR"),
        ("Linking C static library ", "AR"),
        ("Linking CXX executable ", "LINK"),
        ("Linking C executable ", "LINK"),
        ("Linking C shared library ", "LINK"),
        ("Linking CXX shared library ", "LINK"),
        ("Generating ", "GEN"),
        ("Built target ", "BUILD"),
        ("-- Configuring done", "CONFIG"),
        ("-- Generating done", "GEN"),
        ("-- Installing: ", "INSTALL"),
    ] {
        if let Some(t) = s.strip_prefix(prefix) {
            return Some(Event::action(
                label,
                if prefix.starts_with("-- ") && !prefix.ends_with(' ') {
                    &s[3..]
                } else {
                    t
                },
            ));
        }
    }
    None
}

pub fn secondary(s: &str) -> Option<Event> {
    for (prefix, label) in [
        ("Compiling ", "BUILD"),
        ("Checking ", "CHECK"),
        ("Documenting ", "GEN"),
        ("Running unittests ", "TEST"),
        ("Running tests/", "TEST"),
        ("[info] compiling ", "BUILD"),
        ("[info] Elaborating ", "ELAB"),
        ("[info] Generating FIRRTL ", "GEN"),
        ("[info] running chisel", "ELAB"),
    ] {
        if let Some(body) = s.strip_prefix(prefix) {
            if matches!(prefix, "Compiling " | "Checking " | "Documenting ") && !body.contains(" v")
            {
                continue;
            }
            return Some(Event::action(
                label,
                if prefix == "Running tests/" || prefix == "[info] running chisel" {
                    s
                } else {
                    body
                },
            ));
        }
    }
    if s.contains("Executing SYNTH pass") && s.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return Some(Event::action("SYNTH", s));
    }
    if s.contains("Executing Verilog-2005 frontend: ")
        && let Some((_, f)) = s.split_once("frontend: ")
    {
        return Some(Event::action("RTL", f));
    }
    None
}
