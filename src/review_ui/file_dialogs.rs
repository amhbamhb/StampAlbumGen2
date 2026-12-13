use super::*;

pub(super) fn pick_bootstrap_albums_root_via_dialog() -> Result<Option<String>, String> {
    let current = current_bootstrap_albums_root().unwrap_or_else(|| ".".to_string());
    pick_folder_via_dialog("Select Albums Root (Albums folder or its parent)", &current)
}

#[cfg(windows)]
pub(crate) fn pick_folder_via_dialog(title: &str, current: &str) -> Result<Option<String>, String> {
    windows_picker::pick(windows_picker::PickerKind::Folder, title, current)
}

#[cfg(not(windows))]
pub(crate) fn pick_folder_via_dialog(title: &str, current: &str) -> Result<Option<String>, String> {
    if which::which("zenity").is_ok() {
        let output = Command::new("zenity")
            .arg("--file-selection")
            .arg("--directory")
            .arg("--title")
            .arg(title)
            .arg("--filename")
            .arg(format!("{}/", current.trim_end_matches('/')))
            .output()
            .map_err(|e| format!("failed to launch zenity: {}", e))?;

        return folder_picker_result("zenity", output);
    }

    if which::which("kdialog").is_ok() {
        let output = Command::new("kdialog")
            .arg("--getexistingdirectory")
            .arg(current)
            .arg("--title")
            .arg(title)
            .output()
            .map_err(|e| format!("failed to launch kdialog: {}", e))?;

        return folder_picker_result("kdialog", output);
    }

    Err("No supported folder picker found (install zenity or kdialog)".to_string())
}

#[cfg(not(windows))]
pub(super) fn folder_picker_result(
    name: &str,
    output: std::process::Output,
) -> Result<Option<String>, String> {
    if output.status.success() {
        let selected = String::from_utf8(output.stdout)
            .map_err(|e| format!("{} returned an invalid UTF-8 folder path: {}", name, e))?;
        let selected = selected.trim().to_string();
        return if selected.is_empty() {
            Ok(None)
        } else {
            Ok(Some(selected))
        };
    }
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    Err(format!(
        "{} failed ({}): {}",
        name,
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

pub(super) fn pick_and_copy_stampworld_file_via_dialog(
    country: &str,
) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let countries = scan_bootstrap_countries();
    let info = match countries.iter().find(|c| c.country == country) {
        Some(i) => i.clone(),
        None => return fail(format!("Country '{}' not found", country)),
    };

    let sw_dir = PathBuf::from(&info.stampworld_dir);
    let sw_dir_str = sw_dir.to_string_lossy().to_string();
    let title = format!("Select StampWorld PDF/HTML for {}", country);
    pick_and_copy_colnect_file_to_dir(&sw_dir, &title, &sw_dir_str, true, fail)
}

pub(super) fn pick_and_copy_colnect_file_via_dialog(
    country: &str,
) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let countries = scan_bootstrap_countries();
    let info = match countries.iter().find(|c| c.country == country) {
        Some(i) => i.clone(),
        None => return fail(format!("Country '{}' not found", country)),
    };

    let colnect_dir = PathBuf::from(&info.colnect_dir);
    let colnect_dir_str = colnect_dir.to_string_lossy().to_string();
    let title = format!("Select Colnect CSV for {}", country);
    pick_and_copy_colnect_file_to_dir(&colnect_dir, &title, &colnect_dir_str, false, fail)
}

#[cfg(windows)]
pub(super) fn pick_albumeasy_cli_path_via_dialog(
    current_path: Option<&str>,
) -> Result<Option<String>, String> {
    let start = current_path
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(".");
    windows_picker::pick(
        windows_picker::PickerKind::Executable,
        "Select AlbumEasy CLI executable",
        start,
    )
}

#[cfg(not(windows))]
pub(super) fn pick_albumeasy_cli_path_via_dialog(
    current_path: Option<&str>,
) -> Result<Option<String>, String> {
    let title = "Select AlbumEasy CLI executable";
    let start = current_path
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("/");

    if which::which("zenity").is_ok() {
        let output = Command::new("zenity")
            .arg("--file-selection")
            .arg("--title")
            .arg(title)
            .arg("--filename")
            .arg(start)
            .output()
            .map_err(|e| format!("failed to launch zenity: {}", e))?;

        if output.status.success() {
            let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if selected.is_empty() {
                None
            } else {
                Some(selected)
            });
        }

        if output.status.code() == Some(1) {
            return Ok(None);
        }

        return Err(format!(
            "zenity failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    if which::which("kdialog").is_ok() {
        let output = Command::new("kdialog")
            .arg("--getopenfilename")
            .arg(start)
            .arg("*")
            .arg("--title")
            .arg(title)
            .output()
            .map_err(|e| format!("failed to launch kdialog: {}", e))?;

        if output.status.success() {
            let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if selected.is_empty() {
                None
            } else {
                Some(selected)
            });
        }

        if output.status.code() == Some(1) {
            return Ok(None);
        }

        return Err(format!(
            "kdialog failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Err("No supported file picker found (install zenity or kdialog)".to_string())
}

pub(super) fn pick_and_copy_colnect_file_for_db(db_path: &str) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let colnect_dir = Path::new(db_path)
        .parent()
        .map(|p| p.join("colnect"))
        .unwrap_or_else(|| PathBuf::from("colnect"));
    let colnect_dir_str = colnect_dir.to_string_lossy().to_string();
    let title = "Select Colnect CSV for current country".to_string();
    pick_and_copy_colnect_file_to_dir(&colnect_dir, &title, &colnect_dir_str, false, fail)
}

pub(super) fn pick_and_copy_colnect_file_to_dir<F>(
    colnect_dir: &Path,
    title: &str,
    colnect_dir_str: &str,
    stampworld: bool,
    fail: F,
) -> BootstrapPickColnectFileResponse
where
    F: Fn(String) -> BootstrapPickColnectFileResponse,
{
    if !colnect_dir.exists()
        && let Err(e) = fs::create_dir_all(colnect_dir)
    {
        return fail(format!("Could not create colnect dir: {}", e));
    }
    #[cfg(windows)]
    let pick_result = windows_picker::pick(
        if stampworld {
            windows_picker::PickerKind::Stampworld
        } else {
            windows_picker::PickerKind::Csv
        },
        title,
        colnect_dir_str,
    );

    #[cfg(not(windows))]
    let pick_result: Result<Option<String>, String> = (|| {
        let starting = format!("{}/", colnect_dir_str.trim_end_matches('/'));
        let filter = if stampworld {
            "StampWorld PDF/HTML | *.pdf *.html *.htm *.PDF *.HTML *.HTM"
        } else {
            "Colnect CSV | *.csv *.CSV"
        };
        if which::which("zenity").is_ok() {
            let output = Command::new("zenity")
                .arg("--file-selection")
                .arg("--title")
                .arg(title)
                .arg("--filename")
                .arg(&starting)
                .arg("--file-filter")
                .arg(filter)
                .output()
                .map_err(|e| format!("failed to launch zenity: {}", e))?;

            if output.status.success() {
                let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(if selected.is_empty() {
                    None
                } else {
                    Some(selected)
                });
            }
            if output.status.code() == Some(1) {
                return Ok(None);
            }
            return Err(format!(
                "zenity failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        if which::which("kdialog").is_ok() {
            let output = Command::new("kdialog")
                .arg("--getopenfilename")
                .arg(&starting)
                .arg(filter)
                .arg("--title")
                .arg(title)
                .output()
                .map_err(|e| format!("failed to launch kdialog: {}", e))?;

            if output.status.success() {
                let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(if selected.is_empty() {
                    None
                } else {
                    Some(selected)
                });
            }
            if output.status.code() == Some(1) {
                return Ok(None);
            }
            return Err(format!(
                "kdialog failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        Err("No supported file picker found (install zenity or kdialog)".to_string())
    })();

    match pick_result {
        Err(e) => fail(e),
        Ok(None) => BootstrapPickColnectFileResponse {
            ok: true,
            picked: false,
            message: "Cancelled".to_string(),
            file_name: None,
            dest_path: None,
            colnect_dir: Some(colnect_dir_str.to_string()),
        },
        Ok(Some(src_path)) => {
            let src = PathBuf::from(&src_path);
            if stampworld && !is_stampworld_import_file(&src) {
                return fail("Select a StampWorld PDF or HTML file".to_string());
            }
            let file_name = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "file.csv".to_string());
            let dest = colnect_dir.join(&file_name);
            let copy = if stampworld && dest.exists() {
                let source = match fs::canonicalize(&src) {
                    Ok(path) => path,
                    Err(error) => return fail(format!("Cannot resolve selected file: {}", error)),
                };
                let destination = match fs::canonicalize(&dest) {
                    Ok(path) => path,
                    Err(error) => {
                        return fail(format!("Cannot resolve destination file: {}", error));
                    }
                };
                if source != destination {
                    return fail(format!(
                        "Destination already exists: {}. Select the existing file or rename the new file to avoid overwriting it.",
                        dest.display()
                    ));
                }
                Ok(0)
            } else {
                fs::copy(&src, &dest)
            };
            match copy {
                Ok(_) => BootstrapPickColnectFileResponse {
                    ok: true,
                    picked: true,
                    message: format!("Copied '{}' to user folder(s) dir.", file_name),
                    file_name: Some(file_name),
                    dest_path: Some(dest.to_string_lossy().to_string()),
                    colnect_dir: Some(colnect_dir_str.to_string()),
                },
                Err(e) => fail(format!("Copy failed: {}", e)),
            }
        }
    }
}

/// Normalize a folder path for Windows `explorer.exe`: strip `\\?\` / `\\?\UNC\`
/// verbatim prefixes and convert forward slashes to backslashes so Explorer never
/// mistakes `/` for a command-line switch or fails on verbatim paths.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn normalize_windows_explorer_path(path: &str) -> String {
    let trimmed = path.trim();
    let stripped = if let Some(unc) = trimmed.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", unc)
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        trimmed.to_string()
    };
    stripped.replace('/', "\\")
}

/// Open `path` in the OS file manager. Returns `true` if a command was
/// successfully spawned. Works on Linux (xdg-open / gio / nautilus) and
/// Windows (explorer.exe).
pub(crate) fn open_folder_in_file_manager(path: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        let resolved = {
            let p = Path::new(path);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|cwd| cwd.join(p))
                    .unwrap_or_else(|_| p.to_path_buf())
            }
        };
        let explorer_arg = normalize_windows_explorer_path(&resolved.to_string_lossy());
        let ok = Command::new("explorer")
            .arg(&explorer_arg)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok();
        if ok {
            log_runtime_event(&format!(
                "Opened folder in Windows Explorer: {}",
                explorer_arg
            ));
        } else {
            log_runtime_event(&format!(
                "Failed to open folder in Windows Explorer: {}",
                explorer_arg
            ));
        }
        ok
    }
    #[cfg(not(target_os = "windows"))]
    {
        for prog in &[
            "xdg-open",
            "/usr/bin/xdg-open",
            "/bin/xdg-open",
            "gio",
            "/usr/bin/gio",
        ] {
            let args: &[&str] = if prog.ends_with("gio") {
                &["open", path]
            } else {
                &[path]
            };
            let ok = Command::new(prog)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok();
            if ok {
                return true;
            }
        }
        false
    }
}
