//! Never evaluate a command. Only direct compiler argv can name a readable response file.
use crate::event::Event;
use std::path::Path;

pub fn basename(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}
/// Read a bounded, local GCC/Clang response file, never a path from build output.
/// Keep the original argv for exec. Do not follow nested @-files or block on a FIFO.
pub fn direct(argv: &[String]) -> Event {
    let Some(exe) = argv.first() else {
        return Event::Raw;
    };
    if !matches!(
        tool_name(exe),
        "cc" | "gcc" | "g++" | "c++" | "clang" | "clang++" | "ld"
    ) || !argv[1..].iter().any(|a| a.starts_with('@'))
    {
        return parse(argv);
    }
    let mut expanded = vec![exe.clone()];
    let mut available = 256 * 1024;
    for arg in &argv[1..] {
        if let Some(name) = arg.strip_prefix('@') {
            let Some(words) = response(name, &mut available) else {
                return parse(argv);
            };
            expanded.extend(words);
        } else {
            expanded.push(arg.clone())
        }
    }
    parse(&expanded)
}

fn response(name: &str, available: &mut u64) -> Option<Vec<String>> {
    use std::{fs, io::Read, os::unix::fs::OpenOptionsExt};
    let root = std::env::current_dir().ok()?;
    let path = fs::canonicalize(name).ok()?;
    if !path.starts_with(&root)
        || root == Path::new("/")
        || !matches!(suffix(path.to_str()?), "rsp" | "args" | "response")
    {
        return None;
    }
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let info = f.metadata().ok()?;
    if !info.is_file() || info.len() > *available {
        return None;
    }
    let mut data = String::new();
    f.take(*available + 1).read_to_string(&mut data).ok()?;
    *available = available.checked_sub(data.len() as u64)?;
    if data.contains(['\0', '#', '\x1b']) {
        return None;
    }
    let args = shell_words::split(&data).ok()?;
    if args
        .iter()
        .any(|s| s.starts_with('@') || s.chars().any(char::is_control))
    {
        return None;
    }
    Some(args)
}
pub fn tool_name(s: &str) -> &str {
    let name = basename(s);
    let stem = match name.rsplit_once('-') {
        Some((stem, n)) if n.bytes().all(|c| c.is_ascii_digit() || c == b'.') => stem,
        _ => name,
    };
    for tool in [
        "gcc-ar",
        "llvm-ar",
        "llvm-objdump",
        "llvm-objcopy",
        "clang++",
        "clang",
        "g++",
        "gcc",
        "c++",
        "cc",
        "objcopy",
        "objdump",
        "ar",
        "as",
        "ld.lld",
        "ld.bfd",
        "ld",
    ] {
        if stem == tool
            || stem
                .strip_suffix(tool)
                .is_some_and(|p| p.ends_with('-') && p[..p.len() - 1].contains('-'))
        {
            return match tool {
                "gcc-ar" | "llvm-ar" => "ar",
                "llvm-objdump" => "objdump",
                "llvm-objcopy" => "objcopy",
                "ld.lld" | "ld.bfd" => "ld",
                _ => tool,
            };
        }
    }
    name
}

fn suffix(s: &str) -> &str {
    Path::new(s)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
}
fn source(s: &str) -> bool {
    matches!(
        suffix(s),
        "c" | "i"
            | "ii"
            | "C"
            | "cc"
            | "cpp"
            | "cxx"
            | "c++"
            | "m"
            | "mm"
            | "s"
            | "S"
            | "asm"
            | "sx"
            | "cu"
            | "cppm"
    )
}
fn object(s: &str) -> bool {
    matches!(suffix(s), "o" | "obj" | "a" | "so" | "lo" | "bc" | "rlib")
}
fn rtl(s: &str) -> bool {
    matches!(suffix(s), "v" | "sv" | "vh" | "svh" | "vhd" | "vhdl")
}
fn assignment(s: &str) -> bool {
    s.split_once('=').is_some_and(|(key, _)| {
        !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

pub fn split(line: &str) -> Option<Vec<String>> {
    // shell-words treats operators like text. Check operators outside quotes
    // first so -DHEADER="<file.h>" is not confused with shell redirection.
    let mut quote = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quote != Some('\'') => {
                chars.next();
            }
            '\'' | '"' if quote == Some(c) => quote = None,
            '\'' | '"' if quote.is_none() => quote = Some(c),
            '$' | '\x60' if quote != Some('\'') => return None,
            ';' | '|' | '&' | '<' | '\0' if quote.is_none() => return None,
            '>' if quote.is_none() && !line.contains("/verilator_includer ") => return None,
            _ => {}
        }
    }
    let mut args = shell_words::split(line).ok()?;
    let mut i = 0;
    while let Some(word) = args.get(i) {
        if assignment(word)
            || matches!(
                basename(word),
                "env" | "ccache" | "sccache" | "distcc" | "icecc"
            )
        {
            i += 1
        } else {
            break;
        }
    }
    args.drain(..i);
    (!args.is_empty()).then_some(args)
}

#[derive(Default)]
struct Args<'a> {
    files: Vec<&'a str>,
    output: Option<&'a str>,
    language: Option<&'a str>,
    compile: bool,
    preprocess: bool,
    assembly: bool,
    check: bool,
    response: bool,
}
fn operands(a: &[String]) -> Option<Args<'_>> {
    let mut p = Args::default();
    let mut words = a.iter().map(String::as_str);
    while let Some(w) = words.next() {
        match w {
            "-o" | "--output" => p.output = Some(words.next()?),
            "-x" => p.language = Some(words.next()?),
            "-c" | "--compile" => p.compile = true,
            "-E" | "-M" | "-MM" => p.preprocess = true,
            "-S" => p.assembly = true,
            "-fsyntax-only" => p.check = true,
            "-include" | "-include-pch" | "-imacros" | "-isystem" | "-idirafter" | "-iquote"
            | "-isysroot" | "-MF" | "-MT" | "-MQ" | "-MJ" | "-Xclang" | "-Xassembler"
            | "-Xlinker" | "-Xpreprocessor" | "-target" | "--target" | "--sysroot" | "-arch"
            | "-I" | "-L" | "-D" | "-U" | "-l" | "-B" | "-T" | "-e" | "-z" | "-march"
            | "-CFLAGS" | "-LDFLAGS" | "--top-module" | "--top" | "-Mdir" | "--Mdir" | "-s"
            | "-f" | "-F" | "-y" | "-P" | "-vlib" | "-t" | "-b" | "-I-" | "--out-fmt"
            | "--prefix" | "--exe-name" | "-m" | "-j" | "-J" | "-O" | "-R" | "-K" => {
                // Common switches which can also appear without a value.
                if !matches!(w, "-O" | "-s" | "-P" | "-I-" | "-j") {
                    words.next()?;
                }
            }
            "--" => {
                p.files.extend(words);
                break;
            }
            "-" => p.files.push(w),
            _ if w.starts_with('@') => {
                p.response = true;
                p.files.push(w)
            }
            _ if w.starts_with("--output=") => p.output = w.strip_prefix("--output="),
            _ if w.starts_with("-o") && !w.starts_with("-openmp") => p.output = Some(&w[2..]),
            _ if w.starts_with('-') || w.starts_with('+') => {}
            _ => p.files.push(w),
        }
    }
    Some(p)
}

fn compiler(tool: &str, a: &[String], p: &Args<'_>) -> Event {
    if a.iter().any(|w| {
        matches!(
            w.as_str(),
            "--version"
                | "-###"
                | "--help"
                | "-dumpmachine"
                | "-dumpversion"
                | "-print-search-dirs"
        )
    }) {
        return Event::Raw;
    }
    let src: Vec<String> = p
        .files
        .iter()
        .filter(|s| source(s) || **s == "-" || s.starts_with('@') || p.language.is_some())
        .map(|s| s.to_string())
        .collect();
    if p.check || p.preprocess || p.assembly || p.compile || tool == "as" {
        let label = if p.check {
            "CHECK"
        } else if p.preprocess {
            "CPP"
        } else if p.assembly
            || tool == "as"
            || p.language.is_some_and(|l| l.starts_with("assembler"))
            || src
                .first()
                .is_some_and(|s| matches!(suffix(s), "s" | "S" | "asm" | "sx"))
        {
            "AS"
        } else if p.language.is_some_and(|l| l.contains("++"))
            || (p.language.is_none()
                && (tool.ends_with("++")
                    || src.first().is_some_and(|s| {
                        matches!(
                            suffix(s),
                            "C" | "cc" | "cpp" | "cxx" | "c++" | "ii" | "cppm" | "mm"
                        )
                    })))
        {
            "CXX"
        } else {
            "CC"
        };
        return Event::inputs(label, src);
    }
    if p.response {
        return Event::Raw;
    } // A hidden -c in a response file cannot be ruled out.
    if !src.is_empty() || p.files.iter().any(|s| object(s)) {
        return Event::action(
            if tool == "ld" { "LD" } else { "LINK" },
            p.output.unwrap_or("a.out"),
        );
    }
    Event::Raw
}

pub fn parse(args: &[String]) -> Event {
    let Some((exe, a)) = args.split_first() else {
        return Event::Raw;
    };
    let tool = tool_name(exe);
    if let Some(event) = super::toolchains::classify(tool, a) {
        return event;
    }
    let Some(p) = operands(a) else {
        return Event::Raw;
    };
    match tool {
        "cc" | "gcc" | "g++" | "c++" | "clang" | "clang++" | "as" | "ld" => compiler(tool, a, &p),
        "ar" => {
            let mode = a.first().map_or("", |s| s.trim_start_matches('-'));
            if mode.contains(['r', 'q', 's'])
                && !mode.starts_with('-')
                && let Some(lib) = a
                    .iter()
                    .skip(1)
                    .find(|s| !s.starts_with('-') && s.ends_with(".a"))
            {
                return Event::action("AR", lib);
            }
            Event::Raw
        }
        "objcopy" | "objdump" => p.files.last().map_or(Event::Raw, |path| {
            Event::action(if tool == "objcopy" { "COPY" } else { "DUMP" }, *path)
        }),
        "iverilog" | "verilator" | "verilator_bin" => {
            let label = if a.iter().any(|w| w == "--lint-only" || w == "-lint-only") {
                "LINT"
            } else if a.iter().any(|w| w == "-E") {
                "CPP"
            } else {
                "RTL"
            };
            let files = p
                .files
                .iter()
                .filter(|s| rtl(s) || s.starts_with('@'))
                .map(|s| s.to_string())
                .collect();
            Event::inputs(label, files)
        }
        "vvp" => p
            .files
            .first()
            .map_or(Event::Raw, |s| Event::action("SIM", *s)),
        "rustc" => Event::inputs(
            "RUSTC",
            p.files
                .iter()
                .filter(|s| s.ends_with(".rs"))
                .map(|s| s.to_string())
                .collect(),
        ),
        "python" | "python3" if a.len() >= 3 && basename(&a[0]) == "auto_pin_bind.py" => {
            Event::action("GEN", a.last().unwrap())
        }
        "python" | "python3"
            if a.len() >= 3
                && basename(&a[0]) == "verilator_includer"
                && a[a.len() - 2] == ">"
                && a.iter().filter(|s| s.as_str() == ">").count() == 1 =>
        {
            Event::action("GEN", a.last().unwrap())
        }
        "cp" | "install" if p.files.len() >= 2 => Event::action(
            if tool == "cp" { "COPY" } else { "INSTALL" },
            *p.files.last().unwrap(),
        ),
        "mkdir" if a.first().is_some_and(|s| s == "-p") && a.len() > 1 => Event::Internal,
        "rm" if !p.files.is_empty()
            && p.files
                .iter()
                .all(|s| s.ends_with(".verilator_deplist.tmp")) =>
        {
            Event::Internal
        }
        "rm" if !p.files.is_empty() && a.iter().any(|s| s.starts_with('-') && s.contains('r')) => {
            Event::inputs("CLEAN", p.files.iter().map(|s| s.to_string()).collect())
        }
        "yosys" if a.iter().any(|s| s == "-s" || s.ends_with(".ys")) => a
            .iter()
            .find(|s| s.ends_with(".ys"))
            .map_or(Event::Raw, |f| Event::action("SYNTH", f)),
        "cmake" if a.first().is_some_and(|s| s == "--build") && a.len() >= 2 => {
            Event::action("BUILD", &a[1])
        }
        "cmake" if a.iter().any(|s| s == "-S" || s == "-B") => Event::action("CONFIG", a.join(" ")),
        _ => Event::Raw,
    }
}
