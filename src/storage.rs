//! Private, bounded and atomic files. Hold an advisory lock across each sync.
use crate::http::Result;
use std::{
    fs::{DirBuilder, File},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(crate) const FILE_LIMIT: usize = 65536;
const IO: &str = "Cannot access ~/.elglabs/elgddns. Check directory ownership and permissions.";
const UNSAFE: &str = "Refusing an unsafe data path. Check links and file permissions.";

pub struct Storage {
    dir: PathBuf,
}

pub struct Guard<'a> {
    store: &'a Storage,
    _lock: File,
}

#[cfg(unix)]
fn owner_ok(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid takes no arguments and does not access caller memory.
    meta.uid() == unsafe { libc::geteuid() }
}

fn check(path: &Path, dir: bool, private: bool) -> Result<bool> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(IO),
        Ok(meta) => meta,
    };
    if meta.file_type().is_symlink() || if dir { !meta.is_dir() } else { !meta.is_file() } {
        return Err(UNSAFE);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let forbidden = if private { 0o077 } else { 0o022 };
        if !owner_ok(&meta) || meta.mode() & forbidden != 0 || (!dir && meta.nlink() != 1) {
            return Err(UNSAFE);
        }
    }
    #[cfg(not(unix))]
    let _ = private;
    Ok(true)
}

#[derive(Clone, Copy)]
pub enum Item {
    Vault,
    State,
    Schedule,
}

impl Item {
    fn name(self) -> &'static str {
        match self {
            Self::Vault => "vault.bin",
            Self::State => "state.json",
            Self::Schedule => "schedule.json",
        }
    }
}

impl Storage {
    pub fn home() -> Result<Self> {
        let home = std::env::home_dir().filter(|p| p.is_absolute()).ok_or(IO)?;
        Self::under(&home)
    }

    pub fn under(home: &Path) -> Result<Self> {
        let mut dir = home.to_owned();
        for component in [".elglabs", "elgddns"] {
            dir.push(component);
            #[cfg(not(unix))]
            let builder = DirBuilder::new();
            #[cfg(unix)]
            let builder = {
                let mut builder = DirBuilder::new();
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
                builder
            };
            match builder.create(&dir) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(IO),
                _ => {}
            }
            if !check(&dir, true, component == "elgddns")? {
                return Err(UNSAFE);
            }
        }
        Ok(Self { dir })
    }

    pub fn lock(&self) -> Result<Guard<'_>> {
        let file = self
            .try_lock("sync.lock")?
            .ok_or("Another elgddns sync is running.")?;
        Ok(Guard {
            store: self,
            _lock: file,
        })
    }

    /// A process can own the background loop without blocking manual syncs.
    /// The OS drops this lease on exit, including after a crash.
    pub fn worker_lease(&self) -> Result<Option<File>> {
        self.try_lock("worker.lock")
    }

    fn try_lock(&self, name: &str) -> Result<Option<File>> {
        let path = self.dir.join(name);
        check(&path, false, true)?;
        let mut options = File::options();
        options.create(true).read(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        let file = options.open(&path).map_err(|_| IO)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(_)) => Err(IO),
        }
    }

    pub fn read(&self, item: Item) -> Result<Option<Vec<u8>>> {
        let path = self.dir.join(item.name());
        if !check(&path, false, true)? {
            return Ok(None);
        }
        let mut options = File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW);
        }
        let mut data = Vec::new();
        options
            .open(path)
            .map_err(|_| IO)?
            .take(FILE_LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| IO)?;
        if data.len() > FILE_LIMIT {
            return Err("Local data exceeds the file size limit.");
        }
        Ok(Some(data))
    }
}

impl Guard<'_> {
    pub fn save(&self, item: Item, bytes: &[u8]) -> Result<()> {
        let path = self.store.dir.join(item.name());
        check(&path, false, true)?;
        if bytes.len() > FILE_LIMIT {
            return Err("Local data exceeds the file size limit.");
        }
        let mut file = NamedTempFile::new_in(&self.store.dir).map_err(|_| IO)?;
        file.write_all(bytes).map_err(|_| IO)?;
        file.as_file().sync_all().map_err(|_| IO)?;
        file.persist(&path).map_err(|_| IO)?;
        #[cfg(unix)]
        File::open(&self.store.dir)
            .and_then(|d| d.sync_all())
            .map_err(|_| IO)?;
        Ok(())
    }
}
