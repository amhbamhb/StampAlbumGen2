use std::path::{Path, PathBuf};

pub(super) fn looks_like_runtime_root(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    path.join("config.toml").exists()
        || path.join("Albums").is_dir()
        || path.join("assets").is_dir()
}

fn allow_ancestor_runtime_root_search() -> bool {
    std::env::var("STAMP_ALBUM_ALLOW_ANCESTOR_RUNTIME_ROOT")
        .map(|v| {
            let t = v.trim();
            t.eq_ignore_ascii_case("1") || t.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

fn runtime_root_from_executable_path(exe_path: &Path) -> Option<PathBuf> {
    let exe_dir = exe_path.parent()?;
    if looks_like_runtime_root(exe_dir) {
        return Some(exe_dir.to_path_buf());
    }

    if !allow_ancestor_runtime_root_search() {
        return None;
    }

    let mut candidate = exe_dir.parent();
    for _ in 0..6 {
        let dir = candidate?;
        if looks_like_runtime_root(dir) {
            return Some(dir.to_path_buf());
        }
        candidate = dir.parent();
    }

    None
}

pub(super) fn find_runtime_root_from(current_dir: &Path, exe_path: &Path) -> Option<PathBuf> {
    if looks_like_runtime_root(current_dir) {
        return None;
    }

    // Prefer executable-adjacent runtime for portable/single-binary usage,
    // with optional ancestor search when enabled via env var.
    runtime_root_from_executable_path(exe_path)
}

fn fallback_runtime_root_from(exe_path: &Path) -> Option<PathBuf> {
    // First-start/portable behavior: if no markers are found yet, anchor runtime
    // paths to the executable directory so config/logs are consistent regardless
    // of launch origin (terminal, menu, file explorer).
    exe_path.parent().map(|p| p.to_path_buf())
}

pub fn align_process_working_dir_to_runtime_layout() -> std::io::Result<Option<PathBuf>> {
    let current_dir = std::env::current_dir()?;
    let exe_path = std::env::current_exe()?;

    if looks_like_runtime_root(&current_dir) {
        // When an external/portable executable is launched from a different
        // runtime-like directory (for example the workspace root), prefer the
        // executable-adjacent runtime tree. For dev builds under the workspace,
        // the executable remains inside the current runtime root, so keep cwd.
        if let Some(exe_runtime_root) = runtime_root_from_executable_path(&exe_path)
            && exe_runtime_root != current_dir
            && !exe_path.starts_with(&current_dir)
        {
            std::env::set_current_dir(&exe_runtime_root)?;
            return Ok(Some(exe_runtime_root));
        }
        return Ok(None);
    }

    let target_dir = find_runtime_root_from(&current_dir, &exe_path)
        .or_else(|| fallback_runtime_root_from(&exe_path));

    let Some(target_dir) = target_dir else {
        return Ok(None);
    };

    if current_dir == target_dir {
        return Ok(None);
    }

    std::env::set_current_dir(&target_dir)?;
    Ok(Some(target_dir))
}
