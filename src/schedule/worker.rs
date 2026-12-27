//! Portable fallback when a user scheduler cannot unlock this profile.
//! The child receives a vault key on an anonymous pipe, acknowledges that
//! it has opened the vault, and owns a process lock until it exits.
use super::{Mode, Plan};
use crate::app::{Session, SyncKind, now};
use elgddns::{http::Result, storage::Storage};
use std::{
    io::{IsTerminal, Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const FAILED: &str = "Cannot start the background worker. Check the vault and try again.";
const READY: u8 = 1;
const POLL: Duration = Duration::from_secs(2);

fn detached() -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe().map_err(|_| FAILED)?);
    cmd.arg("--worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.current_dir("/");
        // SAFETY: in the post-fork child only call the async-signal-safe
        // setsid and capture errno. No allocation, logging or locks here.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd)
}

pub(super) fn start(session: &Session) -> Result<()> {
    let mut child = detached()?.spawn().map_err(|_| FAILED)?;
    let ready = (|| {
        session
            .key
            .send_to_worker(child.stdin.take().ok_or(FAILED)?)?;
        let mut output = child.stdout.take().ok_or(FAILED)?;
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || {
                let mut byte = [0u8; 1];
                let _ = send.send(output.read_exact(&mut byte).is_ok() && byte[0] == READY);
            })
            .map_err(|_| FAILED)?;
        if recv.recv_timeout(Duration::from_secs(10)) != Ok(true) {
            return Err(FAILED);
        }
        Ok(())
    })();
    if ready.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    } else {
        // Reap a stopped worker while the parent TUI remains open.
        let _ = std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || {
                let _ = child.wait();
            });
    }
    ready
}

pub(super) fn wait_for_stop(store: &Storage) -> Result<()> {
    let start = Instant::now();
    while store.worker_lease()?.is_none() {
        if start.elapsed() > POLL + Duration::from_secs(3) {
            return Err("Checks disabled. The worker has not yet exited.");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub(crate) fn run(store: &Storage) -> Result<()> {
    if std::io::stdin().is_terminal() || std::io::stdout().is_terminal() {
        return Err(FAILED);
    }
    let _lease = store
        .worker_lease()?
        .ok_or("A background worker already owns this profile.")?;
    let plan = Plan::load(store)?;
    if plan.mode != Mode::Worker {
        return Err(FAILED);
    }
    let mut session = Session::worker(store, None)?;
    std::io::stdout()
        .write_all(&[READY])
        .and_then(|()| std::io::stdout().flush())
        .map_err(|_| FAILED)?;
    let mut last = Instant::now();
    let mut interval = plan.minutes;
    loop {
        let plan = Plan::load(store)?;
        if plan.mode != Mode::Worker {
            return Ok(());
        }
        if plan.minutes != interval {
            interval = plan.minutes;
            last = Instant::now();
        }
        let remaining = plan.minutes.duration().saturating_sub(last.elapsed());
        if !remaining.is_zero() {
            std::thread::sleep(remaining.min(POLL));
            continue;
        }
        // A manual update may hold this lock. Retry without starting a
        // competing request and re-check for stop or interval changes.
        let Ok(guard) = store.lock() else {
            std::thread::sleep(POLL);
            continue;
        };
        if Plan::load(store)? != plan {
            continue;
        }
        last = Instant::now();
        let started = now();
        if session.changed(store)? {
            session = Session::worker(store, Some(&session))?;
        }
        let result = session.sync_locked(store, &guard, SyncKind::Background);
        super::record(plan, &guard, started, &result)?;
    }
}
