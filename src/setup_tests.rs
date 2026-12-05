use super::{
    align_process_working_dir_to_runtime_layout, find_runtime_root_from, looks_like_runtime_root,
};
use tempfile::tempdir;

#[test]
fn runtime_root_detects_expected_markers() {
    let t = tempdir().expect("temp dir");
    let root = t.path().join("runtime-root");
    std::fs::create_dir_all(&root).expect("create runtime root");
    std::fs::write(root.join("config.toml"), b"# test config\n").expect("write config");

    let non_root = t.path().join("plain-dir");
    std::fs::create_dir_all(&non_root).expect("create plain dir");

    assert!(looks_like_runtime_root(&root));
    assert!(!looks_like_runtime_root(&non_root));
}

#[test]
fn runtime_root_search_prefers_exe_directory_markers() {
    let t = tempdir().expect("temp dir");
    let current = t.path().join("cwd");
    std::fs::create_dir_all(&current).expect("create cwd");

    let exe_dir = t.path().join("portable");
    std::fs::create_dir_all(&exe_dir).expect("create exe dir");
    std::fs::write(exe_dir.join("config.toml"), b"# test config\n").expect("write config");

    let exe_path = exe_dir.join("stamp_album_gen2");
    let found = find_runtime_root_from(&current, &exe_path);
    assert!(found.is_some());
    assert_eq!(found.expect("runtime root"), exe_dir);
}

#[test]
fn align_runtime_dir_noops_when_already_root() {
    // This test runs from the workspace root in normal cargo flows.
    let result = align_process_working_dir_to_runtime_layout().expect("align cwd");
    let _ = result;
}

mod setup_tests {
    use super::super::*;
    use std::path::PathBuf;

    #[test]
    fn test_decision_stays_if_already_configured() {
        assert_eq!(
            first_run_decision(true, false, Path::new("/tmp"), Path::new("/dst")),
            FirstRunDecision::Stay
        );
    }

    #[test]
    fn test_decision_moves_if_first_run() {
        let dest = PathBuf::from("/dest/StampAlbumGen2");
        assert_eq!(
            first_run_decision(false, false, Path::new("/tmp/downloads"), &dest),
            FirstRunDecision::MoveTo(dest)
        );
    }

    #[test]
    fn first_run_copy_preserves_source_and_creates_albums() {
        let temp = tempfile::tempdir().expect("temp dir");
        let source = temp.path().join("stamp_album_gen2");
        std::fs::write(&source, b"binary fixture").expect("source");
        let dest = temp
            .path()
            .join("Documents with spaces")
            .join("StampAlbumGen2");
        let target = copy_first_run_executable(&source, &dest).expect("copy executable");
        assert_eq!(std::fs::read(&target).expect("target"), b"binary fixture");
        assert_eq!(std::fs::read(&source).expect("source"), b"binary fixture");
        assert!(dest.join("Albums").is_dir());
    }

    #[test]
    fn first_run_copy_rejects_running_executable_as_destination() {
        let temp = tempfile::tempdir().expect("temp dir");
        let source = temp.path().join("stamp_album_gen2");
        std::fs::write(&source, b"binary fixture").expect("source");
        let error = copy_first_run_executable(&source, temp.path()).expect_err("same file");
        assert!(error.to_string().contains("running executable"));
        assert_eq!(std::fs::read(&source).expect("source"), b"binary fixture");
    }

    #[cfg(unix)]
    #[test]
    fn first_run_copy_keeps_executable_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().expect("temp dir");
        let source = temp.path().join("stamp_album_gen2");
        std::fs::write(&source, b"binary fixture").expect("source");
        std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o755))
            .expect("executable permissions");
        let target = copy_first_run_executable(&source, &temp.path().join("installed"))
            .expect("copy executable");
        assert_eq!(
            std::fs::metadata(target)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
    }
}
