//! The scheduler wakes us up. The profile decides whether a check is due.
use crate::app::now;
use elgddns::{
    http::Result,
    storage::{Guard, Item, Storage},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const INVALID: &str = "Enter a whole number of minutes from 1 to 1440.";
pub const BROKEN: &str = "Invalid schedule.json. Check the saved interval and mode.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Minutes(u16);

impl Minutes {
    pub const DEFAULT: Self = Self(1);

    pub fn parse(input: &str) -> Result<Self> {
        let s = input.trim();
        if !s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(INVALID);
        }
        Self::try_from(s.parse::<u16>().map_err(|_| INVALID)?)
    }

    pub fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.0) * 60)
    }
}

impl TryFrom<u16> for Minutes {
    type Error = &'static str;
    fn try_from(n: u16) -> Result<Self> {
        if (1..=1440).contains(&n) {
            Ok(Self(n))
        } else {
            Err(INVALID)
        }
    }
}

impl From<Minutes> for u16 {
    fn from(v: Minutes) -> u16 {
        v.0
    }
}

impl std::fmt::Display for Minutes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Off,
    Systemd,
    Cron,
    Launchd,
    Windows,
    Worker,
}

impl Mode {
    pub fn native(self) -> bool {
        !matches!(self, Self::Off | Self::Worker)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Worker => "Background worker",
            Self::Systemd => "systemd user timer",
            Self::Cron => "cron",
            Self::Launchd => "launchd at login",
            Self::Windows => "Windows Task Scheduler at login",
        }
    }
}

// Keep the schedule state separate from its display label. A saved OS job
// is not proof of a successful check or of a currently running process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Off,
    Scheduled,
    Running,
    Stopped,
    Failed,
    Overdue,
    External,
}

#[derive(Debug)]
pub struct Status {
    pub state: State,
    label: &'static str,
    minutes: Option<Minutes>,
}

impl Status {
    pub fn new(state: State, label: &'static str, minutes: Option<Minutes>) -> Self {
        Self {
            state,
            label,
            minutes,
        }
    }

    /// The narrowest settings row has 23 columns for the value.
    #[cfg(feature = "tui")]
    pub fn summary(&self) -> String {
        let status = match self.state {
            State::Off => "Off",
            State::Scheduled => "Scheduled",
            State::Running => "Running",
            State::Stopped => "Stopped",
            State::Failed => "Failed",
            State::Overdue => "Overdue",
            State::External => "External",
        };
        match self.minutes {
            Some(minutes) => format!("{status} / {minutes} min"),
            None => status.into(),
        }
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)?;
        if let Some(minutes) = self.minutes {
            write!(f, " / {minutes} min")?;
        }
        f.write_str(match self.state {
            State::Stopped => " / restart to resume",
            State::External if self.minutes.is_some() => " when started headless",
            State::Failed => " / last check failed",
            State::Overdue => " / overdue",
            _ => "",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub mode: Mode,
    pub minutes: Minutes,
    pub last_attempt: Option<u64>,
    pub success: Option<bool>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            minutes: Minutes::DEFAULT,
            last_attempt: None,
            success: None,
        }
    }
}

impl Plan {
    pub fn load(store: &Storage) -> Result<Self> {
        match store.read(Item::Schedule)? {
            Some(bytes) => serde_json::from_slice(&bytes).map_err(|_| BROKEN),
            None => Ok(Self::default()),
        }
    }

    pub fn save(self, guard: &Guard<'_>) -> Result<()> {
        guard.save(
            Item::Schedule,
            &serde_json::to_vec(&self).map_err(|_| BROKEN)?,
        )
    }

    // A native one-shot needs a durable deadline between invocations. Our
    // long-lived worker already tracks time in RAM, so only write its first
    // result and state transitions, especially on routers with flash storage.
    pub fn after_check(self, started: u64, success: bool) -> Option<Self> {
        if self.mode == Mode::Worker && self.success == Some(success) {
            return None;
        }
        Some(Self {
            last_attempt: Some(started),
            success: Some(success),
            ..self
        })
    }

    // Compare whole minute slots, so successive cron invocations a second
    // apart from the nominal time cannot accidentally skip a full interval.
    pub fn due(self, at: u64) -> bool {
        self.mode != Mode::Off
            && self
                .last_attempt
                .is_none_or(|last| at < last || at / 60 - last / 60 >= u64::from(self.minutes.0))
    }

    pub fn status(self, store: &Storage) -> Result<Status> {
        let interval = self.minutes;
        let label = match self.mode {
            Mode::Off => return Ok(Status::new(State::Off, "Off", None)),
            Mode::Worker if store.worker_lease()?.is_some() => {
                return Ok(Status::new(State::Stopped, "Stopped", Some(interval)));
            }
            Mode::Worker => "Background",
            mode => mode.label(),
        };
        let state = if self.success == Some(false) {
            State::Failed
        } else if self.mode.native()
            && self
                .last_attempt
                .is_some_and(|t| now().saturating_sub(t) > interval.duration().as_secs() + 90)
        {
            State::Overdue
        } else if self.mode == Mode::Worker {
            State::Running
        } else {
            State::Scheduled
        };
        Ok(Status::new(state, label, Some(interval)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "tui")]
    #[test]
    fn narrow_settings_keep_timer_health_and_interval_in_view() {
        let minutes = Minutes::try_from(1440).unwrap();
        for (state, label) in [
            (State::Scheduled, "Scheduled"),
            (State::Running, "Running"),
            (State::Stopped, "Stopped"),
            (State::Failed, "Failed"),
            (State::Overdue, "Overdue"),
            (State::External, "External"),
        ] {
            let status = Status::new(state, Mode::Windows.label(), Some(minutes));
            assert_eq!(status.summary(), format!("{label} / 1440 min"));
            assert!(status.summary().len() <= 23);
        }
    }

    #[test]
    fn only_short_lived_jobs_persist_identical_results() {
        let worker = Plan {
            mode: Mode::Worker,
            ..Plan::default()
        };
        let ok = worker.after_check(60, true).unwrap();
        assert!(ok.after_check(120, true).is_none());
        let failed = ok.after_check(180, false).unwrap();
        assert!(failed.after_check(240, false).is_none());
        let recovered = failed.after_check(300, true).unwrap();
        assert_eq!(recovered.success, Some(true));
        let store_dir = tempfile::tempdir().unwrap();
        let store = Storage::under(store_dir.path()).unwrap();
        assert_eq!(Plan::default().status(&store).unwrap().state, State::Off);
        assert_eq!(recovered.status(&store).unwrap().state, State::Stopped);
        let _lease = store.worker_lease().unwrap().unwrap();
        assert_eq!(failed.status(&store).unwrap().state, State::Failed);
        assert_eq!(recovered.status(&store).unwrap().state, State::Running);
        assert_eq!(
            recovered.status(&store).unwrap().to_string(),
            "Background / 1 min"
        );
        for mode in [Mode::Systemd, Mode::Cron, Mode::Launchd, Mode::Windows] {
            let native = Plan { mode, ..recovered };
            let next = native.after_check(360, true).unwrap();
            assert_eq!(next.last_attempt, Some(360));
            assert!(!next.due(361));
            assert!(next.due(420));
            assert_eq!(next.status(&store).unwrap().state, State::Overdue);
            assert!(
                next.status(&store)
                    .unwrap()
                    .to_string()
                    .ends_with("overdue")
            );
            let current = next.after_check(now(), true).unwrap();
            assert_eq!(current.status(&store).unwrap().state, State::Scheduled);
            let failed = next
                .after_check(now(), false)
                .unwrap()
                .status(&store)
                .unwrap();
            assert_eq!(failed.state, State::Failed);
            assert!(failed.to_string().ends_with("last check failed"));
        }
    }

    #[test]
    fn intervals_are_bounded_and_round_trip() {
        for n in ["1", " 7 ", "60", "90", "1440"] {
            let m = Minutes::parse(n).unwrap();
            assert_eq!(
                m.duration().as_secs(),
                n.trim().parse::<u64>().unwrap() * 60
            );
            let db = tempfile::tempdir().unwrap();
            let store = Storage::under(db.path()).unwrap();
            let plan = Plan {
                mode: Mode::Cron,
                minutes: m,
                ..Plan::default()
            };
            plan.save(&store.lock().unwrap()).unwrap();
            assert_eq!(Plan::load(&store).unwrap(), plan);
        }
        for s in ["", "0", "-1", "+1", "1s", "1.2", "1441", "65536", "1 2"] {
            assert!(Minutes::parse(s).is_err());
        }
        for s in ["0", "1441", "null", "-1"] {
            assert!(serde_json::from_str::<Minutes>(s).is_err());
        }
    }

    #[test]
    fn due_checks_do_not_restart_at_an_hour_boundary() {
        let start = 58 * 60 + 2;
        for n in [1, 7, 90, 1440] {
            let mut plan = Plan {
                mode: Mode::Cron,
                minutes: Minutes::try_from(n).unwrap(),
                ..Plan::default()
            };
            assert!(plan.due(start));
            plan.last_attempt = Some(start);
            assert!(!plan.due(start));
            let boundary = 58 * 60 + u64::from(n) * 60;
            assert!(!plan.due(boundary - 1));
            assert!(plan.due(boundary));
            assert!(plan.due(start - 60));
            plan.mode = Mode::Off;
            assert!(!plan.due(boundary + 3000));
        }
    }
}
