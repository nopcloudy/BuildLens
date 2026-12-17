use std::{
    io::Write,
    process::{Command, Stdio},
};
use unicode_width::UnicodeWidthStr;

fn render(raw: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_buildlens"))
        .args(["--verbose", "--filter"])
        .env("NO_COLOR", "1")
        .env(
            "XDG_CONFIG_HOME",
            std::env::temp_dir().join(format!("buildlens-test-config-{}", std::process::id())),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(raw).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

#[test]
fn command_body_round_trips_with_original_quoting_and_order() {
    let cases = [
        r#"ccache g++ -I. -MMD -I"目录 inc" -DVM_PREFIX_INCLUDE="<Vtop.h>" -DTOP_NAME="\"Vtop\"" -Wno-shadow -O3 -c 'src/a b.cpp' -o build/a\ b.o"#,
        "verilator -MMD --build -cc \\\n\t--top-module top vsrc/alu.v vsrc/top.v \\\n\t-CFLAGS -O3 -CFLAGS '-Iwith spaces' -CFLAGS -DTOP_NAME=\"\\\"Vtop\\\"\" -LDFLAGS -lSDL2 -LDFLAGS -lSDL2_ttf --Mdir ./build/obj_dir --exe -o build/top",
        "g++ a.o b.o -Llibs -lfirst c.o -lsecond -lfirst -o top",
        "python3 /usr/share/verilator/bin/verilator_includer -DVL_INCLUDE_OPT=include Vtop.cpp 'Vtop More.cpp' > Vtop__ALL.cpp",
        "env A=1 sccache riscv64-linux-gnu-gcc -O2 -I include -D NAME -Wall -c '中文/空 格.c' -o '结果/空 格.o'",
    ];
    for case in cases {
        let out = String::from_utf8(render(format!("{case}\n").as_bytes())).unwrap();
        let (_, body) = out.split_once('\n').unwrap();
        assert!(body.contains(" \\\n          "), "{out}");
        assert_eq!(
            shell_words::split(case).unwrap(),
            shell_words::split(body).unwrap(),
            "{out}"
        );
        for pair in [
            "--top-module top",
            "-CFLAGS '-Iwith spaces'",
            "-LDFLAGS -lSDL2",
            "-o '结果/空 格.o'",
            r#"-DTOP_NAME="\"Vtop\"""#,
            r#"-DVM_PREFIX_INCLUDE="<Vtop.h>""#,
        ] {
            if case.contains(pair) {
                assert!(body.contains(pair), "{out}")
            }
        }
        assert!(!body.contains('\x1b'));
    }
}

#[test]
fn real_make_markers_control_nested_indentation() {
    let data=b"make[1]: Entering directory '/tmp/lib'\nmake[1]: Entering directory '/tmp/other'\nmake[2]: Entering directory '/tmp/sub'\ngcc -c in.c\nmake[2]: Leaving directory '/tmp/sub'\nmake[1]: Leaving directory '/tmp/lib'\ngcc -c other.c\nmake[1]: Leaving directory '/tmp/other'\ngcc -c top.c\n";
    let out = String::from_utf8(render(data)).unwrap();
    assert!(
        out.contains("\n      CC        in.c\n          gcc -c in.c\n"),
        "{out}"
    );
    assert!(
        out.contains("\n    CC        other.c\n        gcc -c other.c\n"),
        "{out}"
    );
    assert!(
        out.ends_with("\n  CC        top.c\n      gcc -c top.c\n"),
        "{out}"
    );
    assert_eq!(out.matches("directory '").count(), 6);
}

#[test]
fn wrapping_uses_terminal_cells_and_never_splits_quoted_paths() {
    let s = format!(
        "gcc {} -Wall -c '路径/含 空格.c' -o out.o\n",
        "-I目录 ".repeat(20)
    );
    let out = String::from_utf8(render(s.as_bytes())).unwrap();
    assert!(out.lines().all(|l| l.width() <= 80), "{out}");
    assert!(out.contains("'路径/含 空格.c'"));
    assert!(!out.lines().any(|l| l.ends_with("\\ ")));
}

#[test]
fn deep_checkout_preserves_long_quoted_input() {
    let path = format!("'/tmp/{}源 文件.c'", "long-directory/".repeat(8));
    let command = format!("gcc -c {path}");
    let out = String::from_utf8(render(format!("{command}\n").as_bytes())).unwrap();
    let (_, body) = out.split_once('\n').unwrap();
    assert!(body.contains(" \\\n          "), "{out}");
    assert!(body.contains(&path), "{out}");
    assert_eq!(
        shell_words::split(body).unwrap(),
        shell_words::split(&command).unwrap()
    );
}

#[test]
fn diagnostics_unknown_lines_and_non_utf8_survive() {
    let raw = b"ERROR from program\nRUN keep\ngcc -c 'bad\n\xff\xfe\n  3 | char y;\n    | ^~~\n";
    assert_eq!(render(raw), raw);
    let s = b"%Warning-WIDTH: foo.sv:3:8: message\n    3 | x = y;\n      |     ^\n";
    assert!(render(s).ends_with(s));
}
