//! SQLite persistence, schema migrations, inventory/layout verification, and album
//! listing/loading for imported AlbumEasy layouts.

use super::fs_assets::{digest, layout_hash, no_links, relative, uploaded_hash, validate_slug};
use super::parser;
use super::render::Rendered;
use super::{AlbumDetails, AlbumSummary, LayoutCommand, LayoutPage, Result, err, json};
use rusqlite::{Connection, params};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn sql_integer(value: usize) -> Result<i64> {
    i64::try_from(value).map_err(|e| err("Layout index exceeds SQLite range", e))
}

fn sql_usize(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<usize> {
    let value: i64 = row.get(column)?;
    usize::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, value))
}

pub(super) fn schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS external_album (
           id INTEGER PRIMARY KEY CHECK(id=1), display_name TEXT NOT NULL,
           status TEXT NOT NULL CHECK(status IN ('draft','validated','ready')),
           revision INTEGER NOT NULL, entry TEXT NOT NULL, globals TEXT NOT NULL,
           warnings TEXT NOT NULL, message TEXT NOT NULL DEFAULT '',
           reference_pdf TEXT NOT NULL DEFAULT '', generated_pdf TEXT NOT NULL DEFAULT '',
           reference_hash TEXT NOT NULL DEFAULT '', generated_hash TEXT NOT NULL DEFAULT '',
           layout_hash TEXT NOT NULL DEFAULT '', uploaded_hash TEXT NOT NULL DEFAULT '');
         CREATE TABLE IF NOT EXISTS external_layout_commands (
           id INTEGER PRIMARY KEY, page_index INTEGER NOT NULL, ordinal INTEGER NOT NULL,
           name TEXT NOT NULL, args TEXT NOT NULL, source_line INTEGER NOT NULL,
           UNIQUE(page_index,ordinal));
         CREATE TABLE IF NOT EXISTS external_layout_placements (
           command_id INTEGER PRIMARY KEY REFERENCES external_layout_commands(id) ON DELETE CASCADE,
           stamp_id INTEGER NOT NULL REFERENCES stamps(id), image_path TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS external_layout_assets (
           path TEXT PRIMARY KEY, bytes INTEGER NOT NULL, sha256 TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS external_layout_sources (
           path TEXT PRIMARY KEY, content TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS external_layout_compatibility (
           source_line INTEGER NOT NULL, severity TEXT NOT NULL, message TEXT NOT NULL);",
    )
    .map_err(|e| err("Create additive external layout schema", e))?;
    let has_upload_hash: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('external_album') WHERE name='uploaded_hash')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Inspect uploaded image metadata migration", e))?;
    if !has_upload_hash {
        conn.execute_batch(
            "ALTER TABLE external_album ADD COLUMN uploaded_hash TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| err("Add uploaded image checksum metadata", e))?;
    }
    let zero_based: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM external_layout_commands WHERE page_index=0)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Inspect legacy page numbering", e))?;
    if zero_based {
        // Two phases avoid page/ordinal uniqueness collisions while retaining row identities.
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| err("Begin page numbering migration", e))?;
        tx.execute_batch(
            "UPDATE external_layout_commands SET page_index=-page_index-1;
             UPDATE external_layout_commands SET page_index=-page_index;",
        )
        .map_err(|e| err("Migrate legacy pages to one-based indices", e))?;
        tx.commit()
            .map_err(|e| err("Commit page numbering migration", e))?;
    }
    Ok(())
}

pub fn is_imported(conn: &Connection) -> Result<bool> {
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='external_album')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Inspect imported album schema", e))?;
    if !exists {
        return Ok(false);
    }
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM external_album WHERE id=1)",
        [],
        |r| r.get(0),
    )
    .map_err(|e| err("Inspect imported album metadata", e))
}

fn paths(root: &Path, name: &str) -> Result<(PathBuf, PathBuf)> {
    validate_slug(name)?;
    let root = root
        .canonicalize()
        .map_err(|e| err("Resolve selected album root", e))?;
    let album = root.join(name);
    no_links(&album)?;
    let db = album.join(format!("{name}.db"));
    no_links(&db)?;
    Ok((album, db))
}

pub(super) fn open(root: &Path, name: &str) -> Result<(PathBuf, Connection)> {
    let (album, db) = paths(root, name)?;
    let conn = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| err("Open imported album", e))?;
    if !is_imported(&conn)? {
        return Err("Not an imported layout album".into());
    }
    schema(&conn)?;
    Ok((album, conn))
}

pub(super) fn details(conn: &Connection, name: &str) -> Result<AlbumDetails> {
    let zero_based: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM external_layout_commands WHERE page_index=0)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Read public page numbering", e))?;
    let mut result = conn
        .query_row(
            "SELECT display_name,status,revision,globals,warnings,reference_pdf,generated_pdf,message
             FROM external_album WHERE id=1",
            [],
            |row| {
                Ok(AlbumDetails {
                    name: name.into(),
                    display_name: row.get(0)?,
                    status: row.get(1)?,
                    revision: row.get(2)?,
                    globals: serde_json::from_str(&row.get::<_, String>(3)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            3,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
                    warnings: serde_json::from_str(&row.get::<_, String>(4)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            4,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
                    pages: vec![],
                    reference_pdf: row.get(5)?,
                    generated_pdf: row.get(6)?,
                    message: row.get(7)?,
                })
            },
        )
        .map_err(|e| err("Read external album", e))?;
    let mut stmt = conn
        .prepare("SELECT page_index,name,args,source_line FROM external_layout_commands ORDER BY page_index,ordinal")
        .map_err(|e| err("Read layout commands", e))?;
    let commands = stmt
        .query_map([], |r| {
            Ok((
                sql_usize(r, 0)?,
                LayoutCommand {
                    name: r.get(1)?,
                    args: serde_json::from_str(&r.get::<_, String>(2)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            2,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
                    source_line: sql_usize(r, 3)?,
                },
            ))
        })
        .map_err(|e| err("Query layout commands", e))?;
    for command in commands {
        let (index, command) = command.map_err(|e| err("Decode layout command", e))?;
        let index = if zero_based {
            index.checked_add(1).ok_or("Page index overflow")?
        } else {
            index
        };
        if result.pages.last().is_none_or(|p| p.index != index) {
            result.pages.push(LayoutPage {
                index,
                commands: vec![],
            });
        }
        result
            .pages
            .last_mut()
            .ok_or("Layout page missing")?
            .commands
            .push(command);
    }
    parser::validate_document(&result.globals, &result.pages)?;
    Ok(result)
}

pub fn load_album(root: &Path, name: &str) -> Result<AlbumDetails> {
    let (_, conn) = open(root, name)?;
    details(&conn, name)
}

pub fn asset_directory(root: &Path, name: &str) -> Result<PathBuf> {
    let (album, _) = open(root, name)?;
    let directory = album.join("imported-assets");
    match fs::symlink_metadata(&directory) {
        Ok(_) => no_links(&directory)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&directory).map_err(|e| err("Create uploaded asset directory", e))?;
        }
        Err(e) => return Err(err("Inspect uploaded asset directory", e)),
    }
    no_links(&directory)?;
    if !directory.is_dir() {
        return Err("Uploaded asset path is not a directory".into());
    }
    Ok(directory)
}

pub fn list_albums(root: &Path) -> Result<Vec<AlbumSummary>> {
    let root = root
        .canonicalize()
        .map_err(|e| err("Resolve selected album root", e))?;
    log::info!("Scanning album root: {:?}", root);
    let mut result = Vec::new();
    for entry in fs::read_dir(&root).map_err(|e| err("List album root", e))? {
        let entry = entry.map_err(|e| err("Read album listing", e))?;
        let name = entry
            .file_name()
            .to_str()
            .ok_or("Non-UTF-8 album folder")?
            .to_owned();

        let is_dir = entry
            .file_type()
            .map_err(|e| err("Inspect album folder", e))?
            .is_dir();
        let slug_valid = validate_slug(&name).is_ok();

        log::debug!(
            "Checking entry: {} (is_dir={}, slug_valid={})",
            name,
            is_dir,
            slug_valid
        );

        if !slug_valid || !is_dir {
            continue;
        }
        let db = entry.path().join(format!("{name}.db"));
        if !db.exists() {
            log::debug!("Skipping album {}: database not found at {:?}", name, db);
            continue;
        }
        no_links(&db)?;
        let conn = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| err("Inspect album database", e))?;
        if is_imported(&conn)? {
            let album = details(&conn, &name)?;
            result.push(AlbumSummary {
                name,
                display_name: album.display_name,
                status: album.status,
                revision: album.revision,
            });
        }
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

pub(super) fn persist_pages(
    conn: &Connection,
    pages: &[LayoutPage],
    selected: Option<usize>,
) -> Result<()> {
    for page in pages
        .iter()
        .filter(|p| selected.is_none_or(|i| p.index == i))
    {
        let page_index = sql_integer(page.index)?;
        let old_commands: Vec<(i64, LayoutCommand, Option<i64>)> = {
            let mut stmt = conn
                .prepare("SELECT c.id,c.name,c.args,c.source_line,p.stamp_id FROM external_layout_commands c LEFT JOIN external_layout_placements p ON p.command_id=c.id WHERE c.page_index=? ORDER BY c.ordinal")
                .map_err(|e| err("Read existing page identities", e))?;
            let rows = stmt
                .query_map([page_index], |r| {
                    let args = serde_json::from_str(&r.get::<_, String>(2)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            2,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;
                    Ok((
                        r.get(0)?,
                        LayoutCommand {
                            name: r.get(1)?,
                            args,
                            source_line: sql_usize(r, 3)?,
                        },
                        r.get(4)?,
                    ))
                })
                .map_err(|e| err("Query existing page identities", e))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| err("Decode existing page identities", e))?
        };
        let mut next_id: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(id),0) FROM external_layout_commands",
                [],
                |r| r.get(0),
            )
            .map_err(|e| err("Allocate layout identity", e))?;
        let mut reused = HashSet::new();
        conn.execute(
            "DELETE FROM external_layout_commands WHERE page_index=?",
            [page_index],
        )
        .map_err(|e| err("Replace page commands", e))?;
        for (ordinal, command) in page.commands.iter().enumerate() {
            let existing = old_commands
                .iter()
                .find(|(id, old, _)| !reused.contains(id) && old == command)
                .or_else(|| {
                    old_commands.iter().find(|(id, old, _)| {
                        !reused.contains(id)
                            && command.source_line != 0
                            && old.source_line == command.source_line
                            && old.name == command.name
                    })
                });
            let (command_id, existing_stamp) = if let Some((id, _, stamp)) = existing {
                reused.insert(*id);
                (*id, *stamp)
            } else {
                next_id = next_id.checked_add(1).ok_or("Layout identity exhausted")?;
                (next_id, None)
            };
            conn.execute(
                "INSERT INTO external_layout_commands(id,page_index,ordinal,name,args,source_line) VALUES(?,?,?,?,?,?)",
                params![
                    command_id,
                    page_index,
                    sql_integer(ordinal)?,
                    command.name,
                    json(&command.args)?,
                    sql_integer(command.source_line)?
                ],
            )
            .map_err(|e| err("Save layout command", e))?;
            if command.name == "STAMP_ADD_IMG" {
                let stamp_id = if let Some(id) = existing_stamp {
                    conn.execute(
                        "UPDATE stamps SET image_path=?,description=? WHERE id=?",
                        params![command.args[2].value, command.args[4].value, id],
                    )
                    .map_err(|e| err("Update existing imported placement", e))?;
                    id
                } else {
                    conn.execute(
                        "INSERT INTO stamps(image_path,description,type,uniq_key) VALUES(?,?,'external-layout',?)",
                        params![
                            command.args[2].value,
                            command.args[4].value,
                            format!("external-layout-command:{command_id}")
                        ],
                    )
                    .map_err(|e| err("Save imported stamp placement", e))?;
                    conn.last_insert_rowid()
                };
                conn.execute(
                    "INSERT INTO external_layout_placements(command_id,stamp_id,image_path) VALUES(?,?,?)",
                    params![command_id, stamp_id, command.args[2].value],
                )
                .map_err(|e| err("Link imported placement", e))?;
            }
        }
        for (_, _, id) in old_commands {
            if let Some(id) = id {
                conn.execute(
                    "DELETE FROM stamps WHERE id=? AND NOT EXISTS(SELECT 1 FROM external_layout_placements WHERE stamp_id=stamps.id)",
                    [id],
                )
                .map_err(|e| err("Remove deleted imported placement", e))?;
            }
        }
    }
    Ok(())
}

pub(super) fn read_entry(conn: &Connection) -> Result<PathBuf> {
    let entry: String = conn
        .query_row("SELECT entry FROM external_album WHERE id=1", [], |r| {
            r.get(0)
        })
        .map_err(|e| err("Read entry path", e))?;
    relative(&entry)
}

pub(super) fn verify_source(conn: &Connection, source: &Path) -> Result<()> {
    let mut stmt = conn
        .prepare("SELECT path,bytes,sha256 FROM external_layout_assets")
        .map_err(|e| err("Read source inventory", e))?;
    let assets = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| err("Query source inventory", e))?;
    for asset in assets {
        let (path, bytes, hash) = asset.map_err(|e| err("Decode source inventory", e))?;
        let path = source.join(relative(&path)?);
        no_links(&path)?;
        let bytes = u64::try_from(bytes).map_err(|e| err("Invalid stored asset size", e))?;
        if fs::metadata(&path)
            .map_err(|e| err("Inspect preserved asset", e))?
            .len()
            != bytes
            || digest(&path)? != hash
        {
            return Err(format!(
                "Preserved source asset changed: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

pub(super) fn verify_layout(conn: &Connection, current: &AlbumDetails) -> Result<()> {
    let saved: String = conn
        .query_row(
            "SELECT layout_hash FROM external_album WHERE id=1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Read validated layout checksum", e))?;
    if saved != layout_hash(&parser::serialize(&current.globals, &current.pages)?) {
        return Err(
            "Saved layout changed since validation; retry rendering and approve fidelity again"
                .into(),
        );
    }
    Ok(())
}

pub(super) fn set_rendered(conn: &Connection, rendered: &Rendered) -> Result<()> {
    conn.execute(
        "UPDATE external_album SET status='validated',message='Awaiting user fidelity approval',reference_pdf=?,generated_pdf=?,reference_hash=?,generated_hash=?,layout_hash=?,uploaded_hash=? WHERE id=1",
        params![
            rendered.reference,
            rendered.generated,
            rendered.reference_hash,
            rendered.generated_hash,
            rendered.layout_hash,
            rendered.uploaded_hash
        ],
    )
    .map_err(|e| err("Save render validation", e))?;
    Ok(())
}

pub(super) fn verify_uploaded(
    conn: &Connection,
    album: &Path,
    current: &AlbumDetails,
) -> Result<()> {
    let saved: String = conn
        .query_row(
            "SELECT uploaded_hash FROM external_album WHERE id=1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| err("Read uploaded image validation checksum", e))?;
    if saved != uploaded_hash(album, &current.pages)? {
        return Err(
            "Uploaded images changed since validation; retry rendering before approval or export"
                .into(),
        );
    }
    Ok(())
}
