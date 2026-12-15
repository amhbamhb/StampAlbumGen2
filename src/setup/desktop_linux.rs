use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DESKTOP_LAUNCHER_DISABLED_MARKER: &str = "desktop_launcher_disabled.flag";

#[derive(Debug, Clone)]
pub struct LinuxDesktopIntegrationReport {
    pub changed: bool,
    pub summary: String,
    pub desktop_entry_path: String,
    pub icon_path: String,
}

/// Returns true when the running binary lives inside a Cargo build tree
/// (`target/debug/` or `target/release/`). Those binaries should never
/// overwrite the installed desktop launcher.
fn is_cargo_build_binary() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let path = exe.to_string_lossy();
    // Match both Unix and Windows path separators
    path.contains("/target/debug/")
        || path.contains("/target/release/")
        || path.contains("\\target\\debug\\")
        || path.contains("\\target\\release\\")
}

fn desktop_exec_path() -> std::io::Result<String> {
    let exe = std::env::current_exe()?;
    let raw = exe.to_string_lossy().to_string();
    if raw.trim().is_empty() {
        return Err(std::io::Error::other(
            "current executable path resolved to empty string",
        ));
    }
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    if escaped.trim().is_empty() {
        return Err(std::io::Error::other(
            "escaped executable path resolved to empty string",
        ));
    }
    Ok(format!("\"{}\"", escaped))
}

fn desktop_working_dir() -> std::io::Result<String> {
    let exe = std::env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("failed to determine executable parent directory"))?;
    let raw = dir.to_string_lossy().to_string();
    if raw.trim().is_empty() {
        return Err(std::io::Error::other(
            "desktop working directory resolved to empty string",
        ));
    }
    Ok(raw)
}

fn desktop_exec_value(contents: &str) -> Option<&str> {
    contents.lines().find_map(|line| line.strip_prefix("Exec="))
}

fn command_exists(name: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {} >/dev/null 2>&1", name))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn refresh_linux_desktop_caches(applications_dir: &Path) {
    if command_exists("update-desktop-database") {
        let _ = Command::new("update-desktop-database")
            .arg(applications_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // Refresh the hicolor icon theme cache so Wayland compositors (GNOME Shell,
    // Mutter) pick up newly installed icons without requiring a re-login.
    // The cache lives alongside the icons themselves, not in applications/.
    let hicolor_dir = applications_dir
        .parent()
        .map(|d| d.join("icons/hicolor"))
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default())
                .join(".local/share/icons/hicolor")
        });
    for cmd in &["gtk-update-icon-cache", "gtk4-update-icon-cache"] {
        if command_exists(cmd) {
            let _ = Command::new(cmd)
                .arg("-f")
                .arg("-t")
                .arg(&hicolor_dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            break; // one is enough
        }
    }

    if command_exists("kbuildsycoca6") {
        let _ = Command::new("kbuildsycoca6")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    } else if command_exists("kbuildsycoca5") {
        let _ = Command::new("kbuildsycoca5")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn user_home_dir() -> std::io::Result<PathBuf> {
    let home = std::env::var("HOME")
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home))
}

/// Mark a `~/Desktop/*.desktop` file as trusted so GNOME Shell / Nautilus
/// will launch it directly without the "Untrusted application launcher" dialog.
///
/// Internally this sets the GIO metadata attribute `metadata::trusted` to
/// `true` — the same action as right-clicking → "Allow Launching" in
/// Nautilus.  The `gio` CLI is the portable way to set this attribute without
/// linking to libgio at compile time.
fn mark_desktop_file_trusted(path: &Path) {
    // Only meaningful on Linux; silently skip elsewhere.
    if !std::env::consts::OS.eq_ignore_ascii_case("linux") {
        return;
    }
    // `gio set <file> metadata::trusted true`
    // Available on any Ubuntu / GNOME install; older distros may lack it but
    // the failure is harmless — the user will just see the trust dialog once.
    for gio in &["gio", "/usr/bin/gio", "/usr/lib/x86_64-linux-gnu/gio"] {
        if command_exists(gio) {
            let _ = Command::new(gio)
                .args(["set", &path.to_string_lossy(), "metadata::trusted", "true"])
                .status();
            return;
        }
    }
}

fn app_state_dir(home: &Path) -> PathBuf {
    home.join(".config/stamp_album_gen2")
}

fn desktop_launcher_disable_marker_path(home: &Path) -> PathBuf {
    app_state_dir(home).join(DESKTOP_LAUNCHER_DISABLED_MARKER)
}

fn is_desktop_launcher_auto_install_disabled(home: &Path) -> bool {
    desktop_launcher_disable_marker_path(home).exists()
}

fn set_desktop_launcher_auto_install_disabled(home: &Path, disabled: bool) -> std::io::Result<()> {
    let marker = desktop_launcher_disable_marker_path(home);
    let state_dir = app_state_dir(home);
    std::fs::create_dir_all(&state_dir)?;

    if disabled {
        std::fs::write(&marker, b"disabled\n")?;
    } else if marker.exists() {
        std::fs::remove_file(&marker)?;
    }

    Ok(())
}

pub(super) fn bundled_icon_png() -> &'static [u8] {
    include_bytes!("../../assets/icons/generated/MainIcon-256.png")
}

pub(super) fn bundled_icon_48_png() -> &'static [u8] {
    include_bytes!("../../assets/icons/generated/MainIcon-48.png")
}

pub fn ensure_linux_desktop_integration() -> std::io::Result<LinuxDesktopIntegrationReport> {
    if !std::env::consts::OS.eq_ignore_ascii_case("linux") {
        return Ok(LinuxDesktopIntegrationReport {
            changed: false,
            summary: "Skipped desktop integration (non-Linux OS).".to_string(),
            desktop_entry_path: String::new(),
            icon_path: String::new(),
        });
    }

    // A Cargo-built binary (target/debug or target/release) must never
    // overwrite the installed desktop launcher — that would redirect the
    // desktop shortcut to the dev-tree path on the next click.
    if is_cargo_build_binary() {
        let home = user_home_dir().unwrap_or_else(|_| PathBuf::from("/tmp"));
        return Ok(LinuxDesktopIntegrationReport {
            changed: false,
            summary: "Desktop launcher update skipped (Cargo build binary — only installed binaries update the launcher).".to_string(),
            desktop_entry_path: home
                .join(".local/share/applications/stamp-album-gen2.desktop")
                .to_string_lossy()
                .to_string(),
            icon_path: home
                .join(".local/share/icons/hicolor/256x256/apps/stamp_album_gen2.png")
                .to_string_lossy()
                .to_string(),
        });
    }

    let home = user_home_dir()?;

    if is_desktop_launcher_auto_install_disabled(&home) {
        return Ok(LinuxDesktopIntegrationReport {
            changed: false,
            summary: "Desktop launcher auto-install is disabled (use --install-desktop-launcher to re-enable).".to_string(),
            desktop_entry_path: home
                .join(".local/share/applications/stamp-album-gen2.desktop")
                .to_string_lossy()
                .to_string(),
            icon_path: home
                .join(".local/share/icons/hicolor/256x256/apps/stamp_album_gen2.png")
                .to_string_lossy()
                .to_string(),
        });
    }

    let applications_dir = home.join(".local/share/applications");
    // PNG icons must be in sized hicolor directories, not scalable/ (which is
    // for SVGs).  256x256 matches the bundled asset; 48x48 covers taskbars.
    let icons_dir_256 = home.join(".local/share/icons/hicolor/256x256/apps");
    let icons_dir_48 = home.join(".local/share/icons/hicolor/48x48/apps");
    let desktop_dir = home.join("Desktop");
    std::fs::create_dir_all(&applications_dir)?;
    std::fs::create_dir_all(&icons_dir_256)?;
    std::fs::create_dir_all(&icons_dir_48)?;

    let desktop_path = applications_dir.join("stamp-album-gen2.desktop");
    let icon_path_256 = icons_dir_256.join("stamp_album_gen2.png");
    let icon_path_48 = icons_dir_48.join("stamp_album_gen2.png");

    // Legacy paths to clean up
    let legacy_scalable_dir = home.join(".local/share/icons/hicolor/scalable/apps");
    let legacy_svg_icon_path = legacy_scalable_dir.join("stamp_album_gen2.svg");
    let legacy_png_icon_path = legacy_scalable_dir.join("stamp_album_gen2.png");

    let exec_path = desktop_exec_path()?;
    let working_dir = desktop_working_dir()?;
    if exec_path.trim().is_empty() {
        return Err(std::io::Error::other(
            "desktop launcher command cannot be empty",
        ));
    }
    // Use the icon *name* (not an absolute path) so GNOME/Wayland resolves it
    // through the hicolor icon theme — required for App Details and taskbar
    // icons to work correctly under Wayland.
    let exec_cmd = format!("{} --review-ui", exec_path);

    let desktop_contents = format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Stamp Album Generator 2\nComment=Open Stamp Album Generator 2 Review UI\nExec={}\nPath={}\nIcon=stamp_album_gen2\nTerminal=false\nCategories=Graphics;Education;Utility;\nStartupNotify=true\n",
        exec_cmd, working_dir,
    );

    let mut changed = false;

    let existing_desktop = std::fs::read_to_string(&desktop_path).ok();
    if existing_desktop.as_deref() != Some(desktop_contents.as_str()) {
        std::fs::write(&desktop_path, desktop_contents.as_bytes())?;

        let written = std::fs::read_to_string(&desktop_path)?;
        let Some(exec_line) = desktop_exec_value(&written) else {
            return Err(std::io::Error::other(
                "desktop launcher verification failed: missing Exec line",
            ));
        };
        if exec_line.trim().is_empty() {
            return Err(std::io::Error::other(
                "desktop launcher verification failed: Exec line is blank",
            ));
        }

        changed = true;
    }

    // Also write the .desktop file to ~/Desktop so it appears as a clickable
    // icon on the GNOME/Nautilus-managed desktop.  The file must be executable
    // AND marked trusted via GIO metadata for GNOME/DING to launch it without
    // the "Untrusted application launcher" warning.
    if desktop_dir.exists() {
        let desktop_shortcut = desktop_dir.join("stamp-album-gen2.desktop");
        let existing_shortcut = std::fs::read_to_string(&desktop_shortcut).ok();
        if existing_shortcut.as_deref() != Some(desktop_contents.as_str()) {
            std::fs::write(&desktop_shortcut, desktop_contents.as_bytes())?;
            changed = true;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ =
                std::fs::set_permissions(&desktop_shortcut, std::fs::Permissions::from_mode(0o755));
        }
        // Mark the file as trusted in GIO metadata so GNOME Shell / Nautilus
        // will launch it directly without the "Untrusted application launcher"
        // prompt.  This is the programmatic equivalent of right-clicking
        // "Allow Launching" in the Nautilus file manager.
        mark_desktop_file_trusted(&desktop_dir.join("stamp-album-gen2.desktop"));
    }

    let bundled_icon_256 = bundled_icon_png();
    let existing_icon_256 = std::fs::read(&icon_path_256).ok();
    if existing_icon_256.as_deref() != Some(bundled_icon_256) {
        std::fs::write(&icon_path_256, bundled_icon_256)?;
        changed = true;
    }
    let bundled_icon_48 = bundled_icon_48_png();
    let existing_icon_48 = std::fs::read(&icon_path_48).ok();
    if existing_icon_48.as_deref() != Some(bundled_icon_48) {
        std::fs::write(&icon_path_48, bundled_icon_48)?;
        changed = true;
    }

    // Clean up legacy placements
    if legacy_svg_icon_path.exists() {
        let _ = std::fs::remove_file(&legacy_svg_icon_path);
        changed = true;
    }
    if legacy_png_icon_path.exists() {
        let _ = std::fs::remove_file(&legacy_png_icon_path);
        changed = true;
    }

    if changed {
        refresh_linux_desktop_caches(&applications_dir);
    }

    let summary = if changed {
        "Desktop launcher and icon installed/updated in ~/.local/share."
    } else {
        "Desktop launcher already configured."
    };

    Ok(LinuxDesktopIntegrationReport {
        changed,
        summary: summary.to_string(),
        desktop_entry_path: desktop_path.to_string_lossy().to_string(),
        icon_path: icon_path_256.to_string_lossy().to_string(),
    })
}

pub fn uninstall_linux_desktop_integration() -> std::io::Result<LinuxDesktopIntegrationReport> {
    if !std::env::consts::OS.eq_ignore_ascii_case("linux") {
        return Ok(LinuxDesktopIntegrationReport {
            changed: false,
            summary: "Skipped desktop integration uninstall (non-Linux OS).".to_string(),
            desktop_entry_path: String::new(),
            icon_path: String::new(),
        });
    }

    let home = user_home_dir()?;

    let applications_dir = home.join(".local/share/applications");
    let desktop_path = applications_dir.join("stamp-album-gen2.desktop");
    let legacy_desktop_path = applications_dir.join("stamp_album_gen2.desktop");
    let desktop_shortcut_path = home.join("Desktop/stamp-album-gen2.desktop");

    // All icon placements (current sized dirs + legacy scalable)
    let icon_256 = home
        .join(".local/share/icons/hicolor/256x256/apps")
        .join("stamp_album_gen2.png");
    let icon_48 = home
        .join(".local/share/icons/hicolor/48x48/apps")
        .join("stamp_album_gen2.png");
    let legacy_icon_png = home
        .join(".local/share/icons/hicolor/scalable/apps")
        .join("stamp_album_gen2.png");
    let legacy_icon_svg = home
        .join(".local/share/icons/hicolor/scalable/apps")
        .join("stamp_album_gen2.svg");

    let mut changed = false;

    for path in &[
        &desktop_path,
        &legacy_desktop_path,
        &desktop_shortcut_path,
        &icon_256,
        &icon_48,
        &legacy_icon_png,
        &legacy_icon_svg,
    ] {
        if path.exists() {
            std::fs::remove_file(path)?;
            changed = true;
        }
    }

    set_desktop_launcher_auto_install_disabled(&home, true)?;

    refresh_linux_desktop_caches(&applications_dir);

    let summary = if changed {
        "Desktop launcher artifacts removed from ~/.local/share and auto-install disabled."
    } else {
        "No desktop launcher artifacts were present. Auto-install disabled."
    };

    Ok(LinuxDesktopIntegrationReport {
        changed,
        summary: summary.to_string(),
        desktop_entry_path: desktop_path.to_string_lossy().to_string(),
        icon_path: icon_256.to_string_lossy().to_string(),
    })
}

pub fn install_linux_desktop_integration() -> std::io::Result<LinuxDesktopIntegrationReport> {
    if !std::env::consts::OS.eq_ignore_ascii_case("linux") {
        return Ok(LinuxDesktopIntegrationReport {
            changed: false,
            summary: "Skipped desktop integration install (non-Linux OS).".to_string(),
            desktop_entry_path: String::new(),
            icon_path: String::new(),
        });
    }

    let home = user_home_dir()?;
    set_desktop_launcher_auto_install_disabled(&home, false)?;
    ensure_linux_desktop_integration()
}
