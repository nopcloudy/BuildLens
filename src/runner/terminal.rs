use std::{
    fs::File,
    io::{self, IsTerminal},
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    process::Stdio,
};

pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal() && io::stderr().is_terminal()
        // SAFETY: fd 0 is inherited. A process in the background must not take over a terminal.
        && unsafe{libc::tcgetpgrp(0)==libc::getpgrp()}
        && std::fs::read_link("/proc/self/fd/0").is_ok_and(|tty|
            [1,2].iter().all(|fd|std::fs::read_link(format!("/proc/self/fd/{fd}")).is_ok_and(|p|p==tty)))
}
pub fn size() -> libc::winsize {
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: the kernel writes a single winsize or leaves the fallback in place.
    unsafe {
        libc::ioctl(1, libc::TIOCGWINSZ, &mut size);
    }
    if size.ws_col == 0 {
        size.ws_col = 80
    }
    size
}
pub fn resize(fd: RawFd, size: &libc::winsize) {
    // SAFETY: size lives across the call and fd refers to an open PTY master.
    unsafe {
        libc::ioctl(fd, libc::TIOCSWINSZ, size);
    }
}
fn cloexec(fd: RawFd) -> io::Result<()> {
    // SAFETY: F_SETFD takes an integer bit mask.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn channel(tty: bool) -> io::Result<(File, Stdio)> {
    if !tty {
        let (r, w) = io::pipe()?;
        return Ok((File::from(OwnedFd::from(r)), Stdio::from(w)));
    }
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty initializes both fds on success. Never call setsid or
    // TIOCSCTTY. The original terminal still owns stdin and foreground signals.
    unsafe {
        let mut attrs: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(1, &mut attrs) < 0 {
            return Err(io::Error::last_os_error());
        }
        // Output conversion (notably NL -> CRNL) happens once, on the real TTY.
        attrs.c_oflag &= !libc::OPOST;
        if libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            &attrs,
            &size(),
        ) < 0
        {
            return Err(io::Error::last_os_error());
        }
        let r = File::from_raw_fd(master);
        let w = File::from_raw_fd(slave);
        cloexec(r.as_raw_fd())?;
        cloexec(w.as_raw_fd())?;
        Ok((r, w.into()))
    }
}
