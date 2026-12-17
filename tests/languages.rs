use std::{
    io::Write,
    process::{Command, Stdio},
};
fn lens() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_buildlens"));
    c.env("NO_COLOR", "1").env(
        "XDG_CONFIG_HOME",
        std::env::temp_dir().join(format!("bl-langs-{}", std::process::id())),
    );
    c
}
#[test]
fn simulated_toolchains_and_diagnostics() {
    let (tags, lines): (Vec<_>, Vec<_>) = include_str!("fixtures/languages.simulated.txt")
        .lines()
        .map(|l| l.split_once('|').unwrap())
        .unzip();
    let mut p = lens()
        .arg("--filter")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(p.stdin.take().unwrap(), "{}", lines.join("\n")).unwrap();
    let out = p.wait_with_output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), tags.len());
    for ((line, tag), actual) in lines.iter().zip(tags).zip(text.lines()) {
        assert!(
            actual.split_whitespace().any(|w| w == tag),
            "{line} => {actual}, expected {tag}"
        );
        if matches!(tag, "ERROR" | "WARNING") {
            assert!(actual.ends_with(line))
        }
    }
}

#[test]
fn runtime_invocations_survive_replay() {
    let input = "go run main.go\npython3 foo.py\npython -m http.server\nruby app.rb\nnode index.js\nnpm start\nnpm run dev\nyarn test\ndotnet run\nswift run\nzig build run\nnim c -r app.nim\nghdl -r top\nnvc -r tb\nflutter run\ndeno run a.ts\njava Main\nphp -S localhost:1234\nsbt run\nmill core.run\nsbt console\n";
    let mut p = lens()
        .arg("--filter")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    assert_eq!(p.wait_with_output().unwrap().stdout, input.as_bytes());
}
#[test]
fn inventory_is_unique() {
    let bytes = lens().arg("--list-tools").output().unwrap().stdout;
    let s = String::from_utf8(bytes).unwrap();
    let tools: std::collections::BTreeSet<_> = s.lines().collect();
    assert_eq!(tools.len(), s.lines().count());
    assert!(tools.contains("clang++") && tools.contains("python3") && tools.contains("ghdl"));
}
