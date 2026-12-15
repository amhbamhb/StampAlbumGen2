use super::*;

pub(super) static CONFIG_FILE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub(crate) fn lock_config_file() -> std::sync::MutexGuard<'static, ()> {
    CONFIG_FILE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn find_global_config_path() -> Option<std::path::PathBuf> {
    // Search up from cwd, then from exe location — mirrors load_config() logic.
    let mut search_dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..8 {
            search_dirs.push(dir.join("config.toml"));
            if !dir.pop() {
                break;
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(mut dir) = exe.parent()
    {
        for _ in 0..8 {
            search_dirs.push(dir.join("config.toml"));
            match dir.parent() {
                Some(p) => dir = p,
                None => break,
            }
        }
    }
    search_dirs.into_iter().find(|p| p.exists())
}

pub(super) fn save_runtime_string_setting_to_path_unlocked(
    config_path: &Path,
    key: &str,
    value: Option<&str>,
) -> Result<(), String> {
    let content = fs::read_to_string(config_path)
        .map_err(|e| format!("failed to read {}: {}", config_path.display(), e))?;
    let mut root_table = toml::from_str::<toml::Table>(&content)
        .map_err(|e| format!("invalid TOML in {}: {}", config_path.display(), e))?;

    let runtime_entry = root_table
        .entry("runtime")
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    if !runtime_entry.is_table() {
        return Err("config runtime section is not a table".to_string());
    }

    let runtime_tbl = runtime_entry
        .as_table_mut()
        .ok_or_else(|| "failed to access runtime table".to_string())?;
    let normalized = value.map(str::trim).unwrap_or("");
    runtime_tbl.insert(key.to_string(), toml::Value::String(normalized.to_string()));

    let rendered = toml::to_string_pretty(&root_table)
        .map_err(|e| format!("failed to render updated config TOML: {}", e))?;
    fs::write(config_path, rendered)
        .map_err(|e| format!("failed to write {}: {}", config_path.display(), e))?;
    Ok(())
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn save_runtime_string_setting_to_path(
    config_path: &Path,
    key: &str,
    value: Option<&str>,
) -> Result<(), String> {
    let _guard = lock_config_file();
    save_runtime_string_setting_to_path_unlocked(config_path, key, value)
}

pub(super) fn save_runtime_string_setting(key: &str, value: Option<&str>) -> Result<(), String> {
    let _guard = lock_config_file();
    ensure_runtime_startup_files()?;
    let config_path =
        find_global_config_path().ok_or_else(|| "could not locate config.toml".to_string())?;
    save_runtime_string_setting_to_path_unlocked(&config_path, key, value)
}

pub(super) fn ensure_runtime_startup_files() -> Result<(), String> {
    crate::config::ensure_config_and_template_files(
        "config.toml",
        "config_template.toml",
        "StampAlbumGenerator2HelpManual.pdf",
    )
    .map_err(|e| format!("failed to initialize startup config files: {}", e))
}

pub(super) fn is_directory_empty(path: &Path) -> Result<bool, String> {
    let mut entries =
        fs::read_dir(path).map_err(|e| format!("failed to read {}: {}", path.display(), e))?;
    Ok(entries.next().is_none())
}

#[derive(Debug, Serialize)]
pub struct SiteAccountDetail {
    pub configured: bool,
    pub username: String,
    pub has_password: bool,
    pub register_url: String,
}

#[derive(Debug, Serialize)]
pub struct AccountAuthStatusResponse {
    pub ok: bool,
    pub stampworld: SiteAccountDetail,
    pub colnect: SiteAccountDetail,
}

#[derive(Debug, Deserialize)]
pub struct SaveSiteCredentialsRequest {
    #[serde(default)]
    pub stampworld_username: Option<String>,
    #[serde(default)]
    pub stampworld_password: Option<String>,
    #[serde(default)]
    pub colnect_username: Option<String>,
    #[serde(default)]
    pub colnect_password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SaveSiteCredentialsResponse {
    pub ok: bool,
    pub message: String,
}

pub fn get_account_auth_status() -> AccountAuthStatusResponse {
    let cfg = crate::config::load_config("config.toml");
    account_auth_status_from_config(&cfg)
}

pub(super) fn account_auth_status_from_config(
    cfg: &crate::config::Config,
) -> AccountAuthStatusResponse {
    let sw_user = cfg.effective_stampworld_username().unwrap_or_default();
    let sw_pass = cfg.effective_stampworld_password().unwrap_or_default();
    let col_user = cfg.effective_colnect_username().unwrap_or_default();
    let col_pass = cfg.effective_colnect_password().unwrap_or_default();

    AccountAuthStatusResponse {
        ok: true,
        stampworld: SiteAccountDetail {
            configured: !sw_user.trim().is_empty() && !sw_pass.trim().is_empty(),
            username: sw_user,
            has_password: !sw_pass.trim().is_empty(),
            register_url: "https://www.stampworld.com/en/profiles/register/".to_string(),
        },
        colnect: SiteAccountDetail {
            configured: !col_user.trim().is_empty() && !col_pass.trim().is_empty(),
            username: col_user,
            has_password: !col_pass.trim().is_empty(),
            register_url: "https://colnect.com/en/account/create".to_string(),
        },
    }
}

pub fn save_site_credentials(
    stampworld_user: Option<&str>,
    stampworld_pass: Option<&str>,
    colnect_user: Option<&str>,
    colnect_pass: Option<&str>,
) -> Result<(), String> {
    let _guard = lock_config_file();
    ensure_runtime_startup_files()?;
    let config_path =
        find_global_config_path().ok_or_else(|| "could not locate config.toml".to_string())?;
    save_site_credentials_to_path_unlocked(
        &config_path,
        stampworld_user,
        stampworld_pass,
        colnect_user,
        colnect_pass,
    )
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn save_site_credentials_to_path(
    config_path: &Path,
    stampworld_user: Option<&str>,
    stampworld_pass: Option<&str>,
    colnect_user: Option<&str>,
    colnect_pass: Option<&str>,
) -> Result<(), String> {
    let _guard = lock_config_file();
    save_site_credentials_to_path_unlocked(
        config_path,
        stampworld_user,
        stampworld_pass,
        colnect_user,
        colnect_pass,
    )
}

pub(super) fn save_site_credentials_to_path_unlocked(
    config_path: &Path,
    stampworld_user: Option<&str>,
    stampworld_pass: Option<&str>,
    colnect_user: Option<&str>,
    colnect_pass: Option<&str>,
) -> Result<(), String> {
    let content = fs::read_to_string(config_path)
        .map_err(|e| format!("failed to read {}: {}", config_path.display(), e))?;
    let mut root_table = toml::from_str::<toml::Table>(&content)
        .map_err(|e| format!("invalid TOML in {}: {}", config_path.display(), e))?;

    if let Some(user) = stampworld_user {
        let sw_tbl = root_table
            .entry("stampworld")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "stampworld config section is not a table".to_string())?;
        sw_tbl.insert(
            "username".to_string(),
            toml::Value::String(user.trim().to_string()),
        );
    }
    if let Some(pass) = stampworld_pass.filter(|pass| !pass.is_empty()) {
        let sw_tbl = root_table
            .entry("stampworld")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "stampworld config section is not a table".to_string())?;
        sw_tbl.insert(
            "password".to_string(),
            toml::Value::String(pass.to_string()),
        );
    }

    if let Some(user) = colnect_user {
        let col_tbl = root_table
            .entry("colnect")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "colnect config section is not a table".to_string())?;
        col_tbl.insert(
            "username".to_string(),
            toml::Value::String(user.trim().to_string()),
        );
    }
    if let Some(pass) = colnect_pass.filter(|pass| !pass.is_empty()) {
        let col_tbl = root_table
            .entry("colnect")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "colnect config section is not a table".to_string())?;
        col_tbl.insert(
            "password".to_string(),
            toml::Value::String(pass.to_string()),
        );
    }

    let rendered = toml::to_string_pretty(&root_table)
        .map_err(|e| format!("failed to render updated config TOML: {}", e))?;
    fs::write(config_path, rendered)
        .map_err(|e| format!("failed to write {}: {}", config_path.display(), e))?;
    Ok(())
}

pub(super) fn save_runtime_albumeasy_cli_path(cli_path: &str) -> Result<(), String> {
    let path = cli_path.trim();
    if path.is_empty() {
        return Err("AlbumEasy CLI path cannot be empty".to_string());
    }

    save_runtime_string_setting("albumeasy_cli_path", Some(path))
}

pub(super) fn save_runtime_bootstrap_albums_root_path(path: Option<&str>) -> Result<(), String> {
    save_runtime_string_setting("bootstrap_albums_root_path", path)
}
