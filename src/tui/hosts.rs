//! One row per name. The detail page keeps the full hostname and record
//! times readable even when the list has to abbreviate a long name.
use super::{CANCEL, Controls, Event, KeyCode, Page, Screen, Wake, age, now, view::HostRow};
use crate::app::{HostAction, Session};
use elgddns::{
    http::Result,
    storage::Storage,
    sync::{Profile, State},
};
use std::time::{Duration, Instant};

fn row<'a>(profile: &'a Profile, state: &State, current: u64) -> HostRow<'a> {
    let mut oldest = u64::MAX;
    let mut missing = false;
    let mut failed = false;
    for target in &profile.targets {
        failed |= state.failed(&profile.zone, &target.id);
        if let Some(entry) = state.get(&profile.zone, &target.id) {
            oldest = oldest.min(entry.verified);
        } else {
            missing = true;
        }
    }
    HostRow {
        name: &profile.hostname,
        families: match profile.targets.as_slice() {
            [only] => only.family.kind(),
            _ => "A + AAAA",
        },
        status: if failed {
            "Failed".into()
        } else if missing {
            "Pending".into()
        } else {
            age(oldest, current)
        },
        failed,
    }
}

pub(super) enum Exit {
    Back,
    View,
    Saved,
    Reloaded,
}

pub(super) const RELOADED: &str = "Settings changed in another window. Hostnames reloaded.";

pub(super) fn refresh_session(
    store: &Storage,
    session: &mut Session,
    active: &mut usize,
) -> Result<bool> {
    let name = session.hosts[*active].profile.hostname.clone();
    let changed = session.refresh(store)?;
    if changed {
        *active = session
            .hosts
            .iter()
            .position(|h| h.profile.hostname == name)
            .unwrap_or(0);
    }
    Ok(changed)
}

pub(super) fn manage(
    screen: &mut Screen,
    store: &Storage,
    session: &mut Session,
    active: &mut usize,
) -> Result<Exit> {
    let count = session.hosts.len();
    let mut selected = *active;
    let mut refresh = Instant::now() + Duration::from_secs(5);
    loop {
        let current = now();
        let rows = session
            .hosts
            .iter()
            .map(|h| row(&h.profile, &session.state, current))
            .collect::<Vec<_>>();
        screen.present(
            Page {
                section: "HOSTNAMES",
                title: &format!("{} / {count}", selected + 1),
                lines: &[],
                field: None,
                alert: false,
                controls: Controls::Hosts {
                    selected,
                    rows: &rows,
                },
            },
            false,
        )?;
        let key = match screen.input(Some(refresh))? {
            Wake::Deadline => {
                refresh = Instant::now() + Duration::from_secs(5);
                if refresh_session(store, session, active)? {
                    // A row might now refer to a different hostname. Discard
                    // the old selection and return to the refreshed overview.
                    screen.pointer.reset();
                    return Ok(Exit::Reloaded);
                }
                continue;
            }
            Wake::SelectHost(i) if i < count => {
                selected = i;
                continue;
            }
            Wake::Input(Event::Key(key)) => key.code,
            _ => continue,
        };
        if screen.control(key)? {
            continue;
        }
        let action = match key {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => return Ok(Exit::Back),
            KeyCode::Enter => {
                *active = selected;
                return Ok(Exit::View);
            }
            KeyCode::Down | KeyCode::Tab => {
                selected = (selected + 1) % count;
                continue;
            }
            KeyCode::Up | KeyCode::BackTab => {
                selected = (selected + count - 1) % count;
                continue;
            }
            KeyCode::Home | KeyCode::PageUp => {
                selected = 0;
                continue;
            }
            KeyCode::End | KeyCode::PageDown => {
                selected = count - 1;
                continue;
            }
            KeyCode::Char('a' | 'A') => HostAction::Add,
            KeyCode::Char('e' | 'E') => HostAction::Edit,
            KeyCode::Char('r' | 'R') => HostAction::Remove,
            _ => continue,
        };
        if !action.available(count) {
            continue;
        }
        match Session::setup(store, screen, Some((session, action, selected))) {
            Ok(Some(new)) => {
                *active = match action {
                    HostAction::Add => count,
                    _ => selected.min(new.hosts.len() - 1),
                };
                *session = new;
                return Ok(Exit::Saved);
            }
            Ok(None) | Err(CANCEL) => {}
            Err(error) => return Err(error),
        }
    }
}
