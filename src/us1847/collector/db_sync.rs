//! SQLite persistence, image downloads, and `us1847_stamps` -> `stamps` syncing.

use super::StampInfo;
use super::parsers::extract_year_from_text;
use log::{error, info};
use reqwest::blocking::Client;
use rusqlite::Connection;
use std::error::Error;
use std::io::Write;
use std::path::Path;

pub(super) fn insert_stamp_if_not_exists(
    conn: &Connection,
    series_id: i64,
    series_title: &str,
    stamp: &StampInfo,
) -> Result<(), Box<dyn Error>> {
    let exists = conn
        .query_row(
            "SELECT COUNT(*) FROM us1847_stamps WHERE scott_number = ?",
            rusqlite::params![&stamp.scott_number],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;

    if exists {
        conn.execute(
            "UPDATE us1847_stamps SET
                name = CASE WHEN name = '' THEN ? ELSE name END,
                color = CASE WHEN color = '' THEN ? ELSE color END,
                place_issued = CASE WHEN place_issued = '' THEN ? ELSE place_issued END,
                issue_date = CASE WHEN issue_date = '' THEN ? ELSE issue_date END,
                quantity_issued = CASE WHEN quantity_issued = '' THEN ? ELSE quantity_issued END,
                designer = CASE WHEN designer = '' THEN ? ELSE designer END,
                vignette = CASE WHEN vignette = '' THEN ? ELSE vignette END,
                frame = CASE WHEN frame = '' THEN ? ELSE frame END,
                lettering = CASE WHEN lettering = '' THEN ? ELSE lettering END,
                engraver = CASE WHEN engraver = '' THEN ? ELSE engraver END,
                printer = CASE WHEN printer = '' THEN ? ELSE printer END,
                perforation = CASE WHEN perforation = '' THEN ? ELSE perforation END,
                printing_details = CASE WHEN printing_details = '' THEN ? ELSE printing_details END,
                tagging = CASE WHEN tagging = '' THEN ? ELSE tagging END,
                collectible_varieties = CASE WHEN collectible_varieties = '' THEN ? ELSE collectible_varieties END,
                usage = CASE WHEN usage = '' THEN ? ELSE usage END,
                description = CASE WHEN description = '' THEN ? ELSE description END,
                stamp_type = CASE WHEN stamp_type = '' THEN ? ELSE stamp_type END,
                design_size = CASE WHEN design_size = '' THEN ? ELSE design_size END
             WHERE scott_number = ?",
            rusqlite::params![
                &stamp.name,
                &stamp.color,
                &stamp.place_issued,
                &stamp.issue_date,
                &stamp.quantity_issued,
                &stamp.designer,
                &stamp.vignette,
                &stamp.frame,
                &stamp.lettering,
                &stamp.engraver,
                &stamp.printer,
                &stamp.perforation,
                &stamp.printing_details,
                &stamp.tagging,
                &stamp.collectible_varieties,
                &stamp.usage,
                &stamp.description,
                &stamp.stamp_type,
                &stamp.design_size,
                &stamp.scott_number
            ],
        )?;
    } else {
        conn.execute(
            "INSERT INTO us1847_stamps (
                series_id, scott_number, denomination, name, color, place_issued, issue_date,
                quantity_issued, designer, vignette, frame, lettering, engraver, image_url, printer, perforation,
                printing_details, tagging, collectible_varieties, usage, description, stamp_type, design_size
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                series_id,
                &stamp.scott_number,
                &stamp.denomination,
                &stamp.name,
                &stamp.color,
                &stamp.place_issued,
                &stamp.issue_date,
                &stamp.quantity_issued,
                &stamp.designer,
                &stamp.vignette,
                &stamp.frame,
                &stamp.lettering,
                &stamp.engraver,
                &stamp.image_url,
                &stamp.printer,
                &stamp.perforation,
                &stamp.printing_details,
                &stamp.tagging,
                &stamp.collectible_varieties,
                &stamp.usage,
                &stamp.description,
                &stamp.stamp_type,
                &stamp.design_size
            ],
        )?;
    }

    // Always insert/update into the main stamps table for album generation
    let year = extract_year_from_text(&stamp.issue_date)
        .or_else(|| extract_year_from_text(series_title))
        .unwrap_or(0);
    let series_label = if !series_title.trim().is_empty() {
        series_title.trim().to_string()
    } else if year > 0 {
        year.to_string()
    } else {
        "Unknown Series".to_string()
    };
    let uniq_key = format!("US|{}|{}", year, stamp.scott_number);

    conn.execute(
        "INSERT OR REPLACE INTO stamps (
            country, series, year, month, month_num, day, sg_number, denomination, color, description,
            stamps_issued, remote_image_url, original_image_url, image_path, design, engraving, perforation,
            uniq_key
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rusqlite::params![
            "United States",
            series_label,
            year,
            "",
            0,
            "",
            &stamp.scott_number,
            &stamp.denomination,
            &stamp.color,
            &stamp.description,
            &stamp.quantity_issued,
            &stamp.image_url,
            &stamp.image_url,
            format!("images/{}.jpg", stamp.scott_number),
            &stamp.designer,
            &stamp.engraver,
            &stamp.perforation,
            uniq_key
        ],
    )?;

    Ok(())
}

pub(super) fn download_stamp_images(
    client: &Client,
    conn: &Connection,
    series_id: i64,
    series_title: &str,
    image_path: &str,
    overwrite_images: bool,
    base_url: &str,
) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(image_path)?;

    let mut stmt = conn.prepare(
        "SELECT scott_number, image_url FROM us1847_stamps WHERE series_id = ? AND image_url != ''",
    )?;
    let stamp_iter = stmt.query_map([series_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    for stamp_result in stamp_iter {
        let (scott_number, image_url) = stamp_result?;
        let filename = format!("{}.jpg", scott_number);
        let filepath = Path::new(image_path).join(&filename);

        if filepath.exists() && !overwrite_images {
            info!("Image {} already exists, skipping", filename);
            continue;
        }

        info!("Downloading image for {} from {}", scott_number, image_url);

        match client.get(&image_url).header("Referer", base_url).send() {
            Ok(resp) => {
                if resp.status().is_success() {
                    match resp.bytes() {
                        Ok(bytes) => match std::fs::File::create(&filepath) {
                            Ok(mut file) => {
                                if let Err(e) = file.write_all(&bytes) {
                                    error!("Failed to write image {}: {}", filename, e);
                                } else {
                                    info!("Successfully downloaded image {}", filename);
                                    if let Err(e) =
                                        crate::db_utils::persist_image_dimensions_from_file(
                                            conn,
                                            "United States",
                                            series_title,
                                            &scott_number,
                                            &filepath.to_string_lossy(),
                                        )
                                    {
                                        error!(
                                            "Failed to update image dimensions for {}: {}",
                                            scott_number, e
                                        );
                                    }
                                }
                            }
                            Err(e) => {
                                error!("Failed to create image file {}: {}", filename, e);
                            }
                        },
                        Err(e) => {
                            error!("Failed to read image bytes for {}: {}", filename, e);
                        }
                    }
                } else {
                    error!("HTTP error downloading {}: {}", image_url, resp.status());
                }
            }
            Err(e) => {
                error!("Failed to download image {}: {}", image_url, e);
            }
        }
    }

    Ok(())
}

pub fn sync_us1847_to_stamps(
    conn: &Connection,
    series_id: i64,
    series_title: &str,
) -> Result<(), Box<dyn Error>> {
    let mut stmt = conn.prepare(
        "SELECT scott_number, denomination, name, place_issued, issue_date, quantity_issued, designer, engraver, printer, perforation, printing_details, description, image_url, color FROM us1847_stamps WHERE series_id = ?",
    )?;
    let stamp_iter = stmt.query_map([series_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
            row.get::<_, String>(10)?,
            row.get::<_, String>(11)?,
            row.get::<_, String>(12)?,
            row.get::<_, String>(13)?,
        ))
    })?;

    for stamp_result in stamp_iter {
        let (
            scott_number,
            denomination,
            _name,
            place_issued,
            issue_date,
            quantity_issued,
            designer,
            engraver,
            _printer,
            perforation,
            _printing_details,
            description,
            image_url,
            color,
        ) = stamp_result?;

        let image_path = if image_url.is_empty() {
            String::new()
        } else {
            format!("images/{}.jpg", scott_number)
        };
        let year = extract_year_from_text(&issue_date)
            .or_else(|| extract_year_from_text(series_title))
            .unwrap_or(0);
        let context = format!("{} - {}", place_issued, issue_date);

        let si = crate::db_utils::StampInsert {
            country: "United States".to_string(),
            series: series_title.to_string(),
            year,
            month: String::new(),
            month_num: String::new(),
            day: String::new(),
            sg_number: scott_number.clone(),
            type_: "Postage Stamp".to_string(),
            denomination,
            color,
            description,
            stamps_issued: quantity_issued,
            mint_condition: String::new(),
            unused: String::new(),
            used: String::new(),
            letter_fdc: String::new(),
            currency: "USD".to_string(),
            image_path: image_path.clone(),
            remote_image_url: image_url.clone(),
            original_image_url: image_url,
            watermark: String::new(),
            design: designer,
            engraving: engraver,
            perforation,
            context,
        };
        crate::db_utils::insert_stamp_from_struct(conn, &si)?;

        if !image_path.is_empty() {
            let full_path = format!("Albums/{}/{}", series_title.replace(' ', "-"), image_path);
            let _ = crate::db_utils::updates::persist_image_dimensions_from_file(
                conn,
                "United States",
                series_title,
                &scott_number,
                &full_path,
            );
        }
    }

    Ok(())
}
