//! Detailed output is a view of the observed command. Keep spelling (including
//! quotes) separate from the decoded values used to classify options.
use super::{Renderer, theme};
use crate::{
    event::Event,
    parser::{self, command},
};
use std::io::{self, Write};
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub(super) struct Nesting {
    // At -jN, two sibling makes may both enter before either leaves.
    active: [usize; 8],
}
impl Nesting {
    fn indent(&self) -> usize {
        self.active
            .iter()
            .rposition(|n| *n > 0)
            .map_or(0, |i| 2 * (i + 1))
    }
    fn directory(&mut self, s: &str) -> usize {
        let level = s
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once("]:"))
            .and_then(|(num, _)| num.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, self.active.len());
        let count = &mut self.active[level - 1];
        if s.contains(": Leaving directory ") || s.contains(": 离开目录") {
            *count = count.saturating_sub(1);
        } else {
            *count += 1;
        }
        2 * level
    }
}

// Split at unquoted argument boundaries only. In particular \⏎ is not a
// literal argument, and neither spaces nor escapes inside a macro may change.
fn spellings(line: &str) -> Option<Vec<&str>> {
    let mut tokens = Vec::new();
    let mut quote = None;
    let mut start = None;
    let mut chars = line.char_indices();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' && quote != Some('\'') {
            let (_, next) = chars.next()?;
            if next == '\n' {
                if start.is_some() || quote.is_some() {
                    return None;
                }
                continue;
            }
            if next == '\r' {
                return None;
            }
            start.get_or_insert(i);
            continue;
        }
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if quote.is_none() && matches!(ch, ' ' | '\t') {
            if let Some(begin) = start.take() {
                tokens.push(&line[begin..i])
            }
            continue;
        }
        start.get_or_insert(i);
        if quote == Some(ch) {
            quote = None
        } else if quote.is_none() && matches!(ch, '\'' | '"') {
            quote = Some(ch)
        }
    }
    if quote.is_some() {
        return None;
    }
    if let Some(begin) = start {
        tokens.push(&line[begin..])
    }
    Some(tokens)
}

struct Invocation<'a> {
    raw: Vec<&'a str>,
    decoded: Vec<String>,
    program: usize,
}
impl<'a> Invocation<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        // Also rules out custom rules, Cargo status lines and other descriptions
        // which have an action label but are not literal command invocations.
        let command = command::split(line)?;
        if command::parse(&command) == Event::Raw {
            return None;
        }
        let raw = spellings(line)?;
        let decoded = shell_words::split(line).ok()?;
        if raw.len() != decoded.len() {
            return None;
        }
        let program = raw.len().checked_sub(command.len())?;
        Some(Self {
            raw,
            decoded,
            program,
        })
    }
}

fn category(s: &str) -> &'static str {
    if s == "-o"
        || s == ">"
        || s == "--output"
        || s.starts_with("--output=")
        || s == "--Mdir"
        || s == "-Mdir"
        || s == "-MF"
        || (s.starts_with("-o") && !s.starts_with("-openmp"))
    {
        "OUTPUT"
    } else if s.starts_with("-I")
        || s.starts_with("+incdir+")
        || matches!(
            s,
            "-isystem" | "-include" | "-iquote" | "-idirafter" | "-imacros"
        )
    {
        "INCLUDE"
    } else if s.starts_with("-D") || s.starts_with("-U") || s.starts_with("+define+") {
        "DEFINE"
    } else if s.starts_with("-L")
        || s.starts_with("-l")
        || s.starts_with("-Wl,")
        || matches!(s, "-pthread" | "-Xlinker" | "-static" | "-shared")
    {
        "LIB"
    } else if s.starts_with("-W") {
        "WARNFLAG"
    } else if s.starts_with('-') || s.starts_with('+') {
        "OPTION"
    } else {
        "INPUT"
    }
}

fn takes_value(s: &str) -> bool {
    matches!(
        s,
        "-D" | "-U"
            | "-I"
            | "-L"
            | "-l"
            | "-o"
            | "--output"
            | "-x"
            | "-include"
            | "-include-pch"
            | "-imacros"
            | "-isystem"
            | "-idirafter"
            | "-iquote"
            | "-isysroot"
            | "-MF"
            | "-MT"
            | "-MQ"
            | "-MJ"
            | "-Xclang"
            | "-Xassembler"
            | "-Xlinker"
            | "-Xpreprocessor"
            | "-target"
            | "--target"
            | "--sysroot"
            | "-arch"
            | "-B"
            | "-T"
            | "-e"
            | "-z"
            | "-march"
            | "--top-module"
            | "--top"
            | "-Mdir"
            | "--Mdir"
            | "-f"
            | "-F"
            | "-y"
            | "-t"
            | "-b"
            | "-J"
            | "-R"
            | "-K"
            | "--prefix"
            | "--x-assign"
            | "--x-initial"
            | "--threads"
            | "--language"
            | "--timing-mode"
            | ">"
    )
}

impl Renderer<'_> {
    fn ink(&self, kind: &str, s: &str) -> String {
        theme::paint(self.cfg, kind, s, self.color)
    }

    fn command_body(&self, cmd: &Invocation<'_>, label: &str) -> String {
        let base = if self.cols >= 40 {
            6 + self.nesting.indent()
        } else {
            2
        };
        let continuation = base + if self.cols >= 40 { 4 } else { 2 };
        let limit = usize::from(self.cols).saturating_sub(2);
        let mut out = " ".repeat(base);
        let mut used = base;
        let mut last = "";
        let mut i = 0;
        while i < cmd.raw.len() {
            let first = i;
            let value = &cmd.decoded[i];
            let kind;
            let mut prefix = None;
            if i <= cmd.program {
                kind = label;
            } else if matches!(
                value.as_str(),
                "-CFLAGS" | "-LDFLAGS" | "--CFLAGS" | "--LDFLAGS"
            ) && i + 1 < cmd.raw.len()
            {
                // Keep Verilator's option and the argument it forwards together.
                prefix = Some(cmd.raw[i]);
                i += 1;
                kind = if value.contains("LDFLAGS") {
                    "LIB"
                } else {
                    category(&cmd.decoded[i])
                };
            } else {
                kind = category(value);
                if (takes_value(value)
                    || (value == "-c"
                        && cmd.decoded.get(i + 1).is_some_and(|s| !s.starts_with('-'))))
                    && i + 1 < cmd.raw.len()
                {
                    i += 1;
                }
            }
            let width = cmd.raw[first..=i].iter().map(|w| w.width()).sum::<usize>() + i - first;
            if first != 0 {
                // A break is always *between* complete shell words. Never sort,
                // deduplicate or move link arguments to an earlier category.
                let boundary = first > cmd.program + 1 && kind != last;
                if boundary || used + 1 + width > limit {
                    out.push_str(" \\\n");
                    out.push_str(&" ".repeat(continuation));
                    used = continuation;
                } else {
                    out.push(' ');
                    used += 1
                }
            }
            if let Some(p) = prefix {
                out.push_str(&self.ink("AUX", p));
                out.push(' ');
                out.push_str(&self.ink(kind, cmd.raw[i]));
            } else {
                out.push_str(&self.ink(kind, cmd.raw[first]));
                if first != i {
                    out.push(' ');
                    out.push_str(&self.ink(
                        if kind == "OUTPUT" { "OUTPUT" } else { "INPUT" },
                        cmd.raw[i],
                    ));
                }
            }
            used += width;
            last = kind;
            i += 1;
        }
        out.push('\n');
        out
    }

    pub(super) fn verbose(
        &mut self,
        w: &mut impl Write,
        event: &Event,
        raw: &[u8],
    ) -> io::Result<()> {
        if raw.is_empty() {
            return Ok(());
        }
        let Some(plain) = parser::plain(raw) else {
            return w.write_all(raw);
        };
        let line = plain.trim_end_matches(['\n', '\r']);
        let indent = self.nesting.indent();
        match event {
            Event::Directory => {
                let spaces = self.nesting.directory(line);
                writeln!(w, "{:spaces$}{}", "", self.ink("AUX", line))
            }
            Event::Action { label, inputs, .. } => {
                if let Some(cmd) = Invocation::parse(line) {
                    let paths = inputs
                        .iter()
                        .map(|s| self.paths.format(s))
                        .collect::<Vec<_>>()
                        .join("  ");
                    let body = self.command_body(&cmd, label);
                    writeln!(w, "{:indent$}{}{}", "", self.label(label), paths)?;
                    w.write_all(body.as_bytes())
                } else if let Some(rest) =
                    line.strip_prefix("+ ").and_then(|s| s.strip_prefix(label))
                {
                    writeln!(w, "{:indent$}  + {}{rest}", "", self.ink(label, label))
                } else {
                    // Keep the original description and any native progress marker.
                    writeln!(w, "{:indent$}{}{}", "", self.label(label), line)
                }
            }
            Event::Internal => writeln!(w, "{:indent$}    {}", "", self.ink("AUX", line)),
            Event::Raw if line.starts_with("- V e r i l a t i o n   R e p o r t:") => {
                writeln!(w, "  {}", self.ink("RTL", line))
            }
            Event::Raw
                if line.starts_with("- Verilator: Built from ")
                    || line.starts_with("- Verilator: Walltime ") =>
            {
                writeln!(w, "      {}", self.ink("AUX", line))
            }
            _ => w.write_all(raw),
        }
    }
}
