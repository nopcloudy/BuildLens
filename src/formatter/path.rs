use std::{
    fmt::Write,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

pub struct Paths {
    pub root: PathBuf,
    pub home: PathBuf,
    pub shorten: bool,
    pub links: bool,
}
impl Paths {
    pub fn format(&self, text: &str) -> String {
        let path = Path::new(text);
        // Keep relative subdirectories. A later parallel job can have the same basename.
        let shown = if !self.shorten {
            text.to_owned()
        } else if let Ok(rel) = path.strip_prefix(&self.root) {
            rel.to_string_lossy().into_owned()
        } else if let Ok(rel) = path.strip_prefix(&self.home) {
            format!("~/{}", rel.display())
        } else {
            text.strip_prefix("./").unwrap_or(text).to_owned()
        };
        if !self.links || text.chars().any(char::is_control) {
            return shown;
        }
        let absolute = self.root.join(path);
        if !absolute.is_file() {
            return shown;
        }
        let mut uri = String::new();
        for &b in absolute.as_os_str().as_bytes() {
            if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
                uri.push(b as char)
            } else {
                let _ = write!(uri, "%{b:02X}");
            }
        }
        format!("\x1b]8;;file://{uri}\x1b\\{shown}\x1b]8;;\x1b\\")
    }
}
