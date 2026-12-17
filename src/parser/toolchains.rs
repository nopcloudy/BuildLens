//! Opt-in recognizers for compilers and build front ends. The same decision
//! gates direct execution and classification of echoed commands.
use super::command::basename;
use crate::event::{Event, Level};
use regex::Regex;
use std::sync::LazyLock;

pub const TOOLS: &str = include_str!("../../integrations/tools.txt");

/// File-driven compilers. A suffix alone never identifies a command.
fn compiler(tool: &str) -> Option<(&'static str, &'static str)> {
    Some(match tool {
        "javac" => ("JAVAC", "java"),
        "kotlinc" | "kotlinc-jvm" => ("KOTLIN", "kt kts"),
        "scalac" => ("SCALA", "scala"),
        "groovyc" => ("GROOVY", "groovy"),
        "csc" | "mcs" => ("CS", "cs"),
        "fsc" => ("FS", "fs fsi fsx"),
        "swiftc" => ("SWIFT", "swift"),
        "ocamlc" | "ocamlopt" => ("OCAML", "ml mli"),
        "ghc" => ("GHC", "hs lhs"),
        "elixirc" => ("ELIXIR", "ex exs"),
        "erlc" => ("ERLANG", "erl"),
        "gfortran" | "flang" | "flang-new" | "ifort" | "ifx" => {
            ("FC", "f for f77 f90 f95 f03 f08 f18 fpp")
        }
        "gnatmake" | "gnatgcc" => ("ADA", "adb ads"),
        "fpc" => ("PASCAL", "pas pp p lpr"),
        "ldc2" | "dmd" | "gdc" => ("D", "d di"),
        "nvcc" => ("CUDA", "cu cuh cpp cc cxx"),
        "hipcc" => ("HIP", "hip cu cpp cc cxx"),
        "icx" | "emcc" => ("CC", "c cc cpp cxx m mm"),
        "icpx" | "nvc++" | "em++" | "clang-cl" => ("CXX", "cpp cc cxx c mm"),
        "cpp" => ("CPP", "c cpp cc h hpp S"),
        "nasm" | "yasm" => ("AS", "asm s nasm"),
        "glslangValidator" | "glslang" | "glslc" | "dxc" => (
            "SHADER",
            "vert frag tesc tese geom comp mesh task glsl hlsl rgen rmiss rchit",
        ),
        "spirv-as" => ("SPIRV", "spvasm"),
        "wat2wasm" => ("WASM", "wat wast"),
        "protoc" => ("PROTO", "proto"),
        "thrift" => ("GEN", "thrift"),
        "bison" => ("BISON", "y yy ypp"),
        "flex" => ("FLEX", "l ll lex"),
        "swig" => ("SWIG", "i"),
        "esbuild" | "swc" | "babel" => ("BUNDLE", "js ts tsx jsx mts cjs mjs vue css"),
        "cython" | "cythonize" => ("CYTHON", "pyx py"),
        "luac" => ("LUA", "lua"),
        "latex" | "pdflatex" | "xelatex" | "lualatex" | "latexmk" => ("TEX", "tex ltx"),
        _ => return None,
    })
}

fn sources(a: &[String], extensions: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut skip = false;
    for word in a {
        if skip {
            skip = false;
            continue;
        }
        if matches!(
            word.as_str(),
            "-o" | "--output"
                | "-d"
                | "-I"
                | "-L"
                | "-D"
                | "-include"
                | "-isystem"
                | "-classpath"
                | "-cp"
                | "--class-path"
                | "-MF"
                | "-MT"
                | "-MQ"
                | "-x"
                | "-target"
                | "-Xcompiler"
                | "-Xlinker"
                | "--out-file"
                | "-Fo"
                | "-h"
                | "--out-dir"
                | "-fmodule-file"
        ) {
            skip = true;
            continue;
        }
        if !word.starts_with('-')
            && word.rsplit_once('.').is_some_and(|(_, ext)| {
                extensions
                    .split_whitespace()
                    .any(|e| ext.eq_ignore_ascii_case(e))
            })
        {
            files.push(word.clone());
        }
    }
    files
}

fn target(tool: &str, action: &str, tag: &str, rest: &[String]) -> Event {
    let mut text = format!("{tool} {action}");
    let mut skip = false;
    for s in rest {
        if skip {
            skip = false;
            continue;
        }
        if matches!(
            s.as_str(),
            "-o" | "-p"
                | "-j"
                | "-C"
                | "--output"
                | "--project"
                | "--config"
                | "-c"
                | "--configuration"
                | "-tags"
                | "-ldflags"
                | "-gcflags"
                | "-modfile"
                | "-buildmode"
                | "-target"
        ) {
            skip = true;
            continue;
        }
        if !s.starts_with('-') {
            text.push(' ');
            text.push_str(s)
        }
    }
    Event::action(tag, text)
}

/// None means this is an older built-in; Some(Raw) means we know the driver
/// but must not touch this invocation (REPL, runtime, queries, pipelines).
pub fn classify(tool: &str, a: &[String]) -> Option<Event> {
    let first = a.first().map_or("", String::as_str);
    let next = a.get(1).map_or("", String::as_str);
    let has = |m: &[&str]| a.iter().any(|w| m.contains(&w.as_str()));
    if let Some((mut label, ext)) = compiler(tool) {
        if has(&[
            "--interactive",
            "-interactive",
            "-i-repl",
            "-script",
            "--run",
            "-run",
            "--watch",
            "--serve",
            "-e",
            "--show-options",
            "--numeric-version",
        ]) || (label == "TEX"
            && !a.iter().any(|s| {
                s.starts_with("-interaction=nonstopmode") || s.starts_with("-interaction=batchmode")
            }))
        {
            return Some(Event::Raw);
        }
        let inputs = sources(a, ext);
        if has(&["-fsyntax-only", "-typecheck", "-fno-code"]) || tool == "luac" && has(&["-p"]) {
            label = "CHECK"
        } else if has(&["-E"]) {
            label = "CPP"
        } else if has(&["-S"]) && matches!(label, "CC" | "CXX" | "FC" | "CUDA" | "HIP") {
            label = "AS"
        } else if inputs.is_empty()
            && matches!(label, "CC" | "CXX" | "FC" | "CUDA" | "HIP" | "D")
            && !sources(a, "o obj a bc").is_empty()
            && let Some(pair) = a.windows(2).find(|p| p[0] == "-o")
        {
            return Some(Event::action("LINK", &pair[1]));
        }
        return Some(Event::inputs(label, inputs));
    }
    let raw = Some(Event::Raw);
    let single = |tag| Some(target(tool, first, tag, a.get(1..).unwrap_or_default()));
    let pair = |tag| {
        Some(target(
            tool,
            &format!("{first} {next}"),
            tag,
            a.get(2..).unwrap_or_default(),
        ))
    };
    let build_words = [
        "build",
        "compile",
        "assemble",
        "bundle",
        "package",
        "classes",
        "typecheck",
        "lint",
        "check",
        "clean",
        "build:prod",
        "build:dev",
        "build:lib",
        "build:app",
    ];
    let job = |name: &str| match name {
        "lint" => "LINT",
        "typecheck" | "check" => "CHECK",
        "clean" => "CLEAN",
        "package" | "bundle" => "PACK",
        _ => "BUILD",
    };
    match tool {
        "go" => match first {
            "build" | "install" | "vet" if !has(&["-json", "-n", "-x", "-help"]) => {
                let files = sources(a, "go");
                let tag = match first {
                    "vet" => "CHECK",
                    "install" => "INSTALL",
                    _ => "GO",
                };
                if files.is_empty() {
                    single(tag)
                } else {
                    Some(Event::inputs(tag, files))
                }
            }
            _ => raw,
        },
        "zig" => match first {
            "build" if next.is_empty() || next.starts_with('-') => single("BUILD"),
            "build-exe" | "build-lib" | "build-obj" | "ast-check" => Some(Event::inputs(
                if first == "ast-check" { "CHECK" } else { "ZIG" },
                sources(a, "zig"),
            )),
            "cc" | "c++" => Some(super::command::parse(a)),
            _ => raw,
        },
        "nim"
            if matches!(first, "c" | "cpp" | "js" | "compile" | "check")
                && !a.iter().any(|s| s == "-r" || s.starts_with("--run")) =>
        {
            Some(Event::inputs(
                if first == "check" { "CHECK" } else { "NIM" },
                sources(a, "nim"),
            ))
        }
        "swift" | "nimble" | "cabal" | "stack" | "dune" | "mix"
            if matches!(first, "build" | "compile" | "clean") =>
        {
            single(job(first))
        }
        "dotnet"
            if matches!(
                first,
                "build" | "publish" | "pack" | "clean" | "msbuild" | "restore"
            ) =>
        {
            single(match first {
                "pack" => "PACK",
                "clean" => "CLEAN",
                "restore" => "CONFIG",
                _ => "BUILD",
            })
        }
        "meson" if matches!(first, "setup" | "compile" | "configure" | "install") => {
            single(match first {
                "setup" | "configure" => "CONFIG",
                "install" => "INSTALL",
                _ => "BUILD",
            })
        }
        "bazel" | "bazelisk" | "xmake" if matches!(first, "build" | "clean") => single(job(first)),
        "scons" | "xmake" if a.is_empty() => Some(Event::action("BUILD", tool)),
        "scons" if matches!(first, "-c" | "--clean") => single("CLEAN"),
        "sbt" | "mill" => {
            // Scala launchers also host REPLs, applications and tests.
            let mut last = None;
            for arg in a.iter().filter(|arg| !arg.starts_with('-')) {
                let task = arg.rsplit(['.', '/', ':']).next().unwrap_or("").trim();
                if !matches!(
                    task,
                    "compile" | "clean" | "package" | "assembly" | "jar" | "doc"
                ) {
                    return raw;
                }
                last = Some(task);
            }
            last.map_or(raw, |task| {
                single(match task {
                    "assembly" | "jar" => "PACK",
                    _ => job(task),
                })
            })
        }
        "gradle" | "gradlew" | "mvn" | "mvnw" | "ant"
            if !a.is_empty()
                && a.iter().all(|s| {
                    s.starts_with('-')
                        || build_words.contains(&s.rsplit(':').next().unwrap_or(s.as_str()))
                }) =>
        {
            let name = a.iter().rev().find(|s| !s.starts_with('-'));
            name.map_or(raw, |s| single(job(s)))
        }
        "tsc" | "vue-tsc" | "svelte-check"
            if !has(&[
                "-w",
                "--watch",
                "--init",
                "--showConfig",
                "--listFilesOnly",
                "--help",
                "-h",
            ]) =>
        {
            let inputs = sources(a, "ts tsx mts cts js jsx svelte vue");
            let tag = if has(&["--noEmit"]) || tool == "svelte-check" {
                "CHECK"
            } else {
                "TSC"
            };
            if !inputs.is_empty() {
                Some(Event::inputs(tag, inputs))
            } else {
                Some(Event::action(
                    tag,
                    a.windows(2)
                        .find(|p| matches!(p[0].as_str(), "-p" | "--project"))
                        .map_or(tool, |p| &p[1]),
                ))
            }
        }
        "python" | "python3"
            if first == "-m" && matches!(next, "py_compile" | "compileall" | "build" | "mypy") =>
        {
            pair(match next {
                "mypy" => "CHECK",
                "build" => "BUILD",
                _ => "PY",
            })
        }
        "python" | "python3"
            if matches!(basename(first), "auto_pin_bind.py" | "verilator_includer") =>
        {
            None
        }
        "ruby" if first == "-c" => Some(Event::inputs("CHECK", sources(a, "rb"))),
        "php" if matches!(first, "-l" | "--syntax-check") => {
            Some(Event::inputs("CHECK", sources(a, "php")))
        }
        "node" if matches!(first, "--check" | "-c") => {
            Some(Event::inputs("CHECK", sources(a, "js mjs cjs")))
        }
        "mypy" | "pyright" if !first.is_empty() && !has(&["--watch", "--outputjson"]) => {
            single("CHECK")
        }
        "ruff" if first == "check" => single("LINT"),
        "bun" | "npm" | "pnpm" | "yarn"
            if matches!(first, "run" | "run-script") && build_words.contains(&next) =>
        {
            pair(job(next))
        }
        "pnpm" | "yarn" | "bun" if build_words.contains(&first) => single(job(first)),
        "vite" | "flutter" if first == "build" => single("BUILD"),
        "dart" | "deno" if matches!(first, "compile" | "bundle" | "check" | "analyze") => {
            single(if matches!(first, "check" | "analyze") {
                "CHECK"
            } else {
                "BUILD"
            })
        }
        "rollup" | "webpack"
            if !has(&["serve", "watch", "-w", "--watch", "--stdin"])
                && (has(&["-c", "--config", "build"])
                    || !sources(a, "ts tsx js jsx").is_empty()) =>
        {
            single("BUNDLE")
        }
        "capnp" if first == "compile" => Some(Event::inputs("GEN", sources(a, "capnp"))),
        "ghdl" | "nvc"
            if has(&["-a", "-e", "-s", "--synth"]) && !has(&["-r", "--elab-run", "--run"]) =>
        {
            let tag = if has(&["-e"]) {
                "ELAB"
            } else if has(&["--synth"]) {
                "SYNTH"
            } else if has(&["-s"]) {
                "CHECK"
            } else {
                "RTL"
            };
            single(tag)
        }
        "nim" | "nimble" | "swift" | "cabal" | "stack" | "dune" | "mix" | "dotnet" | "meson"
        | "bazel" | "bazelisk" | "xmake" | "scons" | "gradle" | "gradlew" | "mvn" | "mvnw"
        | "ant" | "tsc" | "vue-tsc" | "svelte-check" | "python" | "python3" | "ruby" | "php"
        | "node" | "mypy" | "pyright" | "ruff" | "bun" | "npm" | "pnpm" | "yarn" | "vite"
        | "flutter" | "dart" | "deno" | "rollup" | "webpack" | "capnp" | "ghdl" | "nvc" => raw,
        _ => None,
    }
}

static VENDOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(?:.+\(\d+(?:,\d+)*\)|.+:\d+(?::\d+)?|(?:CSC|FSC|MSBUILD|tsc|cl|LINK|nvcc|fatal))\s*:\s*(error|warning|fatal error|note)(?:\s+[a-z]+\d+)?(?:\s*:|\s|$)").unwrap()
});
static FILE_ERROR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^(?:.+\.(?:go|zig|vhd|vhdl|proto|rb|kt|kts|hs|ml|ex|exs|py):\d+(?::\d+)?: (?:undefined:|cannot |syntax error|expected |not enough |too many |invalid |no declaration|unexpected |missing |undeclared |mismatched |unknown |use of |[A-Z].*expected)|(?:SyntaxError|IndentationError|TabError|ModuleNotFoundError|ImportError|TypeError|ReferenceError): |error TS[0-9]+:|(?:ERROR|WARNING): .+:\d+:)").unwrap()
});

pub fn diagnostic(s: &str) -> Option<Level> {
    if s.starts_with("e: ") && (s.contains(".kt:") || s.contains(".kt("))
        || s.starts_with("[ERROR] ")
        || s.starts_with("FAILURE: Build failed with an exception.")
        || s.starts_with("FAILED: ")
    {
        return Some(Level::Error);
    }
    if s.starts_with("w: ") && s.contains(".kt:") || s.starts_with("[WARNING] ") {
        return Some(Level::Warning);
    }
    if let Some(c) = VENDOR.captures(s) {
        return Some(match c[1].to_ascii_lowercase().as_str() {
            "warning" => Level::Warning,
            "note" => Level::Note,
            "fatal error" => Level::Fatal,
            _ => Level::Error,
        });
    }
    FILE_ERROR
        .is_match(s)
        .then_some(if s.starts_with("WARNING:") {
            Level::Warning
        } else {
            Level::Error
        })
}

pub fn status(s: &str) -> Option<Event> {
    if let Some(task) = s.strip_prefix("> Task ")
        && task.starts_with(':')
    {
        return Some(Event::action("BUILD", task));
    }
    if let Some((project, path)) = s.split_once(" -> ")
        && (path.ends_with(".dll") || path.ends_with(".exe"))
        && !project.contains(' ')
    {
        return Some(Event::action("BUILD", s));
    }
    for (prefix, tag) in [
        ("[INFO] Compiling ", "BUILD"),
        ("[INFO] Building jar: ", "PACK"),
        ("Compiling Fortran object ", "FC"),
        ("Building CUDA object ", "CUDA"),
        ("Building Fortran object ", "FC"),
        ("Building HIP object ", "HIP"),
        ("Building Swift object ", "SWIFT"),
        ("Building OBJC object ", "OBJC"),
        ("Building OBJCXX object ", "OBJCXX"),
        ("Linking Fortran executable ", "LINK"),
        ("Linking CUDA executable ", "LINK"),
        ("Compiling C object ", "CC"),
        ("Compiling C++ object ", "CXX"),
        ("Linking target ", "LINK"),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return Some(Event::action(tag, rest));
        }
    }
    None
}
