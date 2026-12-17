//! Bounded physical/continued lines. Idle unterminated prompts are passed through.
use crate::formatter::Renderer;
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};
const LIMIT: usize = 1024 * 1024;
const LATENCY: Duration = Duration::from_millis(25);
#[derive(Default)]
pub struct Stream {
    pending: Vec<u8>,
    start: Option<Instant>,
    through_newline: bool,
    pub compiler: bool,
    pub data: bool,
}
impl Stream {
    pub fn new(compiler: bool, data: bool) -> Self {
        Self {
            compiler,
            data,
            ..Self::default()
        }
    }
    pub fn feed(
        &mut self,
        mut bytes: &[u8],
        w: &mut impl Write,
        r: &mut Renderer<'_>,
        elapsed: Duration,
    ) -> io::Result<()> {
        if self.data || r.running {
            self.flush(w)?;
            return w.write_all(bytes);
        }
        while !bytes.is_empty() {
            if let Some(name) = r.pending_run.take() {
                r.first_output(w, &name, elapsed)?;
                return w.write_all(bytes);
            }
            let n = bytes
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |i| i + 1);
            let (part, rest) = bytes.split_at(n);
            bytes = rest;
            let newline = part.ends_with(b"\n");
            if self.through_newline || self.pending.len() + n > LIMIT {
                self.flush(w)?;
                w.write_all(part)?;
                self.through_newline = !newline;
                continue;
            }
            self.pending.extend_from_slice(part);
            self.start.get_or_insert_with(Instant::now);
            if newline && !self.pending.ends_with(b"\\\n") && !self.pending.ends_with(b"\\\r\n") {
                r.line(w, &self.pending, self.compiler)?;
                self.pending.clear();
                self.start = None;
            }
        }
        Ok(())
    }
    pub fn flush(&mut self, w: &mut impl Write) -> io::Result<()> {
        if !self.pending.is_empty() {
            self.through_newline = !self.pending.ends_with(b"\n");
            w.write_all(&self.pending)?;
            self.pending.clear();
            self.start = None;
        }
        Ok(())
    }
    pub fn idle(&mut self, w: &mut impl Write) -> io::Result<()> {
        if self.start.is_some_and(|s| s.elapsed() >= LATENCY) {
            self.flush(w)?
        }
        w.flush()
    }
    pub fn waiting(&self) -> bool {
        self.start.is_some()
    }
}
