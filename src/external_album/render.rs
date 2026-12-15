//! Reference + reconstructed PDF rendering and validation for external AlbumEasy layouts.

use super::db::verify_source;
use super::fs_assets::{
    asset_errors, copy_tree, copy_uploaded_assets, digest, inventory, layout_hash, no_links,
    portable_path, relative, uploaded_hash,
};
use super::parser;
use super::{AlbumDetails, Result, err};
use rusqlite::Connection;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) const NATIVE_PDF_RENDERER_MARKER: &str = "native_pdf";

pub(super) struct Rendered {
    pub reference: String,
    pub generated: String,
    pub reference_hash: String,
    pub generated_hash: String,
    pub layout_hash: String,
    pub uploaded_hash: String,
}

pub(super) fn render_pair(
    album: &Path,
    conn: &Connection,
    current: &AlbumDetails,
    cli: &str,
    timeout: Duration,
) -> Result<Rendered> {
    let entry: String = conn
        .query_row("SELECT entry FROM external_album WHERE id=1", [], |r| {
            r.get(0)
        })
        .map_err(|e| err("Read entry path", e))?;
    let entry = relative(&entry)?;
    let source = album.join("source");
    verify_source(conn, &source)?;
    let files = inventory(&source)?;
    let build_dir = album.join("build");
    if build_dir.exists() {
        fs::remove_dir_all(&build_dir).map_err(|e| err("Clear build directory", e))?;
    }
    fs::create_dir_all(&build_dir).map_err(|e| err("Create build directory", e))?;
    let reference_dir = build_dir.join("reference");
    let reconstructed_dir = build_dir.join("reconstructed");
    fs::create_dir(&reference_dir).map_err(|e| err("Create reference directory", e))?;
    fs::create_dir(&reconstructed_dir).map_err(|e| err("Create reconstructed directory", e))?;

    copy_tree(&source, &reference_dir, &files)?;
    copy_tree(&source, &reconstructed_dir, &files)?;
    let reference = reference_dir.join(&entry);
    let generated = reconstructed_dir.join(&entry);
    let uploaded_hash = uploaded_hash(album, &current.pages)?;
    copy_uploaded_assets(
        album,
        generated
            .parent()
            .ok_or("Missing reconstructed entry directory")?,
        &current.pages,
    )?;
    let source_text: String = conn
        .query_row(
            "SELECT content FROM external_layout_sources WHERE path=?",
            [portable_path(&entry)?],
            |r| r.get(0),
        )
        .map_err(|e| err("Load reference source snapshot", e))?;
    fs::write(&reference, source_text).map_err(|e| err("Write reference render input", e))?;
    let layout = parser::serialize(&current.globals, &current.pages)?;
    fs::write(&generated, &layout).map_err(|e| err("Write reconstructed render input", e))?;
    for base in [generated.parent()].into_iter().flatten() {
        let errors = asset_errors(base, &current.globals, &current.pages)?;
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
    }
    render(&reference, cli, timeout)?;
    render(&generated, cli, timeout)?;
    let reference = reference.with_extension("pdf");
    let generated = generated.with_extension("pdf");
    Ok(Rendered {
        reference: portable_path(
            reference
                .strip_prefix(album)
                .map_err(|e| err("Reference PDF path", e))?,
        )?,
        generated: portable_path(
            generated
                .strip_prefix(album)
                .map_err(|e| err("Reconstructed PDF path", e))?,
        )?,
        reference_hash: digest(&reference)?,
        generated_hash: digest(&generated)?,
        layout_hash: layout_hash(&layout),
        uploaded_hash,
    })
}

pub(super) fn pdf_valid(path: &Path) -> Result<()> {
    if !path.is_file() {
        return Err(format!("Fresh PDF missing: {}", path.display()));
    }
    no_links(path)?;
    let mut bytes = [0u8; 5];
    File::open(path)
        .map_err(|e| err("Fresh PDF missing", e))?
        .read_exact(&mut bytes)
        .map_err(|e| err("Fresh PDF is empty or truncated", e))?;
    if &bytes != b"%PDF-" {
        return Err(format!("Renderer output is not a PDF: {}", path.display()));
    }
    Ok(())
}

pub(super) fn render(input: &Path, cli: &str, timeout: Duration) -> Result<()> {
    if cli.trim().is_empty() {
        return Err("AlbumEasy executable is required".into());
    }
    if timeout.is_zero() {
        return Err("Renderer timeout must be positive".into());
    }
    let pdf = input.with_extension("pdf");
    if pdf.exists() {
        no_links(&pdf)?;
        fs::remove_file(&pdf)
            .map_err(|e| err("Remove copied stale PDF from rendering workspace", e))?;
    }
    if cli.eq_ignore_ascii_case(NATIVE_PDF_RENDERER_MARKER) {
        let native_cfg = crate::config::load_effective_native_pdf_config("config.toml")
            .map_err(|e| format!("Invalid [native_pdf.*] configuration: {e}"))?;
        crate::native_pdf::albumeasy::render_file_with_config(input, &pdf, Some(&native_cfg))
            .map_err(|e| format!("Native PDF render failed: {e}"))?;
        return pdf_valid(&pdf);
    }
    let parent = input.parent().ok_or("Renderer input has no parent")?;
    // Files, not pipes, prevent full pipe buffers or inherited handles from defeating the deadline.
    let stdout = tempfile::tempfile().map_err(|e| err("Create renderer stdout log", e))?;
    let stderr = tempfile::tempfile().map_err(|e| err("Create renderer stderr log", e))?;
    let read_stdout = stdout
        .try_clone()
        .map_err(|e| err("Clone renderer stdout log", e))?;
    let read_stderr = stderr
        .try_clone()
        .map_err(|e| err("Clone renderer stderr log", e))?;
    let executable = if Path::new(cli).components().count() > 1 {
        Path::new(cli)
            .canonicalize()
            .map_err(|e| err("Resolve AlbumEasy executable", e))?
    } else {
        PathBuf::from(cli)
    };
    let mut child = Command::new(executable)
        .arg("-c")
        .arg(input.file_name().ok_or("Missing entry filename")?)
        .current_dir(parent)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|e| err("Launch AlbumEasy", e))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => std::thread::sleep(
                Duration::from_millis(20).min(timeout.saturating_sub(started.elapsed())),
            ),
            outcome => {
                let reason = match outcome {
                    Err(e) => err("Wait for AlbumEasy", e),
                    _ => format!(
                        "AlbumEasy renderer timed out after {}ms",
                        timeout.as_millis()
                    ),
                };
                child.kill().map_err(|e| err(&reason, e))?;
                child
                    .wait()
                    .map_err(|e| err("Reap timed-out AlbumEasy", e))?;
                return Err(reason);
            }
        }
    };
    let mut diagnostics = String::new();
    for mut file in [read_stdout, read_stderr] {
        if file
            .metadata()
            .map_err(|e| err("Inspect renderer diagnostics", e))?
            .len()
            > 1024 * 1024
        {
            return Err("Renderer diagnostics exceeded 1 MiB; validation is blocked rather than truncating errors".into());
        }
        file.seek(SeekFrom::Start(0))
            .map_err(|e| err("Seek renderer diagnostics", e))?;
        let mut bytes = Vec::new();
        file.take(1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| err("Read renderer diagnostics", e))?;
        diagnostics.push_str(&String::from_utf8_lossy(&bytes));
        diagnostics.push('\n');
    }
    let reported_error = diagnostics.lines().any(|line| {
        let line = line.trim().to_ascii_lowercase();
        line.starts_with("error:")
            || line.starts_with("error in line ")
            || line.starts_with("fatal")
    });
    if !status.success() || reported_error {
        return Err(format!(
            "AlbumEasy render failed ({status}): {}",
            diagnostics.trim()
        ));
    }
    pdf_valid(&pdf).map_err(|e| format!("{e}\n{}", diagnostics.trim()))
}
