use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct WindowsDesktopIntegrationReport {
    pub changed: bool,
    pub summary: String,
    pub desktop_shortcut_path: String,
    pub start_menu_shortcut_path: String,
    pub icon_path: String,
}

pub(super) fn bundled_windows_icon_ico() -> &'static [u8] {
    include_bytes!("../../assets/icons/generated/MainIcon.ico")
}

fn escape_powershell_single_quoted(text: &str) -> String {
    text.replace('\'', "''")
}

fn query_windows_special_folder(folder_name: &str) -> Option<PathBuf> {
    let output = Command::new("powershell")
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-Command")
        .arg(format!("[Environment]::GetFolderPath('{}')", folder_name))
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return None;
    }

    Some(PathBuf::from(trimmed))
}

fn create_windows_shortcut(
    shortcut_path: &Path,
    target: &Path,
    working_dir: &Path,
    icon_path: &Path,
) -> std::io::Result<()> {
    let target_ps = escape_powershell_single_quoted(&target.to_string_lossy());
    let cwd_ps = escape_powershell_single_quoted(&working_dir.to_string_lossy());
    let shortcut_ps = escape_powershell_single_quoted(&shortcut_path.to_string_lossy());
    let icon_ps = escape_powershell_single_quoted(&icon_path.to_string_lossy());

    let script = format!(
        "$wsh = New-Object -ComObject WScript.Shell; $sc = $wsh.CreateShortcut('{shortcut}'); $sc.TargetPath = '{target}'; $sc.Arguments = '--review-ui'; $sc.WorkingDirectory = '{cwd}'; $sc.IconLocation = '{icon},0'; $sc.Description = 'Open Stamp Album Generator 2 Review UI'; $sc.Save()",
        shortcut = shortcut_ps,
        target = target_ps,
        cwd = cwd_ps,
        icon = icon_ps
    );

    let output = Command::new("powershell")
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-Command")
        .arg(script)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(std::io::Error::other(format!(
            "failed to create shortcut {}: {}",
            shortcut_path.display(),
            stderr.trim()
        )));
    }

    Ok(())
}

pub fn ensure_windows_desktop_integration() -> std::io::Result<WindowsDesktopIntegrationReport> {
    if !std::env::consts::OS.eq_ignore_ascii_case("windows") {
        return Ok(WindowsDesktopIntegrationReport {
            changed: false,
            summary: "Skipped desktop integration (non-Windows OS).".to_string(),
            desktop_shortcut_path: String::new(),
            start_menu_shortcut_path: String::new(),
            icon_path: String::new(),
        });
    }

    let exe = std::env::current_exe()?;
    let working_dir = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("failed to determine executable parent directory"))?
        .to_path_buf();

    let desktop_dir = query_windows_special_folder("Desktop")
        .or_else(|| std::env::var_os("USERPROFILE").map(|v| PathBuf::from(v).join("Desktop")));
    let desktop_dir = desktop_dir.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "failed to resolve Windows Desktop directory",
        )
    })?;
    std::fs::create_dir_all(&desktop_dir)?;

    let programs_dir = query_windows_special_folder("Programs").or_else(|| {
        std::env::var_os("APPDATA")
            .map(|v| PathBuf::from(v).join("Microsoft\\Windows\\Start Menu\\Programs"))
    });
    let programs_dir = programs_dir.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "failed to resolve Windows Start Menu Programs directory",
        )
    })?;
    std::fs::create_dir_all(&programs_dir)?;

    let app_icon_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| working_dir.clone())
        .join("StampAlbumGen2");
    std::fs::create_dir_all(&app_icon_dir)?;
    let icon_path = app_icon_dir.join("stamp_album_gen2.ico");
    let bundled_icon = bundled_windows_icon_ico();
    if std::fs::read(&icon_path).ok().as_deref() != Some(bundled_icon) {
        std::fs::write(&icon_path, bundled_icon)?;
    }

    let desktop_shortcut_path = desktop_dir.join("Stamp Album Generator 2.lnk");
    let start_menu_shortcut_path = programs_dir.join("Stamp Album Generator 2.lnk");
    let mut changed = false;

    if !desktop_shortcut_path.exists() || !start_menu_shortcut_path.exists() {
        changed = true;
    }

    create_windows_shortcut(&desktop_shortcut_path, &exe, &working_dir, &icon_path)?;
    create_windows_shortcut(&start_menu_shortcut_path, &exe, &working_dir, &icon_path)?;

    let summary = if changed {
        "Windows desktop and Start Menu shortcuts installed/updated."
    } else {
        "Windows desktop and Start Menu shortcuts already configured."
    };

    Ok(WindowsDesktopIntegrationReport {
        changed,
        summary: summary.to_string(),
        desktop_shortcut_path: desktop_shortcut_path.to_string_lossy().to_string(),
        start_menu_shortcut_path: start_menu_shortcut_path.to_string_lossy().to_string(),
        icon_path: icon_path.to_string_lossy().to_string(),
    })
}
