use super::*;
use crate::native_pdf::albumeasy::{convert_txt_to_stampalbum, render_file_with_config};

#[test]
fn empty_style_serializes_to_empty_and_emits_nothing() {
    let style = StampNativeStyle::default();
    assert!(style.is_empty());
    assert_eq!(style.to_json_string(), "");
    assert!(style.emit_pre_commands().is_empty());
    assert!(style.emit_post_commands().is_empty());
}

#[test]
fn legacy_double_border_and_left_right_footer_align_normalize_gracefully() {
    let raw_json = r##"{
        "background_color": "mistyrose",
        "border_color": "darkred",
        "border_style": "DOUBLE",
        "inner_border_enabled": true,
        "inner_border_offset_mm": 0.7,
        "inner_border_width_mm": 0.35,
        "inner_border_style": "DOUBLE",
        "inner_border_color": "#2477eb",
        "footer_text_align": "LEFT"
    }"##;
    let parsed = StampNativeStyle::from_json_str(raw_json).expect("legacy json parses");
    assert_eq!(parsed.border_style, "SOLID");
    assert_eq!(parsed.inner_border_style, "SOLID");
    assert_eq!(parsed.footer_text_align, "ALIGN");
    let pre = parsed.emit_pre_commands();
    assert!(pre.iter().any(|l| l == "NATIVE_STAMP_BORDER_STYLE (SOLID)"));
    assert!(
        pre.iter()
            .any(|l| l == "NATIVE_STAMP_INNER_BORDER_STYLE (SOLID)")
    );
    assert!(
        pre.iter()
            .any(|l| l == "COLOR_STAMP_INNER_BORDER (#2477eb)")
    );
    assert!(
        pre.iter()
            .any(|l| l == "NATIVE_STAMP_FOOTER_TEXT_ALIGN (ALIGN)")
    );
}

#[test]
fn partial_image_policy_preserves_album_defaults_via_inherit() {
    let style = StampNativeStyle {
        grayscale: Some(true),
        ..Default::default()
    };
    let pre = style.emit_pre_commands();
    assert!(pre.iter().any(|l| {
        l == "NATIVE_STAMP_IMAGE_POLICY (INHERIT INHERIT INHERIT INHERIT INHERIT GRAYSCALE INHERIT)"
    }));

    let pad_only = StampNativeStyle {
        padding_unit: "PERCENT".to_string(),
        padding_h: Some(12.0),
        ..Default::default()
    };
    let pre_pad = pad_only.emit_pre_commands();
    assert!(pre_pad.iter().any(|l| {
        l == "NATIVE_STAMP_IMAGE_POLICY (PERCENT 12.00 INHERIT INHERIT INHERIT INHERIT INHERIT)"
    }));
}

#[test]
fn blank_inner_border_color_inherits_outer_border_color() {
    let style = StampNativeStyle {
        border_color: "darkgreen".to_string(),
        inner_border_enabled: true,
        ..Default::default()
    };
    let pre = style.emit_pre_commands();
    assert!(
        pre.iter()
            .any(|l| l == "COLOR_STAMP_INNER_BORDER (darkgreen)")
    );
}

#[test]
fn box_size_adjust_emits_relative_delta_command() {
    let style = StampNativeStyle {
        box_size_adjust_mm: Some(4.0),
        ..Default::default()
    };
    let pre = style.emit_pre_commands();
    assert!(
        pre.iter()
            .any(|l| l == "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (4.00)")
    );
    assert!((box_size_adjust_from_json(&style.to_json_string()) - 4.0).abs() < 1e-6);
}

#[test]
fn validate_rejects_invalid_border_style_color_align_and_percent_padding() {
    let bad_border = StampNativeStyle {
        border_style: "DOUBLE".to_string(),
        ..Default::default()
    };
    assert!(bad_border.validate().is_err());

    let bad_inner = StampNativeStyle {
        inner_border_enabled: true,
        inner_border_style: "WAVY".to_string(),
        ..Default::default()
    };
    assert!(bad_inner.validate().is_err());

    let bad_color = StampNativeStyle {
        background_color: "not_a_real_color".to_string(),
        ..Default::default()
    };
    assert!(bad_color.validate().is_err());

    let bad_align = StampNativeStyle {
        footer_text_align: "LEFT".to_string(),
        ..Default::default()
    };
    assert!(bad_align.validate().is_err());

    let bad_pct = StampNativeStyle {
        padding_unit: "PERCENT".to_string(),
        padding_h: Some(50.0),
        ..Default::default()
    };
    assert!(bad_pct.validate().is_err());

    let good_hex = StampNativeStyle {
        background_color: "mistyrose".to_string(),
        border_color: "darkred".to_string(),
        border_style: "DOT_DASH".to_string(),
        inner_border_enabled: true,
        inner_border_style: "CORNER".to_string(),
        inner_border_color: "#2477eb".to_string(),
        footer_text_align: "CNR_CENTER".to_string(),
        ..Default::default()
    };
    assert!(good_hex.validate().is_ok());
}

#[test]
fn full_style_roundtrips_json_and_emits_save_restore_and_labels() {
    let style = StampNativeStyle {
        background_color: "ivory".to_string(),
        border_color: "darkblue".to_string(),
        border_style: "dashed".to_string(),
        no_frame: false,
        inner_border_enabled: true,
        inner_border_offset_mm: Some(1.2),
        inner_border_width_mm: Some(0.25),
        inner_border_style: "corner".to_string(),
        inner_border_color: "navy".to_string(),
        label_above: StampLabelStyle {
            text: "Die I".to_string(),
            font: "HB".to_string(),
            size_pt: Some(5.5),
            color: "darkblue".to_string(),
        },
        label_left: StampLabelStyle {
            text: "Perf 14".to_string(),
            font: "HN".to_string(),
            size_pt: Some(4.0),
            color: "black".to_string(),
        },
        side_label_wrap_width_mm: Some(14.0),
        side_label_max_lines: Some(3),
        grayscale: Some(true),
        ..Default::default()
    };
    let json = style.to_json_string();
    let parsed = StampNativeStyle::from_json_str(&json).expect("roundtrip parse");
    let pre = parsed.emit_pre_commands();
    let post = parsed.emit_post_commands();
    assert_eq!(
        pre.first().map(String::as_str),
        Some("NATIVE_STAMP_SETTINGS_SAVE")
    );
    assert!(pre.iter().any(|l| l == "NATIVE_STAMP_BACKGROUND (ivory)"));
    assert!(
        pre.iter()
            .any(|l| l == "NATIVE_STAMP_BORDER_STYLE (DASHED)")
    );
    assert!(
        pre.iter()
            .any(|l| l == "NATIVE_STAMP_INNER_BORDER_STYLE (CORNER)")
    );
    assert!(
        pre.iter()
            .any(|l| l.starts_with("NATIVE_STAMP_IMAGE_POLICY ("))
    );
    assert!(
        post.iter()
            .any(|l| l.contains("NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \"Die I\" \"\")"))
    );
    assert!(post.iter().any(|l| {
        l.contains("NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.0 black 14.0 3 \"Perf 14\" \"\")")
    }));
    assert_eq!(
        post.last().map(String::as_str),
        Some("NATIVE_STAMP_SETTINGS_RESTORE")
    );
}

#[test]
fn exhaustive_stamp_style_options_render_end_to_end_in_native_pdf() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Create a tiny valid 1x1 PNG so STAMP_ADD_IMG can load it.
    let img_dir = dir.path().join("images");
    std::fs::create_dir_all(&img_dir).expect("mkdir images");
    let img_path = img_dir.join("sample.png");
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 90, 180, 255]));
    img.save(&img_path).expect("save sample png");

    let mut styles: Vec<StampNativeStyle> = Vec::new();

    // 1. All 6 valid border styles for both outer and inner border + hex inner color
    for &bs in VALID_BORDER_STYLES {
        styles.push(StampNativeStyle {
            background_color: "mistyrose".to_string(),
            border_color: "darkred".to_string(),
            border_style: bs.to_string(),
            inner_border_enabled: true,
            inner_border_offset_mm: Some(0.7),
            inner_border_width_mm: Some(0.35),
            inner_border_style: bs.to_string(),
            inner_border_color: "#2477eb".to_string(),
            box_size_adjust_mm: Some(2.0),
            ..Default::default()
        });
    }

    // 2. All 3 canonical footer alignments + heading/footer padding
    for &align in &["ALIGN", "CENTER", "CNR_CENTER"] {
        styles.push(StampNativeStyle {
            footer_text_align: align.to_string(),
            footer_text_pad_mm: Some(1.2),
            heading_padding_mm: Some(0.8),
            ..Default::default()
        });
    }

    // 3. All 12 built-in font tokens on above/below + side labels
    for &font in VALID_FONT_TOKENS {
        styles.push(StampNativeStyle {
            label_above: StampLabelStyle {
                text: format!("Above {font}"),
                font: font.to_string(),
                size_pt: Some(5.5),
                color: "#1E4A7A".to_string(),
            },
            label_below: StampLabelStyle {
                text: "Below".to_string(),
                font: font.to_string(),
                size_pt: Some(5.5),
                color: "#1E4A7A".to_string(),
            },
            label_left: StampLabelStyle {
                text: "Long left side variety note".to_string(),
                font: font.to_string(),
                size_pt: Some(4.5),
                color: "navy".to_string(),
            },
            label_right: StampLabelStyle {
                text: "Right watermark note".to_string(),
                font: font.to_string(),
                size_pt: Some(4.5),
                color: "navy".to_string(),
            },
            side_label_wrap_width_mm: Some(12.0),
            side_label_max_lines: Some(3),
            ..Default::default()
        });
    }

    // 4. Image policies (MM/PERCENT, grayscale, hidden, stretch, fit) + NO_FRAME + rotation
    styles.push(StampNativeStyle {
        no_frame: true,
        grayscale: Some(true),
        padding_unit: "PERCENT".to_string(),
        padding_h: Some(8.0),
        padding_v: Some(6.0),
        stretch_small: Some(true),
        aspect_ratio: "FIT".to_string(),
        image_rotation_deg: Some(90.0),
        ..Default::default()
    });
    styles.push(StampNativeStyle {
        image_rotation_deg: Some(45.0),
        background_color: "black".to_string(),
        ..Default::default()
    });
    styles.push(StampNativeStyle {
        hide_image: true,
        border_style: "CORNER".to_string(),
        ..Default::default()
    });

    // 5. Legacy "DOUBLE" & "LEFT" JSON (reproducing the Canada 1967 bug report!)
    let legacy_canada_json = r##"{"background_color":"mistyrose","border_color":"darkred","border_style":"DASHED","inner_border_enabled":true,"inner_border_offset_mm":0.7,"inner_border_width_mm":0.35,"inner_border_style":"DOUBLE","inner_border_color":"#2477eb","box_size_adjust_mm":2.5,"footer_text_align":"LEFT"}"##;

    let mut txt_lines = vec![
        "ALBUM_PAGES_SIZE (215.9 279.4)".to_string(),
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)".to_string(),
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)".to_string(),
        "ALBUM_PAGES_SPACING (4.0 4.0)".to_string(),
        "ALBUM_STAMP_IMG_ASPECT_RATIO (true)".to_string(),
        "ALBUM_STAMP_IMG_NEW_SETTING (3.0 3.0 true)".to_string(),
        "STAMP_BOXES_SIZE_ADJUST (2.0)".to_string(),
    ];

    // Put 2 stamps per page so rows never overflow vertically or horizontally.
    let mut all_jsons: Vec<String> = styles.iter().map(|s| s.to_json_string()).collect();
    all_jsons.push(legacy_canada_json.to_string());

    for (idx, chunk) in all_jsons.chunks(2).enumerate() {
        txt_lines.push("PAGE_START".to_string());
        txt_lines.push("ROW_START_ES (HN 6 0.2)".to_string());
        for (sub, json) in chunk.iter().enumerate() {
            txt_lines.push(format!("{NATIVE_STAMP_STYLE_MARKER}{json}"));
            if (idx + sub) % 5 == 4 {
                txt_lines.push(
                    "STAMP_ADD (30.0 24.0 \"Inside\" \"5c\" \"Center\" \"Right\")".to_string(),
                );
            } else {
                txt_lines.push(
                    "STAMP_ADD_IMG (30.0 24.0 \"images/sample.png\" \"5c\" \"Center\" \"Right\")"
                        .to_string(),
                );
            }
            txt_lines.push("STAMP_HEADING_VA (HN 6 \"Scott 473i\")".to_string());
        }
    }

    let txt_path = dir.path().join("matrix.txt");
    let stampalbum_path = dir.path().join("matrix.stampalbum");
    let pdf_path = dir.path().join("matrix.pdf");
    std::fs::write(&txt_path, txt_lines.join("\n")).expect("write txt");

    convert_txt_to_stampalbum(&txt_path, &stampalbum_path).expect("convert txt to stampalbum");
    let rendered_pages = render_file_with_config(&stampalbum_path, &pdf_path, None)
        .expect("native pdf render of exhaustive style matrix must succeed");
    assert!(rendered_pages >= 1);
    assert!(pdf_path.exists());
}

#[test]
fn feature_box_auto_expand_roundtrips_and_emits_save_restore_command() {
    let style = StampNativeStyle {
        feature_box_auto_expand: true,
        ..Default::default()
    };
    assert!(!style.is_empty());
    let json = style.to_json_string();
    assert!(auto_expand_from_json(&json));
    assert!(!auto_expand_from_json("{}"));
    let pre = style.emit_pre_commands();
    let post = style.emit_post_commands();
    assert_eq!(
        pre.first().map(String::as_str),
        Some("NATIVE_STAMP_SETTINGS_SAVE")
    );
    assert!(pre.iter().any(|l| l == "NATIVE_STAMP_AUTO_EXPAND (ON)"));
    assert_eq!(
        post.last().map(String::as_str),
        Some("NATIVE_STAMP_SETTINGS_RESTORE")
    );
}

#[test]
fn rotation_normalization_and_dimensions_math_cover_cardinal_and_arbitrary_angles() {
    // Normalization snaps 0/360 and wraps negative angles into [0, 360)
    assert_eq!(normalize_rotation_deg(0.0), None);
    assert_eq!(normalize_rotation_deg(360.0), None);
    assert_eq!(normalize_rotation_deg(-360.0), None);
    assert_eq!(normalize_rotation_deg(0.004), None);
    assert_eq!(normalize_rotation_deg(-90.0), Some(270.0));
    assert_eq!(normalize_rotation_deg(90.001), Some(90.0));
    assert_eq!(normalize_rotation_deg(180.0), Some(180.0));
    assert_eq!(normalize_rotation_deg(45.0), Some(45.0));
    assert_eq!(normalize_rotation_deg(-45.0), Some(315.0));

    // 0° and 180° keep exact w × h
    assert_eq!(rotated_dimensions_mm(160.0, 40.0, 0.0), (160.0, 40.0));
    assert_eq!(rotated_dimensions_mm(160.0, 40.0, 180.0), (160.0, 40.0));

    // 90° and 270° (-90°) swap w ↔ h exactly
    assert_eq!(rotated_dimensions_mm(160.0, 40.0, 90.0), (40.0, 160.0));
    assert_eq!(rotated_dimensions_mm(160.0, 40.0, 270.0), (40.0, 160.0));
    assert_eq!(rotated_dimensions_mm(160.0, 40.0, -90.0), (40.0, 160.0));

    // 45° expands both dimensions by (w + h) * cos(45°)
    let (rw, rh) = rotated_dimensions_mm(160.0, 40.0, 45.0);
    let expected = (160.0 + 40.0) * std::f64::consts::FRAC_1_SQRT_2;
    assert!((rw - expected).abs() < 1e-6);
    assert!((rh - expected).abs() < 1e-6);
}

#[test]
fn rotation_style_roundtrips_json_emits_command_and_respects_adjust_dimensions_flag() {
    // 0° or 360° with default adjust flag counts as empty style
    let zero = StampNativeStyle {
        image_rotation_deg: Some(360.0),
        ..Default::default()
    }
    .normalized();
    assert!(zero.is_empty());
    assert_eq!(zero.to_json_string(), "");

    // 90° clockwise swaps dimensions when rotation_adjust_dimensions is true (default)
    let rot90 = StampNativeStyle {
        image_rotation_deg: Some(90.0),
        ..Default::default()
    };
    assert!(rot90.rotation_adjust_dimensions);
    assert!(!rot90.is_empty());
    let json90 = rot90.to_json_string();
    let parsed90 = StampNativeStyle::from_json_str(&json90).expect("parse rot90");
    assert_eq!(parsed90.image_rotation_deg, Some(90.0));
    assert!(parsed90.rotation_adjust_dimensions);
    let pre90 = parsed90.emit_pre_commands();
    assert!(pre90.iter().any(|l| l == "NATIVE_STAMP_IMAGE_ROTATE (90)"));
    assert_eq!(
        rotated_dimensions_from_json(&json90, 50.0, 30.0),
        (30.0, 50.0)
    );

    // 45° with rotation_adjust_dimensions = false preserves original dimensions
    let rot45_keep = StampNativeStyle {
        image_rotation_deg: Some(45.5),
        rotation_adjust_dimensions: false,
        ..Default::default()
    };
    let json45 = rot45_keep.to_json_string();
    let parsed45 = StampNativeStyle::from_json_str(&json45).expect("parse rot45");
    assert_eq!(parsed45.image_rotation_deg, Some(45.5));
    assert!(!parsed45.rotation_adjust_dimensions);
    let pre45 = parsed45.emit_pre_commands();
    assert!(
        pre45
            .iter()
            .any(|l| l == "NATIVE_STAMP_IMAGE_ROTATE (45.5)")
    );
    assert_eq!(
        rotated_dimensions_from_json(&json45, 50.0, 30.0),
        (50.0, 30.0)
    );

    // Non-finite rotation fails validation
    let bad_rot = StampNativeStyle {
        image_rotation_deg: Some(f64::NAN),
        ..Default::default()
    };
    assert!(bad_rot.validate().is_err());
}

#[test]
fn field_visibility_normalizes_preserves_visual_style_and_emits_no_empty_save_restore() {
    let mut raw_vis = std::collections::BTreeMap::new();
    raw_vis.insert("  description ".to_string(), false);
    raw_vis.insert("colnect.paper".to_string(), false);
    raw_vis.insert("not_a_real_key".to_string(), true);

    let norm = normalize_field_visibility_map(&raw_vis);
    assert_eq!(norm.len(), 2);
    assert_eq!(norm.get("description"), Some(&false));
    assert_eq!(norm.get("colnect.paper"), Some(&false));
    assert!(!norm.contains_key("not_a_real_key"));

    // Visibility-only style does not emit Native PDF visual save/restore commands
    let vis_only = StampNativeStyle {
        field_visibility: norm.clone(),
        ..Default::default()
    };
    assert!(!vis_only.is_empty());
    assert!(vis_only.emit_pre_commands().is_empty());
    assert!(vis_only.emit_post_commands().is_empty());

    // Merging visibility into an existing visual style preserves all visual attributes
    let visual = StampNativeStyle {
        background_color: "#f5efe6".to_string(),
        image_rotation_deg: Some(90.0),
        ..Default::default()
    }
    .to_json_string();
    let merged = merge_field_visibility_into_json(&visual, &norm);
    let parsed = StampNativeStyle::from_json_str(&merged).expect("parse merged");
    assert_eq!(parsed.background_color, "#f5efe6");
    assert_eq!(parsed.image_rotation_deg, Some(90.0));
    assert_eq!(parsed.field_visibility, norm);
    assert_eq!(field_visibility_from_json(&merged), norm);

    // Clearing visibility leaves visual style intact
    let cleared = merge_field_visibility_into_json(&merged, &std::collections::BTreeMap::new());
    let parsed_cleared = StampNativeStyle::from_json_str(&cleared).expect("parse cleared");
    assert_eq!(parsed_cleared.background_color, "#f5efe6");
    assert!(parsed_cleared.field_visibility.is_empty());

    // Clearing visibility when no visual style exists returns empty string
    let empty_again = merge_field_visibility_into_json(
        &vis_only.to_json_string(),
        &std::collections::BTreeMap::new(),
    );
    assert!(empty_again.is_empty());

    // Config defaults map includes core, series header, and Colnect keys
    let defaults = config_field_visibility_defaults(&crate::config::Config::default());
    assert!(defaults.contains_key("series"));
    assert!(defaults.contains_key("catalog_numbers"));
    assert!(defaults.contains_key("description"));
    assert!(defaults.contains_key("colnect.paper"));
}
