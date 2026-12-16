use crate::archive::{ArchiveEntry, ArchiveError};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const MAX_PAGE_SIZE: usize = 500;

#[derive(Clone, Default)]
pub(crate) struct ArchiveStore(
    Arc<Mutex<BTreeMap<PathBuf, OpenArchive>>>,
    Arc<Mutex<Option<CachedView>>>,
);

#[derive(PartialEq, Eq)]
struct ViewKey {
    folder: String,
    query: String,
    filters: SearchFilters,
    file_type: String,
    sort: SortKey,
    descending: bool,
    show_hidden: bool,
}
struct CachedView {
    source: std::sync::Weak<[ArchiveEntry]>,
    key: ViewKey,
    visible: Vec<ArchiveEntry>,
    file_types: Vec<String>,
}

struct OpenArchive {
    nested: bool,
    path: PathBuf,
    entries: Arc<[ArchiveEntry]>,
    fingerprint: Fingerprint,
}

use crate::safe_paths::{self, RewriteFingerprint};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Fingerprint {
    pub(crate) strict: RewriteFingerprint,
    #[cfg(target_os = "macos")]
    generation: Option<u32>,
}

impl Fingerprint {
    pub(crate) fn matches(self, other: Self) -> bool {
        // Finder can update last-used metadata shortly after launch. This
        // changes ctime, but does not advance the file's write generation.
        #[cfg(target_os = "macos")]
        if let (Some(a), Some(b)) = (self.generation, other.generation) {
            return a == b && self.strict.same_file_and_mtime(other.strict);
        }
        self.strict == other.strict
    }
}

#[cfg(target_os = "macos")]
fn write_generation(path: &Path) -> Option<u32> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS | libc::ATTR_CMN_GEN_COUNT,
        reserved: 0,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    // getattrlist returns the length, the five returned attribute masks,
    // then the requested UInt32 generation. Unsupported volumes may omit it.
    let mut result = [0_u32; 7];
    let len = std::mem::size_of_val(&result);
    // SAFETY: the path is NUL-terminated and both buffers remain live for
    // this synchronous call. The supplied byte count matches the output.
    let status = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            std::ptr::addr_of_mut!(request).cast(),
            result.as_mut_ptr().cast(),
            len,
            libc::FSOPT_ATTR_CMN_EXTENDED,
        )
    };
    (status == 0
        && result[0] as usize == len
        && result[1] & libc::ATTR_CMN_GEN_COUNT != 0
        && result[6] != 0)
        .then_some(result[6])
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveDocument {
    pub path: String,
    pub name: String,
    pub engine_version: String,
    pub entry_count: usize,
    pub folder_count: usize,
    pub total_bytes: u64,
    pub archive_bytes: Option<u64>,
    pub encrypted: bool,
    pub skipped_links: usize,
    pub comment: Option<String>,
    pub nested: bool,
    pub can_modify: bool,
    pub volume_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SortKey {
    Name,
    Type,
    Size,
    PackedSize,
    Ratio,
    Modified,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EntryPage {
    pub folder: String,
    pub entries: Vec<ArchiveEntry>,
    pub file_types: Vec<String>,
    pub page: usize,
    pub page_size: usize,
    pub total: usize,
    pub total_pages: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveFolder {
    pub path: String,
    pub name: String,
    pub has_children: bool,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct SearchFilters {
    current_folder: bool,
    extension: String,
    min_bytes: Option<u64>,
    max_bytes: Option<u64>,
    from: Option<String>,
    through: Option<String>,
}

impl ArchiveStore {
    pub(crate) fn release(&self, path: &str) -> Result<(), ArchiveError> {
        self.0.lock().map_err(lock_error)?.remove(Path::new(path));
        self.1.lock().map_err(lock_error)?.take();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn install(
        &self,
        path: String,
        engine_version: String,
        entries: Vec<ArchiveEntry>,
    ) -> Result<ArchiveDocument, ArchiveError> {
        let version = fingerprint(Path::new(&path))?;
        self.install_version(path, engine_version, entries, version)
    }

    pub(crate) fn mark_nested(&self, path: &Path) -> Result<(), ArchiveError> {
        let mut archives = self.0.lock().map_err(lock_error)?;
        let entry = archives
            .get_mut(path)
            .ok_or_else(safe_paths::archive_changed)?;
        entry.nested = true;
        Ok(())
    }

    pub(crate) fn rewrite(&self, path: &Path) -> Result<safe_paths::ArchiveRewrite, ArchiveError> {
        let version = {
            let guard = self.0.lock().map_err(lock_error)?;
            let entry = current(&guard, &path.to_string_lossy())?;
            if entry.nested {
                return Err(ArchiveError::new(
                    "archive_not_writable",
                    "Extract this nested archive before editing it.",
                ));
            }
            entry.fingerprint
        };
        // Start the rewrite with fresh strict metadata only after validating
        // against the open document. Keep strict checks throughout the write.
        let now = fingerprint(path)?;
        if !version.matches(now) {
            return Err(safe_paths::archive_changed());
        }
        safe_paths::ArchiveRewrite::from_version(path, now.strict)
    }

    pub(crate) fn install_version(
        &self,
        path: String,
        engine_version: String,
        entries: Vec<ArchiveEntry>,
        expected: Fingerprint,
    ) -> Result<ArchiveDocument, ArchiveError> {
        reject_duplicate_paths(&entries)?;
        let path_buf = PathBuf::from(&path);
        let fingerprint = fingerprint(&path_buf)?;
        if !fingerprint.matches(expected) {
            return Err(safe_paths::archive_changed());
        }
        let name = path_buf
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        let document = summary(&path, &name, &engine_version, &entries);
        self.0.lock().map_err(lock_error)?.insert(
            path_buf.clone(),
            OpenArchive {
                nested: false,
                path: path_buf,
                entries: entries.into(),
                fingerprint,
            },
        );
        Ok(document)
    }

    /// Summarises an archive without making it the one being browsed.
    pub(crate) fn describe(
        path: &str,
        engine_version: &str,
        entries: &[ArchiveEntry],
    ) -> ArchiveDocument {
        let name = Path::new(path)
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        summary(path, &name, engine_version, entries)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn page(
        &self,
        path: &str,
        folder: &str,
        query: &str,
        filters: &SearchFilters,
        file_type: &str,
        sort: SortKey,
        descending: bool,
        page: usize,
        page_size: usize,
        show_hidden: bool,
    ) -> Result<EntryPage, ArchiveError> {
        validate_folder(folder)?;
        let entries = {
            let guard = self.0.lock().map_err(lock_error)?;
            Arc::clone(&current(&guard, path)?.entries)
        };
        let key = ViewKey {
            folder: folder.into(),
            query: query.into(),
            filters: filters.clone(),
            file_type: file_type.into(),
            sort,
            descending,
            show_hidden,
        };
        let source = Arc::downgrade(&entries);
        if let Some(view) = self
            .1
            .lock()
            .map_err(lock_error)?
            .as_ref()
            .filter(|v| v.source.ptr_eq(&source) && v.key == key)
        {
            return Ok(slice_page(
                folder,
                &view.visible,
                &view.file_types,
                page,
                page_size,
            ));
        }
        let (visible, file_types) = sorted_view(
            &entries,
            folder,
            query,
            filters,
            file_type,
            sort,
            descending,
            show_hidden,
        );
        let result = slice_page(folder, &visible, &file_types, page, page_size);
        // Bound retained copies to one multi-page view. A new listing changes Arc identity.
        *self.1.lock().map_err(lock_error)? =
            (visible.len() > page_size && visible.len() <= 100_000).then_some(CachedView {
                source,
                key,
                visible,
                file_types,
            });
        Ok(result)
    }

    /// Every entry path in a view, across all of its pages.
    pub(crate) fn paths(
        &self,
        path: &str,
        folder: &str,
        query: &str,
        filters: &SearchFilters,
        file_type: &str,
        show_hidden: bool,
    ) -> Result<Vec<String>, ArchiveError> {
        validate_folder(folder)?;
        let entries = {
            let guard = self.0.lock().map_err(lock_error)?;
            Arc::clone(&current(&guard, path)?.entries)
        };
        Ok(view_paths(
            &entries,
            folder,
            query,
            filters,
            file_type,
            show_hidden,
        ))
    }

    pub(crate) fn folders(
        &self,
        path: &str,
        folder: &str,
        show_hidden: bool,
    ) -> Result<Vec<ArchiveFolder>, ArchiveError> {
        validate_folder(folder)?;
        let entries = {
            let guard = self.0.lock().map_err(lock_error)?;
            Arc::clone(&current(&guard, path)?.entries)
        };
        Ok(child_folders(&entries, folder, show_hidden))
    }

    // Finder can extract an unopened archive. A selection from an existing
    // tab, however, must still describe the same archive we listed.
    pub(crate) fn extraction_version(&self, path: &Path) -> Result<Fingerprint, ArchiveError> {
        let version = fingerprint(path)?;
        if self
            .0
            .lock()
            .map_err(lock_error)?
            .get(path)
            .is_some_and(|open| !open.fingerprint.matches(version))
        {
            return Err(safe_paths::archive_changed());
        }
        Ok(version)
    }

    pub(crate) fn changed(&self, path: &str) -> Result<bool, ArchiveError> {
        // A cloud volume may stall during stat. Do not block the other tabs.
        let (path, expected) = {
            let guard = self.0.lock().map_err(lock_error)?;
            let archive = current(&guard, path)?;
            (archive.path.clone(), archive.fingerprint)
        };
        Ok(!fingerprint(&path)?.matches(expected))
    }

    #[cfg(test)]
    fn install_for_test(&self, path: PathBuf, entries: Vec<ArchiveEntry>) {
        self.0.lock().unwrap().insert(
            path.clone(),
            OpenArchive {
                nested: false,
                fingerprint: fingerprint(&path).unwrap(),
                path,
                entries: entries.into(),
            },
        );
    }
}

fn reject_duplicate_paths(entries: &[ArchiveEntry]) -> Result<(), ArchiveError> {
    let mut seen = HashSet::with_capacity(entries.len());
    for entry in entries {
        if !seen.insert(entry.path.as_str()) {
            return Err(ArchiveError::new(
                "duplicate_entry",
                format!(
                    "This archive contains a duplicate entry path that cannot be selected safely: {}",
                    entry.path
                ),
            ));
        }
    }
    Ok(())
}

fn current<'a>(
    archives: &'a BTreeMap<PathBuf, OpenArchive>,
    path: &str,
) -> Result<&'a OpenArchive, ArchiveError> {
    archives.get(Path::new(path)).ok_or_else(|| {
        ArchiveError::new(
            "archive_not_open",
            "Open the archive before browsing its entries",
        )
    })
}

fn summary(
    path: &str,
    name: &str,
    engine_version: &str,
    entries: &[ArchiveEntry],
) -> ArchiveDocument {
    ArchiveDocument {
        path: path.to_string(),
        name: name.to_string(),
        engine_version: engine_version.to_string(),
        entry_count: entries.len(),
        folder_count: entries.iter().filter(|e| e.is_directory).count(),
        total_bytes: entries
            .iter()
            .filter_map(|entry| entry.size)
            .fold(0, u64::saturating_add),
        archive_bytes: if path.ends_with(".001") {
            None
        } else {
            fs::metadata(path).ok().map(|m| m.len())
        },
        encrypted: entries.iter().any(|entry| entry.encrypted),
        skipped_links: 0,
        comment: None,
        nested: false,
        can_modify: crate::archive::writable_format(Path::new(path)).is_some(),
        volume_count: volume_count(Path::new(path)),
    }
}

fn volume_count(path: &Path) -> usize {
    let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
        return 1;
    };
    let Some(prefix) = name.strip_suffix("001") else {
        return 1;
    };
    let Some(parent) = path.parent() else {
        return 1;
    };
    (2..=999)
        .take_while(|number| parent.join(format!("{prefix}{number:03}")).is_file())
        .count()
        + 1
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn build_page(
    entries: &[ArchiveEntry],
    folder: &str,
    query: &str,
    filters: &SearchFilters,
    file_type: &str,
    sort: SortKey,
    descending: bool,
    requested_page: usize,
    requested_page_size: usize,
    show_hidden: bool,
) -> EntryPage {
    let (visible, types) = sorted_view(
        entries,
        folder,
        query,
        filters,
        file_type,
        sort,
        descending,
        show_hidden,
    );
    slice_page(
        folder,
        &visible,
        &types,
        requested_page,
        requested_page_size,
    )
}

#[allow(clippy::too_many_arguments)]
fn sorted_view(
    entries: &[ArchiveEntry],
    folder: &str,
    query: &str,
    filters: &SearchFilters,
    file_type: &str,
    sort: SortKey,
    descending: bool,
    show_hidden: bool,
) -> (Vec<ArchiveEntry>, Vec<String>) {
    let mut visible = view_entries(entries, folder, query, filters, show_hidden);
    let file_types = visible
        .iter()
        .map(file_type_key)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let file_type = file_type.trim().to_lowercase();
    if !file_type.is_empty() {
        visible.retain(|entry| file_type_key(entry) == file_type);
    }
    visible.sort_by(|left, right| compare_entries(left, right, sort, descending));

    (visible, file_types)
}
fn slice_page(
    folder: &str,
    visible: &[ArchiveEntry],
    file_types: &[String],
    requested_page: usize,
    requested_page_size: usize,
) -> EntryPage {
    let page_size = requested_page_size.clamp(25, MAX_PAGE_SIZE);
    let total = visible.len();
    let total_pages = total.div_ceil(page_size).max(1);
    let page = requested_page.clamp(1, total_pages);
    let start = (page - 1) * page_size;
    let entries = visible[start..total.min(start + page_size)].to_vec();
    EntryPage {
        folder: folder.to_string(),
        entries,
        file_types: file_types.to_vec(),
        page,
        page_size,
        total,
        total_pages,
    }
}

fn view_entries(
    entries: &[ArchiveEntry],
    folder: &str,
    query: &str,
    filters: &SearchFilters,
    show_hidden: bool,
) -> Vec<ArchiveEntry> {
    let query = query.trim().to_lowercase();
    let ext = filters
        .extension
        .trim()
        .trim_start_matches('.')
        .to_lowercase();
    let constrained = !ext.is_empty()
        || filters.min_bytes.is_some()
        || filters.max_bytes.is_some()
        || filters.from.is_some()
        || filters.through.is_some();
    let suffix = format!(".{ext}");
    let matches = |entry: &ArchiveEntry| {
        let date = entry.modified.as_deref().and_then(|s| s.get(..10));
        (!constrained || !entry.is_directory)
            && (query.is_empty() || leaf_name(&entry.path).to_lowercase().contains(&query))
            && (ext.is_empty() || leaf_name(&entry.path).to_lowercase().ends_with(&suffix))
            && filters
                .min_bytes
                .is_none_or(|n| entry.size.is_some_and(|size| size >= n))
            && filters
                .max_bytes
                .is_none_or(|n| entry.size.is_some_and(|size| size <= n))
            && filters
                .from
                .as_deref()
                .is_none_or(|d| date.is_some_and(|v| v >= d))
            && filters
                .through
                .as_deref()
                .is_none_or(|d| date.is_some_and(|v| v <= d))
    };
    if filters.current_folder || (query.is_empty() && !constrained) {
        folder_entries(entries, folder, show_hidden)
            .into_iter()
            .filter(matches)
            .collect()
    } else {
        entries
            .iter()
            .filter(|e| (show_hidden || !is_hidden(&e.path)) && matches(e))
            .cloned()
            .collect()
    }
}

fn view_paths(
    entries: &[ArchiveEntry],
    folder: &str,
    query: &str,
    filters: &SearchFilters,
    file_type: &str,
    show_hidden: bool,
) -> Vec<String> {
    let file_type = file_type.trim().to_lowercase();
    view_entries(entries, folder, query, filters, show_hidden)
        .into_iter()
        .filter(|entry| file_type.is_empty() || file_type_key(entry) == file_type)
        .map(|entry| entry.path)
        .collect()
}

fn folder_entries(entries: &[ArchiveEntry], folder: &str, show_hidden: bool) -> Vec<ArchiveEntry> {
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut children = BTreeMap::<String, ArchiveEntry>::new();
    for entry in entries {
        if !show_hidden && is_hidden(&entry.path) {
            continue;
        }
        let Some(rest) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        if let Some((name, _)) = rest.split_once('/') {
            let path = format!("{prefix}{name}");
            let child = children
                .entry(path.clone())
                .or_insert_with(|| ArchiveEntry {
                    path,
                    is_directory: true,
                    size: Some(0),
                    packed_size: Some(0),
                    modified: None,
                    encrypted: false,
                    method: None,
                    crc: None,
                    is_link: false,
                    link_target: None,
                    hard_link: false,
                });
            child.size = add_optional(child.size, entry.size);
            child.packed_size = add_optional(child.packed_size, entry.packed_size);
            child.encrypted |= entry.encrypted;
        } else if entry.is_directory && children.contains_key(&entry.path) {
            let child = children.get_mut(&entry.path).expect("checked above");
            child.modified.clone_from(&entry.modified);
            child.method.clone_from(&entry.method);
            child.is_link = entry.is_link;
            child.link_target.clone_from(&entry.link_target);
        } else {
            children.insert(entry.path.clone(), entry.clone());
        }
    }
    children.into_values().collect()
}

fn child_folders(entries: &[ArchiveEntry], folder: &str, show_hidden: bool) -> Vec<ArchiveFolder> {
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let mut children = BTreeMap::<&str, bool>::new();
    for entry in entries {
        if !show_hidden && is_hidden(&entry.path) {
            continue;
        }
        let Some(rest) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        let (name, has_children) = match rest.split_once('/') {
            Some((name, remainder)) if !name.is_empty() => (name, !remainder.is_empty()),
            None if entry.is_directory && !rest.is_empty() => (rest, false),
            _ => continue,
        };
        children
            .entry(name)
            .and_modify(|current| *current |= has_children)
            .or_insert(has_children);
    }
    children
        .into_iter()
        .map(|(name, has_children)| ArchiveFolder {
            path: if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix}{name}")
            },
            name: name.to_string(),
            has_children,
        })
        .collect()
}

fn compare_entries(
    left: &ArchiveEntry,
    right: &ArchiveEntry,
    sort: SortKey,
    descending: bool,
) -> Ordering {
    let folders = right.is_directory.cmp(&left.is_directory);
    if folders != Ordering::Equal {
        return folders;
    }
    let order = match sort {
        SortKey::Name => leaf_name(&left.path)
            .to_lowercase()
            .cmp(&leaf_name(&right.path).to_lowercase()),
        SortKey::Type => file_type_key(left).cmp(&file_type_key(right)),
        SortKey::Size => left.size.cmp(&right.size),
        SortKey::PackedSize => left.packed_size.cmp(&right.packed_size),
        SortKey::Ratio => ratio(left).total_cmp(&ratio(right)),
        SortKey::Modified => left.modified.cmp(&right.modified),
    };
    let order = if descending { order.reverse() } else { order };
    order.then_with(|| left.path.cmp(&right.path))
}

fn file_type_key(entry: &ArchiveEntry) -> String {
    if entry.is_link && !entry.hard_link {
        return "__link__".to_string();
    }
    if entry.is_directory {
        return "__folder__".to_string();
    }
    let name = leaf_name(&entry.path);
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
            extension.to_lowercase()
        }
        _ => "__file__".to_string(),
    }
}

fn ratio(entry: &ArchiveEntry) -> f64 {
    match (entry.size, entry.packed_size) {
        (Some(size), Some(packed)) if size > 0 => packed as f64 / size as f64,
        _ => 0.0,
    }
}

fn add_optional(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.saturating_add(right)),
        _ => None,
    }
}

fn is_hidden(path: &str) -> bool {
    path.split('/')
        .any(|part| part.starts_with('.') && part != ".")
}

fn leaf_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn validate_folder(folder: &str) -> Result<(), ArchiveError> {
    if folder.starts_with('/')
        || folder.starts_with('\\')
        || folder.contains('\0')
        || folder.split('/').any(|part| part == "..")
    {
        Err(ArchiveError::new(
            "invalid_folder",
            "The archive folder path is invalid",
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn fingerprint(path: &Path) -> Result<Fingerprint, ArchiveError> {
    let metadata = fs::metadata(path).map_err(|error| {
        ArchiveError::new(
            "archive_not_found",
            format!("Could not inspect the open archive: {error}"),
        )
    })?;
    Ok(Fingerprint {
        strict: safe_paths::rewrite_fingerprint(&metadata),
        #[cfg(target_os = "macos")]
        generation: write_generation(path),
    })
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> ArchiveError {
    ArchiveError::new("internal_error", "Archive browser state is unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        mem,
        time::{Duration, Instant},
    };

    fn entry(path: String, directory: bool, size: u64) -> ArchiveEntry {
        ArchiveEntry {
            path,
            is_directory: directory,
            size: Some(size),
            packed_size: Some(size / 2),
            modified: None,
            encrypted: false,
            method: None,
            crc: None,
            is_link: false,
            link_target: None,
            hard_link: false,
        }
    }

    #[test]
    fn frontend_archive_contract_uses_camel_case_fields() {
        let item = entry("file.txt".to_string(), false, 2);
        let document = ArchiveDocument {
            nested: false,
            path: "/tmp/test.zip".to_string(),
            name: "test.zip".to_string(),
            engine_version: "7-Zip test".to_string(),
            entry_count: 1,
            folder_count: 0,
            total_bytes: 2,
            archive_bytes: Some(123),
            encrypted: false,
            skipped_links: 0,
            comment: None,
            can_modify: true,
            volume_count: 1,
        };
        let page = EntryPage {
            folder: String::new(),
            entries: vec![item],
            file_types: vec!["txt".to_string()],
            page: 1,
            page_size: 200,
            total: 1,
            total_pages: 1,
        };
        let folder = ArchiveFolder {
            path: "folder".to_string(),
            name: "folder".to_string(),
            has_children: true,
        };

        assert_eq!(
            serde_json::to_value(document).unwrap(),
            serde_json::json!({
                "path": "/tmp/test.zip",
                "name": "test.zip",
                "engineVersion": "7-Zip test",
                "entryCount": 1, "folderCount": 0,
                "totalBytes": 2,
                "archiveBytes": 123,
                "encrypted": false,
                "skippedLinks": 0,
                "comment": null,
                "canModify": true, "nested":false,
                "volumeCount": 1
            })
        );
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::json!({
                "folder": "",
                "entries": [{
                    "path": "file.txt",
                    "isDirectory": false,
                    "size": 2,
                    "packedSize": 1,
                    "modified": null,
                    "encrypted": false,
                    "method": null, "crc": null,
                    "isLink": false,
                    "linkTarget": null,
                    "hardLink": false
                }],
                "fileTypes": ["txt"],
                "page": 1,
                "pageSize": 200,
                "total": 1,
                "totalPages": 1
            })
        );
        assert_eq!(
            serde_json::to_value(folder).unwrap(),
            serde_json::json!({
                "path": "folder",
                "name": "folder",
                "hasChildren": true
            })
        );
    }

    #[test]
    fn lists_only_immediate_visible_folder_children() {
        let entries = vec![
            entry("docs/readme.txt".to_string(), false, 1),
            entry("docs/guides/start.txt".to_string(), false, 1),
            entry("docs/empty".to_string(), true, 0),
            entry(".private/secret.txt".to_string(), false, 1),
            entry("docs/.drafts/note.txt".to_string(), false, 1),
        ];

        assert_eq!(
            child_folders(&entries, "", false),
            vec![ArchiveFolder {
                path: "docs".to_string(),
                name: "docs".to_string(),
                has_children: true,
            }]
        );
        assert_eq!(
            child_folders(&entries, "docs", false),
            vec![
                ArchiveFolder {
                    path: "docs/empty".to_string(),
                    name: "empty".to_string(),
                    has_children: false,
                },
                ArchiveFolder {
                    path: "docs/guides".to_string(),
                    name: "guides".to_string(),
                    has_children: true,
                },
            ]
        );
        assert_eq!(child_folders(&entries, "", true).len(), 2);
        assert_eq!(child_folders(&entries, "docs", true).len(), 3);
    }

    #[test]
    fn counts_only_contiguous_archive_volumes() {
        let root = tempfile::tempdir().unwrap();
        for suffix in ["001", "002", "004"] {
            fs::write(root.path().join(format!("split.7z.{suffix}")), suffix).unwrap();
        }
        assert_eq!(volume_count(&root.path().join("split.7z.001")), 2);
        assert_eq!(volume_count(&root.path().join("single.7z")), 1);
    }

    #[test]
    fn pages_virtual_folders_search_and_large_listings() {
        let started = Instant::now();
        let mut entries = vec![
            entry("folder/first.txt".to_string(), false, 10),
            entry("folder/nested/second.txt".to_string(), false, 20),
            entry(".hidden".to_string(), false, 1),
        ];
        entries.extend(
            (0..100_000).map(|index| entry(format!("bulk/file-{index:06}.txt"), false, index)),
        );
        assert_eq!(
            view_paths(&entries, "bulk", "", &SearchFilters::default(), "", false).len(),
            100_000
        );
        assert_eq!(
            view_paths(
                &entries,
                "",
                "second",
                &SearchFilters::default(),
                "txt",
                false
            ),
            ["folder/nested/second.txt"]
        );
        assert_eq!(
            view_paths(&entries, "", "", &SearchFilters::default(), "", false),
            ["bulk", "folder"]
        );
        let root = build_page(
            &entries,
            "",
            "",
            &SearchFilters::default(),
            "",
            SortKey::Name,
            false,
            1,
            200,
            false,
        );
        assert_eq!(
            root.entries
                .iter()
                .map(|value| value.path.as_str())
                .collect::<Vec<_>>(),
            ["bulk", "folder"]
        );
        let bulk = build_page(
            &entries,
            "bulk",
            "",
            &SearchFilters::default(),
            "",
            SortKey::Name,
            false,
            500,
            200,
            false,
        );
        assert_eq!(bulk.total, 100_000);
        assert_eq!(bulk.entries.len(), 200);
        let search = build_page(
            &entries,
            "",
            "second",
            &SearchFilters::default(),
            "",
            SortKey::Name,
            false,
            1,
            200,
            false,
        );
        assert_eq!(search.entries[0].path, "folder/nested/second.txt");
        let root_folders = child_folders(&entries, "", false);
        assert_eq!(root_folders.len(), 2);
        assert_eq!(child_folders(&entries, "bulk", false), []);
        let estimated_bytes = entries.len() * mem::size_of::<ArchiveEntry>()
            + entries
                .iter()
                .map(|entry| entry.path.capacity())
                .sum::<usize>();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(estimated_bytes < 300 * 1024 * 1024);
        eprintln!(
            "100k browse: {:?}, estimated Rust archive memory: {} MiB",
            started.elapsed(),
            estimated_bytes / 1024 / 1024
        );
    }

    #[test]
    fn filters_and_sorts_by_file_type() {
        let entries = vec![
            entry("photo.PNG".to_string(), false, 3),
            entry("notes.txt".to_string(), false, 2),
            entry("README".to_string(), false, 1),
            entry("folder".to_string(), true, 0),
        ];
        let filtered = build_page(
            &entries,
            "",
            "",
            &SearchFilters::default(),
            "png",
            SortKey::Type,
            false,
            1,
            200,
            false,
        );
        assert_eq!(filtered.entries[0].path, "photo.PNG");
        assert_eq!(
            filtered.file_types,
            ["__file__", "__folder__", "png", "txt"]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finder_metadata_does_not_invalidate_an_open_zip() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sample.zip");
        fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../tests/fixtures/archives/sample.zip"
            ),
            &path,
        )
        .unwrap();
        let name = path.to_str().unwrap();
        let store = ArchiveStore::default();
        let engine = crate::archive::bundled_engine().unwrap();
        let listing = crate::archive::inspect_archive(&engine, &path, None).unwrap();
        store
            .install(name.into(), "test".into(), listing.entries)
            .unwrap();
        let before = fingerprint(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        let status = std::process::Command::new("/usr/bin/xattr")
            .args([
                "-wx",
                "com.apple.lastuseddate#PS",
                "01000000000000000000000000000000",
            ])
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        assert!(!store.changed(name).unwrap());
        let manager = crate::jobs::JobManager::default();
        let job = manager.start("extract", 0).unwrap();
        let plan =
            crate::archive::prepare_extraction(&["hello.txt".into()], listing.layout).unwrap();
        let stage = safe_paths::StagingDirectory::create().unwrap();
        crate::jobs::run_extract(&job, &engine, &path, stage.path(), &plan, None, Some(1024))
            .unwrap();
        let after = fingerprint(&path).unwrap();
        assert!(before.matches(after));
        assert!(store.extraction_version(&path).is_ok());
        assert!(!Fingerprint {
            generation: None,
            ..before
        }
        .matches(after));
        assert_eq!(
            fs::read(stage.path().join("hello.txt")).unwrap(),
            b"Hello from Archive App.\n"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        let mut edited = original;
        edited[0] ^= 1;
        fs::write(&path, edited).unwrap();
        fs::File::open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(store.changed(name).unwrap());
        assert_eq!(
            store.extraction_version(&path).unwrap_err().code,
            "archive_changed"
        );
        assert_eq!(store.rewrite(&path).err().unwrap().code, "archive_changed");
        store.release(name).unwrap();
        assert!(store.extraction_version(&path).is_ok());
    }

    #[test]
    fn rejects_replacement_even_with_same_size_and_modification_time() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sample.zip");
        fs::write(&path, "one").unwrap();
        let version = fingerprint(&path).unwrap();
        let store = ArchiveStore::default();
        store.install_for_test(path.clone(), vec![]);
        let replacement = root.path().join("replacement.zip");
        fs::write(&replacement, "two").unwrap();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        fs::File::open(&replacement)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        fs::rename(replacement, &path).unwrap();
        assert_eq!(store.rewrite(&path).err().unwrap().code, "archive_changed");
        assert_eq!(
            store
                .install_version(
                    path.to_string_lossy().into_owned(),
                    "test".into(),
                    vec![],
                    version
                )
                .unwrap_err()
                .code,
            "archive_changed"
        );
        assert_eq!(fs::read(&path).unwrap(), b"two");
    }

    #[test]
    fn cache_tracks_listing_identity_and_nested_tabs_are_read_only() {
        let store = ArchiveStore::default();
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_string_lossy();
        let load = |name: &str| {
            store.install_for_test(
                file.path().into(),
                (0..350)
                    .map(|n| entry(format!("{name}{n:03}.txt"), false, 5))
                    .collect(),
            )
        };
        let page = |n| {
            store
                .page(
                    &path,
                    "",
                    "",
                    &SearchFilters::default(),
                    "",
                    SortKey::Name,
                    false,
                    n,
                    100,
                    true,
                )
                .unwrap()
        };
        load("a");
        assert_eq!(page(1).entries[0].path, "a000.txt");
        assert_eq!(page(3).entries[0].path, "a200.txt");
        load("b");
        assert_eq!(page(3).entries[0].path, "b200.txt");
        store.mark_nested(file.path()).unwrap();
        assert!(store.rewrite(file.path()).is_err());
        store.release(&path).unwrap();
        assert!(store.1.lock().unwrap().is_none());
    }

    #[test]
    fn tab_indexes_release_independently() {
        let a = tempfile::NamedTempFile::new().unwrap();
        let b = tempfile::NamedTempFile::new().unwrap();
        let store = ArchiveStore::default();
        for file in [&a, &b] {
            store.install_for_test(file.path().into(), vec![entry("a.txt".into(), false, 5)]);
        }
        let path = a.path().to_str().unwrap();
        assert!(!store.changed(path).unwrap());
        store.release(path).unwrap();
        assert_eq!(store.changed(path).unwrap_err().code, "archive_not_open");
        assert!(!store.changed(b.path().to_str().unwrap()).unwrap());
    }

    #[test]
    fn filtered_pages_and_select_all_agree() {
        let mut entries: Vec<_> = [
            "a/p.PDF",
            "b/p.pdf",
            "b/test.pdf",
            "a/p.doc",
            ".hidden/p.pdf",
            "a/small.pdf",
            "a/old.pdf",
            "a/unknown.pdf",
        ]
        .iter()
        .map(|s| entry(s.to_string(), false, 50))
        .collect();
        for item in &mut entries {
            item.modified = Some("2026-10-01 09:30:00".into());
        }
        entries[5].size = Some(49);
        entries[6].modified = Some("2026-09-30".into());
        entries[7].modified = None;
        let mut filters = SearchFilters {
            extension: ".PDF".into(),
            min_bytes: Some(50),
            max_bytes: Some(50),
            from: Some("2026-10-01".into()),
            through: Some("2026-10-01".into()),
            current_folder: false,
        };
        assert_eq!(
            view_paths(&entries, "a", "", &filters, "", false),
            ["a/p.PDF", "b/p.pdf", "b/test.pdf"]
        );
        filters.current_folder = true;
        assert_eq!(
            view_paths(&entries, "a", "p", &filters, "pdf", false),
            ["a/p.PDF"]
        );
        let page = build_page(
            &entries,
            "a",
            "p",
            &filters,
            "pdf",
            SortKey::Name,
            false,
            1,
            25,
            false,
        );
        assert_eq!(page.total, 1);
        assert_eq!(page.entries[0].path, "a/p.PDF");
    }

    #[test]
    fn detects_external_archive_changes() {
        let mut archive = tempfile::NamedTempFile::new().unwrap();
        archive.write_all(b"one").unwrap();
        let store = ArchiveStore::default();
        store.install_for_test(archive.path().to_path_buf(), vec![]);
        assert!(!store.changed(archive.path().to_str().unwrap()).unwrap());
        archive.write_all(b"two").unwrap();
        archive.flush().unwrap();
        assert!(store.changed(archive.path().to_str().unwrap()).unwrap());
    }

    #[test]
    fn rejects_duplicate_paths_before_they_reach_the_table() {
        let archive = tempfile::NamedTempFile::new().unwrap();
        let store = ArchiveStore::default();
        let error = store
            .install(
                archive.path().to_string_lossy().into_owned(),
                "test engine".to_string(),
                vec![
                    entry("duplicate.txt".to_string(), false, 1),
                    entry("duplicate.txt".to_string(), false, 2),
                ],
            )
            .unwrap_err();
        assert_eq!(error.code, "duplicate_entry");
    }
}
