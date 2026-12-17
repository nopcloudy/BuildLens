use std::{
    io,
    sync::atomic::{AtomicBool, AtomicI32, Ordering},
};
pub static RESIZED: AtomicBool = AtomicBool::new(false);
static DIRECT: AtomicI32 = AtomicI32::new(0);

extern "C" fn signal(sig: i32, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
    if sig == libc::SIGWINCH {
        RESIZED.store(true, Ordering::Relaxed);
        return;
    }
    // Terminal-generated signals already went to the whole foreground group.
    // SAFETY: SA_SIGINFO supplies a live siginfo_t for the handler duration.
    if !info.is_null() && unsafe { (*info).si_code } != libc::SI_KERNEL {
        DIRECT.store(sig, Ordering::Relaxed)
    }
}
pub fn install() -> io::Result<()> {
    // SAFETY: only lock-free atomics are used in the handler. Caught signals
    // return to default disposition on exec, so children keep normal behavior.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = signal as *const () as usize;
        action.sa_flags = libc::SA_SIGINFO;
        libc::sigemptyset(&mut action.sa_mask);
        for sig in [
            libc::SIGINT,
            libc::SIGQUIT,
            libc::SIGHUP,
            libc::SIGTERM,
            libc::SIGWINCH,
        ] {
            if libc::sigaction(sig, &action, std::ptr::null_mut()) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}
pub fn forward(pid: u32) {
    let sig = DIRECT.swap(0, Ordering::Relaxed);
    if sig != 0 {
        // SAFETY: called only while the direct child has not been reaped.
        unsafe {
            libc::kill(pid as i32, sig);
        }
    }
}
pub fn exit_signal(sig: i32) -> ! {
    // SAFETY: restore the terminating signal so a parent can use WIFSIGNALED.
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
    std::process::exit(128 + sig)
}
