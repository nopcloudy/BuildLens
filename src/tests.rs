use crate::{
    config::{self, Config},
    event::{Event, Level},
    parser,
};
fn parse(s: &str) -> Event {
    parser::parse(s.as_bytes(), &Config::default(), true, false)
}
fn check(s: &str, label: &str, path: &str) {
    assert_eq!(parse(s), Event::action(label, path), "{s}")
}
#[test]
fn command_stages() {
    check(
        "g++ -DVM_PREFIX_INCLUDE=\"<Vtop.h>\" -c main.cpp",
        "CXX",
        "main.cpp",
    );
    for (s, label, path) in [
        (
            "gcc -c -O3 -fPIC src/one.c -obuild/one.o",
            "CC",
            "src/one.c",
        ),
        (
            "sccache clang++ -isystem prefix -c 'some path/设计.cpp'",
            "CXX",
            "some path/设计.cpp",
        ),
        (
            "ccache riscv64-linux-gnu-gcc -c boot.S -o boot.o",
            "AS",
            "boot.S",
        ),
        (
            "CCACHE_DIR=/tmp ccache /usr/bin/riscv64-unknown-elf-g++ -c a.cc",
            "CXX",
            "a.cc",
        ),
        ("clang -S main.c -o main.s", "AS", "main.c"),
        ("gcc -E a.c", "CPP", "a.c"),
        ("g++ -c @args.rsp", "CXX", "@args.rsp"),
        ("gcc -fsyntax-only a.c", "CHECK", "a.c"),
        ("g++ a.o b.o -o build/top", "LINK", "build/top"),
        ("ld -T link.ld obj/a.o -o kernel.elf", "LD", "kernel.elf"),
        (
            "riscv64-linux-gnu-ar rcs build/lib.a foo.o",
            "AR",
            "build/lib.a",
        ),
        ("objcopy -O binary a.elf image.bin", "COPY", "image.bin"),
        ("objdump -d bin/main", "DUMP", "bin/main"),
        (
            "iverilog -g2012 -s foo -o foo.vvp src/foo.sv",
            "RTL",
            "src/foo.sv",
        ),
        ("vvp build/foo.vvp", "SIM", "build/foo.vvp"),
        ("verilator --lint-only a.sv", "LINT", "a.sv"),
        (
            "python3 /nvboard/scripts/auto_pin_bind.py top.nxdc /work/auto_bind.cpp",
            "GEN",
            "/work/auto_bind.cpp",
        ),
        (
            "+ CXX -> NVBOARD_HOME/src/keyboard.cpp",
            "CXX",
            "NVBOARD_HOME/src/keyboard.cpp",
        ),
    ] {
        check(s, label, path)
    }
}
#[test]
fn single_rtl_operation() {
    let s = "verilator -cc --top-module top \\\n   rtl/top.v \"rtl/按键 控制.sv\" -CFLAGS '-I/long' --exe main.cpp";
    assert_eq!(
        parse(s),
        Event::inputs("RTL", vec!["rtl/top.v".into(), "rtl/按键 控制.sv".into()])
    )
}
#[test]
fn raw_on_ambiguity() {
    for s in [
        "gcc @options.rsp",
        "gcc -c 'oops.c",
        "gcc -c a.c && echo hi",
        "gcc -c $(unknown).c",
        "gcc --version",
        "echo 'gcc -c a.c'",
        "  CXX       main.cc",
        "ERROR program message",
        "RUN normal",
        "g++ -o",
        "gcc -c a.c | cat",
        "unused text",
    ] {
        assert_eq!(parse(s), Event::Raw, "{s}")
    }
    assert_eq!(
        parser::parse(b"gcc -c \xff.c", &Config::default(), true, false),
        Event::Raw
    )
}
#[test]
fn diagnostic_headers() {
    for (s, level) in [
        (
            "\x1b[31msrc/控制 unit.cpp:47:21: warning: unused [-Wall]\x1b[0m",
            Level::Warning,
        ),
        ("foo.h:1:5: note: declared here", Level::Note),
        ("ld: undefined reference to foo", Level::Error),
        ("cc1: fatal error: gone.h", Level::Fatal),
        ("file.v:8: syntax error", Level::Error),
        ("%Warning-WIDTH: foo.v:1:3: width", Level::Warning),
        ("%Error: top.sv:1:5: not found", Level::Error),
        ("Makefile:2: *** missing separator.  Stop.", Level::Error),
        ("error[E0382]: use of moved value", Level::Error),
    ] {
        assert_eq!(
            parse(s),
            Event::Diagnostic {
                level,
                message: parser::plain(s.as_bytes()).unwrap().into_owned()
            },
            "{s}"
        )
    }
}
#[test]
fn no_generated_progress() {
    assert_eq!(
        parse("[ 3/24] Building CXX object foo.dir/bar.cpp.o"),
        Event::Action {
            label: "CXX".into(),
            inputs: vec!["foo.dir/bar.cpp.o".into()],
            progress: Some("[ 3/24]".into())
        }
    );
    assert_eq!(parse("[5/7] unknown command"), Event::Raw);
    check("gcc -c test.c", "CC", "test.c");
}
#[test]
fn config_and_rules() {
    Config::parse(config::DEFAULT).unwrap();
    let cfg = Config::parse("[[rules]]\nlabel='GEN'\npattern='^MYGEN (.+)$'").unwrap();
    assert_eq!(
        parser::parse(b"MYGEN rtl.v", &cfg, false, false),
        Event::action("GEN", "rtl.v")
    );
    for data in [
        "[general]\ntheme='bad'",
        "[logging]\nmax_files=0",
        "[[rules]]\npattern='bad'\nlabel='X'",
        "[display]\nshorten_path=true",
    ] {
        assert!(Config::parse(data).is_err())
    }
}
#[test]
fn simulated_secondary_tools() {
    for line in include_str!("../tests/fixtures/secondary.simulated.txt").lines() {
        let (tag, s) = line.split_once('|').unwrap();
        assert!(
            matches!(parse(s),Event::Action{label,..} if label==tag),
            "{s}"
        )
    }
}
