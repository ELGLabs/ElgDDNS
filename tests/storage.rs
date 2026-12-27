use elgddns::storage::{Item, Storage};

#[test]
fn one_worker_can_coexist_with_a_manual_sync() {
    let home = tempfile::tempdir().unwrap();
    let store = Storage::under(home.path()).unwrap();
    let worker = store.worker_lease().unwrap().unwrap();
    let other = Storage::under(home.path()).unwrap();
    assert!(other.worker_lease().unwrap().is_none());
    let guard = other.lock().unwrap();
    assert!(store.lock().is_err());
    guard.save(Item::Schedule, b"test").unwrap();
    assert_eq!(store.read(Item::Schedule).unwrap().unwrap(), b"test");
    drop(worker);
    assert!(other.worker_lease().unwrap().is_some());
}

#[test]
fn holds_an_exclusive_lock_and_replaces_state() {
    let home = tempfile::tempdir().unwrap();
    let store = Storage::under(home.path()).unwrap();
    let guard = store.lock().unwrap();
    assert!(store.lock().is_err());
    assert!(store.read(Item::State).unwrap().is_none());
    guard.save(Item::State, b"first").unwrap();
    guard.save(Item::State, b"next").unwrap();
    assert!(guard.save(Item::State, &[1; 65537]).is_err());
    assert_eq!(store.read(Item::State).unwrap().unwrap(), b"next");
    drop(guard);
    assert!(store.lock().is_ok());
    assert!(home.path().join(".elglabs/elgddns/state.json").exists());
}

#[cfg(unix)]
#[test]
fn refuses_links_and_exposed_vaults() {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    let home = tempfile::tempdir().unwrap();
    let store = Storage::under(home.path()).unwrap();
    let guard = store.lock().unwrap();
    let dir = home.path().join(".elglabs/elgddns");
    let permissions =
        |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(permissions(&dir), 0o700);
    let file = dir.join("vault.bin");
    guard.save(Item::Vault, b"fixture").unwrap();
    assert_eq!(permissions(&file), 0o600);
    symlink(&file, dir.join("state.json")).unwrap();
    symlink(&file, dir.join("schedule.json")).unwrap();
    symlink(&file, dir.join("worker.lock")).unwrap();
    assert!(store.worker_lease().is_err());
    assert!(store.read(Item::Schedule).is_err());
    assert!(guard.save(Item::Schedule, b"replaced").is_err());
    assert!(store.read(Item::State).is_err());
    assert!(guard.save(Item::State, b"replaced").is_err());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.read(Item::Vault).is_err());
    let other = tempfile::tempdir().unwrap();
    symlink(&dir, other.path().join(".elglabs")).unwrap();
    assert!(Storage::under(other.path()).is_err());
}
