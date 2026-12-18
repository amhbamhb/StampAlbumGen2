//! End-to-end external AlbumEasy workflows: inspect, import, retry, approve, edit,
//! export, and artifact generation.

use super::db::{
    details, is_imported, load_album, open, persist_pages, read_entry, schema, set_rendered,
    verify_layout, verify_source, verify_uploaded,
};
use super::fs_assets::{
    asset_errors, copy_tree, copy_uploaded_assets, digest, editable_asset_errors, entry_relative,
    inventory, no_links, portable_path, relative, scan_inventory, slug,
};
use super::render::{NATIVE_PDF_RENDERER_MARKER, pdf_valid, render, render_pair};
use super::{
    AlbumDetails, Inspection, LayoutCommand, LayoutPage, Result, err, json, parser, reflow,
};
use rusqlite::{Connection, params};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

pub fn inspect(source: &Path, entry: &Path) -> Result<Inspection> {
    let entry = entry_relative(source, entry)?;
    let source = source
        .canonicalize()
        .map_err(|e| err("Resolve selected source directory", e))?;
    let source = source.as_path();
    let files = scan_inventory(source, false)?;
    let text = fs::read_to_string(source.join(&entry))
        .map_err(|e| err("Read entry TXT (UTF-8 required)", e))?;
    let (globals, pages, mut errors) = parser::parse(&text);
    errors.extend(asset_errors(
        &source.join(entry.parent().unwrap_or(Path::new(""))),
        &globals,
        &pages,
    )?);
    let commands: BTreeSet<_> = globals
        .iter()
        .chain(pages.iter().flat_map(|p| &p.commands))
        .map(|c| c.name.clone())
        .collect();
    let placements: Vec<_> = pages
        .iter()
        .flat_map(|p| &p.commands)
        .filter(|c| c.name == "STAMP_ADD_IMG")
        .collect();
    let images: HashSet<_> = placements
        .iter()
        .filter_map(|c| c.args.get(2))
        .map(|a| a.value.replace('\\', "/"))
        .collect();
    Ok(Inspection {
        files: files.files.len(),
        bytes: files.files.iter().map(|f| f.1).sum(),
        pages: pages.len(),
        placements: placements.len(),
        unique_images: images.len(),
        warnings: if commands.contains("ALBUM_STAMP_IMG_SETTING") {
            vec!["Legacy image padding is preserved in 0.35mm units; it is not converted to the new command.".into()]
        } else {
            vec![]
        },
        commands: commands.into_iter().collect(),
        errors,
    })
}

pub fn import_album(
    root: &Path,
    name: &str,
    source: &Path,
    entry: &Path,
    cli: &str,
    timeout: Duration,
) -> Result<AlbumDetails> {
    let entry = entry_relative(source, entry)?;
    let source = source
        .canonicalize()
        .map_err(|e| err("Resolve selected source directory", e))?;
    let source = source.as_path();
    let entry = entry.as_path();
    if root.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Album root must not contain parent traversal".into());
    }
    let name_slug = slug(name)?;
    let inspection = inspect(source, entry)?;
    if !inspection.errors.is_empty() {
        return Err(inspection.errors.join("\n"));
    }
    let absolute_root = if root.is_absolute() {
        root.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| err("Resolve album root", e))?
            .join(root)
    };
    let mut existing = absolute_root.as_path();
    while !existing.exists() {
        existing = existing
            .parent()
            .ok_or("Album root has no existing ancestor")?;
    }
    let canonical_root = existing
        .canonicalize()
        .map_err(|e| err("Resolve album root", e))?
        .join(
            absolute_root
                .strip_prefix(existing)
                .map_err(|e| err("Resolve album root", e))?,
        );
    let canonical_source = source
        .canonicalize()
        .map_err(|e| err("Resolve source folder", e))?;
    let destination = canonical_root.join(&name_slug);
    if destination.starts_with(&canonical_source) || canonical_source.starts_with(&destination) {
        return Err("Source and album destination must not contain one another".into());
    }
    fs::create_dir_all(root).map_err(|e| err("Create album root", e))?;
    let root = root
        .canonicalize()
        .map_err(|e| err("Resolve selected album root", e))?;
    let root = root.as_path();
    for existing in fs::read_dir(root).map_err(|e| err("Check destination collision", e))? {
        if existing
            .map_err(|e| err("Read destination entry", e))?
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(&name_slug)
        {
            return Err(format!("Album destination already exists: {name_slug}"));
        }
    }
    let entry = entry_relative(source, entry)?;
    let files = inventory(source)?;
    let text = fs::read_to_string(source.join(&entry)).map_err(|e| err("Read entry source", e))?;
    let (globals, pages, errors) = parser::parse(&text);
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let stage = tempfile::Builder::new()
        .prefix(".external-import-")
        .tempdir_in(root)
        .map_err(|e| err("Create import staging folder", e))?;
    copy_tree(source, &stage.path().join("source"), &files)?;
    let db = stage.path().join(format!("{name_slug}.db"));
    let conn = crate::db_utils::init_db(db.to_str().ok_or("Non-UTF-8 database path")?)
        .map_err(|e| err("Initialize imported stamp database", e))?;
    schema(&conn)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| err("Begin import transaction", e))?;
    tx.execute(
        "INSERT INTO external_album(id,display_name,status,revision,entry,globals,warnings,message) VALUES(1,?,'draft',1,?,?,?,'Awaiting successful reference and reconstructed renders')",
        params![
            name.trim(),
            portable_path(&entry)?,
            json(&globals)?,
            json(&inspection.warnings)?
        ],
    )
    .map_err(|e| err("Save imported album metadata", e))?;
    persist_pages(&tx, &pages, None)?;
    for (path, bytes, hash) in &files.files {
        let hash = hash
            .as_ref()
            .ok_or("Import persistence requires asset checksums")?;
        tx.execute(
            "INSERT INTO external_layout_assets(path,bytes,sha256) VALUES(?,?,?)",
            params![
                portable_path(path)?,
                i64::try_from(*bytes).map_err(|e| err("Asset size exceeds SQLite range", e))?,
                hash
            ],
        )
        .map_err(|e| err("Save source inventory", e))?;
    }
    tx.execute(
        "INSERT INTO external_layout_sources(path,content) VALUES(?,?)",
        params![portable_path(&entry)?, text],
    )
    .map_err(|e| err("Save source snapshot", e))?;
    for warning in &inspection.warnings {
        tx.execute(
            "INSERT INTO external_layout_compatibility(source_line,severity,message) VALUES(0,'warning',?)",
            [warning],
        )
        .map_err(|e| err("Save compatibility record", e))?;
    }
    tx.commit().map_err(|e| err("Commit import database", e))?;
    let current = details(&conn, &name_slug)?;
    match render_pair(stage.path(), &conn, &current, cli, timeout) {
        Ok(rendered) => {
            set_rendered(&conn, &rendered)?;
        }
        Err(message) => {
            log::warn!("External album {name_slug} remains draft: {message}");
            conn.execute("UPDATE external_album SET message=? WHERE id=1", [message])
                .map_err(|e| err("Save draft render failure", e))?;
        }
    }
    drop(conn);
    // Keep TempDir cleanup armed until publication succeeds.
    fs::rename(stage.path(), root.join(&name_slug))
        .map_err(|e| err("Publish imported draft", e))?;
    load_album(root, &name_slug)
}

pub fn retry_album(root: &Path, name: &str, cli: &str, timeout: Duration) -> Result<AlbumDetails> {
    let (album, conn) = open(root, name)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| err("Lock album for retry", e))?;
    let current = details(&tx, name)?;
    match render_pair(&album, &tx, &current, cli, timeout) {
        Ok(rendered) => {
            tx.execute(
                "UPDATE external_album SET revision=revision+1 WHERE id=1",
                [],
            )
            .map_err(|e| err("Invalidate prior approval", e))?;
            set_rendered(&tx, &rendered)?;
        }
        Err(message) => {
            log::warn!("External album retry failed: {message}");
            tx.execute(
                "UPDATE external_album SET status='draft',revision=revision+1,message=?,reference_pdf='',generated_pdf='',reference_hash='',generated_hash='' WHERE id=1",
                [message],
            )
            .map_err(|e| err("Save retry failure", e))?;
        }
    }
    tx.commit().map_err(|e| err("Commit retry", e))?;
    details(&conn, name)
}

pub fn approve_album(root: &Path, name: &str, revision: i64) -> Result<AlbumDetails> {
    let (album, conn) = open(root, name)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| err("Begin approval", e))?;
    let current = details(&tx, name)?;
    if current.revision != revision {
        return Err("Revision conflict: reload the album before approving".into());
    }
    if current.status != "validated" {
        return Err("Approval requires successful reference and reconstructed renders".into());
    }
    verify_layout(&tx, &current)?;
    verify_uploaded(&tx, &album, &current)?;
    verify_source(&tx, &album.join("source"))?;
    let hashes: (String, String) = tx
        .query_row(
            "SELECT reference_hash,generated_hash FROM external_album WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| err("Read validated PDF checksums", e))?;
    for (path, hash) in [
        (&current.reference_pdf, hashes.0),
        (&current.generated_pdf, hashes.1),
    ] {
        let path = album.join(relative(path)?);
        pdf_valid(&path)?;
        if digest(&path)? != hash {
            return Err("Validated PDF has changed; retry validation before approval".into());
        }
    }
    tx.execute(
        "UPDATE external_album SET status='ready',message='',revision=revision+1 WHERE id=1",
        [],
    )
    .map_err(|e| err("Approve imported album", e))?;
    tx.commit().map_err(|e| err("Commit approval", e))?;
    details(&conn, name)
}

pub fn edit_page(
    root: &Path,
    name: &str,
    page: usize,
    commands: Vec<LayoutCommand>,
    revision: i64,
    cli: &str,
    timeout: Duration,
) -> Result<AlbumDetails> {
    let (album, conn) = open(root, name)?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| err("Begin page edit", e))?;
    let mut current = details(&tx, name)?;
    if current.revision != revision {
        return Err("Revision conflict: reload the album before editing".into());
    }
    let approved_reference = if current.status == "ready" {
        let hash: String = tx
            .query_row(
                "SELECT reference_hash FROM external_album WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| err("Read approved reference checksum", e))?;
        let path = album.join(relative(&current.reference_pdf)?);
        pdf_valid(&path)?;
        if digest(&path)? != hash {
            return Err(
                "Approved reference PDF changed; restore or revalidate it before editing".into(),
            );
        }
        Some((current.reference_pdf.clone(), hash))
    } else {
        None
    };
    if page == 0 {
        current.globals = commands;
        parser::validate_document(&current.globals, &current.pages)?;
        // Global geometry affects every page; existing page boundaries remain fixed.
        current.pages = current
            .pages
            .into_iter()
            .map(|candidate| reflow::reflow(&current.globals, candidate))
            .collect::<Result<Vec<_>>>()?;
    } else {
        let index = current
            .pages
            .iter()
            .position(|p| p.index == page)
            .ok_or("Page does not exist")?;
        let candidate = LayoutPage {
            index: page,
            commands,
        };
        parser::validate_page(&candidate)?;
        current.pages[index] = reflow::reflow(&current.globals, candidate)?;
    }
    parser::validate_document(&current.globals, &current.pages)?;
    let errors =
        editable_asset_errors(&album, &read_entry(&tx)?, &current.globals, &current.pages)?;
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    current.revision += 1;
    let rendered = render_pair(&album, &tx, &current, cli, timeout);
    persist_pages(
        &tx,
        &current.pages,
        if page == 0 { None } else { Some(page) },
    )?;
    tx.execute(
        "UPDATE external_album SET revision=?,globals=? WHERE id=1",
        params![current.revision, json(&current.globals)?],
    )
    .map_err(|e| err("Save edit revision", e))?;
    match rendered {
        Ok(rendered) => {
            set_rendered(&tx, &rendered)?;
            if let Some((reference, hash)) = &approved_reference {
                tx.execute(
                    "UPDATE external_album SET status='ready',message='',reference_pdf=?,reference_hash=? WHERE id=1",
                    params![reference, hash],
                )
                .map_err(|e| err("Preserve approved album state after intentional edit", e))?;
            }
        }
        Err(message) => {
            log::warn!("Saved external album edit remains draft: {message}");
            tx.execute(
                "UPDATE external_album SET status='draft',message=?,reference_pdf='',generated_pdf='',reference_hash='',generated_hash='',layout_hash='' WHERE id=1",
                [message],
            )
            .map_err(|e| err("Save edited draft rendering failure", e))?;
        }
    }
    tx.commit().map_err(|e| err("Commit page edit", e))?;
    details(&conn, name)
}

/// Export the saved layout with its assets; never invoke the ordinary country generator.
pub fn export_layout(conn: &Connection) -> Result<PathBuf> {
    if !is_imported(conn)? {
        return Err("Not an imported layout database".into());
    }
    let db: String = conn
        .query_row(
            "SELECT file FROM pragma_database_list WHERE name='main'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Locate imported database", e))?;
    let album = Path::new(&db)
        .parent()
        .ok_or("Imported database has no album directory")?;
    let album = album
        .canonicalize()
        .map_err(|e| err("Resolve imported database directory", e))?;
    let album = album.as_path();
    no_links(album)?;
    let current = details(conn, "export")?;
    if current.status != "ready" {
        return Err(
            "Imported album is not ready; validate both PDFs and approve fidelity first".into(),
        );
    }
    verify_layout(conn, &current)?;
    verify_uploaded(conn, album, &current)?;
    let source = album.join("source");
    verify_source(conn, &source)?;
    let stage = tempfile::Builder::new()
        .prefix("export-")
        .tempdir_in(album)
        .map_err(|e| err("Create export workspace", e))?;
    let target = stage.path().join("layout");
    copy_tree(&source, &target, &inventory(&source)?)?;
    let output = target.join(read_entry(conn)?);
    copy_uploaded_assets(
        album,
        output.parent().ok_or("Missing export entry directory")?,
        &current.pages,
    )?;
    fs::write(
        &output,
        parser::serialize(&current.globals, &current.pages)?,
    )
    .map_err(|e| err("Export saved layout", e))?;
    let stale_pdf = output.with_extension("pdf");
    if stale_pdf.exists() {
        fs::remove_file(&stale_pdf).map_err(|e| err("Remove copied stale export PDF", e))?;
    }
    let _ = stage.keep();
    Ok(output)
}

pub(crate) fn generate_artifacts(
    conn: &Connection,
    pdf_override: Option<bool>,
) -> Result<crate::album_globals::GeneratedAlbumArtifacts> {
    generate_artifacts_with_format(conn, pdf_override, false)
}

pub(crate) fn generate_artifacts_with_format(
    conn: &Connection,
    pdf_override: Option<bool>,
    stampalbum_only: bool,
) -> Result<crate::album_globals::GeneratedAlbumArtifacts> {
    let output = export_layout(conn)?;
    let cfg = crate::config::load_effective_config("config.toml");
    let generate_pdf = pdf_override.unwrap_or_else(|| cfg.albumeasy_auto_pdf_enabled());
    let already_stampalbum = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stampalbum"));
    let stampalbum_path = output.with_extension("stampalbum");
    let converted_ok = if already_stampalbum {
        true
    } else {
        match crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&output, &stampalbum_path) {
            Ok(_) => {
                if stampalbum_only {
                    // Native-only generation must not leave a fresh compatibility .txt behind.
                    let _ = fs::remove_file(&output);
                }
                true
            }
            Err(err) => {
                if stampalbum_only {
                    return Err(format!(
                        "External album .stampalbum conversion failed for '{}': {err}",
                        output.display()
                    ));
                }
                log::warn!(
                    "External album .stampalbum conversion failed for '{}': {err}. Falling back to rendering the fresh layout source directly.",
                    output.display()
                );
                crate::review_ui::log_runtime_event(&format!(
                    "[PDF] Warning: external album .stampalbum conversion failed ({}); falling back to rendering the fresh layout source directly.",
                    err
                ));
                false
            }
        }
    };
    let primary_output = if stampalbum_only {
        stampalbum_path.clone()
    } else {
        output.clone()
    };
    let mut result = crate::album_globals::GeneratedAlbumArtifacts {
        output_txt_path: primary_output.clone(),
        generated_pdf_path: None,
        pdf_failure_reason: None,
    };
    if generate_pdf {
        let timeout = Duration::from_secs(u64::from(cfg.albumeasy_pdf_timeout_secs()));
        if stampalbum_only {
            match render(&stampalbum_path, NATIVE_PDF_RENDERER_MARKER, timeout) {
                Ok(()) => result.generated_pdf_path = Some(stampalbum_path.with_extension("pdf")),
                Err(e) => result.pdf_failure_reason = Some(e),
            }
        } else {
            match cfg.effective_pdf_renderer() {
                crate::config::PdfRenderer::NativePdf => {
                    let render_input = if converted_ok {
                        &stampalbum_path
                    } else {
                        &output
                    };
                    match render(render_input, NATIVE_PDF_RENDERER_MARKER, timeout) {
                        Ok(()) => result.generated_pdf_path = Some(output.with_extension("pdf")),
                        Err(e) => result.pdf_failure_reason = Some(e),
                    }
                }
                crate::config::PdfRenderer::AlbumEasy => match cfg.effective_albumeasy_cli_path() {
                    Some(cli) => match render(&output, cli, timeout) {
                        Ok(()) => result.generated_pdf_path = Some(output.with_extension("pdf")),
                        Err(e) => result.pdf_failure_reason = Some(e),
                    },
                    None => {
                        result.pdf_failure_reason =
                            Some("AlbumEasy executable is not configured".into())
                    }
                },
            }
        }
    }
    Ok(result)
}
