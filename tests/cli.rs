use std::{
    io::Write,
    process::{Command, Output, Stdio},
};
fn cmd() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_buildlens"));
    c.env("NO_COLOR", "1");
    c.env(
        "XDG_CONFIG_HOME",
        std::env::temp_dir().join(format!("buildlens-test-config-{}", std::process::id())),
    );
    c
}
fn replay(bytes: Vec<u8>, flags: &[&str]) -> Output {
    let mut p = cmd()
        .arg("--filter")
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = p.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(&bytes).unwrap());
    let out = p.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    out
}
#[test]
fn unknown_bytes_and_long_input() {
    let mut bytes = vec![b'X'; 1_300_000];
    bytes.extend(b"\n\xff\xfe\n  ERROR program\nRUN normal\n\x00tail");
    assert_eq!(replay(bytes.clone(), &[]).stdout, bytes);
    let s = format!("g++ -c {} mem.cpp\n", "-Ilong ".repeat(12000));
    assert_eq!(replay(s.into_bytes(), &[]).stdout, b"  CXX       mem.cpp\n")
}
#[test]
fn mode_and_path_behavior() {
    let root = std::env::current_dir().unwrap();
    let s = format!(
        "gcc -c '{}/cpu/main.c'\ngcc -c '{}/dev/main.c'\n",
        root.display(),
        root.display()
    );
    assert_eq!(
        replay(s.clone().into_bytes(), &[]).stdout,
        b"  CC        cpu/main.c\n  CC        dev/main.c\n"
    );
    let detailed =
        String::from_utf8(replay(s.clone().into_bytes(), &["--verbose"]).stdout).unwrap();
    assert!(detailed.contains("  CC        cpu/main.c\n"));
    assert!(detailed.contains("  CC        dev/main.c\n"));
    // A deep packaging checkout can put the quoted input on a continuation.
    let logical = detailed.replace(" \\\n          ", " ");
    for original in s.lines() {
        assert!(logical.contains(original), "{detailed}")
    }
    assert!(
        replay(s.clone().into_bytes(), &["--quiet"])
            .stdout
            .is_empty()
    );
    assert!(
        String::from_utf8(replay(s.into_bytes(), &["--full-paths"]).stdout)
            .unwrap()
            .contains(root.to_str().unwrap())
    );
}
#[test]
fn multiline_and_ansi() {
    let s=b"\x1b[32mverilator\x1b[0m -cc \\\n\ttop.v ctl.sv\n%Error-TEST: top.v:4:2: bad\n   4 | xyz\n     | ^~~\n info: detail\n";
    assert_eq!(replay(s.to_vec(),&[]).stdout,b"  RTL       top.v  ctl.sv\n  ERROR     %Error-TEST: top.v:4:2: bad\n   4 | xyz\n     | ^~~\n info: detail\n")
}
#[test]
fn raw_status_and_streams() {
    for flags in [&["--raw"][..], &[][..]] {
        let out = cmd()
            .args(flags)
            .args(["sh", "-c", "printf 'hello'; printf '\\377' >&2; exit 37"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(37));
        assert_eq!(out.stdout, b"hello");
        assert_eq!(out.stderr, b"\xff")
    }
    assert_eq!(
        cmd()
            .arg("missing-buildlens-binary-123")
            .output()
            .unwrap()
            .status
            .code(),
        Some(127)
    )
}
