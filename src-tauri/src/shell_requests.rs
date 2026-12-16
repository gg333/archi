use crate::archive::ArchiveError;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const REQUEST_VERSION: u8 = 1;
// Room for the largest allowed selection of long paths.
const MAX_REQUEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_REQUEST_AGE_SECONDS: u64 = 60;
const MAX_PATHS: usize = 1_000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ShellAction {
    Open,
    ExtractHere,
    ExtractToFolder,
    TestArchive,
    CompressZip,
    CompressOptions,
}

impl ShellAction {
    fn parse(value: &str) -> Result<Self, ArchiveError> {
        serde_json::from_value(serde_json::Value::String(value.to_string())).map_err(|_| {
            ArchiveError::new(
                "invalid_shell_request",
                format!("Unknown shell action: {value}"),
            )
        })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShellRequest {
    version: u8,
    pub(crate) action: ShellAction,
    pub(crate) paths: Vec<String>,
    created_at: u64,
    nonce: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShellIntegrationStatus {
    available: bool,
    provider_registered: bool,
    document_extensions: usize,
    service_actions: usize,
    default_extensions: Vec<String>,
    handlers: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Clone)]
pub(crate) struct ShellRequestStore(Arc<ShellRequestStoreInner>);

struct ShellRequestStoreInner {
    directory: PathBuf,
    queue: Mutex<VecDeque<ShellRequest>>,
    // Requests Archi refused, waiting to be shown to the user.
    rejections: Mutex<Vec<String>>,
    io_lock: Mutex<()>,
    provider_registered: AtomicBool,
}

impl ShellRequestStore {
    pub(crate) fn initialize(app: &AppHandle) -> Result<Self, ArchiveError> {
        let directory = app
            .path()
            .app_config_dir()
            .map_err(shell_error)?
            .join("shell-requests");
        Self::in_directory(directory)
    }

    fn in_directory(directory: PathBuf) -> Result<Self, ArchiveError> {
        fs::create_dir_all(&directory).map_err(shell_error)?;
        restrict_directory(&directory)?;
        let store = Self(Arc::new(ShellRequestStoreInner {
            directory,
            queue: Mutex::new(VecDeque::new()),
            rejections: Mutex::new(Vec::new()),
            io_lock: Mutex::new(()),
            provider_registered: AtomicBool::new(false),
        }));
        store.remove_stale_files()?;
        Ok(store)
    }

    pub(crate) fn submit(&self, action: &str, paths: Vec<String>) -> Result<(), ArchiveError> {
        let request = ShellRequest {
            version: REQUEST_VERSION,
            action: ShellAction::parse(action)?,
            paths,
            created_at: now_seconds(),
            nonce: secure_nonce()?,
        };
        validate_request(&request)?;
        let path = self.0.directory.join(format!("{}.json", request.nonce));
        let bytes = serde_json::to_vec(&request).map_err(shell_error)?;
        if bytes.len() as u64 > MAX_REQUEST_BYTES {
            return Err(invalid_request(
                "The selection is too large to pass to Archi",
            ));
        }
        let mut file = create_private_file(&path)?;
        file.write_all(&bytes).map_err(shell_error)?;
        file.sync_all().map_err(shell_error)?;
        drop(file);
        let request = self.consume_file(&path)?;
        self.0.queue.lock().map_err(lock_error)?.push_back(request);
        Ok(())
    }

    pub(crate) fn take(&self) -> Result<Vec<ShellRequest>, ArchiveError> {
        Ok(self
            .0
            .queue
            .lock()
            .map_err(lock_error)?
            .pop_front()
            .into_iter()
            .collect())
    }

    pub(crate) fn reject(&self, reason: &str) {
        if let Ok(mut rejections) = self.0.rejections.lock() {
            rejections.push(format!(
                "Archi could not handle the Finder request. {reason}"
            ));
        }
    }

    pub(crate) fn idle(&self) -> bool {
        self.0.queue.lock().is_ok_and(|queue| queue.is_empty())
            && self
                .0
                .rejections
                .lock()
                .is_ok_and(|errors| errors.is_empty())
    }

    pub(crate) fn take_rejections(&self) -> Vec<String> {
        self.0
            .rejections
            .lock()
            .map(|mut rejections| std::mem::take(&mut *rejections))
            .unwrap_or_default()
    }

    pub(crate) fn set_provider_registered(&self, registered: bool) {
        self.0
            .provider_registered
            .store(registered, Ordering::Relaxed);
    }

    pub(crate) fn status(&self) -> ShellIntegrationStatus {
        let mut result = ShellIntegrationStatus {
            available: cfg!(target_os = "macos"),
            provider_registered: self.0.provider_registered.load(Ordering::Relaxed),
            service_actions: 0,
            document_extensions: 0,
            default_extensions: vec![],
            handlers: Default::default(),
        };
        if let Some(info) = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent()?.parent().map(|p| p.join("Info.plist")))
            .and_then(|path| plist::Value::from_file(path).ok())
        {
            let (services, extensions) = bundle_actions(&info);
            result.service_actions = services;
            result.document_extensions = extensions.len();
            #[cfg(target_os = "macos")]
            for ext in extensions {
                unsafe extern "C" {
                    fn archi_handler_info(
                        extension: *const std::ffi::c_char,
                    ) -> *mut std::ffi::c_char;
                    fn archive_app_free_string(value: *mut std::ffi::c_char);
                }
                if let Ok(name) = std::ffi::CString::new(ext) {
                    // SAFETY: the extension lives through this synchronous call.
                    let raw = unsafe { archi_handler_info(name.as_ptr()) };
                    if raw.is_null() {
                        continue;
                    }
                    // SAFETY: the bridge returns an owned, NUL-terminated strdup.
                    let info = unsafe {
                        let info = serde_json::from_slice::<serde_json::Value>(
                            std::ffi::CStr::from_ptr(raw).to_bytes(),
                        );
                        archive_app_free_string(raw);
                        info
                    };
                    if let Ok(info) = info {
                        if info["current"] == true {
                            result.default_extensions.push(ext.to_owned());
                        }
                        result.handlers.insert(ext.to_owned(), info);
                    }
                }
            }
        }
        result
    }

    pub(crate) fn use_for_type(&self, extension: String) -> Result<(), ArchiveError> {
        let unavailable = || {
            ArchiveError::new("association_unavailable","Open Archi from Applications and select a supported file type. You can also use Get Info in Finder.")
        };
        if !self
            .status()
            .handlers
            .get(&extension)
            .is_some_and(|h| h["canChange"] == true)
        {
            return Err(unavailable());
        }
        #[cfg(target_os = "macos")]
        {
            unsafe extern "C" {
                fn archi_use_for_type(extension: *const std::ffi::c_char) -> std::ffi::c_int;
            }
            let name = std::ffi::CString::new(extension.as_str()).map_err(|_| unavailable())?;
            // SAFETY: the bridge copies the extension before dispatching to AppKit.
            let result = unsafe { archi_use_for_type(name.as_ptr()) };
            association_result(result)?;
            // Launch Services can report success before publishing its new handler.
            for attempt in 0..5 {
                if attempt > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                if self.status().default_extensions.contains(&extension) {
                    return Ok(());
                }
            }
            Err(ArchiveError::new("association_pending","macOS has not confirmed this copy of Archi as the default. Refresh Status before trying again."))
        }
        #[cfg(not(target_os = "macos"))]
        Err(unavailable())
    }

    fn consume_file(&self, path: &Path) -> Result<ShellRequest, ArchiveError> {
        let _guard = self.0.io_lock.lock().map_err(lock_error)?;
        if path.parent().and_then(|parent| parent.canonicalize().ok())
            != Some(self.0.directory.canonicalize().map_err(shell_error)?)
        {
            return Err(invalid_request(
                "Shell request is outside the private request folder",
            ));
        }
        let metadata = fs::symlink_metadata(path).map_err(shell_error)?;
        if !metadata.file_type().is_file() || metadata.len() > MAX_REQUEST_BYTES {
            let _ = fs::remove_file(path);
            return Err(invalid_request("Shell request is not a small regular file"));
        }
        validate_owner_and_permissions(&self.0.directory, &metadata).inspect_err(|_| {
            let _ = fs::remove_file(path);
        })?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(shell_error)?
            .take(MAX_REQUEST_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(shell_error)?;
        let request: ShellRequest = serde_json::from_slice(&bytes).map_err(|_| {
            let _ = fs::remove_file(path);
            invalid_request("Shell request JSON is invalid")
        })?;
        let expected_nonce = path.file_stem().and_then(|value| value.to_str());
        let result = validate_request(&request).and_then(|()| {
            if expected_nonce == Some(request.nonce.as_str()) {
                Ok(request)
            } else {
                Err(invalid_request(
                    "Shell request nonce does not match its filename",
                ))
            }
        });
        fs::remove_file(path).map_err(shell_error)?;
        result
    }

    fn remove_stale_files(&self) -> Result<(), ArchiveError> {
        for entry in fs::read_dir(&self.0.directory).map_err(shell_error)? {
            let entry = entry.map_err(shell_error)?;
            if entry.file_type().map_err(shell_error)?.is_file() {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }
}

#[cfg(any(target_os = "macos", test))]
fn association_result(status: i32) -> Result<(), ArchiveError> {
    let (code,message) = match status {
        0 => return Ok(()),
        -2 => ("association_timeout","The macOS prompt timed out. Check for a pending prompt, then refresh the status."),
        -3 => ("association_declined","The change was cancelled. Check the current default below."),
        -4 => ("association_missing","macOS could not locate the item (error 2). Open Archi from Applications and try a local copy in Finder."),
        -5 => ("association_permission","macOS denied the change. Check account restrictions or use Get Info in Finder."),
        _ => ("association_failed","macOS could not set this default. Open Archi from Applications and try Get Info → Open with → Change All in Finder."),
    };
    Err(ArchiveError::new(code, message))
}

#[test]
fn finder_failures_are_distinct() {
    assert!(association_result(0).is_ok());
    for (status, code) in [
        (-2, "association_timeout"),
        (-3, "association_declined"),
        (-4, "association_missing"),
        (-5, "association_permission"),
        (-6, "association_failed"),
    ] {
        assert_eq!(association_result(status).unwrap_err().code, code);
    }
}

// A live provider alone does not imply a correctly packaged service or association.
fn bundle_actions(info: &plist::Value) -> (usize, Vec<&str>) {
    use plist::Value;
    let Some(fields) = info.as_dictionary() else {
        return (0, vec![]);
    };
    let executable = fields.get("CFBundleExecutable").and_then(Value::as_string);
    let services = fields
        .get("NSServices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .filter(|item| {
            executable.is_some()
                && item.get("NSPortName").and_then(Value::as_string) == executable
                && item
                    .get("NSUserData")
                    .and_then(Value::as_string)
                    .is_some_and(|action| ShellAction::parse(action).is_ok())
        })
        .count();
    let extensions = fields
        .get("CFBundleDocumentTypes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .filter_map(|entry| entry.get("CFBundleTypeExtensions"))
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_string)
        .collect();
    (services, extensions)
}

fn validate_request(request: &ShellRequest) -> Result<(), ArchiveError> {
    if request.version != REQUEST_VERSION {
        return Err(invalid_request("Unsupported shell request version"));
    }
    if request.paths.is_empty() {
        return Err(invalid_request(
            "Finder sent no readable items. Select the files again or open them directly in Archi.",
        ));
    }
    if request.paths.len() > MAX_PATHS {
        return Err(invalid_request("Select at most 1,000 items at a time"));
    }
    if request.nonce.len() != 32 || !request.nonce.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid_request("Shell request nonce is invalid"));
    }
    let age = now_seconds().saturating_sub(request.created_at);
    if request.created_at > now_seconds().saturating_add(5) || age > MAX_REQUEST_AGE_SECONDS {
        return Err(invalid_request("Shell request is stale"));
    }
    if request
        .paths
        .iter()
        .any(|path| !Path::new(path).is_absolute() || !Path::new(path).exists())
    {
        return Err(invalid_request(
            "One or more items are unavailable. Reconnect the drive or download cloud files, then try again.",
        ));
    }
    Ok(())
}

fn secure_nonce() -> Result<String, ArchiveError> {
    #[cfg(unix)]
    {
        let mut bytes = [0_u8; 16];
        fs::File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut bytes))
            .map_err(shell_error)?;
        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
    #[cfg(not(unix))]
    {
        Err(ArchiveError::new(
            "shell_integration_unavailable",
            "Secure shell requests are not implemented on this platform",
        ))
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(unix)]
fn create_private_file(path: &Path) -> Result<fs::File, ArchiveError> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(shell_error)
}

#[cfg(not(unix))]
fn create_private_file(path: &Path) -> Result<fs::File, ArchiveError> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(shell_error)
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> Result<(), ArchiveError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(shell_error)
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> Result<(), ArchiveError> {
    Ok(())
}

#[cfg(unix)]
fn validate_owner_and_permissions(
    directory: &Path,
    metadata: &fs::Metadata,
) -> Result<(), ArchiveError> {
    use std::os::unix::fs::MetadataExt;
    let directory = fs::metadata(directory).map_err(shell_error)?;
    if metadata.uid() != directory.uid() || metadata.mode() & 0o077 != 0 {
        return Err(invalid_request(
            "Shell request owner or permissions are invalid",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn validate_owner_and_permissions(
    _directory: &Path,
    _metadata: &fs::Metadata,
) -> Result<(), ArchiveError> {
    Ok(())
}

fn invalid_request(message: &str) -> ArchiveError {
    ArchiveError::new("invalid_shell_request", message)
}

fn shell_error(error: impl std::fmt::Display) -> ArchiveError {
    ArchiveError::new(
        "shell_request_unavailable",
        format!("Could not process the shell request: {error}"),
    )
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> ArchiveError {
    ArchiveError::new(
        "shell_request_unavailable",
        "Shell requests are temporarily unavailable",
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn status_checks_the_packaged_ports_and_extensions() {
        let mut info =
            plist::Value::from_reader_xml(include_bytes!("../Info.plist").as_slice()).unwrap();
        assert_eq!(super::bundle_actions(&info).0, 0);
        info.as_dictionary_mut()
            .unwrap()
            .insert("CFBundleExecutable".into(), "archive-app".into());
        assert_eq!(super::bundle_actions(&info).0, 5);
        let mut types = plist::Dictionary::new();
        types.insert(
            "CFBundleTypeExtensions".into(),
            plist::Value::Array(vec!["zip".into(), "7z".into()]),
        );
        info.as_dictionary_mut().unwrap().insert(
            "CFBundleDocumentTypes".into(),
            plist::Value::Array(vec![types.into()]),
        );
        assert_eq!(super::bundle_actions(&info).1, ["zip", "7z"]);
    }

    use super::*;

    #[test]
    fn private_request_round_trip_is_validated_and_consumed_once() {
        let root = tempfile::tempdir().unwrap();
        let selected = root.path().join("selected.txt");
        fs::write(&selected, "test").unwrap();
        let store = ShellRequestStore::in_directory(root.path().join("requests")).unwrap();

        store
            .submit(
                "compress_zip",
                vec![selected.to_string_lossy().into_owned()],
            )
            .unwrap();
        let requests = store.take().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].action, ShellAction::CompressZip);
        assert!(store.take().unwrap().is_empty());
        assert!(fs::read_dir(root.path().join("requests"))
            .unwrap()
            .next()
            .is_none());
    }

    #[test]
    fn large_selections_fit_and_refusals_are_kept_for_the_user() {
        let root = tempfile::tempdir().unwrap();
        let store = ShellRequestStore::in_directory(root.path().join("requests")).unwrap();
        let deep = root.path().join("a".repeat(200)).join("b".repeat(200));
        fs::create_dir_all(&deep).unwrap();
        let selected = (0..MAX_PATHS)
            .map(|index| {
                let path = deep.join(format!("item-{index:04}.txt"));
                fs::write(&path, "x").unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect::<Vec<_>>();
        store.submit("compress_zip", selected.clone()).unwrap();
        assert_eq!(store.take().unwrap()[0].paths.len(), MAX_PATHS);

        let mut too_many = selected;
        too_many.push(too_many[0].clone());
        let error = store.submit("compress_zip", too_many).unwrap_err();
        store.reject(&error.message);
        let shown = store.take_rejections();
        assert_eq!(shown.len(), 1);
        assert!(shown[0].contains("at most 1,000 items"), "{}", shown[0]);
        assert!(store.take_rejections().is_empty());
    }

    #[test]
    fn rejects_unknown_stale_relative_and_outside_requests() {
        let root = tempfile::tempdir().unwrap();
        let store = ShellRequestStore::in_directory(root.path().join("requests")).unwrap();
        assert_eq!(
            store
                .submit("delete_everything", vec!["/tmp".into()])
                .unwrap_err()
                .code,
            "invalid_shell_request"
        );
        assert_eq!(
            store
                .submit("open", vec!["relative.zip".into()])
                .unwrap_err()
                .code,
            "invalid_shell_request"
        );

        let outside = root.path().join("outside.json");
        fs::write(&outside, "{}").unwrap();
        assert_eq!(
            store.consume_file(&outside).unwrap_err().code,
            "invalid_shell_request"
        );

        let selected = root.path().join("selected.zip");
        fs::write(&selected, "test").unwrap();
        let stale = ShellRequest {
            version: 1,
            action: ShellAction::Open,
            paths: vec![selected.to_string_lossy().into_owned()],
            created_at: 0,
            nonce: "0123456789abcdef0123456789abcdef".into(),
        };
        let path = store.0.directory.join(format!("{}.json", stale.nonce));
        let mut file = create_private_file(&path).unwrap();
        serde_json::to_writer(&mut file, &stale).unwrap();
        drop(file);
        assert_eq!(
            store.consume_file(&path).unwrap_err().code,
            "invalid_shell_request"
        );
        assert!(!path.exists());
    }
}
