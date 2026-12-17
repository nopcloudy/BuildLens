use crate::config::{Logging, log_dir};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Log {
    file: File,
    left: u64,
}
impl Log {
    pub fn create(opt: &Logging) -> io::Result<Self> {
        let dir = log_dir();
        DirBuilder::new().mode(0o700).recursive(true).create(&dir)?;
        let meta = fs::symlink_metadata(&dir)?;
        // SAFETY: geteuid has no preconditions.
        if !meta.is_dir()
            || meta.permissions().mode() & 0o077 != 0
            || meta.uid() != unsafe { libc::geteuid() }
        {
            return Err(io::Error::other("日志目录必须是本人拥有的 0700 私有目录"));
        }
        let lock = File::open(&dir)?;
        lock.lock()?;
        let mut logs = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let e = entry?;
            let name = e.file_name();
            if e.file_type()?.is_file()
                && name
                    .to_str()
                    .and_then(|s| {
                        s.strip_prefix("buildlens-")?
                            .strip_suffix(".log")?
                            .split_once('-')
                    })
                    .is_some_and(|(ts, pid)| {
                        ts.parse::<u128>().is_ok() && pid.parse::<u32>().is_ok()
                    })
            {
                logs.push(e.path())
            }
        }
        logs.sort();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = dir.join(format!("buildlens-{now:020}-{}.log", std::process::id()));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        let excess = (logs.len() + 1).saturating_sub(opt.max_files);
        for p in logs.iter().take(excess) {
            fs::remove_file(p)?
        }
        Ok(Self {
            file,
            left: opt.max_bytes,
        })
    }
    pub fn record(&mut self, bytes: &[u8]) -> io::Result<()> {
        let n = bytes.len().min(self.left as usize);
        self.file.write_all(&bytes[..n])?;
        self.left -= n as u64;
        Ok(())
    }
}
