use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};

pub(super) const RUNTIME_LOG_CAP: usize = 800;
pub(super) static RUNTIME_LOG_SEQ: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub(super) static REVIEW_UI_RUNTIME_LOG: OnceLock<Mutex<VecDeque<(usize, String)>>> =
    OnceLock::new();

pub(super) fn runtime_log_buffer() -> &'static Mutex<VecDeque<(usize, String)>> {
    REVIEW_UI_RUNTIME_LOG.get_or_init(|| Mutex::new(VecDeque::with_capacity(RUNTIME_LOG_CAP)))
}

pub fn sanitize_credentials_in_text(raw: &str) -> String {
    let mut clean = raw.to_string();
    for key in &["password", "pass", "secret", "token"] {
        let json_pattern = format!(r#"(?i)("{}":\s*")[^"]+(")"#, key);
        if let Ok(re) = regex::Regex::new(&json_pattern) {
            clean = re.replace_all(&clean, "${1}********$2").to_string();
        }
        let kv_pattern = format!(r#"(?i)({}\s*=\s*)(?:"[^"]*"|'[^']*'|[^\s,;&]+)"#, key);
        if let Ok(re) = regex::Regex::new(&kv_pattern) {
            clean = re.replace_all(&clean, "${1}\"********\"").to_string();
        }
    }
    clean
}

pub fn log_runtime_event(message: &str) {
    let sanitized = sanitize_credentials_in_text(message);
    let stamped = format!(
        "[{}] {}",
        chrono::Local::now().format("%H:%M:%S"),
        sanitized
    );
    eprintln!("{}", stamped);
    let seq = RUNTIME_LOG_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut q) = runtime_log_buffer().lock() {
        q.push_back((seq, stamped));
        while q.len() > RUNTIME_LOG_CAP {
            let _ = q.pop_front();
        }
    }
}

pub fn runtime_log_seq() -> usize {
    RUNTIME_LOG_SEQ.load(Ordering::SeqCst)
}

pub fn get_runtime_log_since(start_seq: usize) -> Vec<String> {
    runtime_log_buffer()
        .lock()
        .map(|q| {
            q.iter()
                .filter(|(seq, _)| *seq > start_seq)
                .map(|(_, line)| line.clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn get_runtime_log_lines() -> Vec<String> {
    runtime_log_buffer()
        .lock()
        .map(|q| q.iter().map(|(_, line)| line.clone()).collect())
        .unwrap_or_default()
}

/// Tail the most recent log file in the Logs/ directory, returning the last N lines.
/// Used during StampWorld pulls to display real-time feedback of DB inserts and progress.
pub fn tail_current_log(lines_count: usize) -> Vec<String> {
    // Prefer in-memory runtime events first. These are emitted immediately by the
    // Review UI process and include child stdout/stderr forwarding for StampWorld runs.
    let runtime_lines = get_runtime_log_lines();
    if !runtime_lines.is_empty() {
        let stampworld_lines: Vec<String> = runtime_lines
            .into_iter()
            .filter(|line| line.to_ascii_lowercase().contains("stampworld"))
            .collect();
        if !stampworld_lines.is_empty() {
            return stampworld_lines
                .iter()
                .rev()
                .take(lines_count)
                .rev()
                .cloned()
                .collect();
        }
    }

    // Find the most recent log file in Logs/
    let logs_dir = std::path::Path::new("Logs");
    if !logs_dir.exists() {
        return vec![];
    }

    let mut log_files: Vec<_> = fs::read_dir(logs_dir)
        .ok()
        .and_then(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|e| {
                    e.metadata()
                        .ok()
                        .map(|m| (e.path(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
                })
                .collect::<Vec<_>>()
                .into()
        })
        .unwrap_or_default();

    if log_files.is_empty() {
        return vec![];
    }

    // Sort by modification time, most recent first
    log_files.sort_by_key(|b| std::cmp::Reverse(b.1));
    let log_path = &log_files[0].0;

    // Read the last N lines efficiently
    match fs::File::open(log_path) {
        Ok(file) => {
            let reader = BufReader::new(file);
            let mut lines_iter = reader.lines().map_while(Result::ok);
            let _first_line: Option<String> = lines_iter.next();
            let lines: Vec<String> = lines_iter.collect();
            lines
                .iter()
                .rev()
                .take(lines_count)
                .rev()
                .cloned()
                .collect()
        }
        Err(_) => vec![],
    }
}
