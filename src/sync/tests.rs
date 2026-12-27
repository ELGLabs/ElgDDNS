use super::*;
use crate::dns::Record;
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Fake {
    existing: RefCell<Vec<&'static str>>,
    reads: Cell<usize>,
    writes: Cell<usize>,
    fail: Cell<bool>,
}

fn host() -> Host {
    "home.example.com".parse().unwrap()
}

fn lookup(family: Family) -> Result<IpAddr> {
    Ok(match family {
        Family::V4 => "1.1.1.1",
        Family::V6 => "2606:4700:4700::1111",
    }
    .parse()
    .unwrap())
}

impl Provider for Fake {
    fn zone(&self, _: &Host) -> Result<String> {
        Ok("zone".into())
    }
    fn records(&self, _: &str, _: &Host) -> Result<Vec<Record>> {
        self.reads.set(self.reads.get() + 1);
        Ok(self
            .existing
            .borrow()
            .iter()
            .map(|ip| {
                let kind = Family::of(ip.parse().unwrap()).kind();
                Record {
                    name: host().as_str().into(),
                    id: kind.into(),
                    kind: kind.into(),
                    content: (*ip).into(),
                }
            })
            .collect())
    }
    fn apply(&self, _: &str, _: &Host, ip: IpAddr, change: &Change) -> Result<String> {
        if !matches!(change, Change::Keep(_)) {
            self.writes.set(self.writes.get() + 1);
            if self.fail.get() {
                return Err("write failed");
            }
        }
        Ok(Family::of(ip).kind().into())
    }
}

#[test]
fn setup_previews_before_writing_and_detects_races() {
    let api = Fake::default();
    let draft = Draft::inspect(&api, host(), lookup).unwrap();
    assert_eq!(draft.changes.len(), 2);
    assert_eq!(api.writes.get(), 0);
    api.existing.borrow_mut().push("1.0.0.1");
    assert!(draft.confirm(&api, 0).is_err());
    assert_eq!(api.writes.get(), 0);
    let draft = Draft::inspect(&api, host(), lookup).unwrap();
    assert_eq!(draft.changes.len(), 1);
    draft.confirm(&api, 0).unwrap();
    assert_eq!(api.writes.get(), 1);
}

#[test]
fn respects_cache_expiry_and_clock_rollback() {
    let api = Fake::default();
    api.existing.borrow_mut().push("1.1.1.1");
    let (profile, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 1)
        .unwrap();
    api.reads.set(0);
    for (now, expected) in [
        (2, Status::Cached),
        (1 + RECHECK_SECS, Status::Verified),
        (0, Status::Verified),
    ] {
        let result = reconcile(&api, &profile, &mut state, lookup, now, false).unwrap();
        assert_eq!(result[0].result.unwrap().1, expected);
    }
    assert_eq!(api.reads.get(), 2);
    assert_eq!(api.writes.get(), 0);
}

#[test]
fn due_checks_share_one_dns_read_and_repair_drift_with_a_stable_ip() {
    let api = Fake::default();
    api.existing
        .replace(vec!["1.1.1.1", "2606:4700:4700::1111"]);
    let (profile, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 1)
        .unwrap();
    api.reads.set(0);
    for minute in 1..=10 {
        let at = 1 + minute * 60;
        let results = reconcile(&api, &profile, &mut state, lookup, at, true).unwrap();
        assert_eq!(results.len(), 2);
        assert!(
            results
                .iter()
                .all(|o| matches!(o.result, Ok((_, Status::Verified))))
        );
        assert!(state.entries.iter().all(|e| e.verified == at));
        assert_eq!(api.reads.get(), minute as usize);
        assert_eq!(api.writes.get(), 0);
    }
    // The router still has the same IP, but the zone no longer matches it.
    api.existing.borrow_mut()[0] = "1.0.0.1";
    let results = reconcile(&api, &profile, &mut state, lookup, 661, true).unwrap();
    assert_eq!(results[0].result.unwrap().1, Status::Updated);
    assert_eq!(results[1].result.unwrap().1, Status::Verified);
    assert_eq!(api.reads.get(), 11);
    assert_eq!(api.writes.get(), 1);
}

#[test]
fn failed_writes_leave_cache_untouched_and_retry() {
    let api = Fake::default();
    api.existing.borrow_mut().push("1.1.1.1");
    let (profile, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 1)
        .unwrap();
    let changed = |_| Ok("1.0.0.1".parse().unwrap());
    api.fail.set(true);
    assert!(
        reconcile(&api, &profile, &mut state, changed, 2, false).unwrap()[0]
            .result
            .is_err()
    );
    assert_eq!(state.entries[0].verified, 1);
    assert_eq!(state.entries[0].ip, lookup(Family::V4).unwrap());
    api.fail.set(false);
    assert_eq!(
        reconcile(&api, &profile, &mut state, changed, 3, false).unwrap()[0]
            .result
            .unwrap()
            .1,
        Status::Updated
    );
    assert_eq!(api.writes.get(), 2);
}

#[test]
fn missing_ipv6_does_not_block_ipv4_or_delete_aaaa() {
    let api = Fake::default();
    let (profile, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 1)
        .unwrap();
    api.existing
        .replace(vec!["1.1.1.1", "2606:4700:4700::1111"]);
    api.writes.set(0);
    let v4 = |family| {
        if family == Family::V4 {
            Ok("1.0.0.1".parse().unwrap())
        } else {
            Err("offline")
        }
    };
    let results = reconcile(&api, &profile, &mut state, v4, 2, false).unwrap();
    assert_eq!(results[0].result.unwrap().1, Status::Updated);
    assert!(results[1].result.is_err());
    assert_eq!(api.writes.get(), 1);
    assert_eq!(state.get("AAAA").unwrap().verified, 1);
}
