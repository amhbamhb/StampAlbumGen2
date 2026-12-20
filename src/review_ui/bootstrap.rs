use super::*;

pub(super) static BOOTSTRAP_ALBUMS_ROOT_OVERRIDE: OnceLock<Mutex<Option<PathBuf>>> =
    OnceLock::new();

pub(super) fn bootstrap_albums_root_override() -> &'static Mutex<Option<PathBuf>> {
    BOOTSTRAP_ALBUMS_ROOT_OVERRIDE.get_or_init(|| Mutex::new(None))
}

pub(super) fn is_colnect_csv_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".csv")
        && (lower.contains("colnect") || lower.starts_with("en_stamps_csv_list_countr"))
}

pub(super) fn count_colnect_csv_files_rec(root: &Path) -> usize {
    count_import_files_rec(root, is_colnect_csv_file)
}

pub(super) fn is_stampworld_import_file(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "pdf" | "html" | "htm"))
}

pub(super) fn count_import_files_rec(root: &Path, accepts: fn(&Path) -> bool) -> usize {
    if !root.exists() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };

    let mut count = 0usize;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            count += count_import_files_rec(&p, accepts);
        } else if accepts(&p) {
            count += 1;
        }
    }
    count
}

pub(super) fn count_colnect_candidates_in_db(db_path: &Path) -> usize {
    let Ok(conn) = Connection::open(db_path) else {
        return 0;
    };
    let has_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='colnect_stamps'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_table <= 0 {
        return 0;
    }
    conn.query_row(
        "SELECT COUNT(*) FROM colnect_stamps WHERE COALESCE(is_deleted, 0) = 0",
        [],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0)
    .max(0) as usize
}

pub(super) fn scan_bootstrap_countries() -> Vec<BootstrapCountryInfo> {
    let Some(albums_root) = resolve_bootstrap_albums_root() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&albums_root) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(slug) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let db_path = dir.join(format!("{}.db", slug));
        if !db_path.exists() {
            continue;
        }
        match Connection::open_with_flags(&db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| e.to_string())
            .and_then(|conn| crate::external_album::is_imported(&conn))
        {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                log_runtime_event(&format!("Album discovery: {}: {error}", db_path.display()));
                continue;
            }
        }

        let country = slug.replace('-', " ");
        let colnect_dir = dir.join("colnect");
        let stampworld_dir = dir.join("stampworld");
        let colnect_file_count = count_colnect_csv_files_rec(&colnect_dir);
        let stampworld_file_count =
            count_import_files_rec(&stampworld_dir, is_stampworld_import_file);
        let colnect_candidate_count = count_colnect_candidates_in_db(&db_path);
        out.push(BootstrapCountryInfo {
            country,
            db_path: db_path.to_string_lossy().to_string(),
            colnect_file_count,
            colnect_candidate_count,
            colnect_dir: colnect_dir.to_string_lossy().to_string(),
            stampworld_file_count,
            stampworld_dir: stampworld_dir.to_string_lossy().to_string(),
        });
    }

    out.sort_by_key(|a| a.country.to_lowercase());
    out
}

pub(super) fn bundled_placeholder_jpg() -> &'static [u8] {
    include_bytes!("../../assets/new/stampplaceholder.jpg")
}

pub(super) fn create_bootstrap_country_or_theme(
    req: &BootstrapCreateCountryRequest,
) -> Result<BootstrapCreateCountryResponse, String> {
    let raw_name = req.name.trim();
    if raw_name.is_empty() {
        return Err("Country or theme name cannot be empty.".to_string());
    }

    if raw_name.chars().any(|c| {
        matches!(
            c,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'..='\x1f'
        )
    }) || raw_name.contains("..")
    {
        return Err(
            "Name contains invalid characters (/ \\ : * ? \" < > | or control characters)"
                .to_string(),
        );
    }

    let upper_name = raw_name.to_ascii_uppercase();
    if matches!(
        upper_name.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return Err("Name is a reserved system device name.".to_string());
    }

    let albums_root = resolve_bootstrap_albums_root()
        .ok_or_else(|| "Albums root directory could not be resolved.".to_string())?;

    let slug = raw_name.replace(' ', "-");
    let country_dir = albums_root.join(&slug);
    let colnect_dir = country_dir.join("colnect");
    let images_dir = country_dir.join("images");
    let db_path = country_dir.join(format!("{}.db", slug));

    fs::create_dir_all(&country_dir).map_err(|e| {
        format!(
            "Failed to create country directory {}: {}",
            country_dir.display(),
            e
        )
    })?;
    fs::create_dir_all(&colnect_dir).map_err(|e| {
        format!(
            "Failed to create colnect directory {}: {}",
            colnect_dir.display(),
            e
        )
    })?;
    fs::create_dir_all(&images_dir).map_err(|e| {
        format!(
            "Failed to create images directory {}: {}",
            images_dir.display(),
            e
        )
    })?;

    let db_path_str = db_path.to_string_lossy().to_string();
    let was_new = !db_path.exists();
    let conn = crate::db_utils::init_db(&db_path_str)
        .map_err(|e| format!("Failed to initialize database {}: {}", db_path.display(), e))?;

    if was_new {
        log_runtime_event(&format!(
            "Bootstrap: created new country/theme '{}' at {} with initialized database",
            raw_name,
            country_dir.display()
        ));
    } else {
        log_runtime_event(&format!(
            "Bootstrap: country/theme '{}' already exists at {}",
            raw_name,
            country_dir.display()
        ));
    }

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |row| row.get(0))
        .unwrap_or(0);
    if count == 0 {
        let placeholder_path = images_dir.join("placeholder.jpg");
        if !placeholder_path.exists() {
            match fs::write(&placeholder_path, bundled_placeholder_jpg()) {
                Ok(()) => {}
                Err(e) => {
                    log_runtime_event(&format!(
                        "Bootstrap: warning: failed to write starter placeholder image {}: {}",
                        placeholder_path.display(),
                        e
                    ));
                }
            }
        }
        if let Err(e) = conn.execute(
            "INSERT INTO stamps (
                country, sg_number, catalog_code, year, series, description, image_path
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                raw_name,
                "1",
                "sg",
                2026,
                "Starter Placeholder",
                "Starter placeholder stamp — delete or edit after adding/matching records.",
                "images/placeholder.jpg",
            ],
        ) {
            log_runtime_event(&format!(
                "Bootstrap: warning: failed to insert starter placeholder stamp: {}",
                e
            ));
        } else {
            log_runtime_event(&format!(
                "Bootstrap: seeded starter placeholder stamp and image for '{}'",
                raw_name
            ));
        }
    }

    let display_country = slug.replace('-', " ");
    // New countries and themes always start in .stampalbum-only (native_pdf) mode.
    if let Err(err) = pin_album_pdf_renderer_native(
        &country_dir,
        &display_country,
        "config.toml",
        "config_template.toml",
        "StampAlbumGenerator2HelpManual.pdf",
    ) {
        log_runtime_event(&format!(
            "Bootstrap: warning: could not pin native_pdf renderer for '{}': {}",
            display_country, err
        ));
    }
    Ok(BootstrapCreateCountryResponse {
        ok: true,
        message: format!("Country/Theme '{}' is ready.", display_country),
        country: Some(display_country),
        db_path: Some(db_path_str),
    })
}

pub(super) fn current_bootstrap_albums_root() -> Option<String> {
    resolve_bootstrap_albums_root().map(|p| p.to_string_lossy().to_string())
}

pub(super) fn set_bootstrap_albums_root_override(path: &str) -> Result<Option<String>, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        save_runtime_bootstrap_albums_root_path(None)?;
        {
            let mut guard = bootstrap_albums_root_override()
                .lock()
                .map_err(|_| "failed to lock albums root override state".to_string())?;
            *guard = None;
        }
        return Ok(current_bootstrap_albums_root());
    }

    let candidate = PathBuf::from(trimmed);
    let resolved = if let Some(path) = normalize_albums_root_candidate(&candidate) {
        path
    } else if candidate.exists() && candidate.is_dir() && is_directory_empty(&candidate)? {
        // For a brand-new empty folder, create an Albums root inside it so
        // startup behavior matches first-run expectations.
        candidate.join("Albums")
    } else {
        return Err(
            "Path must point to an Albums directory, a folder containing Albums, or an empty folder"
                .to_string(),
        );
    };

    if !resolved.exists() {
        fs::create_dir_all(&resolved)
            .map_err(|e| format!("failed to create Albums root {}: {}", resolved.display(), e))?;
    }

    if !resolved.exists() || !resolved.is_dir() {
        return Err(format!(
            "Albums path does not exist or is not a directory: {}",
            resolved.display()
        ));
    }

    save_runtime_bootstrap_albums_root_path(Some(&resolved.to_string_lossy()))?;

    let mut guard = bootstrap_albums_root_override()
        .lock()
        .map_err(|_| "failed to lock albums root override state".to_string())?;
    *guard = Some(resolved.clone());
    Ok(Some(resolved.to_string_lossy().to_string()))
}

pub(super) fn resolve_bootstrap_albums_root() -> Option<PathBuf> {
    if let Ok(guard) = bootstrap_albums_root_override().lock()
        && let Some(path) = guard.as_ref()
        && path.exists()
        && path.is_dir()
    {
        return Some(path.clone());
    }

    if let Some(persisted) = crate::config::load_config("config.toml")
        .effective_bootstrap_albums_root_path()
        .map(PathBuf::from)
        && let Some(albums_dir) = normalize_albums_root_candidate(&persisted)
    {
        if let Ok(mut guard) = bootstrap_albums_root_override().lock() {
            *guard = Some(albums_dir.clone());
        }
        return Some(albums_dir);
    }

    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..8 {
            if let Some(albums_dir) = normalize_albums_root_candidate(&dir) {
                return Some(albums_dir);
            }
            if !dir.pop() {
                break;
            }
        }
    }

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(mut dir) = exe_path.parent().map(|p| p.to_path_buf())
    {
        for _ in 0..8 {
            if let Some(albums_dir) = normalize_albums_root_candidate(&dir) {
                return Some(albums_dir);
            }
            if !dir.pop() {
                break;
            }
        }
    }

    None
}

pub(super) fn normalize_albums_root_candidate(path: &Path) -> Option<PathBuf> {
    if !path.exists() || !path.is_dir() {
        return None;
    }

    let direct = path.join("Albums");
    if direct.exists() && direct.is_dir() {
        return Some(direct);
    }

    if path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|name| name.eq_ignore_ascii_case("albums"))
        .unwrap_or(false)
    {
        return Some(path.to_path_buf());
    }

    None
}
