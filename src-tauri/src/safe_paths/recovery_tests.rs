use super::*;
use std::{env, process::Command, thread, time::Instant};

const WORKER: &str = "ARCHI_TEST_RECOVERY_WORKER";
pub(super) fn checkpoint(phase: &str, n: usize) {
    let Some(base) = env::var_os(WORKER) else {
        return;
    };
    if env::var("ARCHI_TEST_STOP").unwrap_or_default() != format!("{phase}:{n}") {
        return;
    }
    let base = PathBuf::from(base);
    fs::write(base.join("ready"), phase).unwrap();
    loop {
        thread::sleep(Duration::from_millis(50));
    }
}

// Only the test executable can enter a checkpoint. Exercise the same paths as
// real jobs in a separate process, so unwinding and Drop cannot hide crash bugs.
#[test]
fn crash_worker() {
    let Some(base) = env::var_os(WORKER) else {
        return;
    };
    let base = PathBuf::from(base);
    initialize(base.join("records")).unwrap();
    let dest = base.join("target");
    let stage = base.join("stage");
    match env::var("ARCHI_TEST_OPERATION").unwrap().as_str() {
        "resume" => {
            recover();
        }
        "full" => {
            let result = install_created_archive(&base.join("large.zip"), &dest.join("large.zip"))
                .unwrap_err();
            assert_eq!(result.code, "insufficient_space", "{result:?}");
            return;
        }
        "edit" => {
            let rewrite = ArchiveRewrite::create(&dest.join("a")).unwrap();
            fs::write(rewrite.path(), "NEW").unwrap();
            checkpoint("rewriting", 0);
            rewrite.commit().unwrap();
        }
        "split" => {
            let base = dest.join("x.zip");
            let approved = output_files(&base, true).unwrap();
            let part = stage.join("x.zip.001");
            fs::write(&part, "NEW").unwrap();
            install_approved(&[part], &stage.join("x.zip"), &base, &approved).unwrap();
        }
        "stage" => {
            let dir = StagingDirectory::create_near(&dest).unwrap();
            fs::write(dir.path().join("partial"), "partial").unwrap();
            checkpoint("staging", 0);
        }
        _ => {
            commit_staging(
                &stage,
                &dest,
                &base.join("source.zip"),
                ConflictPolicy::Replace,
            )
            .unwrap();
        }
    }
    panic!("did not reach checkpoint");
}
fn interrupt(base: &Path, op: &str, stop: &str) {
    interrupt_with(base, op, stop, || {});
}
fn interrupt_with(base: &Path, op: &str, stop: &str, before_kill: impl FnOnce()) {
    let ready = base.join("ready");
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "safe_paths::recovery::tests::crash_worker",
            "--nocapture",
        ])
        .env(WORKER, base)
        .env("ARCHI_TEST_OPERATION", op)
        .env("ARCHI_TEST_STOP", stop)
        .env("TMPDIR", base)
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !ready.exists() {
        assert!(
            child.try_wait().unwrap().is_none(),
            "worker stopped before {stop}"
        );
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("waiting for {stop}");
        }
        thread::sleep(Duration::from_millis(10));
    }
    let report = recover_in(&base.join("records"));
    assert!(
        report.pending.is_empty() && report.cleaned + report.rolled_back == 0,
        "{report:?}"
    );
    let disconnected = std::panic::catch_unwind(std::panic::AssertUnwindSafe(before_kill));
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    fs::remove_file(ready).unwrap();
    if let Err(e) = disconnected {
        std::panic::resume_unwind(e);
    }
}
fn setup(base: &Path) {
    fs::write(base.join("source.zip"), "archive").unwrap();
    let target = base.join("target");
    let stage = base.join("stage");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(stage.join("b")).unwrap();
    fs::write(target.join("a"), "old").unwrap();
    fs::write(stage.join("a"), "NEW").unwrap();
    fs::write(stage.join("b/c"), "added").unwrap();
}
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    dir
}
fn recovered(base: &Path, rolled_back: usize) {
    let records = base.join("records");
    let report = recover_in(&records);
    assert!(report.pending.is_empty(), "{report:?}");
    assert_eq!(report.rolled_back, rolled_back);
    assert_eq!(report.cleaned, 1 - rolled_back);
    assert_eq!(fs::read_dir(&records).unwrap().count(), 0);
    assert!(!fs::read_dir(base.join("target")).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(PREFIX)));
    assert_eq!(recover_in(&records).rolled_back, 0);
}
#[test]
fn kill_before_and_after_commit_including_during_rollback() {
    for stop in [
        "prepared:0",
        "installed:0",
        "installed:1",
        "installed:2",
        "synced:0",
        "committed:0",
        "cleanup:0",
    ] {
        let dir = fixture();
        let base = dir.path();
        interrupt(base, "extract", stop);
        if stop == "synced:0" {
            interrupt(base, "resume", "undone:2");
        }
        let committed = matches!(stop, "committed:0" | "cleanup:0");
        recovered(base, usize::from(!committed));
        assert_eq!(
            fs::read_to_string(base.join("target/a")).unwrap(),
            if committed { "NEW" } else { "old" }
        );
        assert_eq!(base.join("target/b/c").exists(), committed);
        if !committed {
            assert!(!base.join("target/b").exists());
        }
    }
}
#[test]
fn interrupted_large_replacement_preserves_both_hashes_on_repeated_recovery() {
    use sha2::{Digest, Sha256};
    let fixture = fixture();
    let base = fixture.path();
    let target = base.join("target/a");
    let source = base.join("source.zip");
    fs::write(&target, vec![0x5a; 1024 * 1024 + 31]).unwrap();
    let digest = |p: &Path| Sha256::digest(fs::read(p).unwrap());
    let original = (digest(&target), digest(&source));
    interrupt(base, "extract", "installed:1");
    recovered(base, 1);
    assert_eq!(original, (digest(&target), digest(&source)));
}

#[test]
fn interrupted_edit_and_split_retirement_restore_originals() {
    for (op, stop) in [("edit", "installed:0"), ("split", "retired:1")] {
        let dir = fixture();
        let base = dir.path();
        for part in ["x.zip.001", "x.zip.002"] {
            fs::write(base.join("target").join(part), part).unwrap();
        }
        interrupt(base, op, stop);
        recovered(base, 1);
        cleanup_staging_in(base).unwrap();
        assert_eq!(fs::read(base.join("target/a")).unwrap(), b"old");
        for part in ["x.zip.001", "x.zip.002"] {
            assert_eq!(
                fs::read_to_string(base.join("target").join(part)).unwrap(),
                part
            );
        }
    }
}
#[test]
fn post_crash_edit_preserves_both_versions_even_with_matching_timestamp() {
    let dir = fixture();
    let base = dir.path();
    interrupt(base, "extract", "installed:0");
    let a = base.join("target/a");
    let time = a.metadata().unwrap().modified().unwrap();
    fs::write(&a, "fix").unwrap();
    File::open(&a).unwrap().set_modified(time).unwrap();
    let report = recover_in(&base.join("records"));
    assert_eq!(report.pending.len(), 1);
    assert_eq!(fs::read(&a).unwrap(), b"fix");
    let log = fs::read_dir(base.join("records"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let owner: Owner = read(&log.join("owner")).unwrap();
    assert_eq!(
        fs::read(if owner.slot(0).exists() {
            owner.slot(0)
        } else {
            owner.backup(0)
        })
        .unwrap(),
        b"old"
    );
    fs::rename(a, base.join("saved")).unwrap();
    recovered(base, 1);
    assert_eq!(fs::read(base.join("target/a")).unwrap(), b"old");
}
#[test]
fn late_name_collision_undoes_installed_files() {
    let dir = fixture();
    let root = dir.path().canonicalize().unwrap();
    let a = root.join("target/a");
    let b = root.join("target/b");
    let result = Transaction::run(&root, |tx| {
        tx.file(Some(&root.join("stage/a")), &a, Some(output_version(&a)?))?;
        tx.file(Some(&root.join("stage/b/c")), &b, None)?;
        fs::write(&b, "concurrent").unwrap();
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(fs::read(a).unwrap(), b"old");
    assert_eq!(fs::read(b).unwrap(), b"concurrent");
}
#[cfg(unix)]
#[test]
fn retry_after_missing_volume_or_redirected_parent() {
    let dir = fixture();
    let base = dir.path();
    interrupt(base, "extract", "installed:2");
    let target = base.join("target");
    let offline = base.join("offline");
    fs::rename(&target, &offline).unwrap();
    let records = base.join("records");
    assert_eq!(recover_in(&records).pending.len(), 1);
    std::os::unix::fs::symlink(&offline, &target).unwrap();
    assert_eq!(recover_in(&records).pending.len(), 1);
    assert_eq!(fs::read(offline.join("a")).unwrap(), b"NEW");
    fs::remove_file(&target).unwrap();
    fs::rename(offline, target).unwrap();
    recovered(base, 1);
}
#[test]
fn invalid_record_kept_for_review() {
    let dir = fixture();
    let base = dir.path();
    interrupt(base, "extract", "installed:0");
    let records = base.join("records");
    let log = fs::read_dir(&records)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(log.join(PLAN), "{").unwrap();
    assert_eq!(recover_in(&records).pending.len(), 1);
    assert!(log.exists());
    assert_eq!(fs::read(base.join("target/a")).unwrap(), b"NEW");
}

#[cfg(unix)]
#[test]
fn permission_denial_preserves_destination() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture();
    let dest = dir.path().join("target");
    fs::set_permissions(&dest, fs::Permissions::from_mode(0o555)).unwrap();
    let preflight = ensure_space(&dest, 1);
    let install = install_created_archive(&dir.path().join("stage/a"), &dest.join("new.zip"));
    fs::set_permissions(&dest, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(preflight.unwrap_err().code, "permission_denied");
    assert_eq!(install.unwrap_err().code, "permission_denied");
    assert_eq!(fs::read(dest.join("a")).unwrap(), b"old");
    assert!(!dest.join("new.zip").exists());
}

// Opt in explicitly. Only attach an image just created in our private folder.
// Never write the disk-filling fixture unless both device and capacity agree.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "ARCHI_TEST_DISK_IMAGE=1 mounts a disposable 128 MiB APFS image"]
fn isolated_apfs_volume() {
    use std::os::unix::fs::MetadataExt;
    if env::var("ARCHI_TEST_DISK_IMAGE").as_deref() != Ok("1") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let fs_type = if env::var_os("ARCHI_TEST_EXFAT").is_some() {
        "ExFAT"
    } else {
        "APFS"
    };
    let image = base.join("qa.sparseimage");
    let mount = base.join("target");
    let disk = |args: &[&str], file: &Path| {
        assert!(Command::new("/usr/bin/hdiutil")
            .args(args)
            .arg(file)
            .status()
            .unwrap()
            .success());
    };
    disk(
        &[
            "create", "-size", "128m", "-type", "SPARSE", "-fs", fs_type, "-volname", "ARCHIQA",
        ],
        &image,
    );
    let attach = || {
        fs::create_dir_all(&mount).unwrap();
        disk(
            &[
                "attach",
                "-quiet",
                "-nobrowse",
                "-mountpoint",
                mount.to_str().unwrap(),
            ],
            &image,
        );
        assert_ne!(
            base.metadata().unwrap().dev(),
            mount.metadata().unwrap().dev()
        );
        assert!(fs2::total_space(&mount).unwrap() <= 128 << 20);
    };
    let detach = || disk(&["detach", "-quiet"], &mount);
    // Keep the mount point outside automatic recursive TempDir cleanup.
    let _ = dir.keep();
    struct Unmount<'a>(&'a Path);
    impl Drop for Unmount<'_> {
        fn drop(&mut self) {
            if self.0.metadata().is_ok_and(|m| {
                self.0
                    .parent()
                    .unwrap()
                    .metadata()
                    .is_ok_and(|p| p.dev() != m.dev())
            }) {
                let _ = Command::new("/usr/bin/hdiutil")
                    .arg("detach")
                    .arg(self.0)
                    .status();
            }
        }
    }
    let _guard = Unmount(&mount);
    attach();
    setup(&base);
    interrupt_with(&base, "stage", "staging:0", detach);
    assert!(cleanup_staging_in(&base).is_err());
    attach();
    assert_eq!(cleanup_staging_in(&base).unwrap(), 1);
    assert!(!fs::read_dir(&mount).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(EXTERNAL_STAGING_PREFIX)));
    interrupt_with(&base, "extract", "installed:2", detach);
    assert_eq!(recover_in(&base.join("records")).pending.len(), 1);
    attach();
    recovered(&base, 1);
    assert_eq!(fs::read(mount.join("a")).unwrap(), b"old");
    assert!(!mount.join("b").exists());
    assert_eq!(
        ensure_space(&mount, 140 << 20).unwrap_err().code,
        "insufficient_space"
    );
    // A sparse source on the host, with actual bytes streamed into the image.
    let big = base.join("large.zip");
    File::create_new(&big).unwrap().set_len(140 << 20).unwrap();
    let outcome = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "safe_paths::recovery::tests::crash_worker",
            "--nocapture",
        ])
        .env(WORKER, &base)
        .env("ARCHI_TEST_OPERATION", "full")
        .env("TMPDIR", &base)
        .status()
        .unwrap();
    assert!(!mount.join("large.zip").exists());
    assert_eq!(fs::read(mount.join("a")).unwrap(), b"old");
    detach();
    fs::remove_dir_all(&base).unwrap();
    assert!(outcome.success());
}

#[test]
fn killed_during_rewrite_keeps_original_and_cleans_scratch_copy() {
    let fixture = fixture();
    let root = fixture.path();
    interrupt(root, "edit", "rewriting:0");
    assert_eq!(cleanup_staging_in(root).unwrap(), 1);
    assert_eq!(fs::read(root.join("target/a")).unwrap(), b"old");
    assert_eq!(fs::read_dir(root.join("target")).unwrap().count(), 1);
}

#[test]
fn missing_plan_and_valid_json_corruption_do_not_discard_previous_files() {
    let dir = fixture();
    let base = dir.path();
    interrupt(base, "extract", "installed:0");
    let records = base.join("records");
    let log = fs::read_dir(&records)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let plan = log.join(PLAN);
    let bytes = fs::read(&plan).unwrap();
    fs::remove_file(&plan).unwrap();
    assert_eq!(recover_in(&records).pending.len(), 1);
    fs::write(&plan, "[]").unwrap();
    assert_eq!(recover_in(&records).pending.len(), 1);
    fs::write(plan, bytes).unwrap();
    recovered(base, 1);
    assert_eq!(fs::read(base.join("target/a")).unwrap(), b"old");
}

#[test]
fn new_files_in_recovered_directory_are_never_discarded() {
    let fixture = fixture();
    let base = fixture.path();
    interrupt(base, "extract", "installed:2");
    let added = base.join("target/b/after.txt");
    fs::write(&added, "mine").unwrap();
    let report = recover_in(&base.join("records"));
    assert_eq!(report.pending.len(), 1);
    assert_eq!(fs::read(&added).unwrap(), b"mine");
    assert_eq!(fs::read(base.join("target/a")).unwrap(), b"old");
    fs::rename(added, base.join("safe")).unwrap();
    recovered(base, 1);
    assert!(!base.join("target/b").exists());
}
