use crate::archive::{
    self, ArchiveError, ArchiveFormat, ArchiveLayout, ArchiveListing, CompressionLevel,
    CreationPlan, DeletionPlan, ExtractionPlan, RenamePlan,
};
use crate::safe_paths;
use serde::Serialize;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::Deref,
    path::Path,
    process::{Child, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const STARTING: u8 = 0;
const RUNNING: u8 = 1;
const COMMITTING: u8 = 2;
const DONE: u8 = 3;

#[derive(Clone)]
pub(crate) struct JobManager {
    current: Arc<Mutex<Option<Arc<JobControl>>>>,
    next_id: Arc<AtomicU64>,
}

impl Default for JobManager {
    fn default() -> Self {
        Self {
            current: Arc::new(Mutex::new(None)),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }
}

pub(crate) struct JobControl {
    id: u64,
    operation: &'static str,
    child: Mutex<Option<Child>>,
    cancel_requested: AtomicBool,
    phase: AtomicU8,
    progress: Mutex<Progress>,
    started: Instant,
}

pub(crate) struct ActiveJob {
    manager: JobManager,
    control: Arc<JobControl>,
}

impl Deref for ActiveJob {
    type Target = Arc<JobControl>;

    fn deref(&self) -> &Self::Target {
        &self.control
    }
}

impl Drop for ActiveJob {
    fn drop(&mut self) {
        self.manager.finish(&self.control);
    }
}

impl Drop for JobControl {
    fn drop(&mut self) {
        if let Ok(slot) = self.child.get_mut() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

#[derive(Default)]
struct Progress {
    percent: u8,
    measured: Option<u64>,
    total_bytes: u64,
    current_entry: Option<String>,
    warning_count: usize,
    // Set while the engine prints an archive listing, which is not progress output.
    quiet: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobSnapshot {
    pub id: u64,
    pub operation: String,
    pub phase: String,
    pub percent: u8,
    pub processed_bytes: u64,
    pub total_bytes: u64,
    pub elapsed_ms: u64,
    pub bytes_per_second: u64,
    pub current_entry: Option<String>,
    pub warning_count: usize,
    pub cancellable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JobOutcome {
    pub elapsed_ms: u64,
    pub warning_count: usize,
}

impl JobManager {
    pub(crate) fn start(
        &self,
        operation: &'static str,
        total_bytes: u64,
    ) -> Result<ActiveJob, ArchiveError> {
        Ok(ActiveJob {
            manager: self.clone(),
            control: self.begin(operation, total_bytes)?,
        })
    }

    pub(crate) fn begin(
        &self,
        operation: &'static str,
        total_bytes: u64,
    ) -> Result<Arc<JobControl>, ArchiveError> {
        let mut current = self.current.lock().map_err(lock_error)?;
        if current.is_some() {
            return Err(ArchiveError::new(
                "job_busy",
                "Another archive operation is already running",
            ));
        }
        let control = Arc::new(JobControl {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            operation,
            child: Mutex::new(None),
            cancel_requested: AtomicBool::new(false),
            phase: AtomicU8::new(STARTING),
            progress: Mutex::new(Progress {
                total_bytes,
                ..Progress::default()
            }),
            started: Instant::now(),
        });
        *current = Some(control.clone());
        Ok(control)
    }

    pub(crate) fn finish(&self, control: &Arc<JobControl>) {
        control.phase.store(DONE, Ordering::SeqCst);
        if let Ok(mut current) = self.current.lock() {
            if current
                .as_ref()
                .is_some_and(|active| Arc::ptr_eq(active, control))
            {
                *current = None;
            }
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.current.lock().is_ok_and(|current| current.is_some())
    }

    pub(crate) fn status(&self) -> Result<Option<JobSnapshot>, ArchiveError> {
        self.current
            .lock()
            .map_err(lock_error)?
            .as_ref()
            .map(|control| control.snapshot())
            .transpose()
    }

    pub(crate) fn cancel(&self) -> Result<bool, ArchiveError> {
        self.cancel_matching(None)
    }

    pub(crate) fn cancel_matching(&self, expected: Option<u64>) -> Result<bool, ArchiveError> {
        let current = self.current.lock().map_err(lock_error)?.clone();
        let Some(control) = current else {
            return Ok(false);
        };
        let mut child = control.child.lock().map_err(lock_error)?;
        if expected.is_some_and(|id| id != control.id)
            || control.phase.load(Ordering::SeqCst) >= COMMITTING
        {
            return Ok(false);
        }
        control.cancel_requested.store(true, Ordering::SeqCst);
        if let Some(child) = child.as_mut() {
            let _ = child.kill();
        }
        Ok(true)
    }
}

impl JobControl {
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel_requested.load(Ordering::SeqCst)
    }

    pub(crate) fn set_total_bytes(&self, total_bytes: u64) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.total_bytes = total_bytes;
        }
    }

    pub(crate) fn begin_commit(&self) -> Result<(), ArchiveError> {
        // Serialize the last cancellable instant with cancel_matching.
        let _guard = self.child.lock().map_err(lock_error)?;
        self.phase.store(COMMITTING, Ordering::SeqCst);
        if self.cancelled() {
            return Err(cancelled_error());
        }
        Ok(())
    }

    fn prepare_stage(&self) {
        self.phase.store(STARTING, Ordering::SeqCst);
        if let Ok(mut progress) = self.progress.lock() {
            progress.percent = 0;
            progress.measured = None;
            progress.current_entry = None;
            progress.quiet = false;
        }
    }

    /// Advances the bar from bytes actually written, for engines that print no percentage.
    fn observe_processed(&self, processed: u64) {
        if let Ok(mut progress) = self.progress.lock() {
            let percent = processed
                .saturating_mul(100)
                .checked_div(progress.total_bytes)
                .unwrap_or(0)
                .min(99) as u8;
            progress.percent = progress.percent.max(percent);
        }
    }

    pub(crate) fn update_processed(&self, processed: u64) -> Result<(), ArchiveError> {
        if self.cancelled() {
            return Err(cancelled_error());
        }
        let mut progress = self.progress.lock().map_err(lock_error)?;
        let _ = self
            .phase
            .compare_exchange(STARTING, RUNNING, Ordering::SeqCst, Ordering::SeqCst);
        progress.measured = Some(processed);
        progress.percent = processed
            .saturating_mul(100)
            .checked_div(progress.total_bytes)
            .unwrap_or(0)
            .min(99) as u8;
        Ok(())
    }

    fn install(&self, mut child: Child) -> Result<(), ArchiveError> {
        let mut slot = self.child.lock().map_err(lock_error)?;
        if self.cancelled() {
            let _ = child.kill();
        }
        *slot = Some(child);
        self.phase.store(RUNNING, Ordering::SeqCst);
        Ok(())
    }

    fn wait(
        &self,
        stdout: &mut File,
        stderr: &mut File,
        mut monitor: impl FnMut() -> Result<(), ArchiveError>,
    ) -> Result<ExitStatus, ArchiveError> {
        loop {
            let mut slot = self.child.lock().map_err(lock_error)?;
            let child = slot.as_mut().ok_or_else(|| {
                ArchiveError::new("internal_error", "Archive worker was not started")
            })?;
            if let Err(error) = self.read_progress(stdout, stderr).and_then(|_| monitor()) {
                let _ = child.kill();
                let _ = child.wait();
                slot.take();
                return Err(error);
            }
            if let Some(status) = child.try_wait().map_err(|error| {
                ArchiveError::new(
                    "engine_unavailable",
                    format!("Could not monitor 7-Zip: {error}"),
                )
            })? {
                slot.take();
                self.phase.store(COMMITTING, Ordering::SeqCst);
                self.read_progress(stdout, stderr)?;
                return Ok(status);
            }
            drop(slot);
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn read_progress(&self, stdout: &mut File, stderr: &mut File) -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        if self.progress.lock().map_err(lock_error)?.quiet {
            if stdout.metadata().map_err(log_error)?.len() > archive::MAX_LIST_BYTES {
                return Err(archive::listing_limit());
            }
            return Ok(());
        }
        stdout
            .take(64 * 1024)
            .read_to_end(&mut bytes)
            .map_err(log_error)?;
        stderr
            .take(64 * 1024)
            .read_to_end(&mut bytes)
            .map_err(log_error)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let chunk = String::from_utf8_lossy(&bytes);
        let mut progress = self.progress.lock().map_err(lock_error)?;
        if progress.quiet {
            return Ok(());
        }
        if let Some(percent) = parse_percent(&chunk) {
            progress.percent = progress.percent.max(percent);
        }
        if let Some(entry) = parse_current_entry(&chunk) {
            progress.current_entry = Some(entry);
        }
        progress.warning_count += warning_count(&chunk);
        Ok(())
    }

    fn complete_output(&self, stdout: &str, stderr: &str) -> Result<JobOutcome, ArchiveError> {
        let text = format!("{stdout}\n{stderr}");
        let mut progress = self.progress.lock().map_err(lock_error)?;
        progress.percent = 100;
        progress.warning_count = warning_count(&text);
        if let Some(entry) = parse_current_entry(&text) {
            progress.current_entry = Some(entry);
        }
        Ok(JobOutcome {
            elapsed_ms: elapsed_ms(self.started),
            warning_count: progress.warning_count,
        })
    }

    fn snapshot(&self) -> Result<JobSnapshot, ArchiveError> {
        let progress = self.progress.lock().map_err(lock_error)?;
        let elapsed_ms = elapsed_ms(self.started);
        let processed_bytes = progress
            .measured
            .unwrap_or_else(|| progress.total_bytes.saturating_mul(progress.percent as u64) / 100);
        let phase = self.phase.load(Ordering::SeqCst);
        Ok(JobSnapshot {
            id: self.id,
            operation: self.operation.to_string(),
            phase: if self.cancelled() && phase < COMMITTING {
                "cancelling"
            } else {
                match phase {
                    STARTING => "preparing",
                    RUNNING => "running",
                    COMMITTING => "finishing",
                    _ => "done",
                }
            }
            .to_string(),
            percent: progress.percent,
            processed_bytes,
            total_bytes: progress.total_bytes,
            elapsed_ms,
            bytes_per_second: processed_bytes.saturating_mul(1_000) / elapsed_ms.max(1),
            current_entry: progress.current_entry.clone(),
            warning_count: progress.warning_count,
            cancellable: phase < COMMITTING && !self.cancelled(),
        })
    }
}

pub(crate) fn run_extract(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    staging: &Path,
    plan: &ExtractionPlan,
    password: Option<&str>,
    max_bytes: Option<u64>,
) -> Result<JobOutcome, ArchiveError> {
    let mut last_check = Instant::now();
    let outcome = run_worker(
        control,
        || {
            if last_check.elapsed() >= Duration::from_millis(200) {
                control.observe_processed(safe_paths::enforce_staging_limits(staging, max_bytes)?);
                last_check = Instant::now();
            }
            Ok(())
        },
        |stdout, stderr| {
            archive::spawn_extract_entries(
                binary,
                archive_path,
                staging,
                plan,
                password,
                stdout,
                stderr,
            )
        },
    )?;
    safe_paths::enforce_staging_limits(staging, max_bytes)?;
    Ok(outcome)
}

#[allow(clippy::too_many_arguments)] // Keep the job wrapper aligned with the archive process.
pub(crate) fn run_create(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    plan: &CreationPlan,
    format: ArchiveFormat,
    compression: CompressionLevel,
    volume_size: Option<u64>,
    password: Option<&str>,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| {
            archive::spawn_create(
                binary,
                archive_path,
                plan,
                format,
                compression,
                volume_size,
                password,
                (stdout, stderr),
            )
        },
    )
}

pub(crate) fn run_create_tar(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    plan: &CreationPlan,
    compression: CompressionLevel,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| {
            archive::spawn_create_tar(binary, archive_path, plan, compression, (stdout, stderr))
        },
    )
}

pub(crate) fn run_compress_stream(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    source: &Path,
    format: ArchiveFormat,
    compression: CompressionLevel,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| {
            archive::spawn_compress_stream(
                binary,
                archive_path,
                source,
                format,
                compression,
                (stdout, stderr),
            )
        },
    )
}

pub(crate) fn run_zstd(
    control: &Arc<JobControl>,
    source: &Path,
    archive_path: &Path,
    compression: CompressionLevel,
) -> Result<JobOutcome, ArchiveError> {
    control.prepare_stage();
    if control.cancelled() {
        return Err(cancelled_error());
    }
    control.phase.store(RUNNING, Ordering::SeqCst);
    archive::encode_zstd(source, archive_path, compression, |processed| {
        control.update_processed(processed)
    })?;
    control.begin_commit()?;
    control.complete_output("", "")
}

pub(crate) fn run_test(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    password: Option<&str>,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| archive::spawn_test(binary, archive_path, password, stdout, stderr),
    )
}

pub(crate) fn run_delete(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    plan: &DeletionPlan,
    password: Option<&str>,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| {
            archive::spawn_delete(binary, archive_path, plan, password, stdout, stderr)
        },
    )
}

pub(crate) fn run_rename(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    plan: &RenamePlan,
    password: Option<&str>,
) -> Result<JobOutcome, ArchiveError> {
    run_worker(
        control,
        || Ok(()),
        |stdout, stderr| {
            archive::spawn_rename(binary, archive_path, plan, password, stdout, stderr)
        },
    )
}

/// Lists an archive as a cancellable stage of `control`'s job, looking inside compressed
/// tarballs the same way `archive::inspect_archive` does.
pub(crate) fn run_inspect(
    control: &Arc<JobControl>,
    binary: &Path,
    archive_path: &Path,
    password: Option<&str>,
) -> Result<ArchiveListing, ArchiveError> {
    let (status, mut stdout, stderr) = run_captured(
        control,
        true,
        || Ok(()),
        |stdout, stderr| archive::spawn_list(binary, archive_path, password, stdout, stderr),
    )?;
    if !status.success() {
        return Err(archive::engine_failure(
            &status,
            &read_log(&mut stdout)?,
            &stderr,
        ));
    }
    let entries = archive::parse_list(&mut stdout, archive_path)?;
    if archive::may_hold_tar(archive_path, &entries) {
        let mut decoder = None;
        let listed = run_captured(
            control,
            true,
            || Ok(()),
            |stdout, stderr| {
                let (lister, stream) =
                    archive::spawn_tar_list(binary, archive_path, stdout, stderr)?;
                decoder = Some(stream);
                Ok(lister)
            },
        );
        match (listed, decoder) {
            (Ok((status, mut stdout, _)), Some(decoder)) => {
                if let Some(entries) = decoder.finish(status.success(), &mut stdout)? {
                    return Ok(ArchiveListing {
                        entries,
                        layout: ArchiveLayout::CompressedTar,
                    });
                }
            }
            (Err(error), decoder) => {
                if let Some(decoder) = decoder {
                    decoder.abandon();
                }
                return Err(error);
            }
            (Ok(_), None) => {}
        }
    }
    Ok(ArchiveListing {
        entries,
        layout: ArchiveLayout::Plain,
    })
}

fn run_worker(
    control: &Arc<JobControl>,
    monitor: impl FnMut() -> Result<(), ArchiveError>,
    spawn: impl FnOnce(Stdio, Stdio) -> Result<Child, ArchiveError>,
) -> Result<JobOutcome, ArchiveError> {
    let (status, mut stdout, stderr) = run_captured(control, false, monitor, spawn)?;
    let stdout = read_log(&mut stdout)?;
    if status.success() {
        control.complete_output(&stdout, &stderr)
    } else {
        Err(archive::engine_failure(&status, &stdout, &stderr))
    }
}

/// Runs one engine process as a cancellable stage and returns its exit status and output.
fn run_captured(
    control: &Arc<JobControl>,
    quiet: bool,
    monitor: impl FnMut() -> Result<(), ArchiveError>,
    spawn: impl FnOnce(Stdio, Stdio) -> Result<Child, ArchiveError>,
) -> Result<(ExitStatus, File, String), ArchiveError> {
    control.prepare_stage();
    if quiet {
        control.progress.lock().map_err(lock_error)?.quiet = true;
    }
    if control.cancelled() {
        return Err(cancelled_error());
    }
    let mut stdout = tempfile::NamedTempFile::new().map_err(log_error)?;
    let mut stderr = tempfile::NamedTempFile::new().map_err(log_error)?;
    let child = spawn(
        Stdio::from(stdout.reopen().map_err(log_error)?),
        Stdio::from(stderr.reopen().map_err(log_error)?),
    )?;
    control.install(child)?;
    let status = control.wait(stdout.as_file_mut(), stderr.as_file_mut(), monitor)?;
    let stdout = stdout.into_file();
    let stderr = read_log(stderr.as_file_mut())?;
    if control.cancelled() {
        Err(cancelled_error())
    } else {
        Ok((status, stdout, stderr))
    }
}

fn read_log(file: &mut File) -> Result<String, ArchiveError> {
    file.seek(SeekFrom::Start(0)).map_err(log_error)?;
    let mut bytes = Vec::new();
    file.take(archive::MAX_LOG_BYTES)
        .read_to_end(&mut bytes)
        .map_err(log_error)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_percent(text: &str) -> Option<u8> {
    let mut latest = None;
    for line in text.lines() {
        let bytes = line.as_bytes();
        for (index, byte) in bytes.iter().enumerate() {
            if *byte != b'%' {
                continue;
            }
            let mut start = index;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < index
                && line[..start]
                    .chars()
                    .all(|character| character.is_whitespace() || character == '\u{8}')
            {
                latest = std::str::from_utf8(&bytes[start..index])
                    .ok()
                    .and_then(|value| value.parse::<u8>().ok())
                    .filter(|value| *value <= 100)
                    .or(latest);
            }
        }
    }
    latest
}

fn parse_current_entry(text: &str) -> Option<String> {
    text.lines().rev().find_map(|line| {
        ["+ ", "T ", "- "].into_iter().find_map(|marker| {
            let value = line.rsplit_once(marker)?.1;
            let value = value
                .chars()
                .filter(|character| !character.is_control())
                .collect::<String>();
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_string())
        })
    })
}

fn warning_count(text: &str) -> usize {
    text.to_ascii_lowercase().matches("warning").count()
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().try_into().unwrap_or(u64::MAX)
}

fn cancelled_error() -> ArchiveError {
    ArchiveError::new("cancelled", "Archive operation was cancelled")
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> ArchiveError {
    ArchiveError::new("internal_error", "Archive job state was unavailable")
}

fn log_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(
        "engine_unavailable",
        format!("Could not capture 7-Zip output: {error}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write, process::Command};

    #[test]
    fn parses_engine_progress_and_current_entry() {
        let output = "  0%\u{8}\u{8}\u{8}\u{8}    \u{8}\u{8}\u{8}\u{8}T report 99%.txt\n 51% 2";
        assert_eq!(parse_percent(output), Some(51));
        assert_eq!(
            parse_current_entry(output).as_deref(),
            Some("report 99%.txt")
        );
    }

    #[test]
    fn frontend_job_contract_uses_camel_case_fields() {
        let snapshot = JobSnapshot {
            id: 1,
            operation: "extract".to_string(),
            phase: "running".to_string(),
            percent: 50,
            processed_bytes: 1,
            total_bytes: 2,
            elapsed_ms: 3,
            bytes_per_second: 4,
            current_entry: None,
            warning_count: 0,
            cancellable: true,
        };
        assert_eq!(
            serde_json::to_value(snapshot).unwrap(),
            serde_json::json!({
                "id": 1,
                "operation": "extract",
                "phase": "running",
                "percent": 50,
                "processedBytes": 1,
                "totalBytes": 2,
                "elapsedMs": 3,
                "bytesPerSecond": 4,
                "currentEntry": null,
                "warningCount": 0,
                "cancellable": true
            })
        );
    }

    #[test]
    fn progress_tolerates_invalid_and_partial_utf8() {
        let manager = JobManager::default();
        let control = manager.begin("extract", 100).unwrap();
        let mut stdout = tempfile::tempfile().unwrap();
        let mut stderr = tempfile::tempfile().unwrap();
        stdout.write_all(b" 42%\nT bad-\xff-name\n").unwrap();
        stdout.rewind().unwrap();
        control.read_progress(&mut stdout, &mut stderr).unwrap();
        assert_eq!(control.snapshot().unwrap().percent, 42);
        manager.finish(&control);
    }

    #[test]
    fn active_job_releases_the_slot_during_unwind() {
        let manager = JobManager::default();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe({
            let manager = manager.clone();
            move || {
                let _active = manager.start("extract", 0).unwrap();
                panic!("simulated worker panic");
            }
        }));
        assert!(result.is_err());
        assert!(manager.begin("test", 0).is_ok());
    }

    #[test]
    fn measured_progress_is_not_rounded_down_to_a_whole_percent() {
        let manager = JobManager::default();
        let job = manager.start("checksum", 10000).unwrap();
        job.update_processed(19).unwrap();
        let status = job.snapshot().unwrap();
        assert_eq!(status.processed_bytes, 19);
        assert_eq!(status.phase, "running");
    }

    #[test]
    fn cancelled_update_cannot_enter_install() {
        let manager = JobManager::default();
        let update = manager.start("update", 0).unwrap();
        assert!(manager.cancel_matching(Some(update.id)).unwrap());
        assert_eq!(update.begin_commit().unwrap_err().code, "cancelled");
        drop(update);
        assert!(!manager.is_active());
    }

    #[test]
    fn delayed_cancel_cannot_stop_the_next_job() {
        let manager = JobManager::default();
        let old = manager.start("extract", 0).unwrap();
        let old_id = old.id;
        drop(old);
        let next = manager.start("extract", 0).unwrap();
        assert!(!manager.cancel_matching(Some(old_id)).unwrap());
        assert!(!next.cancelled());
        next.begin_commit().unwrap();
        assert!(!manager.cancel_matching(Some(next.id)).unwrap());
    }

    #[test]
    fn one_job_at_a_time_and_cancel_preserves_existing_files() {
        let manager = JobManager::default();
        let control = manager.begin("extract", 100).unwrap();
        assert_eq!(manager.begin("test", 0).err().unwrap().code, "job_busy");

        let destination = tempfile::tempdir().unwrap();
        let existing = destination.path().join("existing.txt");
        fs::write(&existing, "keep me").unwrap();
        let child = Command::new(archive::bundled_engine().unwrap())
            .args(["b", "-bsp1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        control.install(child).unwrap();
        let started = Instant::now();
        assert!(manager.cancel().unwrap());
        let mut stdout = tempfile::tempfile().unwrap();
        let mut stderr = tempfile::tempfile().unwrap();
        assert!(!control
            .wait(&mut stdout, &mut stderr, || Ok(()))
            .unwrap()
            .success());
        assert!(control.cancelled());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(fs::read_to_string(existing).unwrap(), "keep me");
        manager.finish(&control);
        assert!(manager.begin("test", 0).is_ok());
    }

    #[test]
    fn worker_is_stopped_when_an_active_limit_fails() {
        let manager = JobManager::default();
        let control = manager.begin("extract", 100).unwrap();
        let child = Command::new(archive::bundled_engine().unwrap())
            .args(["b", "-bsp1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        control.install(child).unwrap();
        let mut stdout = tempfile::tempfile().unwrap();
        let mut stderr = tempfile::tempfile().unwrap();
        let error = control
            .wait(&mut stdout, &mut stderr, || {
                Err(ArchiveError::new("expansion_limit_exceeded", "limit"))
            })
            .unwrap_err();
        assert_eq!(error.code, "expansion_limit_exceeded");
    }
}
