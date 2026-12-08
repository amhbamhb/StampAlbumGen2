//! SQLite storage, validation, and AlbumEasy / Native PDF emission for `album_text_blocks`.
//!
//! Stores collector-authored country introductions, era/section divider pages,
//! series notes (`series_above` / `series_below`), and appendix pages inside the
//! per-country SQLite database (`Albums/<Country>/<Country>.db`).

use std::io::Write;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::native_pdf::colour::NamedColour;
use crate::native_pdf::text_block::{
    TextBlockFormat, TextBlockItem, parse_body, parse_header_options,
};

/// SQL DDL for Optional Schema Upgrade #6 (`album_text_blocks_table`).
pub const CREATE_ALBUM_TEXT_BLOCKS_SQL: &str = "
    CREATE TABLE IF NOT EXISTS album_text_blocks (
        id                 INTEGER PRIMARY KEY AUTOINCREMENT,
        country            TEXT    NOT NULL,
        title              TEXT    NOT NULL,
        anchor_type        TEXT    NOT NULL DEFAULT 'country_intro',
        anchor_key         TEXT    NOT NULL DEFAULT '',
        sort_order         INTEGER NOT NULL DEFAULT 0,
        enabled            INTEGER NOT NULL DEFAULT 1,
        page_break_before  INTEGER NOT NULL DEFAULT 1,
        page_break_after   INTEGER NOT NULL DEFAULT 1,
        body_markdown      TEXT    NOT NULL DEFAULT '',
        style_json         TEXT    NOT NULL DEFAULT '{}',
        source             TEXT    NOT NULL DEFAULT 'manual',
        created_at         TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at         TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP
    );
    CREATE INDEX IF NOT EXISTS idx_album_text_blocks_country_anchor
        ON album_text_blocks (country, anchor_type, anchor_key, sort_order);
";

/// Marker comment emitted into `.txt` albums so `convert_txt_to_stampalbum` can
/// upgrade the block to full `NATIVE_TEXT_BLOCK_START (...) ... NATIVE_TEXT_BLOCK_END`
/// while AlbumEasy 4.5.0 ignores the comments and renders the compatible fallback below.
pub const NATIVE_TEXT_BLOCK_BEGIN_MARKER: &str = "# NATIVE_TEXT_BLOCK_BEGIN ";
/// Closing marker comment pairing with `NATIVE_TEXT_BLOCK_BEGIN_MARKER`.
pub const NATIVE_TEXT_BLOCK_END_MARKER: &str = "# NATIVE_TEXT_BLOCK_END";

/// Allowed `anchor_type` values stored in `album_text_blocks`.
pub const VALID_ANCHOR_TYPES: &[&str] = &[
    "country_intro",
    "standalone_page",
    "series_above",
    "series_below",
    "appendix",
    // Reserved for future expansion (schema-ready):
    "year_before",
    "year_after",
    "stamp_above",
    "stamp_below",
];

/// Allowed `source` values stored in `album_text_blocks`.
pub const VALID_SOURCES: &[&str] = &["manual", "wikipedia", "grokipedia"];

/// JSON payload stored inside `# NATIVE_TEXT_BLOCK_BEGIN <json>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeTextBlockMarkerPayload {
    pub options: String,
    pub body: String,
}

/// Collector-friendly JSON configuration serialized in `album_text_blocks.style_json`.
///
/// Maps 1-to-1 onto `NATIVE_TEXT_BLOCK_START (...)` header options.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextBlockStyleConfig {
    pub font: String,
    pub size_pt: f64,
    pub align: String,
    pub color: String,
    pub pad_l_mm: f64,
    pub pad_r_mm: f64,
    pub vspace_mm: f64,
    pub line_spacing: f64,
    pub format: String,
    pub columns: String,
    pub column_gap_mm: f64,
    pub column_flow: String,
    pub column_rule_mm: f64,
    pub column_rule_color: String,
    pub title_span: bool,
    pub box_border_mm: f64,
    pub box_border_color: String,
    pub box_fill: String,
    pub box_pad_mm: f64,
    pub keep_together: bool,
}

impl Default for TextBlockStyleConfig {
    fn default() -> Self {
        Self {
            font: "TN".to_string(),
            size_pt: 11.0,
            align: "LEFT".to_string(),
            color: "black".to_string(),
            pad_l_mm: 0.0,
            pad_r_mm: 0.0,
            vspace_mm: 4.0,
            line_spacing: 1.25,
            format: "markdown".to_string(),
            columns: "1".to_string(),
            column_gap_mm: 6.0,
            column_flow: "balanced".to_string(),
            column_rule_mm: 0.0,
            column_rule_color: "lightgrey".to_string(),
            title_span: false,
            box_border_mm: 0.0,
            box_border_color: "grey".to_string(),
            box_fill: "none".to_string(),
            box_pad_mm: 4.0,
            keep_together: false,
        }
    }
}

fn format_option_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains(char::is_whitespace) || trimmed.contains('(') || trimmed.contains(')') {
        format!("\"{}\"", trimmed.replace('"', ""))
    } else {
        trimmed.to_string()
    }
}

fn fmt_num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

impl TextBlockStyleConfig {
    /// Parse from stored `style_json`, falling back cleanly to defaults if blank.
    pub fn from_json_str(raw: &str) -> std::result::Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "{}" {
            return Ok(Self::default());
        }
        serde_json::from_str::<Self>(trimmed)
            .map_err(|e| format!("Invalid text block style_json: {e}"))
    }

    /// Serialize to compact JSON for `album_text_blocks.style_json`.
    pub fn to_json_string(&self) -> std::result::Result<String, String> {
        serde_json::to_string(self)
            .map_err(|e| format!("Failed to serialize text block style: {e}"))
    }

    /// Emit the canonical `key=value` header options string for `NATIVE_TEXT_BLOCK_START (...)`.
    pub fn to_header_options(&self) -> String {
        let mut parts = vec![
            format!("font={}", self.font.trim().to_ascii_uppercase()),
            format!("size={}", fmt_num(self.size_pt)),
            format!("align={}", self.align.trim().to_ascii_uppercase()),
            format!("color={}", format_option_value(&self.color)),
            format!("line_spacing={}", fmt_num(self.line_spacing)),
            format!("format={}", self.format.trim().to_ascii_lowercase()),
        ];
        if self.pad_l_mm > 0.0 {
            parts.push(format!("pad_l={}", fmt_num(self.pad_l_mm)));
        }
        if self.pad_r_mm > 0.0 {
            parts.push(format!("pad_r={}", fmt_num(self.pad_r_mm)));
        }
        parts.push(format!("vspace={}", fmt_num(self.vspace_mm)));
        let cols = self.columns.trim();
        if !cols.is_empty() && cols != "1" {
            parts.push(format!("columns={cols}"));
            parts.push(format!("column_gap={}", fmt_num(self.column_gap_mm)));
            parts.push(format!(
                "column_flow={}",
                self.column_flow.trim().to_ascii_lowercase()
            ));
            if self.column_rule_mm > 0.0 {
                parts.push(format!("column_rule={}", fmt_num(self.column_rule_mm)));
                parts.push(format!(
                    "column_rule_color={}",
                    format_option_value(&self.column_rule_color)
                ));
            }
            if self.title_span {
                parts.push("title_span=true".to_string());
            }
        }
        if self.box_border_mm > 0.0 {
            parts.push(format!("box_border={}", fmt_num(self.box_border_mm)));
            parts.push(format!(
                "box_border_color={}",
                format_option_value(&self.box_border_color)
            ));
        }
        let fill = self.box_fill.trim();
        if !fill.is_empty() && !fill.eq_ignore_ascii_case("none") {
            parts.push(format!("box_fill={}", format_option_value(fill)));
        }
        if self.box_border_mm > 0.0 || (!fill.is_empty() && !fill.eq_ignore_ascii_case("none")) {
            parts.push(format!("box_pad={}", fmt_num(self.box_pad_mm)));
        }
        if self.keep_together {
            parts.push("keep_together=true".to_string());
        }
        parts.join(" ")
    }

    /// Validate all fields using the exact same parser used by the Native PDF renderer.
    pub fn validate(&self) -> std::result::Result<(), String> {
        let default_black = NamedColour::parse("black")?;
        let opts = self.to_header_options();
        parse_header_options(&opts, default_black).map(|_| ())
    }

    /// Parse the configured column ratio vector (e.g. `"2"` -> `[50.0, 50.0]`, `"60:40"` -> `[60.0, 40.0]`).
    pub fn parsed_column_percentages(&self) -> Vec<f64> {
        let raw = self.columns.trim();
        if raw.is_empty() || raw == "1" {
            return vec![100.0];
        }
        if raw == "2" {
            return vec![50.0, 50.0];
        }
        if raw == "3" {
            return vec![33.33, 33.33, 33.34];
        }
        let nums: Vec<f64> = raw
            .split(':')
            .filter_map(|p| p.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .collect();
        if nums.len() >= 2 {
            let sum: f64 = nums.iter().sum();
            if sum > 0.0 {
                return nums.into_iter().map(|v| (v / sum) * 100.0).collect();
            }
        }
        vec![100.0]
    }
}

/// A persisted collector text block row from `album_text_blocks`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlbumTextBlock {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub country: String,
    pub title: String,
    #[serde(default = "default_anchor_type")]
    pub anchor_type: String,
    #[serde(default)]
    pub anchor_key: String,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub page_break_before: bool,
    #[serde(default = "default_true")]
    pub page_break_after: bool,
    #[serde(default)]
    pub body_markdown: String,
    #[serde(default)]
    pub style: TextBlockStyleConfig,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_anchor_type() -> String {
    "country_intro".to_string()
}

fn default_source() -> String {
    "manual".to_string()
}

fn default_true() -> bool {
    true
}

impl AlbumTextBlock {
    /// Validate anchor, source, title, and embedded `TextBlockStyleConfig`.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("Text block title cannot be empty".to_string());
        }
        if !VALID_ANCHOR_TYPES.contains(&self.anchor_type.trim()) {
            return Err(format!(
                "Invalid anchor_type '{}'; expected one of: {}",
                self.anchor_type,
                VALID_ANCHOR_TYPES.join(", ")
            ));
        }
        if matches!(self.anchor_type.trim(), "series_above" | "series_below")
            && self.anchor_key.trim().is_empty()
        {
            return Err(format!(
                "anchor_type '{}' requires a series name in anchor_key",
                self.anchor_type
            ));
        }
        if !VALID_SOURCES.contains(&self.source.trim()) {
            return Err(format!(
                "Invalid source '{}'; expected one of: {}",
                self.source,
                VALID_SOURCES.join(", ")
            ));
        }
        self.style.validate()
    }
}

/// Returns `true` when the optional `album_text_blocks` table exists in `conn`.
pub fn album_text_blocks_table_exists(conn: &Connection) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='album_text_blocks')",
        [],
        |r| r.get::<_, i64>(0),
    )
    .map(|v| v != 0)
    .unwrap_or(false)
}

fn row_to_text_block(row: &rusqlite::Row<'_>) -> rusqlite::Result<AlbumTextBlock> {
    let style_raw: String = row.get(10)?;
    let style = TextBlockStyleConfig::from_json_str(&style_raw).unwrap_or_default();
    Ok(AlbumTextBlock {
        id: Some(row.get(0)?),
        country: row.get(1)?,
        title: row.get(2)?,
        anchor_type: row.get(3)?,
        anchor_key: row.get(4)?,
        sort_order: row.get(5)?,
        enabled: row.get::<_, i64>(6)? != 0,
        page_break_before: row.get::<_, i64>(7)? != 0,
        page_break_after: row.get::<_, i64>(8)? != 0,
        body_markdown: row.get(9)?,
        style,
        source: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

/// List all text blocks (optionally filtered by case-insensitive country), ordered by `sort_order, id`.
/// Returns an empty vector gracefully when `album_text_blocks` has not been opted into yet.
pub fn list_text_blocks(
    conn: &Connection,
    country: Option<&str>,
) -> rusqlite::Result<Vec<AlbumTextBlock>> {
    if !album_text_blocks_table_exists(conn) {
        return Ok(Vec::new());
    }
    let mut blocks = Vec::new();
    if let Some(c) = country.map(str::trim).filter(|s| !s.is_empty()) {
        let mut stmt = conn.prepare(
            "SELECT id, country, title, anchor_type, anchor_key, sort_order, enabled,
                    page_break_before, page_break_after, body_markdown, style_json,
                    source, created_at, updated_at
             FROM album_text_blocks
             WHERE lower(trim(country)) = lower(trim(?1)) OR trim(country) = ''
             ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![c], row_to_text_block)?;
        for r in rows {
            blocks.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, country, title, anchor_type, anchor_key, sort_order, enabled,
                    page_break_before, page_break_after, body_markdown, style_json,
                    source, created_at, updated_at
             FROM album_text_blocks
             ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = stmt.query_map([], row_to_text_block)?;
        for r in rows {
            blocks.push(r?);
        }
    }
    Ok(blocks)
}

/// List only enabled text blocks, ordered by `sort_order, id`.
pub fn list_enabled_text_blocks(
    conn: &Connection,
    country: Option<&str>,
) -> rusqlite::Result<Vec<AlbumTextBlock>> {
    Ok(list_text_blocks(conn, country)?
        .into_iter()
        .filter(|b| b.enabled)
        .collect())
}

/// Fetch a single text block by primary key `id`.
pub fn get_text_block(conn: &Connection, id: i64) -> rusqlite::Result<Option<AlbumTextBlock>> {
    if !album_text_blocks_table_exists(conn) {
        return Ok(None);
    }
    conn.query_row(
        "SELECT id, country, title, anchor_type, anchor_key, sort_order, enabled,
                page_break_before, page_break_after, body_markdown, style_json,
                source, created_at, updated_at
         FROM album_text_blocks
         WHERE id = ?1",
        params![id],
        row_to_text_block,
    )
    .optional()
}

/// Insert or update a text block after validating all fields.
/// Returns a helpful error if the optional `album_text_blocks` table has not been enabled yet.
pub fn save_text_block(
    conn: &Connection,
    block: &AlbumTextBlock,
) -> std::result::Result<AlbumTextBlock, String> {
    if !album_text_blocks_table_exists(conn) {
        return Err(
            "The optional album_text_blocks table is not enabled in this database yet. Click 'Update Database Safely' in Review UI first."
                .to_string(),
        );
    }
    block.validate()?;
    let style_json = block.style.to_json_string()?;
    let country = block.country.trim();
    let title = block.title.trim();
    let anchor_type = block.anchor_type.trim();
    let anchor_key = block.anchor_key.trim();
    let source = block.source.trim();
    let enabled_int: i64 = if block.enabled { 1 } else { 0 };
    let pb_before_int: i64 = if block.page_break_before { 1 } else { 0 };
    let pb_after_int: i64 = if block.page_break_after { 1 } else { 0 };

    let saved_id = if let Some(id) = block.id {
        let updated = conn
            .execute(
                "UPDATE album_text_blocks
                 SET country = ?1, title = ?2, anchor_type = ?3, anchor_key = ?4,
                     sort_order = ?5, enabled = ?6, page_break_before = ?7,
                     page_break_after = ?8, body_markdown = ?9, style_json = ?10,
                     source = ?11, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?12",
                params![
                    country,
                    title,
                    anchor_type,
                    anchor_key,
                    block.sort_order,
                    enabled_int,
                    pb_before_int,
                    pb_after_int,
                    &block.body_markdown,
                    &style_json,
                    source,
                    id,
                ],
            )
            .map_err(|e| format!("Failed updating album_text_blocks row {id}: {e}"))?;
        if updated == 0 {
            return Err(format!("Text block id={id} was not found"));
        }
        id
    } else {
        let next_order = if block.sort_order > 0 {
            block.sort_order
        } else {
            conn.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM album_text_blocks",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
        };
        conn.execute(
            "INSERT INTO album_text_blocks (
                 country, title, anchor_type, anchor_key, sort_order, enabled,
                 page_break_before, page_break_after, body_markdown, style_json, source
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                country,
                title,
                anchor_type,
                anchor_key,
                next_order,
                enabled_int,
                pb_before_int,
                pb_after_int,
                &block.body_markdown,
                &style_json,
                source,
            ],
        )
        .map_err(|e| format!("Failed inserting album_text_blocks row: {e}"))?;
        conn.last_insert_rowid()
    };

    get_text_block(conn, saved_id)
        .map_err(|e| format!("Failed reloading saved text block {saved_id}: {e}"))?
        .ok_or_else(|| format!("Saved text block id={saved_id} disappeared after commit"))
}

/// Delete a text block by `id`. Returns number of deleted rows (0 or 1).
pub fn delete_text_block(conn: &Connection, id: i64) -> rusqlite::Result<usize> {
    if !album_text_blocks_table_exists(conn) {
        return Ok(0);
    }
    conn.execute("DELETE FROM album_text_blocks WHERE id = ?1", params![id])
}

/// Persist a new `sort_order` sequence (0, 1, 2, ...) for the given text block IDs.
pub fn reorder_text_blocks(conn: &Connection, ordered_ids: &[i64]) -> rusqlite::Result<usize> {
    if !album_text_blocks_table_exists(conn) {
        return Ok(0);
    }
    let mut updated = 0usize;
    for (idx, id) in ordered_ids.iter().enumerate() {
        updated += conn.execute(
            "UPDATE album_text_blocks
             SET sort_order = ?1, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?2",
            params![idx as i64, id],
        )?;
    }
    Ok(updated)
}

/// Return distinct series names and distinct years from `stamps` for Review UI anchor pickers.
pub fn list_anchor_choices(conn: &Connection) -> (Vec<String>, Vec<i32>) {
    let mut series_list = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT DISTINCT trim(series)
         FROM stamps
         WHERE series IS NOT NULL AND trim(series) != ''
         ORDER BY MIN(COALESCE(year, 9999)) ASC, trim(series) ASC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for s in rows.flatten() {
                series_list.push(s);
            }
        }
    } else if let Ok(mut stmt) = conn.prepare(
        "SELECT DISTINCT trim(series)
         FROM stamps
         WHERE series IS NOT NULL AND trim(series) != ''
         ORDER BY trim(series) ASC",
    ) && let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0))
    {
        for s in rows.flatten() {
            series_list.push(s);
        }
    }

    let mut years = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT DISTINCT year
         FROM stamps
         WHERE year IS NOT NULL AND year > 0
         ORDER BY year ASC",
    ) && let Ok(rows) = stmt.query_map([], |r| r.get::<_, i32>(0))
    {
        for y in rows.flatten() {
            years.push(y);
        }
    }

    (series_list, years)
}

fn escape_albumeasy_quoted(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "")
        .replace('\n', "\\n")
}

fn plain_text_from_spans(spans: &[crate::native_pdf::text_block::InlineSpan]) -> String {
    let mut out = String::new();
    for sp in spans {
        out.push_str(&sp.text);
    }
    out
}

fn bold_font_for(base: &str) -> &'static str {
    match base.trim().to_ascii_uppercase().as_str() {
        "HN" | "HB" | "HI" | "HS" => "HB",
        "CN" | "CB" | "CI" | "CS" => "CB",
        _ => "TB",
    }
}

fn italic_font_for(base: &str) -> &'static str {
    match base.trim().to_ascii_uppercase().as_str() {
        "HN" | "HB" | "HI" | "HS" => "HI",
        "CN" | "CB" | "CI" | "CS" => "CI",
        _ => "TI",
    }
}

fn emit_legacy_items<W: Write>(
    writer: &mut W,
    items: &[TextBlockItem],
    style: &TextBlockStyleConfig,
    pad_l: f64,
    pad_r: f64,
) -> std::io::Result<()> {
    let font = style.font.trim().to_ascii_uppercase();
    let bold_font = bold_font_for(&font);
    let italic_font = italic_font_for(&font);
    let align = match style.align.trim().to_ascii_uppercase().as_str() {
        "CENTER" | "CENTRE" => "CENTRE",
        "RIGHT" => "RIGHT",
        "JUSTIFIED" | "JUSTIFY" => "JUSTIFIED",
        _ => "LEFT",
    };

    for item in items {
        match item {
            TextBlockItem::Heading { level, spans } => {
                let text = plain_text_from_spans(spans);
                if text.trim().is_empty() {
                    continue;
                }
                let scale = match level {
                    1 => 1.45,
                    2 => 1.25,
                    _ => 1.10,
                };
                let sz = (style.size_pt * scale).round().max(8.0);
                writeln!(
                    writer,
                    "PAGE_TEXT ({} {} \"{}\" 3.0)",
                    bold_font,
                    fmt_num(sz),
                    escape_albumeasy_quoted(text.trim())
                )?;
            }
            TextBlockItem::Paragraph { spans } => {
                let text = plain_text_from_spans(spans);
                if text.trim().is_empty() {
                    continue;
                }
                writeln!(
                    writer,
                    "PAGE_TEXT_PARAGRAPH_START ({} {} {} {:.1} {:.1} {:.1})",
                    font,
                    fmt_num(style.size_pt),
                    align,
                    pad_l,
                    style.vspace_mm.max(2.0),
                    pad_r
                )?;
                writeln!(writer, "{}", text.trim())?;
                writeln!(writer, "PAGE_TEXT_PARAGRAPH_END")?;
            }
            TextBlockItem::BulletItem { spans } => {
                let text = plain_text_from_spans(spans);
                if text.trim().is_empty() {
                    continue;
                }
                writeln!(
                    writer,
                    "PAGE_TEXT_PARAGRAPH_START ({} {} LEFT {:.1} 2.0 {:.1})",
                    font,
                    fmt_num(style.size_pt),
                    pad_l + 4.0,
                    pad_r
                )?;
                writeln!(writer, "- {}", text.trim())?;
                writeln!(writer, "PAGE_TEXT_PARAGRAPH_END")?;
            }
            TextBlockItem::NumberedItem { label, spans } => {
                let text = plain_text_from_spans(spans);
                if text.trim().is_empty() {
                    continue;
                }
                writeln!(
                    writer,
                    "PAGE_TEXT_PARAGRAPH_START ({} {} LEFT {:.1} 2.0 {:.1})",
                    font,
                    fmt_num(style.size_pt),
                    pad_l + 4.0,
                    pad_r
                )?;
                writeln!(writer, "{} {}", label, text.trim())?;
                writeln!(writer, "PAGE_TEXT_PARAGRAPH_END")?;
            }
            TextBlockItem::Blockquote { spans } => {
                let text = plain_text_from_spans(spans);
                if text.trim().is_empty() {
                    continue;
                }
                writeln!(
                    writer,
                    "PAGE_TEXT_PARAGRAPH_START ({} {} LEFT {:.1} 3.0 {:.1})",
                    italic_font,
                    fmt_num(style.size_pt),
                    pad_l + 6.0,
                    pad_r
                )?;
                writeln!(writer, "{}", text.trim())?;
                writeln!(writer, "PAGE_TEXT_PARAGRAPH_END")?;
            }
            TextBlockItem::HorizontalRule => {
                writeln!(writer, "PAGE_RULE_H (0.25 0.0 4.0)")?;
            }
            TextBlockItem::ColumnBreak => {}
        }
    }
    Ok(())
}

/// Emit a collector text block into a generated `.txt` album stream with:
/// 1. `# NATIVE_TEXT_BLOCK_BEGIN <json>` so `convert_txt_to_stampalbum` emits the full
///    native `NATIVE_TEXT_BLOCK_START (...) ... NATIVE_TEXT_BLOCK_END`, AND
/// 2. 100% AlbumEasy 4.5.0-compatible fallback commands (`PAGE_TEXT`, `PAGE_TEXT_PARAGRAPH_START`,
///    and `PAGE_COLUMN_START/NEXT/STOP` for 2-column blocks), closed by `# NATIVE_TEXT_BLOCK_END`.
pub fn emit_text_block_for_album<W: Write>(
    writer: &mut W,
    block: &AlbumTextBlock,
    emit_page_start: bool,
) -> std::io::Result<()> {
    if block.body_markdown.trim().is_empty() {
        return Ok(());
    }
    if emit_page_start {
        writeln!(
            writer,
            "### Text Block: {} ###",
            block.title.replace('\n', " ")
        )?;
        writeln!(writer, "PAGE_START")?;
    } else {
        writeln!(writer, "# Text Block: {}", block.title.replace('\n', " "))?;
    }

    let payload = NativeTextBlockMarkerPayload {
        options: block.style.to_header_options(),
        body: block.body_markdown.clone(),
    };
    if let Ok(json) = serde_json::to_string(&payload) {
        writeln!(writer, "{NATIVE_TEXT_BLOCK_BEGIN_MARKER}{json}")?;
    }

    // Legacy AlbumEasy 4.5.0 fallback projection
    let fmt = if block.style.format.trim().eq_ignore_ascii_case("plain") {
        TextBlockFormat::Plain
    } else {
        TextBlockFormat::Markdown
    };
    let mut items = parse_body(&block.body_markdown, fmt);
    let col_pcts = block.style.parsed_column_percentages();
    let has_box_or_rule = block.style.box_border_mm > 0.0
        || (!block.style.box_fill.trim().is_empty()
            && !block.style.box_fill.trim().eq_ignore_ascii_case("none"))
        || block.style.column_rule_mm > 0.0;
    if has_box_or_rule {
        writeln!(
            writer,
            "# NATIVE-ONLY: box border/fill/column_rule omitted in .txt"
        )?;
    }

    let color_trimmed = block.style.color.trim();
    let emit_color = !color_trimmed.is_empty()
        && !color_trimmed.eq_ignore_ascii_case("black")
        && !color_trimmed.starts_with('#')
        && !color_trimmed.to_ascii_lowercase().starts_with("rgb(");
    if emit_color {
        writeln!(writer, "COLOUR_PAGE_TEXT ({color_trimmed})")?;
    }

    if col_pcts.len() == 2 {
        // Optional full-width spanning H1 title before columns
        if block.style.title_span
            && let Some(TextBlockItem::Heading { level: 1, .. }) = items.first()
        {
            let h1 = items.remove(0);
            emit_legacy_items(
                writer,
                &[h1],
                &block.style,
                block.style.pad_l_mm,
                block.style.pad_r_mm,
            )?;
        }

        let (left_items, right_items): (Vec<TextBlockItem>, Vec<TextBlockItem>) =
            if let Some(split_pos) = items
                .iter()
                .position(|it| matches!(it, TextBlockItem::ColumnBreak))
            {
                let mut right = items.split_off(split_pos);
                if !right.is_empty() {
                    right.remove(0);
                }
                (items, right)
            } else {
                let mid = items.len().div_ceil(2);
                let right = items.split_off(mid);
                (items, right)
            };

        let half_gap = (block.style.column_gap_mm / 2.0).max(0.0);
        writeln!(
            writer,
            "PAGE_COLUMN_START ({:.1} {:.1} {:.1} {:.1} {:.1})",
            col_pcts[0], block.style.pad_l_mm, half_gap, half_gap, block.style.pad_r_mm
        )?;
        emit_legacy_items(writer, &left_items, &block.style, 0.0, 0.0)?;
        writeln!(writer, "PAGE_COLUMN_NEXT")?;
        emit_legacy_items(writer, &right_items, &block.style, 0.0, 0.0)?;
        writeln!(writer, "PAGE_COLUMN_STOP")?;
    } else {
        if col_pcts.len() >= 3 {
            writeln!(
                writer,
                "# NATIVE-ONLY: {}-column layout projected to single column in .txt",
                col_pcts.len()
            )?;
        }
        emit_legacy_items(
            writer,
            &items,
            &block.style,
            block.style.pad_l_mm,
            block.style.pad_r_mm,
        )?;
    }

    if emit_color {
        writeln!(writer, "COLOUR_PAGE_TEXT (black)")?;
    }
    writeln!(writer, "{NATIVE_TEXT_BLOCK_END_MARKER}")?;
    Ok(())
}

/// Rough vertical height estimate (mm) for an inline `series_above` / `series_below` block
/// so the album generator's page-fit tracker accounts for its height on a stamp page.
pub fn estimate_inline_text_block_height_mm(block: &AlbumTextBlock) -> f64 {
    let lines = block
        .body_markdown
        .lines()
        .map(|l| (l.len() / 68).max(1))
        .sum::<usize>()
        .max(1);
    let line_h = block.style.size_pt * 0.352778 * block.style.line_spacing.clamp(1.0, 2.5);
    let cols = block.style.parsed_column_percentages().len().max(1) as f64;
    let box_extra = if block.style.box_border_mm > 0.0
        || (!block.style.box_fill.trim().is_empty()
            && !block.style.box_fill.trim().eq_ignore_ascii_case("none"))
    {
        block.style.box_pad_mm * 2.0 + 2.0
    } else {
        0.0
    };
    ((lines as f64) * line_h / cols) + box_extra + block.style.vspace_mm + 4.0
}

#[cfg(test)]
#[path = "text_blocks_tests.rs"]
mod tests;
