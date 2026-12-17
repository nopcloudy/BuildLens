use crate::event::Level;
use regex::Regex;
use std::sync::LazyLock;

// Require a diagnostic header. A program printing "ERROR ..." or "RUN ..." is data.
static LOCATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(?:.+?:[0-9]+(?::[0-9]+)?(?::[0-9]+)?|(?:.*[/\\])?(?:[\w.+-]+-)?(?:gcc|g\+\+|cc1plus|cc1|clang\+*|collect2|ld(?:\.lld|\.bfd)?|as|ar|objcopy|objdump|iverilog|vvp|ninja|rustc|verilator)(?:-[0-9.]+)?):\s*(fatal error|fatal|error|warning|note|hint|help|syntax error|错误|警告|致命错误|附注)(?:\[[^\]]+\])?(?::|：|\s|$)"
).unwrap()
});
static MAKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:.*/)?g?make(?:\[\d+\])?|(?:.*[/\\])?[^:]+(?:[Mm]akefile|\.mk):[0-9]+|[^:]+:[0-9]+):\s*\*\*\*").unwrap()
});
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:.*[/\\])?(?:[\w.-]+-)?ld(?:\.lld|\.bfd)?: |.+:\s*).*?(?:undefined reference|multiple definition|cannot find -l|file format not recognized|undefined symbol|cannot open output file|undefined references)").unwrap()
});

pub fn classify(s: &str, compiler_stream: bool) -> Option<Level> {
    use Level::*;
    if s.starts_with("%Warning:")
        || s.starts_with("%Warning-")
        || s.starts_with("CMake Warning")
        || s.starts_with("[warn] ")
        || s.starts_with("WARNING: Wire ")
        || (s.starts_with("make") && s.contains(": warning: "))
    {
        return Some(Warning);
    }
    if s.starts_with("%Fatal") {
        return Some(Fatal);
    }
    if s.starts_with("%Error:")
        || s.starts_with("%Error-")
        || s.starts_with("CMake Error")
        || s.starts_with("[error] ")
        || s.starts_with("FATAL: ") && s.contains(".v:")
        || s.starts_with("ERROR: ") && s.contains(".sv:")
    {
        return Some(Error);
    }
    if s.starts_with("error[E") || compiler_stream && s.starts_with("error: ") {
        return Some(Error);
    }
    if compiler_stream {
        if s.starts_with("warning: ") {
            return Some(Warning);
        }
        if s.starts_with("note: ") || s.starts_with("help: ") {
            return Some(Note);
        }
    }
    if !s.contains(':') {
        return None;
    }
    if s.starts_with("make") && s.contains(": *** Waiting for unfinished jobs") {
        return None;
    }
    if let Some(cap) = LOCATION.captures(s) {
        return Some(match cap[1].to_ascii_lowercase().as_str() {
            "fatal error" | "fatal" | "致命错误" => Fatal,
            "note" | "hint" | "help" | "附注" => Note,
            "warning" | "警告" => Warning,
            _ => Error,
        });
    }
    if MAKE.is_match(s) || LINK.is_match(s) {
        return Some(Error);
    }
    if s.starts_with("make") && s.contains(": *** ") && !s.contains("Waiting for unfinished jobs") {
        return Some(Error);
    }
    if s.contains(".v:") || s.contains(".sv:") {
        if s.contains(": error:") || s.contains(": syntax error") || s.contains(": Syntax error") {
            return Some(Error);
        }
        if s.contains(": warning:") {
            return Some(Warning);
        }
    }
    None
}
