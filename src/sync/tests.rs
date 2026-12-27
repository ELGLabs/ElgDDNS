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
    assert_eq!(state.get("zone", "AAAA").unwrap().verified, 1);
}

#[test]
fn shared_addresses_are_lazy_and_cache_failures_only_for_this_run() {
    let reads = Cell::new(0);
    let detect = shared_lookup(|family| {
        reads.set(reads.get() + 1);
        match family {
            Family::V4 => lookup(family),
            Family::V6 => Err("offline"),
        }
    });
    assert_eq!(reads.get(), 0);
    for _ in 0..16 {
        assert_eq!(detect(Family::V4), lookup(Family::V4));
    }
    assert_eq!(reads.get(), 1);
    for _ in 0..16 {
        assert_eq!(detect(Family::V6), Err("offline"));
    }
    assert_eq!(reads.get(), 2);
    assert!(shared_lookup(lookup)(Family::V6).is_ok());
}

#[test]
fn legacy_cache_is_bound_once_then_scoped_by_zone() {
    let first = Profile {
        hostname: "home.example.com".into(),
        zone: "zone-one".into(),
        targets: vec![Target {
            family: Family::V4,
            id: "same-id".into(),
        }],
    };
    let second = Profile {
        hostname: "example.net".into(),
        zone: "zone-two".into(),
        ..first.clone()
    };
    let mut state: State = serde_json::from_str(
        r#"{"entries":[{"id":"same-id","ip":"1.1.1.1","verified":22}],"last_background":20}"#,
    )
    .unwrap();
    let mut ambiguous = state.clone();
    ambiguous.bind([&first, &second].into_iter());
    assert!(ambiguous.entries.is_empty());
    state.bind([&first].into_iter());
    assert_eq!(state.last_background, Some(20));
    let ip = lookup(Family::V4).unwrap();
    assert!(state.fresh(&first.zone, "same-id", ip, 24));
    assert!(!state.fresh(&second.zone, "same-id", ip, 24));
    state.verify(&second.zone, "same-id", ip, 44);
    state.bind([&first, &second].into_iter());
    assert_eq!(state.get(&first.zone, "same-id").unwrap().verified, 22);
    assert_eq!(state.get(&second.zone, "same-id").unwrap().verified, 44);
    let json = serde_json::to_string(&state).unwrap();
    assert!(!json.contains("zone-") && !json.contains("example."));
    state.bind([&second].into_iter());
    assert!(state.get(&first.zone, "same-id").is_none());
    assert_eq!(state.entries.len(), 1);
}

#[test]
fn stale_second_preview_stops_the_entire_batch_before_writes() {
    let api = Fake::default();
    let first = Draft::inspect(&api, host(), lookup).unwrap();
    let mut second = Draft::inspect(&api, "nas.example.com".parse().unwrap(), lookup).unwrap();
    second.changes[0].1 = Change::Keep("deleted".into());
    assert!(matches!(
        Draft::confirm_all(vec![first, second], &api, 1),
        Err(CHANGED)
    ));
    assert_eq!(api.writes.get(), 0);
}

#[test]
fn a_failed_background_check_cannot_be_hidden_by_a_recent_cache_hit() {
    let api = Fake::default();
    api.existing.borrow_mut().push("1.1.1.1");
    let (profile, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 1)
        .unwrap();
    api.existing.borrow_mut().clear();
    for at in [2, 3] {
        let items = reconcile(&api, &profile, &mut state, lookup, at, at == 2).unwrap();
        assert!(items[0].result.is_err());
        assert_eq!(state.failed.len(), 1);
        assert_eq!(state.get(&profile.zone, "A").unwrap().verified, 1);
    }
    api.existing.borrow_mut().push("1.1.1.1");
    let items = reconcile(&api, &profile, &mut state, lookup, 4, false).unwrap();
    assert_eq!(items[0].result.unwrap().1, Status::Verified);
    assert!(state.failed.is_empty());
}

#[test]
fn editing_credentials_keeps_a_temporarily_unreachable_family() {
    let api = Fake::default();
    api.existing
        .replace(vec!["1.1.1.1", "2606:4700:4700::1111"]);
    let (previous, mut state) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 10)
        .unwrap();
    let offline = |family| match family {
        Family::V4 => lookup(family),
        Family::V6 => Err("offline"),
    };
    let draft = Draft::inspect_edit(&api, host(), offline, Some(&previous)).unwrap();
    assert_eq!(draft.changes.len(), 1);
    assert_eq!(draft.deferred[0].family, Family::V6);
    let (updated, fresh) = draft.confirm(&api, 20).unwrap();
    state.merge(fresh);
    state.bind([&updated].into_iter());
    assert_eq!(updated.targets.len(), 2);
    assert_eq!(state.get("zone", "A").unwrap().verified, 20);
    assert_eq!(state.get("zone", "AAAA").unwrap().verified, 10);
    assert!(state.failed("zone", "AAAA"));
    let outcomes = reconcile(&api, &updated, &mut state, lookup, 30, false).unwrap();
    assert_eq!(outcomes[0].result.unwrap().1, Status::Cached);
    assert_eq!(outcomes[1].result.unwrap().1, Status::Verified);
    assert!(state.failed.is_empty());
    assert_eq!(api.writes.get(), 0);

    let unavailable = |_| Err("offline");
    let draft = Draft::inspect_edit(&api, host(), unavailable, Some(&updated)).unwrap();
    assert_eq!(draft.deferred.len(), 2);
    api.existing.borrow_mut().pop();
    assert!(draft.confirm(&api, 40).is_err());
    assert_eq!(api.writes.get(), 0);
}

#[test]
fn deferred_records_cannot_move_to_another_zone_or_change_identity() {
    let api = Fake::default();
    api.existing.borrow_mut().push("2606:4700:4700::1111");
    let (mut previous, _) = Draft::inspect(&api, host(), lookup)
        .unwrap()
        .confirm(&api, 10)
        .unwrap();
    let offline = |_| Err("offline");
    previous.zone = "other".into();
    assert!(Draft::inspect_edit(&api, host(), offline, Some(&previous)).is_err());
    previous.zone = "zone".into();
    previous.targets[0].id = "replaced".into();
    assert!(Draft::inspect_edit(&api, host(), offline, Some(&previous)).is_err());
    assert!(Draft::inspect(&api, host(), offline).is_err());
}
