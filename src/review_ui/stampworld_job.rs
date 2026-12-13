use super::*;
use std::io::{BufRead, BufReader};

pub(super) static STAMPWORLD_JOB_STATE: OnceLock<Mutex<StampWorldJobState>> = OnceLock::new();

pub(super) fn stampworld_job_state() -> &'static Mutex<StampWorldJobState> {
    STAMPWORLD_JOB_STATE.get_or_init(|| Mutex::new(StampWorldJobState::Idle))
}

#[derive(Debug, Clone)]
pub(super) enum StampWorldJobState {
    Idle,
    Running {
        country: String,
        db_path: String,
    },
    Finished {
        success: bool,
        country: String,
        db_path: String,
        message: String,
    },
}

pub(super) fn parse_extra_flags(extra_flags: &Option<String>) -> Vec<String> {
    extra_flags
        .as_deref()
        .unwrap_or("")
        .split_whitespace()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .collect()
}

pub(super) fn preset_flags(preset: &Option<String>) -> Vec<String> {
    match preset.as_deref().unwrap_or("basic") {
        "overwrite_album" => vec!["--overwrite-album".to_string()],
        "overwrite_all" => vec![
            "--overwrite-album".to_string(),
            "--overwrite-images".to_string(),
        ],
        "bounded_pages" => vec![
            "--max-pages".to_string(),
            "25".to_string(),
            "--stop-after-no-hits".to_string(),
            "3".to_string(),
        ],
        "accept_typo" => vec!["--yes".to_string()],
        _ => Vec::new(),
    }
}

pub(super) fn build_stampworld_args(
    req: &BootstrapStampWorldRunRequest,
    country_url: &str,
) -> Vec<String> {
    let country = req.country.trim().to_string();
    let mut args = vec![
        "--source".to_string(),
        "stampworld".to_string(),
        "--site-name".to_string(),
        country.clone(),
        "--album-name".to_string(),
        country,
        "--start-year".to_string(),
        req.start_year.to_string(),
        "--end-year".to_string(),
        req.end_year.to_string(),
        "--stampworld-country-url".to_string(),
        country_url.to_string(),
    ];
    args.extend(preset_flags(&req.preset));
    args.extend(parse_extra_flags(&req.extra_flags));
    args
}

pub(super) fn quote_for_log(arg: &str) -> String {
    if arg.contains(' ') || arg.contains('"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

pub(super) fn set_stampworld_state(new_state: StampWorldJobState) {
    if let Ok(mut state) = stampworld_job_state().lock() {
        *state = new_state;
    }
}

pub(super) fn stampworld_db_snapshot(db_path: &str) -> String {
    let db = Path::new(db_path);
    if !db.exists() {
        return format!("db_exists=false path={}", db.display());
    }

    let size = fs::metadata(db).map(|m| m.len()).unwrap_or(0);
    let conn = match Connection::open(db) {
        Ok(c) => c,
        Err(e) => {
            return format!(
                "db_exists=true open_ok=false size_bytes={} path={} open_error={}",
                size,
                db.display(),
                e
            );
        }
    };

    let stamps = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get::<_, i64>(0))
        .ok();
    let colnect = conn
        .query_row("SELECT COUNT(*) FROM colnect_stamps", [], |r| {
            r.get::<_, i64>(0)
        })
        .ok();

    format!(
        "db_exists=true open_ok=true size_bytes={} stamps_count={} colnect_stamps_count={} path={}",
        size,
        stamps
            .map(|v| v.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
        colnect
            .map(|v| v.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
        db.display()
    )
}

pub(super) fn start_bootstrap_stampworld_job(
    req: BootstrapStampWorldRunRequest,
) -> Result<String, String> {
    let country = req.country.trim().to_string();
    if country.is_empty() {
        return Err("Country is required".to_string());
    }
    if req.start_year > req.end_year {
        return Err("Start year must be less than or equal to end year".to_string());
    }
    let (country_url, _) = crate::stampworld::country_url::load_country_url(&country)?;

    let cfg = crate::config::load_config("config.toml");
    let sw_user = cfg.effective_stampworld_username().unwrap_or_default();
    let sw_pass = cfg.effective_stampworld_password().unwrap_or_default();
    if sw_user.trim().is_empty() || sw_pass.trim().is_empty() {
        return Err(
            "StampWorld account login credentials are missing. Please register at https://www.stampworld.com/en/profiles/register/ and save your username and password in Site Accounts before pulling StampWorld data.".to_string(),
        );
    }

    let slug = country.replace(' ', "-");
    let albums_root = resolve_bootstrap_albums_root().unwrap_or_else(|| PathBuf::from("Albums"));
    let db_path = albums_root
        .join(&slug)
        .join(format!("{}.db", slug))
        .to_string_lossy()
        .to_string();
    let command_cwd = albums_root
        .parent()
        .map(|p| p.to_path_buf())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    {
        let mut state = stampworld_job_state()
            .lock()
            .map_err(|_| "Failed to lock StampWorld state".to_string())?;
        if matches!(&*state, StampWorldJobState::Running { .. }) {
            return Err("A StampWorld pull is already running".to_string());
        }
        *state = StampWorldJobState::Running {
            country: country.clone(),
            db_path: db_path.clone(),
        };
    }

    let exe =
        std::env::current_exe().map_err(|e| format!("failed to resolve executable: {}", e))?;
    let args = build_stampworld_args(&req, &country_url);
    let display_cmd = format!(
        "{} {}",
        exe.display(),
        args.iter()
            .map(|a| quote_for_log(a))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let country_for_thread = country.clone();
    let db_path_for_thread = db_path.clone();
    let command_cwd_for_thread = command_cwd.clone();

    log_runtime_event(&format!("StampWorld: starting command {}", display_cmd));
    log_runtime_event(&format!(
        "StampWorld: request context country={} start_year={} end_year={} preset={} extra_flags={}",
        req.country.trim(),
        req.start_year,
        req.end_year,
        req.preset.as_deref().unwrap_or("basic"),
        req.extra_flags.as_deref().unwrap_or("")
    ));
    log_runtime_event(&format!(
        "StampWorld: resolved paths albums_root={} command_cwd={} db_path={}",
        albums_root.display(),
        command_cwd.display(),
        db_path
    ));
    log_runtime_event(&format!(
        "StampWorld: pre-run db snapshot => {}",
        stampworld_db_snapshot(&db_path)
    ));
    log_runtime_event("StampWorld: running. You can watch progress in Runtime Log.");

    thread::spawn(move || {
        let albums_root_env = albums_root.to_string_lossy().to_string();
        let launch_with_cwd = |use_cwd: bool| -> std::io::Result<std::process::Child> {
            let mut cmd = Command::new(&exe);
            if use_cwd {
                cmd.current_dir(&command_cwd_for_thread);
            }
            cmd.env("STAMP_ALBUMS_ROOT", &albums_root_env)
                .args(&args)
                // Force non-interactive execution; if confirmation is needed,
                // the run must provide explicit flags (for example --yes).
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            cmd.spawn()
        };

        let use_preferred_cwd = command_cwd_for_thread.exists() && command_cwd_for_thread.is_dir();
        if !use_preferred_cwd {
            log_runtime_event(&format!(
                "StampWorld: command cwd is not usable, falling back to process default cwd: {}",
                command_cwd_for_thread.display()
            ));
        }

        let mut child = match launch_with_cwd(use_preferred_cwd) {
            Ok(c) => c,
            Err(first_err) => {
                let should_retry_without_cwd =
                    use_preferred_cwd && cfg!(windows) && first_err.raw_os_error() == Some(123);
                if should_retry_without_cwd {
                    log_runtime_event(&format!(
                        "StampWorld: launch failed with invalid path syntax (os error 123). Retrying without custom cwd (cwd was {}).",
                        command_cwd_for_thread.display()
                    ));
                    match launch_with_cwd(false) {
                        Ok(c) => c,
                        Err(retry_err) => {
                            let msg = format!(
                                "StampWorld: failed to launch command after retry: {} (exe={}, cwd={}, args={})",
                                retry_err,
                                exe.display(),
                                command_cwd_for_thread.display(),
                                args.iter()
                                    .map(|a| quote_for_log(a))
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            );
                            log_runtime_event(&msg);
                            set_stampworld_state(StampWorldJobState::Finished {
                                success: false,
                                country: country_for_thread.clone(),
                                db_path: db_path_for_thread.clone(),
                                message: msg,
                            });
                            return;
                        }
                    }
                } else {
                    let msg = format!(
                        "StampWorld: failed to launch command: {} (exe={}, cwd={}, args={})",
                        first_err,
                        exe.display(),
                        command_cwd_for_thread.display(),
                        args.iter()
                            .map(|a| quote_for_log(a))
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    log_runtime_event(&msg);
                    set_stampworld_state(StampWorldJobState::Finished {
                        success: false,
                        country: country_for_thread.clone(),
                        db_path: db_path_for_thread.clone(),
                        message: msg,
                    });
                    return;
                }
            }
        };

        let out_handle = child.stdout.take().map(|stdout| {
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        log_runtime_event(&format!("StampWorld: {}", line));
                    }
                }
            })
        });

        let err_handle = child.stderr.take().map(|stderr| {
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        log_runtime_event(&format!("StampWorld [stderr]: {}", line));
                    }
                }
            })
        });

        let wait_result = child.wait();
        if let Some(h) = out_handle {
            let _ = h.join();
        }
        if let Some(h) = err_handle {
            let _ = h.join();
        }

        match wait_result {
            Ok(status) if status.success() => {
                let msg = format!(
                    "StampWorld pull completed for {}. Open Review to continue.",
                    country_for_thread
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: post-run db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: true,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
            Ok(status) => {
                let msg = format!(
                    "StampWorld pull failed for {} (exit status {}).",
                    country_for_thread, status
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: failed-run db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: false,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
            Err(e) => {
                let msg = format!(
                    "StampWorld command wait failed for {}: {}",
                    country_for_thread, e
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: wait-error db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: false,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
        }
    });

    Ok(format!(
        "StampWorld pull started for {}. Command: {}",
        country, display_cmd
    ))
}
