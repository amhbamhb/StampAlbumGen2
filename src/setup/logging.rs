use super::SetupError;
use flexi_logger::{Cleanup, Criterion, FileSpec, Logger, Naming};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

/// Setup the logging environment
pub fn setup_logging() -> Result<(), SetupError> {
    // Ensure Logs directory exists
    let logs_dir = std::path::Path::new("Logs");
    if !logs_dir.exists() {
        std::fs::create_dir_all(logs_dir).map_err(SetupError::LogsDirectoryCreation)?;
    }

    // Build a timestamped basename like 'stamp_album_gen2-20251020-171234'
    let ts = crate::time_utils::formatted_now("%Y%m%d-%H%M%S");
    let basename = format!("stamp_album_gen2-{}", ts);

    // Use a conservative default filter that keeps this crate at `info` but
    // silences noisy external crates (html5ever, reqwest). Allow overriding
    // via the environment (RUST_LOG) for one-off trace captures during
    // debugging, while keeping a safe default to avoid runaway logs.
    // Also enable size-based rotation so logs cannot grow indefinitely.
    Logger::try_with_env_or_str("stamp_album_gen2=info,html5ever=warn,reqwest=warn")?
        .log_to_file(
            FileSpec::default()
                .directory("Logs")
                .basename(&basename)
                .suffix("log"),
        )
        // Rotate files when they reach ~10 MiB and keep the last 5 files.
        .rotate(
            Criterion::Size(10 * 1024 * 1024),
            Naming::Timestamps,
            Cleanup::KeepLogFiles(5),
        )
        // Only duplicate errors to stderr by default so info/debug go to the log file only
        .duplicate_to_stderr(flexi_logger::Duplicate::Error)
        .start()
        .map_err(SetupError::LoggerInitialization)?;

    Ok(())
}

pub fn startup_probe_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.join("startup_trace.log");
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("startup_trace.log")
}

pub fn write_startup_probe(stage: &str, detail: &str) {
    let ts = crate::time_utils::formatted_now("%Y-%m-%d %H:%M:%S%.3f");
    let pid = std::process::id();
    let line = format!("{} pid={} stage={} detail={}\n", ts, pid, stage, detail);
    let path = startup_probe_path();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn write_startup_probe_snapshot(
    args: &[String],
    launched_without_args: bool,
    interactive_terminal: bool,
) {
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|e| format!("<cwd-error:{}>", e));
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|e| format!("<exe-error:{}>", e));

    let env_keys = [
        "PWD",
        "HOME",
        "PATH",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
        "DESKTOP_SESSION",
    ];
    let mut env_items = Vec::new();
    for key in env_keys {
        if let Ok(v) = std::env::var(key) {
            env_items.push(format!("{}={}", key, v));
        }
    }
    write_startup_probe(
        "startup.snapshot",
        &format!(
            "args={:?}; launched_without_args={}; interactive_terminal={}; cwd={}; exe={}; env=[{}]",
            args,
            launched_without_args,
            interactive_terminal,
            cwd,
            exe,
            env_items.join(", ")
        ),
    );
}
