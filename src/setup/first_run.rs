use std::path::{Path, PathBuf};
use std::process::Command;

const FIRST_RUN_HANDLED_MARKER: &str = ".first_run_handled.flag";

// Decision-making logic
#[derive(Debug, PartialEq)]
pub enum FirstRunDecision {
    Stay,
    MoveTo(PathBuf),
}

pub fn first_run_decision(
    config_exists: bool,
    albums_exists: bool,
    exe_dir: &Path,
    default_dest: &Path,
) -> FirstRunDecision {
    if config_exists || albums_exists {
        return FirstRunDecision::Stay;
    }

    if let Some(dir_name) = exe_dir.file_name().and_then(|n| n.to_str())
        && dir_name.eq_ignore_ascii_case("StampAlbumGen2")
    {
        return FirstRunDecision::Stay;
    }

    FirstRunDecision::MoveTo(default_dest.to_path_buf())
}

pub fn ensure_first_run_installation() -> std::io::Result<()> {
    let exe_path = std::env::current_exe()?;
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| std::io::Error::other("Failed to determine executable directory"))?;
    let config_exists = exe_dir.join("config.toml").exists();
    let albums_exists = exe_dir.join("Albums").exists();
    let handled_marker = exe_dir.join(FIRST_RUN_HANDLED_MARKER);

    if handled_marker.exists() {
        return Ok(());
    }

    let default_dest = directories::UserDirs::new()
        .and_then(|dirs| {
            dirs.document_dir()
                .map(|p| p.to_path_buf().join("StampAlbumGen2"))
        })
        .unwrap_or_else(|| PathBuf::from("StampAlbumGen2"));

    let decision = first_run_decision(config_exists, albums_exists, exe_dir, &default_dest);

    // If we stay, or if user cancels the move, we mark it handled.
    if let FirstRunDecision::Stay = decision {
        std::fs::File::create(&handled_marker)?;
        return Ok(());
    }

    // Portable Linux releases omit rfd; use the same picker as Review UI.
    #[cfg(all(target_os = "linux", not(feature = "rfd")))]
    let dest = crate::review_ui::pick_folder_via_dialog(
        "Select Destination Folder (Cancel to keep current)",
        &default_dest
            .parent()
            .unwrap_or(Path::new("."))
            .to_string_lossy(),
    )
    .map_err(std::io::Error::other)?
    .map(PathBuf::from);
    #[cfg(feature = "rfd")]
    let dest = rfd::FileDialog::new()
        .set_title("Select Destination Folder")
        .set_directory(default_dest.parent().unwrap_or(Path::new(".")))
        .pick_folder();
    #[cfg(all(not(target_os = "linux"), not(feature = "rfd")))]
    let dest: Option<PathBuf> = None;

    if let Some(selected_path) = dest {
        let dest_path =
            if selected_path.file_name().and_then(|n| n.to_str()) != Some("StampAlbumGen2") {
                selected_path.join("StampAlbumGen2")
            } else {
                selected_path
            };

        let target_bin = copy_first_run_executable(&exe_path, &dest_path)?;

        Command::new(&target_bin)
            .current_dir(&dest_path)
            .args(std::env::args_os().skip(1))
            .spawn()?;

        std::process::exit(0);
    }

    // User cancelled move, mark as handled so we stop asking.
    std::fs::File::create(handled_marker)?;
    Ok(())
}

pub(super) fn copy_first_run_executable(
    exe_path: &Path,
    dest_path: &Path,
) -> std::io::Result<PathBuf> {
    let name = exe_path
        .file_name()
        .ok_or_else(|| std::io::Error::other("Failed to determine executable name"))?;
    std::fs::create_dir_all(dest_path)?;
    let target_bin = dest_path.join(name);
    if target_bin.exists()
        && std::fs::canonicalize(exe_path)? == std::fs::canonicalize(&target_bin)?
    {
        return Err(std::io::Error::other(
            "Destination is the running executable; select a different folder or Cancel",
        ));
    }
    std::fs::copy(exe_path, &target_bin)?;
    std::fs::create_dir_all(dest_path.join("Albums"))?;
    Ok(target_bin)
}
