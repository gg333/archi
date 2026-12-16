use crate::update_bundle::verify_bundle;
use crate::{archive::ArchiveError, jobs::JobManager};
use std::time::Duration;
use tauri::Manager;
use tauri_plugin_updater::{Update, UpdaterExt};

// Only the Rust side can select an endpoint, a verification key or an installer.
async fn latest(app: &tauri::AppHandle) -> Result<Option<Update>, ArchiveError> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(update_error)?;
    let update = updater.check().await.map_err(|error| match error {
        tauri_plugin_updater::Error::ReleaseNotFound => ArchiveError::new(
            "update_unavailable",
            "The update feed is unavailable. Try again later or check Archi releases on GitHub.",
        ),
        other => update_error(other),
    })?;
    if let Some(candidate) = &update {
        let expected = format!(
            "https://github.com/gg333/archi/releases/download/v{}/Archi.app.tar.gz",
            candidate.version
        );
        if candidate.download_url.as_str() != expected || candidate.signature.is_empty() {
            return Err(ArchiveError::new(
                "update_invalid",
                "The release does not have a trusted Archi update package.",
            ));
        }
    }
    Ok(update)
}

fn update_error(error: tauri_plugin_updater::Error) -> ArchiveError {
    use tauri_plugin_updater::Error;
    match error {
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => ArchiveError::new(
            "update_invalid", "Archi could not verify the update signature. Nothing was installed. Check for updates again or use the official signed DMG.",
        ),
        Error::Network(_) | Error::Reqwest(_) => ArchiveError::new(
            "update_network", "Could not reach the update server or finish downloading. Check your connection and try again.",
        ),
        _ => ArchiveError::new("update_failed","Could not complete the update. Check available disk space or reinstall from the official signed DMG."),
    }
}

#[tauri::command]
pub(crate) async fn check_update(app: tauri::AppHandle) -> Result<Option<String>, ArchiveError> {
    Ok(latest(&app).await?.map(|u| u.version))
}

#[tauri::command]
pub(crate) async fn install_update(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, JobManager>,
    version: String,
) -> Result<(), ArchiveError> {
    let job = jobs.start("update", 0)?;
    let log = app.state::<crate::settings::LocalData>();
    let trace = |stage: &str| {
        let _ = log.record("update", Some(stage));
    };
    trace("accepted");
    let mut update = latest(&app)
        .await
        .inspect_err(|_| trace("check_failed"))?
        .filter(|u| u.version == version)
        .ok_or_else(|| {
            ArchiveError::new(
                "update_changed",
                "The release changed. Check for updates again.",
            )
        })?;
    update.timeout = Some(Duration::from_secs(180));
    // download() checks the embedded public key before returning any bytes.
    let mut received = 0u64;
    trace("downloading");
    let bytes = update
        .download(
            |chunk, total| {
                if let Some(total) = total {
                    job.set_total_bytes(total);
                }
                received = received.saturating_add(chunk as u64);
                let _ = job.update_processed(received);
            },
            || {},
        )
        .await
        .inspect_err(|_| trace("download_or_signature_failed"))
        .map_err(update_error)?;
    trace("signature_verified");
    let expanded = verify_bundle(&bytes, &version).inspect_err(|_| trace("package_invalid"))?;
    // The updater stages an unpacked copy before replacing the app.
    let required = expanded.saturating_add(16 * 1024 * 1024);
    let executable = std::env::current_exe()
        .map_err(|_| ArchiveError::new("update_failed", "Reopen Archi from Applications."))?;
    for folder in [std::env::temp_dir(), executable] {
        if fs2::available_space(folder).is_ok_and(|free| free < required) {
            trace("insufficient_space");
            return Err(ArchiveError::new(
                "insufficient_space",
                "Free space on the startup and application disks, then retry the update.",
            ));
        }
    }
    job.begin_commit().inspect_err(|_| trace("cancelled"))?;
    trace("installing");
    update
        .install(bytes)
        .inspect_err(|_| trace("install_failed"))
        .map_err(update_error)?;
    trace("restart_requested");
    drop(job);
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_failures_give_specific_guidance_without_echoing_remote_text() {
        use tauri_plugin_updater::Error;
        for (error, code) in [
            (Error::SignatureUtf8("untrusted".into()), "update_invalid"),
            (Error::Network("untrusted".into()), "update_network"),
        ] {
            let failure = update_error(error);
            assert_eq!(failure.code, code);
            assert!(!failure.message.contains("untrusted"));
        }
    }
}
