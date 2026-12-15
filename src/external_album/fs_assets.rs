//! Portable slug validation, safe path checks, SHA-256 checksums, directory inventory,
//! asset verification, and uploaded-asset copying for external AlbumEasy layouts.

use super::{LayoutCommand, LayoutPage, Result, err, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub(super) fn slug(name: &str) -> Result<String> {
    let slug = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    validate_slug(&slug)?;
    Ok(slug)
}

pub(super) fn validate_slug(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 80
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || windows_reserved(name)
    {
        return Err(
            "Album name must be a nonempty portable folder slug (maximum 80 characters)".into(),
        );
    }
    Ok(())
}

fn windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

pub(super) fn relative(value: &str) -> Result<PathBuf> {
    if value.is_empty() || value.contains('\0') || value.contains(':') {
        return Err(format!("Unsafe relative path: {value:?}"));
    }
    // Interpret both separators on both platforms, including Windows drive/UNC paths.
    let normalized = value.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(format!("Unsafe relative path: {value:?}"));
    }
    Ok(path.to_owned())
}

pub(super) fn portable_path(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("Non-UTF-8 path: {}", path.display()))?;
    Ok(text.replace('\\', "/"))
}

pub(super) fn no_links(path: &Path) -> Result<()> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| err("Resolve current directory", e))?
            .join(path)
    };
    for ancestor in absolute.ancestors() {
        if fs::symlink_metadata(ancestor)
            .map_err(|e| err(&format!("Inspect path {}", ancestor.display()), e))?
            .file_type()
            .is_symlink()
        {
            return Err(format!("Symlinks are not allowed: {}", ancestor.display()));
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(super) struct Inventory {
    pub directories: Vec<PathBuf>,
    pub files: Vec<(PathBuf, u64, Option<String>)>,
}

pub(super) fn digest(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| err("Open asset for checksum", e))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|e| err("Read asset checksum", e))?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(super) fn layout_hash(layout: &str) -> String {
    Sha256::digest(layout.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn inventory(source: &Path) -> Result<Inventory> {
    scan_inventory(source, true)
}

pub(super) fn scan_inventory(source: &Path, checksum: bool) -> Result<Inventory> {
    let source = source
        .canonicalize()
        .map_err(|e| err("Resolve selected source directory", e))?;
    let source = source.as_path();
    if !source.is_dir() {
        return Err("Source must be a directory".into());
    }
    let mut result = Inventory {
        directories: Vec::new(),
        files: Vec::new(),
    };
    let mut pending = vec![PathBuf::new()];
    let mut names = HashSet::new();
    while let Some(directory) = pending.pop() {
        for entry in
            fs::read_dir(source.join(&directory)).map_err(|e| err("Read source directory", e))?
        {
            let entry = entry.map_err(|e| err("Read source entry", e))?;
            let path = directory.join(entry.file_name());
            let text = portable_path(&path)?;
            let filename = entry.file_name();
            let filename = filename
                .to_str()
                .ok_or("Non-UTF-8 filenames are not portable")?;
            if filename.ends_with(['.', ' '])
                || filename
                    .chars()
                    .any(|c| c.is_control() || "<>:\"\\|?*".contains(c))
                || windows_reserved(filename)
                || !names.insert(text.to_lowercase())
            {
                return Err(format!("Nonportable filename or case collision: {text}"));
            }
            let metadata =
                fs::symlink_metadata(entry.path()).map_err(|e| err("Inspect source entry", e))?;
            if metadata.is_dir() {
                result.directories.push(path.clone());
                pending.push(path);
            } else if metadata.is_file() {
                result.files.push((
                    path,
                    metadata.len(),
                    if checksum {
                        Some(digest(&entry.path())?)
                    } else {
                        None
                    },
                ));
            } else {
                return Err(format!(
                    "Symlinks and special files are not allowed: {text}"
                ));
            }
        }
    }
    result.directories.sort();
    result.files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(result)
}

pub(super) fn entry_relative(source: &Path, entry: &Path) -> Result<PathBuf> {
    let candidate = if entry.is_absolute() {
        entry
            .strip_prefix(source)
            .map_err(|_| "Entry TXT must be within the source folder")?
            .to_owned()
    } else {
        relative(&portable_path(entry)?)?
    };
    relative(&portable_path(&candidate)?)?;
    if !candidate
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("stampalbum"))
    {
        return Err("Entry must be an AlbumEasy .txt or Native .stampalbum file".into());
    }
    Ok(candidate)
}

pub(super) fn asset_errors(
    base: &Path,
    globals: &[LayoutCommand],
    pages: &[LayoutPage],
) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    let mut checked = HashMap::new();
    for command in globals.iter().chain(pages.iter().flat_map(|p| &p.commands)) {
        if command.name == "STAMP_ADD_IMG" {
            if command.args.len() < 3 {
                continue;
            }
            let path = relative(&command.args[2].value)?;
            let is_file = if let Some(&exists) = checked.get(&path) {
                exists
            } else {
                let full = base.join(&path);
                if full.exists() {
                    no_links(&full)?;
                }
                let exists = full.is_file();
                checked.insert(path, exists);
                exists
            };
            if !is_file {
                errors.push(format!(
                    "Line {}: missing image {}",
                    command.source_line, command.args[2].value
                ));
            }
        }
    }
    Ok(errors)
}

pub(super) fn uploaded_image(command: &LayoutCommand) -> Result<Option<PathBuf>> {
    if command.name != "STAMP_ADD_IMG" {
        return Ok(None);
    }
    let path = relative(&command.args[2].value)?;
    if path
        .components()
        .next()
        .is_some_and(|c| c.as_os_str() == "imported-assets")
    {
        Ok(Some(path))
    } else {
        Ok(None)
    }
}

pub(super) fn uploaded_hash(album: &Path, pages: &[LayoutPage]) -> Result<String> {
    let mut assets = BTreeSet::new();
    if !album.join("imported-assets").exists() {
        return Ok(layout_hash(&json(&assets)?));
    }
    let mut seen = HashSet::new();
    for command in pages.iter().flat_map(|page| &page.commands) {
        if let Some(path) = uploaded_image(command)? {
            if !seen.insert(path.clone()) {
                continue;
            }
            let full = album.join(&path);
            no_links(&full)?;
            if !full.is_file() {
                return Err(format!("Missing uploaded image {}", full.display()));
            }
            assets.insert((portable_path(&path)?, digest(&full)?));
        }
    }
    Ok(layout_hash(&json(&assets)?))
}

pub(super) fn copy_uploaded_assets(
    album: &Path,
    entry_base: &Path,
    pages: &[LayoutPage],
) -> Result<()> {
    let mut referenced = false;
    for command in pages.iter().flat_map(|p| &p.commands) {
        referenced |= uploaded_image(command)?.is_some();
    }
    if !referenced || !album.join("imported-assets").exists() {
        return Ok(());
    }
    let uploads = album.join("imported-assets");
    let target = entry_base.join("imported-assets");
    if target.exists() {
        return Err("Uploaded assets conflict with an original imported-assets folder; this folder name is reserved for uploads".into());
    }
    copy_tree(&uploads, &target, &inventory(&uploads)?)
}

pub(super) fn editable_asset_errors(
    album: &Path,
    entry: &Path,
    globals: &[LayoutCommand],
    pages: &[LayoutPage],
) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    let source_base = album
        .join("source")
        .join(entry.parent().unwrap_or(Path::new("")));
    for command in globals.iter().chain(pages.iter().flat_map(|p| &p.commands)) {
        let base = if uploaded_image(command)?.is_some() && album.join("imported-assets").exists() {
            album
        } else {
            &source_base
        };
        errors.extend(asset_errors(base, std::slice::from_ref(command), &[])?);
    }
    Ok(errors)
}

pub(super) fn copy_tree(source: &Path, target: &Path, files: &Inventory) -> Result<()> {
    fs::create_dir_all(target).map_err(|e| err("Create copied source directory", e))?;
    for directory in &files.directories {
        fs::create_dir_all(target.join(directory)).map_err(|e| err("Copy directory", e))?;
    }
    for (path, size, hash) in &files.files {
        let hash = hash
            .as_ref()
            .ok_or("Copying requires a checksummed inventory")?;
        let original = source.join(path);
        no_links(&original)?;
        let output = target.join(path);
        let mut input = File::open(&original).map_err(|e| err("Open source", e))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
            .map_err(|e| err("Create asset copy", e))?;
        let copied = std::io::copy(&mut input, &mut file).map_err(|e| err("Copy asset", e))?;
        file.sync_all().map_err(|e| err("Sync asset copy", e))?;
        if copied != *size || digest(&output)? != *hash {
            return Err(format!(
                "Source changed during copy: {}",
                original.display()
            ));
        }
    }
    Ok(())
}
