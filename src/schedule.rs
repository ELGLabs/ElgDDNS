//! User-approved background checks. Only the scheduler invokes --scheduled.
#[cfg(unix)]
mod files;
mod plan;
pub(crate) mod worker;

use crate::app::{Input, Session, SyncKind, Wizard, now};
use elgddns::{
    http::Result,
    storage::{Guard, Storage},
    sync::Outcome,
};
use plan::{Minutes, Mode, Plan};
pub(crate) use plan::{State, Status};
#[cfg(unix)]
use std::process::{Command, Stdio};

#[cfg(target_os = "macos")]
#[path = "schedule/launchd.rs"]
mod native;
#[cfg(windows)]
#[path = "schedule/windows.rs"]
mod native;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "schedule/unix.rs"]
mod native;

const FAILED: &str = "Scheduler unavailable. DNS settings are saved. Run elgddns manually.";
const BAD_PATH: &str = "Move elgddns to a permanent path without special characters first.";

const CONFLICT: &str = "A different or edited job already exists. It was left untouched.";

// On the next confirmed edit, accept only the old command in the same
// directory. Keep each backend's checks for job ownership in place.
fn old_command(exe: &str) -> Option<String> {
    let path = std::path::Path::new(exe);
    let suffix = std::env::consts::EXE_SUFFIX;
    if path.file_name()?.to_str()? != format!("elgddns{suffix}") {
        return None;
    }
    path.with_file_name(format!("elglabs{suffix}"))
        .into_os_string()
        .into_string()
        .ok()
}

#[cfg(unix)]
fn command(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| FAILED)?;
    if !status.success() {
        return Err(FAILED);
    }
    Ok(())
}

pub const PROMPT: &str = "Interval in minutes";
const CHANGED: &str = "Schedule changed. Reopen the timer settings.";
const UNCHANGED: &str = "Schedule unchanged.";

pub fn status(store: &Storage) -> Result<Status> {
    if crate::container::active() || crate::container::service() {
        return Ok(Status::new(
            State::External,
            format!(
                "Service / {} min when started headless",
                service_interval()?
            ),
        ));
    }
    let plan = Plan::load(store)?;
    if plan.mode == Mode::Off && store.worker_lease()?.is_none() {
        return Ok(Status::new(
            State::External,
            "Separate service running or worker stopping",
        ));
    }
    plan.status(store)
}

pub fn check_service(store: &Storage) -> Result<()> {
    let _guard = store.lock()?;
    if Plan::load(store)?.mode != Mode::Off {
        return Err("Stop the existing timer before starting a managed service.");
    }
    Ok(())
}

pub fn service_interval() -> Result<Minutes> {
    match std::env::var("ELGDDNS_INTERVAL_MINUTES") {
        Ok(s) => Minutes::parse(&s),
        Err(std::env::VarError::NotPresent) => Ok(Minutes::DEFAULT),
        Err(_) => Err(plan::INVALID),
    }
}

fn record(plan: Plan, lock: &Guard<'_>, started: u64, result: &Result<Vec<Outcome>>) -> Result<()> {
    let success = result
        .as_ref()
        .is_ok_and(|items| !items.is_empty() && items.iter().all(|x| x.result.is_ok()));
    if let Some(next) = plan.after_check(started, success) {
        next.save(lock)?;
    }
    Ok(())
}

/// Called once a minute by the OS. Do not touch the vault or network between
/// scheduled attempts. Acquire the same lock as manual updates and recheck.
pub fn scheduled(store: &Storage) -> Result<()> {
    let due = |p: Plan| p.mode.native() && p.due(now());
    if !due(Plan::load(store)?) {
        return Ok(());
    }
    let lock = store.lock()?;
    let plan = Plan::load(store)?;
    if !due(plan) {
        return Ok(());
    }
    let started = now();
    let result = crate::cli::unattended(store)
        .and_then(|mut s| s.sync_locked(store, &lock, SyncKind::Background));
    record(plan, &lock, started, &result)?;
    if result?.iter().any(|outcome| outcome.result.is_err()) {
        return Err("One or more background checks failed.");
    }
    Ok(())
}

fn validate_current(store: &Storage, previous: Plan, session: &Session) -> Result<()> {
    let current = Plan::load(store)?;
    if current.mode != previous.mode
        || current.minutes != previous.minutes
        || (current.mode != Mode::Worker && store.worker_lease()?.is_none())
        || session.changed(store)?
    {
        return Err(CHANGED);
    }
    Ok(())
}

fn ask_minutes(ui: &mut impl Wizard, plan: Plan) -> Result<Option<Minutes>> {
    let mut hint = format!("1-1440 min. Enter keeps {} min.", plan.minutes);
    if plan.mode != Mode::Off {
        hint.push_str(" Type 0 to stop.");
    }
    loop {
        let input = ui.ask(PROMPT, &hint, Input::OptionalText)?;
        match input.trim() {
            "" => return Ok(Some(plan.minutes)),
            "0" if plan.mode != Mode::Off => return Ok(None),
            s => match Minutes::parse(s) {
                Ok(minutes) => return Ok(Some(minutes)),
                Err(_) => {
                    hint = format!(
                        "Invalid. 1-1440 min. Enter keeps {} min.{}",
                        plan.minutes,
                        if plan.mode != Mode::Off {
                            " 0 stops."
                        } else {
                            ""
                        }
                    )
                }
            },
        }
    }
}

pub fn offer(store: &Storage, ui: &mut impl Wizard, session: &Session) -> Result<String> {
    if crate::container::active() || crate::container::service() {
        return Ok("Set ELGDDNS_INTERVAL_MINUTES in your service or container settings.".into());
    }
    let previous = Plan::load(store)?;
    let running = store.worker_lease()?.is_none();
    if running && previous.mode != Mode::Worker {
        return Err("Another worker is running or stopping. Try again shortly.");
    }
    let path = std::env::current_exe().map_err(|_| BAD_PATH)?;
    let exe = path
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or(BAD_PATH)?;
    let (mut mode, legacy) = if previous.mode.native() {
        (previous.mode, false)
    } else if session.unattended && !running {
        ui.working("Checking available background options...", || {
            native::select(exe)
        })?
    } else {
        (Mode::Worker, false)
    };
    let mut detail = vec![format!(
        "Current: {}",
        if legacy {
            "old 5 min schedule".into()
        } else {
            status(store)?.to_string()
        }
    )];
    if mode.native() {
        detail.push(format!("Use {}. Keep the binary in place.", mode.label()));
        if session.protection() == "Passphrase" {
            detail.push("Unlock again after reboot or kernel key expiry.".into());
        }
    } else {
        detail.push("Separate worker. Vault stays unlocked in memory.".into());
        detail.push("Restart after reboot or logout.".into());
    }
    if !ui.confirm(
        if legacy {
            "Upgrade the 5 min schedule?"
        } else if previous.mode == Mode::Off {
            "Enable background updates?"
        } else {
            "Change or stop background updates?"
        },
        &detail,
    )? {
        return Ok(UNCHANGED.into());
    }
    let choice = if legacy {
        Plan {
            mode,
            minutes: Minutes::try_from(5)?,
            ..previous
        }
    } else {
        previous
    };
    let Some(minutes) = ask_minutes(ui, choice)? else {
        if !ui.confirm(
            "Stop background updates?",
            &["Existing DNS records will stay in place.".into()],
        )? {
            return Ok(UNCHANGED.into());
        }
        let lock = store.lock()?;
        validate_current(store, previous, session)?;
        if mode.native() {
            ui.working("Removing the schedule...", || {
                native::configure(mode, exe, false)
            })?;
        }
        Plan {
            mode: Mode::Off,
            minutes: choice.minutes,
            ..Plan::default()
        }
        .save(&lock)?;
        if mode == Mode::Worker {
            ui.working("Stopping the background worker...", || {
                worker::wait_for_stop(store)
            })?;
        }
        return Ok("Background checks stopped.".into());
    };
    if mode.native() && !session.unattended {
        return Err("Cannot unlock unattended. Stop this schedule first to use a worker.");
    }
    let mut lock = store.lock()?;
    validate_current(store, previous, session)?;
    if mode.native() {
        let result = ui.working("Setting up background updates...", || {
            native::configure(mode, exe, true)
        });
        if let Err(error) = result {
            if error == CONFLICT || previous.mode.native() || legacy {
                return Err(error);
            }
            drop(lock);
            if !ui.confirm(
                "Run a separate worker instead?",
                &[
                    error.into(),
                    "Vault stays unlocked in memory until stop, logout or reboot.".into(),
                ],
            )? {
                return Ok(UNCHANGED.into());
            }
            lock = store.lock()?;
            validate_current(store, previous, session)?;
            mode = Mode::Worker;
        }
    }
    let plan = Plan {
        mode,
        minutes,
        last_attempt: Some(now()),
        success: None,
    };
    plan.save(&lock)?;
    if mode == Mode::Worker
        && store.worker_lease()?.is_some()
        && let Err(error) = ui.working("Starting the background worker...", || {
            worker::start(session)
        })
    {
        previous.save(&lock)?;
        return Err(error);
    }
    Ok(format!(
        "{} / {minutes} min. You can close the terminal.",
        mode.label()
    ))
}
