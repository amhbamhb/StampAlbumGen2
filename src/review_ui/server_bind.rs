use super::*;

pub(super) fn path_to_file_url(path: &Path) -> Option<String> {
    let canonical = path.canonicalize().ok()?;

    #[cfg(windows)]
    {
        let raw = canonical.to_string_lossy().replace('\\', "/");
        let normalized = raw.strip_prefix("//?/").unwrap_or(&raw);
        let encoded = normalized
            .split('/')
            .enumerate()
            .map(|(idx, segment)| {
                // Keep Windows drive prefix (for example C:) readable in file:/// URLs.
                if idx == 0 && segment.ends_with(':') {
                    segment.to_string()
                } else {
                    urlencoding::encode(segment).into_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("/");
        return Some(format!("file:///{}", encoded));
    }

    #[cfg(not(windows))]
    {
        let encoded = canonical
            .to_string_lossy()
            .split('/')
            .map(|segment| urlencoding::encode(segment).into_owned())
            .collect::<Vec<_>>()
            .join("/");
        Some(format!("file://{}", encoded))
    }
}

pub(super) fn open_local_path(path: &Path) -> bool {
    let Some(url) = path_to_file_url(path) else {
        log::warn!("Failed to build file URL for {}", path.display());
        return false;
    };

    if let Err(error) = webbrowser::open(&url) {
        log::warn!(
            "Failed to open {} in default viewer: {}",
            path.display(),
            error
        );
        return false;
    }

    true
}

pub(super) fn try_spawn_browser_command(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

pub(super) fn try_spawn_browser_command_any(programs: &[&str], args: &[&str]) -> bool {
    for program in programs {
        if try_spawn_browser_command(program, args) {
            return true;
        }
    }
    false
}

pub(super) fn try_open_url_once(url: &str) -> bool {
    if webbrowser::open(url).is_ok() {
        return true;
    }

    if try_spawn_browser_command_any(&["xdg-open", "/usr/bin/xdg-open", "/bin/xdg-open"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["gio", "/usr/bin/gio", "/bin/gio"], &["open", url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open5", "/usr/bin/kde-open5"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open6", "/usr/bin/kde-open6"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open", "/usr/bin/kde-open"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["sensible-browser", "/usr/bin/sensible-browser"], &[url]) {
        return true;
    }

    false
}

pub(super) fn open_review_ui_url(url: &str) {
    log_startup(&format!("Review UI: opening browser → {}", url));
    for attempt in 1..=4 {
        if try_open_url_once(url) {
            if attempt > 1 {
                log_runtime_event(&format!(
                    "Review UI: browser auto-open succeeded on retry {}.",
                    attempt
                ));
            }
            return;
        }
        thread::sleep(Duration::from_millis(350));
    }

    log_runtime_event(&format!(
        "Review UI: automatic browser launch failed. Open this URL manually: {}",
        url
    ));
}

pub(super) fn mime_from_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

pub(super) fn bind_review_server(
    bind_addr_opt: Option<&str>,
) -> Result<(Server, String), Box<dyn std::error::Error>> {
    if let Some(explicit) = bind_addr_opt {
        let address = if let Some(port) = explicit.strip_prefix("localhost:") {
            std::net::SocketAddr::from(([127, 0, 0, 1], port.parse::<u16>()?))
        } else {
            explicit.parse::<std::net::SocketAddr>().map_err(|_| {
                std::io::Error::other(
                    "Review UI bind must be a loopback IP or localhost with a port",
                )
            })?
        };
        if !address.ip().is_loopback() {
            return Err(std::io::Error::other(
                "Review UI only supports loopback binding; remote access is not authenticated",
            )
            .into());
        }
        let srv = Server::http(address).map_err(|e| {
            std::io::Error::other(format!(
                "failed to start review UI server on {}: {}",
                explicit, e
            ))
        })?;
        let bound = srv
            .server_addr()
            .to_ip()
            .ok_or_else(|| std::io::Error::other("Review UI did not bind a TCP address"))?;
        return Ok((srv, bound.to_string()));
    }

    // Debug builds use a different base port so a dev instance and a release
    // instance can run side-by-side without fighting over ports.
    const RELEASE_BASE: u16 = 7878;
    const DEBUG_BASE: u16 = 7879;
    let base_port: u16 = if cfg!(debug_assertions) {
        DEBUG_BASE
    } else {
        RELEASE_BASE
    };
    let build_label = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    log_startup(&format!(
        "Review UI startup: build={}, port range {}-{}",
        build_label,
        base_port,
        base_port + 9,
    ));

    const MAX_TRIES: u16 = 10;
    let mut last_err = String::new();
    for offset in 0..MAX_TRIES {
        let candidate = format!("127.0.0.1:{}", base_port + offset);

        match probe_port(&candidate) {
            PortProbeResult::OurApp(url) if offset == 0 => {
                // Base port is already serving our app — reuse it.
                log_startup(&format!(
                    "Review UI: {} instance already running at {} — reusing",
                    build_label, url
                ));
                return Err(std::io::Error::other(format!("__already_running__{}", url)).into());
            }
            PortProbeResult::OurApp(_) | PortProbeResult::OtherApp => {
                // Another session (ours or foreign) owns this port — skip it.
                log_startup(&format!(
                    "Review UI: port {} in use, trying next",
                    base_port + offset
                ));
                last_err = format!("port {} in use", base_port + offset);
                continue;
            }
            PortProbeResult::Free => {}
        }

        match Server::http(&candidate) {
            Ok(srv) => {
                log_startup(&format!("Review UI: bound to {}", candidate));
                return Ok((srv, candidate));
            }
            Err(e) => {
                last_err = format!("{}", e);
            }
        }
    }

    Err(std::io::Error::other(format!(
        "failed to start review UI server: all ports {}-{} are in use (last error: {}). \
                 Kill the existing process with `fuser -k {}/tcp` or specify a free port with \
                 `--review-ui-bind 127.0.0.1:<PORT>`.",
        base_port,
        base_port + MAX_TRIES - 1,
        last_err,
        base_port,
    ))
    .into())
}

/// If `err` is the sentinel error from `bind_review_server` indicating that
/// our own app is already listening, extract and return the URL.
pub(super) fn already_running_url(err: &dyn std::error::Error) -> Option<String> {
    err.to_string()
        .strip_prefix("__already_running__")
        .map(|url| url.to_string())
}

pub(super) enum PortProbeResult {
    /// Nothing is listening on this port.
    Free,
    /// Our app (same build type: debug or release) is listening.
    OurApp(String),
    /// Something else is listening (foreign app, other build type, old binary).
    OtherApp,
}

/// Probe `addr` with a quick HTTP GET `/api/ping`.
/// Classifies the result as Free / OurApp / OtherApp.
/// Append `msg` to a startup log file in the system temp directory.
/// Useful for diagnosing port selection when the app is launched from a
/// desktop shortcut with no terminal (Terminal=false).
pub(super) fn log_startup(msg: &str) {
    use std::io::Write;
    let ts = crate::time_utils::formatted_now("%Y-%m-%d %H:%M:%S");

    // Write to every candidate location — Wayland desktop sessions may use a
    // different TMPDIR than the interactive shell, so we cover both.
    let home = std::env::var("HOME")
        .ok()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
    let candidates: &[std::path::PathBuf] = &[
        std::env::temp_dir().join("stamp_album_gen2_startup.log"),
        // Home-dir fallback: reachable regardless of TMPDIR.
        home.join(".local")
            .join("share")
            .join("stamp_album_gen2_startup.log"),
    ];
    for path in candidates {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "[{}] {}", ts, msg);
        }
    }
    log_runtime_event(msg);
}

pub(super) fn probe_port(addr: &str) -> PortProbeResult {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let sock_addr: std::net::SocketAddr = match addr.parse() {
        Ok(a) => a,
        Err(_) => return PortProbeResult::Free,
    };

    let mut stream = match TcpStream::connect_timeout(&sock_addr, Duration::from_millis(150)) {
        Ok(s) => s,
        Err(_) => return PortProbeResult::Free, // nothing listening
    };

    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));

    let req = format!(
        "GET /api/ping HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n",
        addr
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return PortProbeResult::OtherApp;
    }

    // Read in a loop: HTTP/1.0 + Connection:close means the server closes
    // after the response, but TCP may deliver headers and body in separate
    // reads, so we accumulate until EOF or timeout.
    let mut buf = vec![0u8; 4096];
    let mut total = 0usize;
    loop {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if total >= buf.len() {
                    break;
                }
            }
            Err(_) => break, // read timeout or error — use whatever we got
        }
    }
    let response = std::str::from_utf8(&buf[..total]).unwrap_or("");

    // Grab the body after the HTTP header blank line.
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("").trim();

    let expected_build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };

    let result = if body.contains("\"stamp_album_gen2\"") && body.contains(expected_build) {
        PortProbeResult::OurApp(format!("http://{}/", addr))
    } else if body.contains("\"stamp_album_gen2\"") {
        // Our app but wrong build type (e.g. debug is here, we're release).
        PortProbeResult::OtherApp
    } else {
        // Either no response body, 404, or a completely foreign service.
        PortProbeResult::OtherApp
    };

    let label = match &result {
        PortProbeResult::Free => "Free".to_string(),
        PortProbeResult::OurApp(u) => format!("OurApp({})", u),
        PortProbeResult::OtherApp => format!("OtherApp (body={:?})", body),
    };
    log_startup(&format!("probe_port({}) => {}", addr, label));

    result
}
