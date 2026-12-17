mod path;
mod theme;
mod verbose;
use crate::{
    config::{self, Config},
    event::{Event, Level},
    parser,
};
use std::{
    env,
    io::{self, Write},
    time::Duration,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    Verbose,
    Quiet,
    ErrorsOnly,
}

pub struct Renderer<'a> {
    pub cfg: &'a Config,
    pub mode: Mode,
    pub cols: u16,
    pub run_target: bool,
    pub pending_run: Option<String>,
    pub running: bool,
    paths: path::Paths,
    color: bool,
    warnings: u64,
    errors: u64,
    nesting: verbose::Nesting,
}
impl<'a> Renderer<'a> {
    pub fn new(cfg: &'a Config, mode: Mode, tty: bool, cols: u16, run_target: bool) -> Self {
        let color = env::var_os("NO_COLOR").is_none()
            && match cfg.general.color.as_str() {
                "always" => true,
                "never" => false,
                _ => tty && env::var("TERM").as_deref() != Ok("dumb"),
            };
        let paths = path::Paths {
            root: env::current_dir().unwrap_or_default(),
            home: config::home(),
            shorten: cfg.display.shorten_paths,
            links: tty && cfg.display.hyperlinks,
        };
        Self {
            cfg,
            mode,
            cols,
            run_target,
            pending_run: None,
            running: false,
            paths,
            color,
            warnings: 0,
            errors: 0,
            nesting: verbose::Nesting::default(),
        }
    }
    fn label(&self, s: &str) -> String {
        theme::label(self.cfg, s, self.color, self.cols)
    }
    pub fn first_output(
        &mut self,
        w: &mut impl Write,
        name: &str,
        elapsed: Duration,
    ) -> io::Result<()> {
        if self.running {
            return Ok(());
        }
        self.running = true;
        if self.mode == Mode::Normal || self.mode == Mode::Verbose {
            write!(w, "{}{}", self.label("RUN"), self.paths.format(name))?;
            if self.cfg.general.show_time {
                write!(w, "  (first output +{:.3}s)", elapsed.as_secs_f64())?
            }
            writeln!(w)?;
        }
        Ok(())
    }
    pub fn emit(&mut self, w: &mut impl Write, event: Event, raw: &[u8]) -> io::Result<()> {
        if self.running {
            return w.write_all(raw);
        }
        if self.mode == Mode::Verbose
            && !matches!(event, Event::Diagnostic { .. } | Event::Launch(_))
        {
            return self.verbose(w, &event, raw);
        }
        match event {
            Event::Directory if self.cfg.display.hide_directory_messages => Ok(()),
            Event::Internal if self.cfg.display.hide_internal_commands => Ok(()),
            Event::Launch(name) => {
                self.pending_run = Some(name);
                w.write_all(raw)
            }
            Event::Action {
                label,
                inputs,
                progress,
            } => {
                if matches!(self.mode, Mode::Quiet | Mode::ErrorsOnly) {
                    return Ok(());
                }
                if !self.cfg.display.collapse_flags && !raw.is_empty() {
                    return w.write_all(raw);
                }
                if self.cfg.general.show_progress
                    && let Some(prefix) = progress
                {
                    write!(w, "{prefix}")?
                }
                let paths: Vec<_> = inputs.iter().map(|s| self.paths.format(s)).collect();
                writeln!(w, "{}{}", self.label(&label), paths.join("  "))
            }
            Event::Diagnostic { level, message } => {
                match level {
                    Level::Error | Level::Fatal => self.errors += 1,
                    Level::Warning => self.warnings += 1,
                    Level::Note => {}
                }
                if self.mode == Mode::ErrorsOnly && level == Level::Warning {
                    return Ok(());
                }
                if self.cfg.diagnostics.label {
                    write!(w, "{}", self.label(level.label()))?
                }
                if raw.contains(&0x1b) {
                    writeln!(w, "{message}")
                } else {
                    w.write_all(raw)
                }
            }
            _ => w.write_all(raw),
        }
    }
    pub fn line(&mut self, w: &mut impl Write, raw: &[u8], compiler: bool) -> io::Result<()> {
        // Panic isolation is at record granularity. No partially formatted bytes have
        // been written when the parser returns an error.
        let event =
            std::panic::catch_unwind(|| parser::parse(raw, self.cfg, compiler, self.run_target))
                .unwrap_or(Event::Raw);
        self.emit(w, event, raw)
    }
    pub fn finish(&self, w: &mut impl Write, code: i32, time: Duration) -> io::Result<()> {
        if self.mode == Mode::ErrorsOnly || (code == 0 && self.mode == Mode::Quiet) {
            return Ok(());
        }
        if self.cfg.general.show_summary {
            let tag = if code == 0 { "SUCCESS" } else { "FAILED" };
            write!(w, "{}", self.label(tag))?;
            if code != 0 {
                write!(w, "exit {code}")
            } else if self.run_target || self.running {
                write!(w, "command")
            } else {
                write!(w, "finished")
            }?;
            if self.errors != 0 || self.warnings != 0 {
                write!(
                    w,
                    "  (diagnostic lines: {} error, {} warning)",
                    self.errors, self.warnings
                )?
            }
            writeln!(w)?;
        }
        if self.cfg.general.show_time {
            writeln!(w, "{}{:.3}s total", self.label("TIME"), time.as_secs_f64())?
        }
        Ok(())
    }
}
