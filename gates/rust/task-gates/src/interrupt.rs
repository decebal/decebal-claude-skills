//! A check runs in its own session, so the terminal's job-control signals
//! reach task-gates and never the check. While a check runs, task-gates
//! passes them on: an ending signal is recorded here and acted on by the
//! check's owner, which can reap; a stop is applied to the check's group in
//! the handler, since nothing on the main thread runs while task-gates is
//! stopped.

use std::process;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Once;

use nix::libc;

static GROUP: AtomicI32 = AtomicI32::new(0);
static PENDING: AtomicI32 = AtomicI32::new(0);
static INSTALL: Once = Once::new();

const ENDING: [libc::c_int; 4] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];

/// Passes job-control signals to group `pgid` until dropped.
pub struct Forwarding;

pub fn forward_to(pgid: u32) -> Forwarding {
    INSTALL.call_once(install);
    PENDING.store(0, Ordering::SeqCst);
    GROUP.store(i32::try_from(pgid).unwrap_or(0), Ordering::SeqCst);
    Forwarding
}

impl Forwarding {
    /// The ending signal task-gates received since forwarding began.
    pub fn pending(&self) -> Option<libc::c_int> {
        match PENDING.load(Ordering::SeqCst) {
            0 => None,
            signal => Some(signal),
        }
    }
}

impl Drop for Forwarding {
    fn drop(&mut self) {
        GROUP.store(0, Ordering::SeqCst);
    }
}

pub fn signal_group(pgid: u32, signal: libc::c_int) {
    if let Ok(pgid) = i32::try_from(pgid) {
        // SAFETY: killpg has no memory-safety preconditions.
        unsafe { libc::killpg(pgid, signal) };
    }
}

/// Ends task-gates the way `signal` would have, so its caller sees that status.
pub fn end_with(signal: libc::c_int) -> ! {
    // SAFETY: restores the default action and delivers the signal to this thread.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        unblock(signal);
        libc::raise(signal);
    }
    process::exit(128 + signal);
}

/// A signal the parent set to ignored (`nohup`, a backgrounded job) stays ignored.
fn install() {
    for signal in ENDING {
        set_handler(signal, on_ending as *const () as libc::sighandler_t);
    }
    set_handler(libc::SIGTSTP, on_stop as *const () as libc::sighandler_t);
}

fn set_handler(signal: libc::c_int, handler: libc::sighandler_t) {
    // SAFETY: both handlers only call async-signal-safe functions.
    let previous = unsafe { libc::signal(signal, handler) };
    if previous == libc::SIG_IGN {
        // SAFETY: restores the disposition the parent chose.
        unsafe { libc::signal(signal, libc::SIG_IGN) };
    }
}

/// # Safety
/// Only async-signal-safe calls: it may run on any thread.
unsafe fn unblock(signal: libc::c_int) {
    let mut set: libc::sigset_t = std::mem::zeroed();
    libc::sigemptyset(&mut set);
    libc::sigaddset(&mut set, signal);
    libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
}

extern "C" fn on_ending(signal: libc::c_int) {
    if GROUP.load(Ordering::SeqCst) > 0 {
        PENDING.store(signal, Ordering::SeqCst);
        return;
    }
    // SAFETY: signal, pthread_sigmask and raise are async-signal-safe.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        unblock(signal);
        libc::raise(signal);
    }
}

/// Stops the check's group, stops task-gates, and continues the group when
/// task-gates is continued. The check's deadline keeps running while stopped.
extern "C" fn on_stop(signal: libc::c_int) {
    let group = GROUP.load(Ordering::SeqCst);
    // SAFETY: killpg, signal, pthread_sigmask and raise are async-signal-safe.
    // The signal is blocked while its handler runs, so it is unblocked for the
    // re-raise to stop the process here rather than after the handler returns.
    unsafe {
        if group > 0 {
            libc::killpg(group, libc::SIGSTOP);
        }
        libc::signal(signal, libc::SIG_DFL);
        unblock(signal);
        libc::raise(signal);
        if group > 0 {
            libc::killpg(group, libc::SIGCONT);
        }
        libc::signal(signal, on_stop as *const () as libc::sighandler_t);
    }
}
