use std::process::Command;

pub(super) enum PickerKind {
    Folder,
    Executable,
    Csv,
    Stampworld,
}

fn picker_command(kind: PickerKind, title: &str, start: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            include_str!("windows_picker.ps1"),
        ])
        .env("STAMP_PICKER_TITLE", title)
        .env("STAMP_PICKER_START", start)
        .env(
            "STAMP_PICKER_KIND",
            match kind {
                PickerKind::Folder => "folder",
                PickerKind::Executable => "executable",
                PickerKind::Csv => "csv",
                PickerKind::Stampworld => "stampworld",
            },
        );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW; the dialog remains visible.
    }
    command
}

fn decode_selection(
    status: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<Option<String>, String> {
    match status {
        Some(0) => {
            let selected: String = serde_json::from_slice(stdout)
                .map_err(|e| format!("Windows picker returned an invalid path: {}", e))?;
            if selected.is_empty() {
                return Err("Windows picker returned an empty path".to_string());
            }
            Ok(Some(selected))
        }
        Some(10) => Ok(None),
        _ => Err(format!(
            "Windows picker failed (exit {:?}): {}",
            status,
            String::from_utf8_lossy(stderr).trim()
        )),
    }
}

#[cfg(windows)]
pub(super) fn pick(kind: PickerKind, title: &str, start: &str) -> Result<Option<String>, String> {
    let output = picker_command(kind, title, start)
        .output()
        .map_err(|e| format!("Failed to launch Windows picker (powershell.exe): {}", e))?;
    decode_selection(output.status.code(), &output.stdout, &output.stderr)
}

#[cfg(test)]
#[path = "windows_picker_tests.rs"]
mod tests;
