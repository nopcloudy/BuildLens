use crate::config::{Config, DEFAULT, config_dir, config_root, home, log_dir};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use toml_edit::{DocumentMut, value};

const FISH: &str = include_str!("../integrations/fish/buildlens.fish");
fn binary() -> PathBuf {
    home().join(".local/bin/buildlens")
}
fn fish() -> PathBuf {
    config_root().join("fish/conf.d/buildlens.fish")
}
fn config() -> PathBuf {
    config_dir().join("config.toml")
}
fn receipt() -> PathBuf {
    config_dir().join("install.sha256")
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => fs::read(path).map(Some),
        Ok(_) => Err(io::Error::other(format!(
            "拒绝写入符号链接或非普通文件 {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn write_new(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(mode)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}
fn replace(path: &Path, data: &[u8], mode: u32, old: Option<&[u8]>) -> io::Result<()> {
    if old == Some(data) {
        return Ok(());
    }
    if let Some(old) = old {
        let backup = path.with_added_extension(format!("bak.{}", stamp()));
        write_new(&backup, old, if mode & 0o100 != 0 { 0o700 } else { 0o600 })?;
        println!("已备份 {}", backup.display());
    }
    let tmp = path.with_added_extension(format!("tmp.{}", stamp()));
    write_new(&tmp, data, mode)?;
    if read(path)?.as_deref() != old {
        let _ = fs::remove_file(tmp);
        return Err(io::Error::other("目标在操作中发生了变化，已中止"));
    }
    fs::rename(tmp, path)
}

fn hashes(old: Option<&[u8]>) -> io::Result<Vec<String>> {
    let Some(raw) = old else { return Ok(vec![]) };
    let fields: Vec<_> = String::from_utf8_lossy(raw)
        .lines()
        .map(str::to_owned)
        .collect();
    if fields.len() != 3
        || fields
            .iter()
            .any(|s| s != "-" && (s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit())))
    {
        return Err(io::Error::other("安装记录无效，未改动文件"));
    }
    Ok(fields)
}

pub fn install() -> io::Result<()> {
    let bin = binary();
    let script = fish();
    let conf = config();
    let old_receipt = read(&receipt())?;
    let managed = hashes(old_receipt.as_deref())?;
    let existing = [read(&bin)?, read(&script)?, read(&conf)?];
    for (i, p) in [&bin, &script].iter().enumerate() {
        if let Some(file) = &existing[i]
            && managed.get(i) != Some(&digest(file))
        {
            return Err(io::Error::other(format!(
                "{} 存在未受管理的文件或本地修改，已保留",
                p.display()
            )));
        }
    }
    if let Some(path) = env::var_os("PATH") {
        for candidate in env::split_paths(&path).map(|p| p.join("buildlens")) {
            if candidate != bin
                && candidate.is_file()
                && candidate.metadata()?.permissions().mode() & 0o111 != 0
            {
                eprintln!(
                    "buildlens: PATH 还有同名命令 {}，请检查优先级",
                    candidate.display()
                )
            }
        }
    }
    report_fish();
    Config::load().map_err(io::Error::other)?;
    let bytes = fs::read(env::current_exe()?)?;
    for p in [&bin, &script, &conf] {
        fs::create_dir_all(p.parent().unwrap())?
    }
    let cfg_hash = if existing[2].is_none() {
        digest(DEFAULT.as_bytes())
    } else {
        managed.get(2).cloned().unwrap_or_else(|| "-".into())
    };
    let manifest = format!(
        "{}\n{}\n{cfg_hash}\n",
        digest(&bytes),
        digest(FISH.as_bytes())
    );
    if existing[2].is_none() {
        write_new(&conf, DEFAULT.as_bytes(), 0o600)?
    }
    replace(&bin, &bytes, 0o755, existing[0].as_deref())?;
    replace(&script, FISH.as_bytes(), 0o644, existing[1].as_deref())?;
    replace(
        &receipt(),
        manifest.as_bytes(),
        0o600,
        old_receipt.as_deref(),
    )?;
    println!(
        "已安装 {}\n打开新 Fish，或在当前 Fish 执行 source {}",
        bin.display(),
        script.display()
    );
    Ok(())
}
pub fn uninstall() -> io::Result<()> {
    let recorded = hashes(read(&receipt())?.as_deref())?;
    if recorded.is_empty() {
        return Err(io::Error::other("没有安装记录，未删除任何文件"));
    }
    let files = [binary(), fish(), config()];
    let mut remove = Vec::new();
    for (p, hash) in files.iter().zip(&recorded) {
        if let Some(bytes) = read(p)? {
            if digest(&bytes) == *hash {
                remove.push(p)
            } else if *p == config() {
                println!("保留已有或自定义配置 {}", p.display())
            } else {
                return Err(io::Error::other(format!(
                    "{} 已被改动，为保护文件中止卸载",
                    p.display()
                )));
            }
        }
    }
    for p in remove.into_iter().rev() {
        fs::remove_file(p)?;
        println!("已移除 {}", p.display())
    }
    fs::remove_file(receipt())?;
    let _ = fs::remove_dir(config_dir());
    println!("当前包装函数会直接执行原命令。新 Fish 恢复原有函数。保留用户备份和手动启用的日志。");
    Ok(())
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let path = config();
    let old = read(&path)?;
    let data = old.as_deref().unwrap_or(DEFAULT.as_bytes());
    let mut doc = std::str::from_utf8(data)
        .map_err(io::Error::other)?
        .parse::<DocumentMut>()
        .map_err(io::Error::other)?;
    if !doc.contains_key("general") {
        doc["general"] = toml_edit::Item::Table(toml_edit::Table::new())
    }
    if !doc["general"].is_table_like() {
        return Err(io::Error::other("general 应为 TOML 表"));
    }
    doc["general"]["enabled"] = value(enabled);
    let output = doc.to_string();
    Config::parse(&output).map_err(io::Error::other)?;
    fs::create_dir_all(config_dir())?;
    replace(&path, output.as_bytes(), 0o600, old.as_deref())?;
    println!(
        "自动包装{}。已加载集成的 Fish 从下次命令生效。显式 buildlens 调用独立于开关。",
        if enabled { "已开启" } else { "已关闭" }
    );
    Ok(())
}
fn report_fish() {
    let check = r#"
    for t in make gcc g++ clang clang++ verilator iverilog vvp cmake ninja cargo rustc ld ar objcopy objdump buildlens
        if abbr -q -- $t
            echo "Fish 缩写冲突 $t"
        else if functions -q -- $t
            if not functions --details $t | string match -q '*/fish/conf.d/buildlens.fish'
                echo "Fish 同名函数 $t ("(functions --details $t)")，包括 grc 包装在内的已有函数优先"
            end
        end
    end
    "#;
    match Command::new("fish")
        .args(["-i", "-c", check])
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(o) => print!("{}", String::from_utf8_lossy(&o.stdout)),
        Err(e) => eprintln!("Fish 检查失败 — {e}"),
    }
}
pub fn show(cmd: &str) -> io::Result<()> {
    let cfg = Config::load().map_err(io::Error::other)?;
    let file = config();
    if cmd == "config" {
        println!(
            "# {}\n{}",
            file.display(),
            if file.exists() {
                fs::read_to_string(&file)?
            } else {
                DEFAULT.into()
            }
        );
        return Ok(());
    }
    println!(
        "BuildLens {}  自动包装 {}  主题 {}\n配置 {}\nFish 集成 {}  {}",
        env!("CARGO_PKG_VERSION"),
        if cfg.general.enabled {
            "开启"
        } else {
            "关闭"
        },
        cfg.general.theme,
        file.display(),
        if fish().is_file() {
            "已安装"
        } else {
            "未安装"
        },
        fish().display()
    );
    if cmd == "doctor" {
        println!(
            "TERM={:?}  TERM_PROGRAM={:?}  前台 TTY={}  日志={}  {}",
            env::var_os("TERM"),
            env::var_os("TERM_PROGRAM"),
            crate::runner::terminal::interactive(),
            cfg.logging.enabled,
            log_dir().display()
        );
        if let Some(path) = env::var_os("PATH") {
            for name in [
                "buildlens",
                "fish",
                "make",
                "gcc",
                "g++",
                "clang",
                "clang++",
                "verilator",
                "iverilog",
                "vvp",
                "ld",
                "ar",
                "objcopy",
                "objdump",
                "cmake",
                "ninja",
                "cargo",
                "rustc",
                "yosys",
                "sbt",
                "mill",
                "grc",
            ] {
                let location = env::split_paths(&path).map(|p| p.join(name)).find(|p| {
                    p.metadata()
                        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                });
                println!(
                    "  {name:<12} {}",
                    location
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "未找到".into())
                );
            }
        }
        report_fish();
        println!("在当前 Fish 用 type make 确认实际函数。重定向、CI、子 Make 和调试目标默认直通。")
    }
    Ok(())
}
