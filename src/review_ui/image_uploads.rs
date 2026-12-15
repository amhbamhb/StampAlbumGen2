use super::*;

pub(super) fn resolve_image_abs(db_path: &str, album_name: &str, rel_image_path: &str) -> String {
    let rel = rel_image_path.trim();
    if rel.is_empty() {
        return String::new();
    }

    let p1 = crate::file_utils::resolve_album_image_path(album_name, rel);
    debug!(
        "resolve_image_abs: db_path='{}' album='{}' rel='{}' -> p1='{}' (exists={})",
        db_path,
        album_name,
        rel,
        p1.display(),
        p1.exists()
    );
    if p1.exists() {
        return p1.to_string_lossy().to_string();
    }

    if let Some(parent) = Path::new(db_path).parent() {
        let p2 = parent.join(rel);
        debug!(
            "resolve_image_abs: checking parent path p2='{}' (exists={})",
            p2.display(),
            p2.exists()
        );
        if p2.exists() {
            return p2.to_string_lossy().to_string();
        }
    }

    debug!(
        "resolve_image_abs: no local image resolved for rel='{}'",
        rel
    );
    String::new()
}

pub(super) fn safe_filename_token(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    if out.is_empty() {
        "stamp".to_string()
    } else {
        out
    }
}

pub(super) fn ext_from_data_url(data_url: &str, fallback_name: &str) -> &'static str {
    if data_url.starts_with("data:image/png") {
        return "png";
    }
    if data_url.starts_with("data:image/webp") {
        return "webp";
    }
    if data_url.starts_with("data:image/jpeg") || data_url.starts_with("data:image/jpg") {
        return "jpg";
    }

    let lower = fallback_name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "png"
    } else if lower.ends_with(".webp") {
        "webp"
    } else {
        "jpg"
    }
}

pub(super) const MAX_UPLOADED_IMAGE_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone)]
pub(super) struct StoredUploadedImage {
    pub(super) rel_path: String,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
}

pub(super) fn store_uploaded_image_bytes(
    db_path: &str,
    album_name: &str,
    prefix: &str,
    token: &str,
    bytes: &[u8],
    preferred_ext: Option<&str>,
) -> Result<StoredUploadedImage, String> {
    if bytes.is_empty() {
        return Err("upload bytes are empty".to_string());
    }
    if bytes.len() > MAX_UPLOADED_IMAGE_BYTES {
        return Err(format!(
            "image exceeds maximum allowed size of {} MB",
            MAX_UPLOADED_IMAGE_BYTES / (1024 * 1024)
        ));
    }

    let decoded = image::load_from_memory(bytes)
        .map_err(|_| "uploaded bytes are not a valid image".to_string())?;
    let width_px = decoded.width();
    let height_px = decoded.height();

    let detected_ext = match image::guess_format(bytes).ok() {
        Some(image::ImageFormat::Png) => Some("png"),
        Some(image::ImageFormat::Jpeg) => Some("jpg"),
        // Native PDF (StampImageSettings::prepare) only accepts PNG and JPEG,
        // so convert WebP, GIF, BMP, TIFF, ICO, etc. to PNG before saving.
        _ => None,
    };

    let (final_bytes, ext): (std::borrow::Cow<'_, [u8]>, &str) = match detected_ext {
        Some(e) => (std::borrow::Cow::Borrowed(bytes), e),
        None => {
            let mut png_buf = std::io::Cursor::new(Vec::new());
            decoded
                .write_to(&mut png_buf, image::ImageFormat::Png)
                .map_err(|e| format!("failed to convert image to PNG: {}", e))?;
            let ext = preferred_ext
                .filter(|v| matches!(*v, "png"))
                .unwrap_or("png");
            (std::borrow::Cow::Owned(png_buf.into_inner()), ext)
        }
    };

    let ts = chrono::Utc::now().format("%Y%m%d%H%M%S%3f");
    let safe_prefix = safe_filename_token(prefix);
    let safe_tok = safe_filename_token(token);
    let file_name = format!("{}_{}_{}.{}", safe_prefix, safe_tok, ts, ext);

    let album_dir = album_dir_for_ui(db_path, album_name);
    let images_dir = album_dir.join("images");
    fs::create_dir_all(&images_dir).map_err(|e| {
        format!(
            "failed to create images directory {}: {}",
            images_dir.display(),
            e
        )
    })?;

    let abs_path = images_dir.join(&file_name);
    fs::write(&abs_path, final_bytes.as_ref()).map_err(|e| {
        format!(
            "failed to write uploaded image {}: {}",
            abs_path.display(),
            e
        )
    })?;

    Ok(StoredUploadedImage {
        rel_path: format!("images/{}", file_name),
        width_px,
        height_px,
    })
}

pub(super) fn store_uploaded_image_from_data_url_with_dims(
    db_path: &str,
    album_name: &str,
    prefix: &str,
    token: &str,
    upload_data_url: &str,
    upload_filename: Option<&str>,
) -> Result<StoredUploadedImage, String> {
    let (header, payload) = upload_data_url
        .split_once(',')
        .ok_or_else(|| "upload data URL missing comma separator".to_string())?;

    if !header.contains(";base64") {
        return Err("upload data URL must be base64-encoded".to_string());
    }

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("failed to decode upload bytes: {}", e))?;

    let fallback_name = upload_filename.unwrap_or("upload.jpg");
    let preferred_ext = ext_from_data_url(upload_data_url, fallback_name);

    store_uploaded_image_bytes(
        db_path,
        album_name,
        prefix,
        token,
        &bytes,
        Some(preferred_ext),
    )
}

pub(super) fn store_uploaded_image_from_data_url(
    db_path: &str,
    album_name: &str,
    colnect_id: &str,
    upload_data_url: &str,
    upload_filename: Option<&str>,
) -> Result<String, String> {
    store_uploaded_image_from_data_url_with_dims(
        db_path,
        album_name,
        "colnect",
        colnect_id,
        upload_data_url,
        upload_filename,
    )
    .map(|stored| stored.rel_path)
}

pub(super) const MAX_REMOTE_IMAGE_REDIRECTS: usize = 5;
pub(super) const REMOTE_IMAGE_TOTAL_TIMEOUT_SECS: u64 = 25;

pub(super) fn is_disallowed_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || octets[0] == 0
                || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 64)
                || (octets[0] == 198 && (octets[1] & 0xfe) == 18)
                || (octets[0] & 0xf0) == 240
        }
        std::net::IpAddr::V6(v6) => {
            if v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ((v6.segments()[0] & 0xfe00) == 0xfc00)
                || ((v6.segments()[0] & 0xffc0) == 0xfe80)
                || (v6.segments()[0] == 0x2001 && v6.segments()[1] == 0x0db8)
            {
                return true;
            }
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_disallowed_ip(std::net::IpAddr::V4(v4));
            }
            #[allow(deprecated)]
            if let Some(v4) = v6.to_ipv4() {
                return is_disallowed_ip(std::net::IpAddr::V4(v4));
            }
            false
        }
    }
}

pub(super) fn validate_resolved_remote_addrs(addrs: &[std::net::SocketAddr]) -> Result<(), String> {
    if addrs.is_empty() {
        return Err("could not resolve remote image host".to_string());
    }
    if addrs.iter().any(|addr| is_disallowed_ip(addr.ip())) {
        return Err(
            "downloading images from hosts resolving to local or private IP addresses is not allowed"
                .to_string(),
        );
    }
    Ok(())
}

pub(super) fn validate_remote_image_url(raw_url: &str) -> Result<reqwest::Url, String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err("image URL is empty".to_string());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|e| format!("invalid image URL: {}", e))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(format!(
                "unsupported image URL scheme '{}' (only http/https allowed)",
                other
            ));
        }
    }
    let Some(host_str) = parsed.host_str() else {
        return Err("image URL is missing a host".to_string());
    };
    let unbracketed = host_str
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(host_str);
    if let Ok(ip) = unbracketed.parse::<std::net::IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err(
                "downloading images from local or private IP addresses is not allowed".to_string(),
            );
        }
    } else {
        let lower = unbracketed.to_ascii_lowercase();
        if lower == "localhost"
            || lower.ends_with(".localhost")
            || lower.ends_with(".local")
            || lower.ends_with(".internal")
        {
            return Err("downloading images from local network hosts is not allowed".to_string());
        }
    }
    Ok(parsed)
}

pub(super) struct ValidatedRemoteTarget {
    pub(super) url: reqwest::Url,
    pub(super) host: String,
    pub(super) addrs: Vec<std::net::SocketAddr>,
}

pub(super) async fn resolve_and_validate_remote_image_url(
    raw_url: &str,
) -> Result<ValidatedRemoteTarget, String> {
    let parsed = validate_remote_image_url(raw_url)?;
    let port = parsed
        .port_or_known_default()
        .ok_or_else(|| "image URL is missing a valid port".to_string())?;
    let host_str = parsed
        .host_str()
        .ok_or_else(|| "image URL is missing a host".to_string())?;
    let unbracketed = host_str
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(host_str)
        .to_string();

    let addrs = if let Ok(ip) = unbracketed.parse::<std::net::IpAddr>() {
        vec![std::net::SocketAddr::new(ip, port)]
    } else {
        tokio::net::lookup_host((unbracketed.as_str(), port))
            .await
            .map_err(|e| format!("failed to resolve image host '{}': {}", unbracketed, e))?
            .collect::<Vec<_>>()
    };

    validate_resolved_remote_addrs(&addrs)?;
    Ok(ValidatedRemoteTarget {
        url: parsed,
        host: unbracketed,
        addrs,
    })
}

pub(super) async fn fetch_remote_image_bytes_async(initial_url: String) -> Result<Vec<u8>, String> {
    let total_budget = Duration::from_secs(REMOTE_IMAGE_TOTAL_TIMEOUT_SECS);
    tokio::time::timeout(total_budget, async move {
        let mut current_url = initial_url;
        let mut resp_opt = None;

        for hop in 0..=MAX_REMOTE_IMAGE_REDIRECTS {
            let target = resolve_and_validate_remote_image_url(&current_url).await?;

            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(
                reqwest::header::USER_AGENT,
                reqwest::header::HeaderValue::from_static(
                    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36",
                ),
            );
            headers.insert(
                reqwest::header::ACCEPT,
                reqwest::header::HeaderValue::from_static(
                    "image/webp,image/apng,image/*,*/*;q=0.8",
                ),
            );
            let origin_referer = target.url.origin().ascii_serialization();
            if let Ok(ref_val) =
                reqwest::header::HeaderValue::from_str(&format!("{}/", origin_referer))
            {
                headers.insert(reqwest::header::REFERER, ref_val);
            }

            // Disable system/env proxies and automatic redirects, and pin the
            // pre-validated resolved IPs so every hop connects only to checked
            // public addresses and DNS rebinding / proxy bypass is prevented.
            let mut builder = reqwest::Client::builder()
                .no_proxy()
                .default_headers(headers)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(total_budget);
            if target.host.parse::<std::net::IpAddr>().is_err() {
                builder = builder.resolve_to_addrs(&target.host, &target.addrs);
            }
            let client = builder
                .build()
                .map_err(|e| format!("failed to create HTTP client: {}", e))?;

            let resp = client
                .get(target.url.clone())
                .send()
                .await
                .map_err(|e| format!("failed to download image from URL: {}", e))?;

            if resp.status().is_redirection() {
                if hop >= MAX_REMOTE_IMAGE_REDIRECTS {
                    return Err("too many redirects while downloading image".to_string());
                }
                let location = resp
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| "redirect response missing Location header".to_string())?;
                let next_url = target
                    .url
                    .join(location)
                    .map_err(|e| format!("invalid redirect target URL: {}", e))?;
                current_url = next_url.to_string();
                continue;
            }

            resp_opt = Some(resp);
            break;
        }

        let mut resp =
            resp_opt.ok_or_else(|| "too many redirects while downloading image".to_string())?;

        let status = resp.status();
        if !status.is_success() {
            return Err(format!(
                "remote server returned HTTP {} when downloading image (try saving the image to your computer and dropping the file instead)",
                status.as_u16()
            ));
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("failed reading image download: {}", e))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_UPLOADED_IMAGE_BYTES {
                return Err(format!(
                    "downloaded image exceeds maximum allowed size of {} MB",
                    MAX_UPLOADED_IMAGE_BYTES / (1024 * 1024)
                ));
            }
            bytes.extend_from_slice(&chunk);
        }

        Ok(bytes)
    })
    .await
    .map_err(|_| {
        format!(
            "image download timed out after {} seconds (try saving the image to your computer and dropping the file instead)",
            REMOTE_IMAGE_TOTAL_TIMEOUT_SECS
        )
    })?
}

pub(super) fn fetch_remote_image_bytes_on_worker_thread(url: String) -> Result<Vec<u8>, String> {
    // Run the HTTP fetch on a dedicated OS thread outside the caller's Tokio
    // runtime so creating/dropping a client runtime never panics inside
    // #[tokio::main] / async contexts.
    let handle = std::thread::spawn(move || -> Result<Vec<u8>, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("failed to create async runtime for image download: {}", e))?;

        rt.block_on(fetch_remote_image_bytes_async(url))
    });

    handle
        .join()
        .map_err(|_| "image download worker thread panicked".to_string())?
}

pub(super) fn download_and_store_remote_image(
    db_path: &str,
    album_name: &str,
    prefix: &str,
    token: &str,
    image_url: &str,
) -> Result<StoredUploadedImage, String> {
    let parsed_url = validate_remote_image_url(image_url)?;
    let bytes = fetch_remote_image_bytes_on_worker_thread(parsed_url.as_str().to_string())?;

    store_uploaded_image_bytes(db_path, album_name, prefix, token, &bytes, None).map_err(|_| {
        "The dropped link did not return a valid image (the website may block direct image downloads — try saving the image to your computer and dropping the file instead).".to_string()
    })
}

#[derive(Debug, Clone)]
pub(super) enum RemoteImageUploadTarget {
    Left { rowid: i64, sg_token: String },
    Right { colnect_id: String },
}

impl RemoteImageUploadTarget {
    pub(super) fn key_id(&self) -> String {
        match self {
            RemoteImageUploadTarget::Left { rowid, .. } => format!("left:{}", rowid),
            RemoteImageUploadTarget::Right { colnect_id } => format!("right:{}", colnect_id.trim()),
        }
    }

    pub(super) fn side_str(&self) -> &'static str {
        match self {
            RemoteImageUploadTarget::Left { .. } => "left",
            RemoteImageUploadTarget::Right { .. } => "right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct ImageUploadTargetKey {
    pub(super) db_path: String,
    pub(super) album_name: String,
    pub(super) target_id: String,
}

impl ImageUploadTargetKey {
    pub(super) fn new(db_path: &str, album_name: &str, target: &RemoteImageUploadTarget) -> Self {
        Self {
            db_path: db_path.trim().to_string(),
            album_name: album_name.trim().to_string(),
            target_id: target.key_id(),
        }
    }
}

pub(super) enum RemoteImageJobState {
    Running,
    Finished {
        finished_at: std::time::Instant,
        result: Result<StoredUploadedImage, String>,
    },
}

pub(super) struct RemoteImageJobRecord {
    pub(super) db_path: String,
    pub(super) album_name: String,
    pub(super) target: RemoteImageUploadTarget,
    pub(super) generation: u64,
    pub(super) state: RemoteImageJobState,
}

#[derive(Default)]
pub(super) struct RemoteImageJobRegistry {
    pub(super) jobs: HashMap<String, RemoteImageJobRecord>,
    pub(super) generations: HashMap<ImageUploadTargetKey, u64>,
}

impl RemoteImageJobRegistry {
    pub(super) fn bump_generation(&mut self, key: ImageUploadTargetKey) -> u64 {
        let entry = self.generations.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry
    }

    pub(super) fn prune_old_finished(&mut self) {
        let now = std::time::Instant::now();
        self.jobs.retain(|_, rec| match &rec.state {
            RemoteImageJobState::Running => true,
            RemoteImageJobState::Finished { finished_at, .. } => {
                now.saturating_duration_since(*finished_at) < Duration::from_secs(300)
            }
        });
    }
}

pub(super) enum RemoteImageJobPoll {
    Pending {
        side: &'static str,
    },
    Completed {
        target: RemoteImageUploadTarget,
        result: Result<StoredUploadedImage, String>,
    },
    AlbumMismatch,
    NotFound,
}

pub(super) fn remote_image_registry() -> &'static Mutex<RemoteImageJobRegistry> {
    static REGISTRY: OnceLock<Mutex<RemoteImageJobRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(RemoteImageJobRegistry::default()))
}

pub(super) fn persist_uploaded_image_to_db(
    conn: &Connection,
    target: &RemoteImageUploadTarget,
    stored: &StoredUploadedImage,
) -> Result<(), String> {
    match target {
        RemoteImageUploadTarget::Left { rowid, .. } => conn
            .execute(
                "UPDATE stamps
                 SET image_path = ?1,
                     image_width_px = CASE WHEN ?2 > 0 THEN ?2 ELSE NULL END,
                     image_height_px = CASE WHEN ?3 > 0 THEN ?3 ELSE NULL END
                 WHERE rowid = ?4",
                params![
                    stored.rel_path,
                    stored.width_px as i64,
                    stored.height_px as i64,
                    rowid
                ],
            )
            .map(|_| ())
            .map_err(|e| format!("failed updating base stamp image for row {}: {}", rowid, e)),
        RemoteImageUploadTarget::Right { colnect_id } => conn
            .execute(
                "UPDATE colnect_stamps SET image_path = ?1 WHERE COALESCE(colnect_id, '') = ?2",
                params![&stored.rel_path, colnect_id],
            )
            .map(|_| ())
            .map_err(|e| {
                format!(
                    "failed saving image for Colnect candidate {}: {}",
                    colnect_id, e
                )
            }),
    }
}

pub(super) fn bump_image_upload_generation_for_left(db_path: &str, album_name: &str, rowid: i64) {
    if let Ok(mut guard) = remote_image_registry().lock() {
        let key = ImageUploadTargetKey {
            db_path: db_path.trim().to_string(),
            album_name: album_name.trim().to_string(),
            target_id: format!("left:{}", rowid),
        };
        guard.bump_generation(key);
    }
}

pub(super) fn commit_sync_uploaded_image(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    target: &RemoteImageUploadTarget,
    stored: &StoredUploadedImage,
) -> Result<(), String> {
    let mut guard = remote_image_registry()
        .lock()
        .map_err(|_| "image upload queue lock poisoned".to_string())?;
    let key = ImageUploadTargetKey::new(db_path, album_name, target);
    guard.bump_generation(key);
    persist_uploaded_image_to_db(conn, target, stored)
}

pub(super) fn register_remote_image_upload_job(
    target: RemoteImageUploadTarget,
    db_path: &str,
    album_name: &str,
) -> Result<String, String> {
    let job_id = uuid::Uuid::new_v4().to_string();
    let mut guard = remote_image_registry()
        .lock()
        .map_err(|_| "image upload queue lock poisoned".to_string())?;
    guard.prune_old_finished();
    let key = ImageUploadTargetKey::new(db_path, album_name, &target);
    let generation = guard.bump_generation(key);
    guard.jobs.insert(
        job_id.clone(),
        RemoteImageJobRecord {
            db_path: db_path.trim().to_string(),
            album_name: album_name.trim().to_string(),
            target,
            generation,
            state: RemoteImageJobState::Running,
        },
    );
    Ok(job_id)
}

pub(super) fn finalize_remote_image_job_result(
    job_id: &str,
    result: Result<StoredUploadedImage, String>,
) {
    let Ok(mut guard) = remote_image_registry().lock() else {
        return;
    };
    let Some((db_path, album_name, target, generation)) = guard.jobs.get(job_id).map(|rec| {
        (
            rec.db_path.clone(),
            rec.album_name.clone(),
            rec.target.clone(),
            rec.generation,
        )
    }) else {
        return;
    };

    let key = ImageUploadTargetKey::new(&db_path, &album_name, &target);
    let is_current = guard.generations.get(&key).copied() == Some(generation);

    let final_result = match result {
        Ok(stored) => {
            if !is_current {
                let stale_abs = album_dir_for_ui(&db_path, &album_name).join(&stored.rel_path);
                let _ = std::fs::remove_file(stale_abs);
                Err("Image upload was superseded by a newer image for this stamp.".to_string())
            } else {
                match Connection::open(&db_path) {
                    Ok(worker_conn) => {
                        let _ = worker_conn.busy_timeout(Duration::from_secs(5));
                        match persist_uploaded_image_to_db(&worker_conn, &target, &stored) {
                            Ok(()) => Ok(stored),
                            Err(e) => {
                                let orphan_abs =
                                    album_dir_for_ui(&db_path, &album_name).join(&stored.rel_path);
                                let _ = std::fs::remove_file(orphan_abs);
                                Err(e)
                            }
                        }
                    }
                    Err(e) => {
                        let orphan_abs =
                            album_dir_for_ui(&db_path, &album_name).join(&stored.rel_path);
                        let _ = std::fs::remove_file(orphan_abs);
                        Err(format!(
                            "failed opening album database to attach image: {}",
                            e
                        ))
                    }
                }
            }
        }
        Err(e) => Err(e),
    };

    if let Some(rec) = guard.jobs.get_mut(job_id) {
        rec.state = RemoteImageJobState::Finished {
            finished_at: std::time::Instant::now(),
            result: final_result,
        };
    }
}

pub(super) fn start_remote_image_upload_job(
    target: RemoteImageUploadTarget,
    db_path: &str,
    album_name: &str,
    image_url: &str,
) -> Result<String, String> {
    let parsed_url = validate_remote_image_url(image_url)?;
    let (prefix, token) = match &target {
        RemoteImageUploadTarget::Left { sg_token, .. } => ("left".to_string(), sg_token.clone()),
        RemoteImageUploadTarget::Right { colnect_id } => {
            ("colnect".to_string(), colnect_id.clone())
        }
    };

    let job_id = register_remote_image_upload_job(target, db_path, album_name)?;
    let worker_job_id = job_id.clone();
    let db_path = db_path.to_string();
    let album_name = album_name.to_string();
    let url_str = parsed_url.as_str().to_string();
    std::thread::spawn(move || {
        let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            download_and_store_remote_image(&db_path, &album_name, &prefix, &token, &url_str)
        })) {
            Ok(res) => res,
            Err(_) => Err("image download worker panicked".to_string()),
        };
        finalize_remote_image_job_result(&worker_job_id, result);
    });

    Ok(job_id)
}

pub(super) fn poll_remote_image_upload_job(
    job_id: &str,
    db_path: &str,
    album_name: &str,
) -> RemoteImageJobPoll {
    let Ok(mut guard) = remote_image_registry().lock() else {
        return RemoteImageJobPoll::NotFound;
    };
    let Some(rec) = guard.jobs.get(job_id) else {
        return RemoteImageJobPoll::NotFound;
    };
    if rec.db_path != db_path.trim() || rec.album_name != album_name.trim() {
        return RemoteImageJobPoll::AlbumMismatch;
    }
    if !matches!(rec.state, RemoteImageJobState::Finished { .. }) {
        return RemoteImageJobPoll::Pending {
            side: rec.target.side_str(),
        };
    }
    match guard.jobs.remove(job_id) {
        Some(RemoteImageJobRecord {
            target,
            state: RemoteImageJobState::Finished { result, .. },
            ..
        }) => RemoteImageJobPoll::Completed { target, result },
        _ => RemoteImageJobPoll::NotFound,
    }
}

pub(super) fn validate_and_resolve_existing_album_image(
    db_path: &str,
    album_name: &str,
    source_image_path: &str,
) -> Result<StoredUploadedImage, String> {
    let normalized = source_image_path.trim().replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.contains("..")
        || !normalized.starts_with("images/")
    {
        return Err("source image path must be a valid relative path inside images/".to_string());
    }

    if !http_handlers::is_allowed_image_file(Path::new(&normalized)) {
        return Err("source image path is not an allowed image file".to_string());
    }

    let album_dir = album_dir_for_ui(db_path, album_name);
    let images_dir = album_dir.join("images");
    let abs_path = album_dir.join(&normalized);
    if !abs_path.is_file() {
        return Err(format!("source image file not found: {}", normalized));
    }
    if let (Ok(canon_images), Ok(canon_file)) = (images_dir.canonicalize(), abs_path.canonicalize())
        && !canon_file.starts_with(&canon_images)
    {
        return Err("source image path escapes album images/ directory".to_string());
    }
    let (width_px, height_px) = image::image_dimensions(&abs_path).unwrap_or((0, 0));
    Ok(StoredUploadedImage {
        rel_path: normalized,
        width_px,
        height_px,
    })
}

pub(super) struct DroppedImageInput<'a> {
    pub(super) db_path: &'a str,
    pub(super) album_name: &'a str,
    pub(super) prefix: &'a str,
    pub(super) token: &'a str,
    pub(super) upload_data_url: Option<&'a str>,
    pub(super) upload_filename: Option<&'a str>,
    pub(super) image_url: Option<&'a str>,
    pub(super) source_image_path: Option<&'a str>,
}

pub(super) fn ingest_dropped_image(
    input: DroppedImageInput<'_>,
) -> Result<StoredUploadedImage, String> {
    if let Some(src_path) = input
        .source_image_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return validate_and_resolve_existing_album_image(
            input.db_path,
            input.album_name,
            src_path,
        );
    }
    if let Some(data_url) = input
        .upload_data_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return store_uploaded_image_from_data_url_with_dims(
            input.db_path,
            input.album_name,
            input.prefix,
            input.token,
            data_url,
            input.upload_filename,
        );
    }
    if let Some(url) = input.image_url.map(str::trim).filter(|s| !s.is_empty()) {
        return download_and_store_remote_image(
            input.db_path,
            input.album_name,
            input.prefix,
            input.token,
            url,
        );
    }
    Err("no image file, URL, or source image path provided".to_string())
}
