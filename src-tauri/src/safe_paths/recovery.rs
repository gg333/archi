//! A write-ahead record in the private application directory controls one
//! installation. No recovery instructions are ever read from the target disk.
use super::*;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::BufReader, sync::OnceLock};

static STORE: OnceLock<PathBuf> = OnceLock::new();
pub(super) const PREFIX: &str = ".archi-recovery-";
const PLAN: &str = "pending";
const DONE: &str = "committed";

pub(crate) fn initialize(root: PathBuf) -> io::Result<()> {
    fs::create_dir_all(&root)?;
    if !fs::symlink_metadata(&root)?.is_dir() {
        return Err(unsafe_path());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    }
    STORE
        .set(root.canonicalize()?)
        .map_err(|_| io::Error::other("Recovery already initialized"))
}

fn unsafe_path() -> io::Error {
    io::Error::other("A recovery path or file changed. The remaining copies have been kept.")
}
fn present(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

// Device numbers can change after reconnecting a volume. Match the directory
// itself and the random, private workspace before looking at individual files.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
struct Identity {
    inode: u64,
    birth: Option<u128>,
    file: Option<(u64, Option<u128>)>,
}
fn nanos(time: io::Result<SystemTime>) -> Option<u128> {
    Some(
        time.ok()?
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    )
}
impl Identity {
    fn read(meta: &fs::Metadata) -> io::Result<Self> {
        if !meta.is_dir() && !meta.is_file() {
            return Err(unsafe_path());
        }
        #[cfg(unix)]
        let inode = {
            use std::os::unix::fs::MetadataExt;
            meta.ino()
        };
        #[cfg(not(unix))]
        let inode = 0;
        Ok(Self {
            inode,
            birth: nanos(meta.created()),
            file: meta.is_file().then(|| (meta.len(), nanos(meta.modified()))),
        })
    }
    fn matches(&self, path: &Path) -> io::Result<bool> {
        Ok(present(path)?
            .as_ref()
            .map(Self::read)
            .transpose()?
            .as_ref()
            == Some(self))
    }
}

#[derive(Serialize, Deserialize)]
struct Owner {
    root: PathBuf,
    root_id: Identity,
    work: PathBuf,
    work_id: Identity,
}

#[derive(Serialize, Deserialize)]
struct Change {
    relative: PathBuf,
    old: Option<Identity>,
    new: Option<Identity>,
    // Don't remove a file edited after the crash, even if its date was restored.
    digest: Option<[u8; 32]>,
    #[serde(skip)]
    expected: Option<RewriteFingerprint>,
}

pub(super) struct Transaction {
    owner: Owner,
    log: PathBuf,
    _lock: File,
    changes: Vec<Change>,
    directories: HashSet<PathBuf>,
}

fn digest(path: &Path) -> io::Result<[u8; 32]> {
    let mut input = File::open(path)?;
    let mut hash = Sha256::new();
    use std::io::Read;
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let size = input.read(&mut buffer)?;
        if size == 0 {
            break;
        }
        hash.update(&buffer[..size]);
    }
    Ok(hash.finalize().into())
}

fn save(path: &Path, record: &impl Serialize) -> io::Result<()> {
    let parent = path.parent().ok_or_else(unsafe_path)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut out = io::BufWriter::new(temp.as_file_mut());
        serde_json::to_writer(&mut out, record)?;
        out.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|e| e.error)?;
    sync_parent(parent)
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(unsafe_path());
    }
    Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
}

#[cfg(target_os = "macos")]
fn rename_with_flags(from: &Path, to: &Path, flags: u32) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let src = CString::new(from.as_os_str().as_bytes())?;
    let dst = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both NUL-terminated strings live until the synchronous call returns.
    if unsafe { libc::renamex_np(src.as_ptr(), dst.as_ptr(), flags) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn exclusive(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        match rename_with_flags(from, to, libc::RENAME_EXCL) {
            Err(e) if super::lacks_exclusive_rename(&e) => {}
            result => return result,
        }
        // No exclusive rename on some FAT volumes. Reserve the name first.
        let directory = fs::symlink_metadata(from)?.is_dir();
        if directory {
            fs::create_dir(to)?;
        } else {
            File::create_new(to)?;
        }
        let reservation = Identity::read(&fs::symlink_metadata(to)?)?;
        if !reservation.matches(to)? {
            return Err(unsafe_path());
        }
        if let Err(error) = fs::rename(from, to) {
            if reservation.matches(to)? {
                if directory {
                    fs::remove_dir(to)?;
                } else {
                    fs::remove_file(to)?;
                }
            }
            return Err(error);
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        if present(to)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if from.is_dir() {
            fs::rename(from, to)
        } else if move_without_copy(from, to)? {
            Ok(())
        } else {
            Err(unsafe_path())
        }
    }
}

fn parent_for(owner: &Owner, change: &Change) -> io::Result<PathBuf> {
    let mut parent = owner.root.clone();
    let mut parts = change.relative.components().peekable();
    while let Some(part) = parts.next() {
        let std::path::Component::Normal(name) = part else {
            return Err(unsafe_path());
        };
        if parts.peek().is_none() {
            return Ok(parent);
        }
        parent.push(name);
        if !fs::symlink_metadata(&parent)?.is_dir() {
            return Err(unsafe_path());
        }
    }
    Err(unsafe_path())
}

impl Owner {
    fn verify(&self) -> io::Result<()> {
        if !self.root.is_absolute()
            || self.root.canonicalize()? != self.root
            || self.work.parent() != Some(self.root.as_path())
            || !self
                .work
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(PREFIX))
            || !self.root_id.matches(&self.root)?
            || !self.work_id.matches(&self.work)?
        {
            return Err(unsafe_path());
        }
        Ok(())
    }
    fn slot(&self, n: usize) -> PathBuf {
        self.work.join(format!("item-{n}"))
    }
    fn backup(&self, n: usize) -> PathBuf {
        self.work.join(format!("old-{n}"))
    }
}

impl Transaction {
    pub(super) fn run<T>(
        root: &Path,
        prepare: impl FnOnce(&mut Self) -> Result<T, ArchiveError>,
    ) -> Result<T, ArchiveError> {
        let mut tx = Self::begin(root).map_err(destination_error)?;
        let result = prepare(&mut tx).and_then(|value| tx.publish().map(|()| value));
        let complete = tx.log.join(DONE);
        // Never undo a commit once the durable decision has been published.
        let committed = match present(&complete) {
            Ok(meta) => meta.is_some(),
            Err(e) => return Err(tx.pending(e)),
        };
        if committed && result.is_err() {
            // A failed directory sync after the commit rename is ambiguous.
            // Retain both versions and let recovery retry the durable decision.
            return Err(tx.pending(io::Error::other("Could not confirm the final sync.")));
        }
        if let Err(error) = tx.finish(committed) {
            return Err(tx.pending(error));
        }
        result
    }

    fn pending(&self, cause: io::Error) -> ArchiveError {
        ArchiveError::new("recovery_pending",format!(
            "Check {}. Reconnect the original disk if needed. Save any files you edited elsewhere before choosing Retry Recovery. Keep the recovery folder at {}. {cause}",
            self.owner.root.display(),self.owner.work.display()
        ))
    }

    fn begin(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let store = STORE.get().unwrap_or(&root);
        let log = tempfile::Builder::new()
            .prefix("job-")
            .rand_bytes(20)
            .tempdir_in(store)?;
        let lock = File::create_new(log.path().join("lock"))?;
        lock.lock()?;
        let work = tempfile::Builder::new()
            .prefix(PREFIX)
            .rand_bytes(20)
            .tempdir_in(&root)?;
        restrict_preview_directory(work.path()).map_err(|e| io::Error::other(e.message))?;
        let owner = Owner {
            root_id: Identity::read(&fs::symlink_metadata(&root)?)?,
            work_id: Identity::read(&fs::symlink_metadata(work.path())?)?,
            root: root.clone(),
            work: work.path().to_owned(),
        };
        save(&log.path().join("owner"), &owner)?;
        sync_parent(&owner.root)?;
        sync_parent(store)?;
        let _ = work.keep();
        Ok(Self {
            owner,
            log: log.keep(),
            _lock: lock,
            changes: vec![],
            directories: HashSet::new(),
        })
    }

    fn relative(&self, target: &Path) -> Result<PathBuf, ArchiveError> {
        let relative = target
            .strip_prefix(&self.owner.root)
            .map_err(|_| destination_error(unsafe_path()))?;
        if relative.as_os_str().is_empty()
            || target.starts_with(&self.owner.work)
            || STORE.get().is_some_and(|store| target.starts_with(store))
            || relative
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(destination_error(unsafe_path()));
        }
        Ok(relative.to_owned())
    }

    pub(super) fn directory(&mut self, target: &Path) -> Result<(), ArchiveError> {
        let relative = self.relative(target)?;
        let slot = self.owner.slot(self.changes.len());
        fs::create_dir(&slot).map_err(destination_error)?;
        let new = Identity::read(&fs::symlink_metadata(&slot).map_err(destination_error)?)
            .map_err(destination_error)?;
        self.changes.push(Change {
            relative,
            new: Some(new),
            digest: None,
            old: None,
            expected: None,
        });
        Ok(())
    }

    pub(super) fn file(
        &mut self,
        source: Option<&Path>,
        target: &Path,
        expected: Option<RewriteFingerprint>,
    ) -> Result<(), ArchiveError> {
        let relative = self.relative(target)?;
        let old = if let Some(version) = expected {
            validate_replacement(target, version)?;
            Some(
                Identity::read(&fs::symlink_metadata(target).map_err(destination_error)?)
                    .map_err(destination_error)?,
            )
        } else {
            None
        };
        let slot = self.owner.slot(self.changes.len());
        let (new, digest) = if let Some(source) = source {
            if !fs::symlink_metadata(source)
                .map_err(path_io_error)?
                .is_file()
            {
                return Err(destination_error(unsafe_path()));
            }
            if !move_without_copy(source, &slot).map_err(destination_error)? {
                let mut input = File::open(source).map_err(path_io_error)?;
                let meta = input.metadata().map_err(path_io_error)?;
                let mut out = File::create_new(&slot).map_err(destination_error)?;
                io::copy(&mut input, &mut out).map_err(destination_error)?;
                out.set_permissions(meta.permissions())
                    .map_err(destination_error)?;
                out.set_modified(meta.modified().map_err(path_io_error)?)
                    .map_err(destination_error)?;
                quarantine::copy(source, &slot).map_err(destination_error)?;
            }
            let file = File::open(&slot).map_err(destination_error)?;
            file.sync_all().map_err(destination_error)?;
            (
                Some(
                    Identity::read(&file.metadata().map_err(destination_error)?)
                        .map_err(destination_error)?,
                ),
                Some(digest(&slot).map_err(destination_error)?),
            )
        } else {
            (None, None)
        };
        self.changes.push(Change {
            relative,
            old,
            new,
            digest,
            expected,
        });
        Ok(())
    }

    fn publish(&mut self) -> Result<(), ArchiveError> {
        let owner = &self.owner;
        owner.verify().map_err(destination_error)?;
        sync_parent(&owner.work).map_err(destination_error)?;
        save(&self.log.join(PLAN), &self.changes).map_err(destination_error)?;
        // A missing or damaged plan must never be mistaken for disposable
        // pre-install staging. The seal survives all decision renames.
        let seal = digest(&self.log.join(PLAN)).map_err(destination_error)?;
        save(&self.log.join("seal"), &seal).map_err(destination_error)?;
        checkpoint("prepared", 0);
        for (n, entry) in self.changes.iter().enumerate() {
            let parent = parent_for(owner, entry).map_err(destination_error)?;
            self.directories.insert(parent.clone());
            let target = owner.root.join(&entry.relative);
            let slot = owner.slot(n);
            if let Some(new) = &entry.new {
                if !new.matches(&slot).map_err(destination_error)? {
                    return Err(destination_error(unsafe_path()));
                }
            }
            if let Some(expected) = entry.expected {
                validate_replacement(&target, expected)?;
                #[cfg(target_os = "macos")]
                if entry.new.is_some() {
                    match rename_with_flags(&slot, &target, libc::RENAME_SWAP) {
                        Ok(()) => {
                            if !entry
                                .old
                                .as_ref()
                                .unwrap()
                                .matches(&slot)
                                .map_err(destination_error)?
                            {
                                return Err(output_changed());
                            }
                            checkpoint("installed", n);
                            continue;
                        }
                        Err(e)
                            if lacks_exclusive_rename(&e)
                                || e.kind() == io::ErrorKind::InvalidInput => {}
                        Err(e) => return Err(destination_error(e)),
                    }
                }
                let backup = owner.backup(n);
                exclusive(&target, &backup).map_err(destination_error)?;
                sync_parent(&owner.work).map_err(destination_error)?;
                checkpoint("retired", n);
                if !entry
                    .old
                    .as_ref()
                    .unwrap()
                    .matches(&backup)
                    .map_err(destination_error)?
                {
                    return Err(output_changed());
                }
            }
            if entry.new.is_some() {
                exclusive(&slot, &target).map_err(destination_error)?;
            }
            checkpoint("installed", n);
        }
        for dir in &self.directories {
            sync_parent(dir).map_err(destination_error)?;
        }
        sync_parent(&owner.work).map_err(destination_error)?;
        checkpoint("synced", 0);
        fs::rename(self.log.join(PLAN), self.log.join(DONE)).map_err(destination_error)?;
        sync_parent(&self.log).map_err(destination_error)?;
        checkpoint("committed", 0);
        Ok(())
    }

    fn undo(&self, n: usize, change: &Change) -> io::Result<()> {
        let owner = &self.owner;
        let slot = owner.slot(n);
        let backup = owner.backup(n);
        let has_backup = present(&backup)?.is_some();
        if !has_backup {
            // The staged object is still in its private slot. Either we never
            // reached this change or a prior rollback already undid it.
            if let Some(next) = &change.new {
                if next.matches(&slot)? {
                    return Ok(());
                }
            } else {
                return Ok(());
            }
        }
        let parent = parent_for(owner, change)?;
        let target = owner.root.join(&change.relative);
        let previous = if has_backup { &backup } else { &slot };
        if let Some(old) = &change.old {
            if old.matches(&target)? && present(previous)?.is_none() {
                return Ok(());
            }
            if !old.matches(previous)? {
                return Err(unsafe_path());
            }
        }
        if let Some(meta) = present(&target)? {
            let next = change.new.as_ref().ok_or_else(unsafe_path)?;
            if Identity::read(&meta)? != *next {
                return Err(unsafe_path());
            }
            if let Some(hash) = change.digest {
                if digest(&target)? != hash {
                    return Err(unsafe_path());
                }
            } else if fs::read_dir(&target)?.next().is_some() {
                // Never remove a folder another process has populated.
                return Err(unsafe_path());
            }
            if change.old.is_some() && !has_backup {
                #[cfg(target_os = "macos")]
                {
                    rename_with_flags(&slot, &target, libc::RENAME_SWAP)?;
                    sync_parent(&parent)?;
                    return sync_parent(&owner.work);
                }
                #[cfg(not(target_os = "macos"))]
                return Err(unsafe_path());
            }
            exclusive(&target, &slot)?;
            sync_parent(&parent)?;
            sync_parent(&owner.work)?;
            checkpoint("undone", n);
        }
        if change.old.is_some() {
            exclusive(previous, &target)?;
            sync_parent(&parent)?;
            sync_parent(&owner.work)?;
        }
        Ok(())
    }

    fn finish(&self, committed: bool) -> io::Result<()> {
        let pending = self.log.join(PLAN);
        if present(&self.owner.work)?.is_none()
            && present(&pending)?.is_none()
            && self.owner.root_id.matches(&self.owner.root)?
        {
            return fs::remove_dir_all(&self.log);
        }
        self.owner.verify()?;
        if !committed && present(&pending)?.is_some() {
            let mut problem = None;
            for (n, entry) in self.changes.iter().enumerate().rev() {
                if let Err(e) = self.undo(n, entry) {
                    problem = Some(e);
                }
            }
            if let Some(error) = problem {
                return Err(error);
            }
            sync_parent(&self.owner.work)?;
            fs::rename(&pending, self.log.join("aborted"))?;
        }
        // Make the commit or rollback decision durable before dropping any copy.
        sync_parent(&self.log)?;
        checkpoint("cleanup", 0);
        for item in fs::read_dir(&self.owner.work)? {
            let item = item?;
            let name = item.file_name();
            let name = name.to_str().ok_or_else(unsafe_path)?;
            // macOS manages AppleDouble sidecars with their primary entry
            // on FAT volumes. Never unlink a companion by name. A foreign
            // leftover will make remove_dir fail and retain the record.
            if name.starts_with("._") {
                continue;
            }
            let n = name
                .strip_prefix("item-")
                .or_else(|| name.strip_prefix("old-"))
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(unsafe_path)?;
            let path = item.path();
            let metadata = fs::symlink_metadata(&path)?;
            if let Some(change) = self.changes.get(n) {
                let expected = if committed { &change.old } else { &change.new };
                if Some(&Identity::read(&metadata)?) != expected.as_ref() {
                    return Err(unsafe_path());
                }
            } else if committed || name.starts_with("old-") {
                return Err(unsafe_path());
            }
            if metadata.is_dir() {
                fs::remove_dir(&path)?;
            } else if metadata.is_file() {
                fs::remove_file(&path)?;
            } else {
                return Err(unsafe_path());
            }
        }
        fs::remove_dir(&self.owner.work)?;
        sync_parent(&self.owner.root)?;
        fs::remove_dir_all(&self.log)?;
        if let Some(parent) = self.log.parent() {
            sync_parent(parent)?;
        }
        Ok(())
    }
}

#[derive(Default, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    pub rolled_back: usize,
    pub cleaned: usize,
    pub pending: Vec<String>,
}

fn resume(path: &Path, report: &mut Report) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(unsafe_path());
    }
    let lock_path = path.join("lock");
    if !present(&lock_path)?.is_some_and(|meta| meta.is_file()) {
        return if present(&path.join("owner"))?.is_some() {
            Err(unsafe_path())
        } else {
            Ok(())
        };
    }
    let lock = File::open(lock_path)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(()),
        Err(std::fs::TryLockError::Error(error)) => return Err(error),
    }
    let owner: Owner = read(&path.join("owner"))?;
    let mut state = None;
    for name in [PLAN, DONE, "aborted"] {
        if present(&path.join(name))?.is_some() && state.replace(name).is_some() {
            return Err(unsafe_path());
        }
    }
    let seal = path.join("seal");
    if present(&seal)?.is_some() {
        let hash: [u8; 32] = read(&seal)?;
        let plan = path.join(state.ok_or_else(unsafe_path)?);
        if !fs::symlink_metadata(&plan)?.is_file() || digest(&plan)? != hash {
            return Err(unsafe_path());
        }
    }
    let pending = state == Some(PLAN);
    let committed = state == Some(DONE);
    let changes = state
        .map(|name| read(&path.join(name)))
        .transpose()?
        .unwrap_or_default();
    let tx = Transaction {
        owner,
        changes,
        log: path.to_owned(),
        _lock: lock,
        directories: HashSet::new(),
    };
    match tx.finish(committed) {
        Ok(()) if pending => report.rolled_back += 1,
        Ok(()) => report.cleaned += 1,
        Err(error) => report.pending.push(tx.pending(error).message),
    }
    Ok(())
}

pub(crate) fn recover() -> Report {
    STORE
        .get()
        .map_or_else(Report::default, |path| recover_in(path))
}
fn recover_in(root: &Path) -> Report {
    let mut report = Report::default();
    {
        let mut scan = || -> io::Result<()> {
            for item in fs::read_dir(root)? {
                let path = item?.path();
                if path
                    .file_name()
                    .is_some_and(|s| s.to_string_lossy().starts_with("job-"))
                {
                    if let Err(error) = resume(&path, &mut report) {
                        report.pending.push(format!(
                            "Keep the recovery record at {} for inspection. {error}",
                            path.display()
                        ));
                    }
                }
            }
            Ok(())
        };
        if let Err(e) = scan() {
            report
                .pending
                .push(format!("Could not read the recovery folder. {e}"));
        }
    }
    report
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod tests;

fn checkpoint(_phase: &str, _n: usize) {
    #[cfg(test)]
    tests::checkpoint(_phase, _n)
}
