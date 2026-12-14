//! Optional album cover page emission (coat of arms, country flag, and title).

use crate::album_globals::generator::emit::{EmitContext, emit_image_only};
use crate::album_globals::generator::helpers::RowSpacingMode;
use crate::album_globals::generator::layout;
use crate::config::Config;
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

pub(super) fn cover_image_reference(path: &Path) -> Option<String> {
    if !path.is_file() {
        log::warn!(
            "Cover image omitted because it is not a file: {}",
            path.display()
        );
        return None;
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| format!("images/{}", name))
}

fn emit_fallback_cover_title<W: Write>(
    writer: &mut W,
    album_name: &str,
    cfg: &Config,
    title_size: f32,
) {
    let top_vspace = cfg.flag_cover_text_only_vspace_top.unwrap_or(24.0);
    let after_vspace = cfg.flag_cover_text_only_vspace_after.unwrap_or(18.0);
    let _ = layout::write_page_vspace(writer, top_vspace as f64);
    let _ = layout::emit_row_start(writer, RowSpacingMode::FS, cfg);
    let _ = writeln!(
        writer,
        "PAGE_TEXT_CENTRE (TB {} \"{}\" 1.0)",
        title_size as i32,
        album_name.replace("\\n", " ")
    );
    let _ = layout::write_page_vspace(writer, after_vspace as f64);
}

/// Emits the cover page (flag, coat of arms, and/or title) and returns the updated page counter.
pub(super) async fn emit_cover_page<W: Write>(
    writer: &mut W,
    album_name: &str,
    cfg: &Config,
    cfg_row_start_es: bool,
    mut page_counter: usize,
) -> usize {
    page_counter += 1;

    let _ = writeln!(
        writer,
        "################################################################################"
    );
    let _ = writeln!(writer, "### Page {} ###", page_counter);
    let _ = writeln!(writer, "### {} Flag ###", album_name);
    let _ = layout::write_page_start(writer);

    let album_images_dir = crate::file_utils::resolve_album_dir(album_name)
        .join("images")
        .to_string_lossy()
        .to_string();

    // Asset failures must not prevent the textual cover from being emitted.
    let mut flag_path_opt: Option<String> = None;
    let mut coat_path_opt: Option<String> = None;
    match crate::flagdb::copy_flag_for_album(album_name, &album_images_dir, "w320").await {
        Ok(p) => {
            flag_path_opt = cover_image_reference(Path::new(&p));
        }
        Err(error) => log::warn!("Cover flag unavailable for {album_name:?}: {error}"),
    }
    match crate::flagdb::copy_coa_for_album(album_name, &album_images_dir).await {
        Ok(p) => {
            coat_path_opt = cover_image_reference(Path::new(&p));
        }
        Err(error) => log::warn!("Cover coat of arms unavailable for {album_name:?}: {error}"),
    }

    // Fall back to a pre-existing local coat_of_arms.png or coat_of_arms.svg if present.
    if coat_path_opt.is_none() {
        let png_candidate = Path::new(&album_images_dir).join("coat_of_arms.png");
        let svg_candidate = Path::new(&album_images_dir).join("coat_of_arms.svg");
        if png_candidate.is_file() {
            coat_path_opt = cover_image_reference(&png_candidate);
        } else if svg_candidate.is_file() {
            coat_path_opt = cover_image_reference(&svg_candidate);
        }
    }

    // If flag and coat refer to the same image path, prefer showing the coat only.
    if let (Some(coat_p), Some(flag_p)) = (coat_path_opt.as_ref(), flag_path_opt.as_ref())
        && coat_p == flag_p
    {
        flag_path_opt = None;
    }

    let raw_elements: Vec<String> = cfg
        .flag_cover_elements
        .clone()
        .unwrap_or_else(|| vec!["coat".to_string(), "flag".to_string(), "name".to_string()]);

    let mut seen: HashSet<String> = HashSet::new();
    let mut elements: Vec<String> = Vec::new();
    for e in raw_elements.into_iter() {
        if seen.insert(e.clone()) {
            elements.push(e);
        }
    }

    let any_present = coat_path_opt.is_some() || flag_path_opt.is_some();
    let name_included = elements.iter().any(|e| e.as_str() == "name");
    let top_vspace = cfg.flag_cover_page_vspace_top.unwrap_or(40.0);
    let after_vspace_default = cfg.flag_cover_image_vspace_after.unwrap_or(12.0);

    if any_present {
        // Isolate cover image settings so coat/flag rendering does not affect stamp pages.
        let _ = writeln!(writer, "ALBUM_STAMP_SETTINGS_SAVE");
        let _ = writeln!(writer, "ALBUM_STAMP_IMG_ASPECT_RATIO (true)");
        let _ = layout::write_page_vspace(writer, top_vspace as f64);
    }

    for elem in elements.iter() {
        match elem.as_str() {
            "coat" => {
                if let Some(cp) = coat_path_opt.as_ref() {
                    if cfg_row_start_es {
                        let _ = layout::emit_row_start(writer, RowSpacingMode::FS, cfg);
                    }
                    let coat_bg_color = cfg.color_stamp_background.as_deref().unwrap_or("black");
                    let _ = writeln!(writer, "COLOR_STAMP_BACKGROUND({})", coat_bg_color);
                    let coat_w = cfg.flag_cover_coat_img_w_mm.unwrap_or(80.0);
                    let coat_h = cfg.flag_cover_coat_img_h_mm.unwrap_or(100.0);
                    let _ = writeln!(writer, "# Coat of arms for album (if available)");
                    let ctx = EmitContext {
                        emit_width: coat_w as f64,
                        emit_height: coat_h as f64,
                        image_path: cp,
                        left: "",
                        centre: "",
                        right: "",
                        sh_font: "",
                        sh_size: 0,
                        sh_label: "",
                        sgnum: "",
                        stamp_name: None,
                        perforation: None,
                        include_perforation: false,
                    };
                    let _ = emit_image_only(writer, &ctx, Some("NO_FRAME"));
                    let _ = layout::write_page_vspace(writer, 6.0_f64);
                }
            }
            "flag" => {
                if let Some(fp) = flag_path_opt.as_ref() {
                    if cfg_row_start_es {
                        let _ = layout::emit_row_start(writer, RowSpacingMode::FS, cfg);
                    }
                    let _ = writeln!(writer, "# Cover flag image for album");
                    let img_w = cfg.flag_cover_img_w_mm.unwrap_or(160.0);
                    let img_h = cfg.flag_cover_img_h_mm.unwrap_or(80.0);
                    let ctx = EmitContext {
                        emit_width: img_w as f64,
                        emit_height: img_h as f64,
                        image_path: fp,
                        left: "",
                        centre: "",
                        right: "",
                        sh_font: "",
                        sh_size: 0,
                        sh_label: "",
                        sgnum: "",
                        stamp_name: None,
                        perforation: None,
                        include_perforation: false,
                    };
                    let _ = emit_image_only(writer, &ctx, Some("NO_FRAME"));
                    let default_bg = cfg.color_stamp_background.as_deref().unwrap_or("black");
                    let _ = writeln!(writer, "COLOR_STAMP_BACKGROUND({})", default_bg);
                    let _ = layout::write_page_vspace(writer, after_vspace_default as f64);
                }
            }
            "name" => {
                if cfg_row_start_es {
                    let _ = layout::emit_row_start(writer, RowSpacingMode::FS, cfg);
                }
                let title_size = cfg.flag_cover_image_title_size.unwrap_or(32.0);
                let _ = writeln!(
                    writer,
                    "PAGE_TEXT_CENTRE (TB {} \"{}\" 1.0)",
                    title_size as i32,
                    album_name.replace("\\n", " ")
                );
            }
            _ => {}
        }
    }

    if !any_present {
        if !name_included {
            let configured_size = cfg.flag_cover_text_only_title_size.unwrap_or(48.0);
            let _title_scale = cfg.flag_cover_text_only_title_scale.unwrap_or(1.0);
            let max_safe_size = (180.0 / (album_name.chars().count().max(1) as f32 * 0.22))
                .clamp(12.0, configured_size);
            emit_fallback_cover_title(writer, album_name, cfg, max_safe_size);
        }
    } else {
        if !name_included {
            let title_size = cfg.flag_cover_text_only_title_size.unwrap_or(48.0);
            emit_fallback_cover_title(writer, album_name, cfg, title_size);
        }
        let _ = writeln!(writer, "ALBUM_STAMP_SETTINGS_RESTORE");
    }

    let _ = writeln!(
        writer,
        "################################################################################"
    );

    page_counter
}
