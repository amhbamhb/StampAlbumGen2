use crate::types::OSType;

mod desktop_linux;
mod desktop_windows;
mod first_run;
mod logging;
mod runtime_root;

pub use desktop_linux::{
    LinuxDesktopIntegrationReport, ensure_linux_desktop_integration,
    install_linux_desktop_integration, uninstall_linux_desktop_integration,
};
pub use desktop_windows::{WindowsDesktopIntegrationReport, ensure_windows_desktop_integration};
pub use first_run::{FirstRunDecision, ensure_first_run_installation, first_run_decision};
pub use logging::{
    setup_logging, startup_probe_path, write_startup_probe, write_startup_probe_snapshot,
};
pub use runtime_root::align_process_working_dir_to_runtime_layout;

/// Setup errors that can occur during environment setup
#[derive(Debug)]
pub enum SetupError {
    LogsDirectoryCreation(std::io::Error),
    LoggerInitialization(flexi_logger::FlexiLoggerError),
    UnsupportedOS,
}

impl std::fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetupError::LogsDirectoryCreation(e) => {
                write!(f, "Failed to create Logs directory: {}", e)
            }
            SetupError::LoggerInitialization(e) => {
                write!(f, "Failed to initialize logger: {}", e)
            }
            SetupError::UnsupportedOS => write!(f, "Unsupported operating system"),
        }
    }
}

impl std::error::Error for SetupError {}

impl From<flexi_logger::FlexiLoggerError> for SetupError {
    fn from(err: flexi_logger::FlexiLoggerError) -> Self {
        SetupError::LoggerInitialization(err)
    }
}

/// Get the operating system type
pub fn get_operating_system_type() -> OSType {
    let os = std::env::consts::OS;
    match os {
        "windows" => OSType::Windows,
        "macos" => OSType::MacOS,
        "linux" => OSType::Linux,
        _ => OSType::Unknown,
    }
}

/// Validate the operating system
pub fn validate_os() -> Result<OSType, SetupError> {
    let detected_os = get_operating_system_type();
    if detected_os == OSType::Unknown {
        return Err(SetupError::UnsupportedOS);
    }
    Ok(detected_os)
}

#[cfg(test)]
use desktop_linux::{bundled_icon_48_png, bundled_icon_png};
#[cfg(test)]
use desktop_windows::bundled_windows_icon_ico;
#[cfg(test)]
use first_run::copy_first_run_executable;
#[cfg(test)]
use runtime_root::{find_runtime_root_from, looks_like_runtime_root};
#[cfg(test)]
use std::path::Path;

#[cfg(test)]
mod tests;
