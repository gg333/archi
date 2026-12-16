use crate::update_bundle::verify_bundle;
use crate::{archive::ArchiveError, jobs::JobManager};
use std::time::Duration;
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
    ArchiveError::new("update_failed", format!("Could not complete the update. Check your connection or use the signed DMG from GitHub. {error}"))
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
    let mut update = latest(&app)
        .await?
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
        .map_err(update_error)?;
    verify_bundle(&bytes, &version)?;
    job.begin_commit()?;
    update.install(bytes).map_err(update_error)?;
    drop(job);
    app.request_restart();
    Ok(())
}
