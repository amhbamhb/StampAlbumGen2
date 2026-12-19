use super::*;
use crate::native_pdf::{
    commands::{
        colour::colour_album_border::AlbumBorderColour,
        page::{
            album_pages_border::PageBorder, album_pages_margins::Margins,
            album_pages_size::PageSize, album_pages_spacing::Spacing,
        },
    },
    document::PageSettings,
};

fn page_layout() -> Result<PageLayout> {
    let settings = PageSettings::new(
        PageSize::parse(&[210.0, 297.0])?,
        Margins::parse(&[12.0; 4])?,
        Spacing::parse(&[3.0, 4.0])?,
        PageBorder::parse(&[0.5, 0.0, 0.0, 0.0])?,
        AlbumBorderColour::parse(&["black"])?,
    );
    settings.resolve(1)
}

#[test]
fn natural_size_image_is_centered_in_padded_box_without_upscaling() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(72, 100, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageProofSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 116.0,
            right: 130.0,
            top: 176.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 2.0,
        image_padding_vertical_mm: 2.0,
        text_gap_mm: 2.0,
        heading: Some(StampTextSettings::new(
            "HEADING",
            "HB",
            8.0,
            NamedColour::parse("black")?,
        )),
        caption: Some(StampTextSettings::new(
            "CAPTION",
            "HN",
            6.0,
            NamedColour::parse("black")?,
        )),
        labels: None,
    };

    let prepared = settings.prepare(&page_layout()?)?;

    let width_mm = prepared.image_bounds.right - prepared.image_bounds.left;
    let height_mm = prepared.image_bounds.top - prepared.image_bounds.bottom;
    assert!((width_mm - points_to_mm(72.0)).abs() < 0.000001);
    assert!((height_mm - points_to_mm(100.0)).abs() < 0.000001);
    assert!((prepared.image_bounds.left + prepared.image_bounds.right - 210.0).abs() < 0.000001);
    assert!((prepared.image_bounds.bottom + prepared.image_bounds.top - 292.0).abs() < 0.000001);
    let heading = prepared
        .heading
        .as_ref()
        .and_then(|heading| heading.lines.first())
        .ok_or("heading line")?;
    let heading_metrics = MeasuredText::new("HB", 8.0, "HEADING")?;
    assert!(
        (heading.baseline_mm
            - settings.box_bounds.top
            - settings.text_gap_mm
            - heading_metrics.descent_mm)
            .abs()
            < 0.000001
    );
    let caption = prepared
        .caption
        .as_ref()
        .and_then(|caption| caption.lines.first())
        .ok_or("caption line")?;
    let caption_metrics = MeasuredText::new("HN", 6.0, "CAPTION")?;
    assert!(
        (settings.box_bounds.bottom
            - caption.baseline_mm
            - caption_metrics.ascent_mm
            - settings.text_gap_mm)
            .abs()
            < 0.000001
    );
    Ok(())
}

#[test]
fn embedded_reference_scale_matches_great_britain_albumeasy_footprints() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (_, mm_per_pixel_h) = crate::image_utils::calc_mm_per_pixel_embedded(25.0, 30.0)
        .ok_or("embedded reference image dimensions")?;
    let image_scale_pt_per_pixel = f64::from(mm_per_pixel_h) * 72.0 / 25.4;
    let box_bounds = Bounds {
        left: 80.0,
        bottom: 116.0,
        right: 104.0,
        top: 143.0,
    };

    for (filename, width, height, expected_width_mm) in [
        ("high-resolution.png", 398, 473, 17.6702),
        ("low-resolution.jpg", 117, 140, 17.55),
    ] {
        let path = temporary.path().join(filename);
        image::RgbImage::from_pixel(width, height, image::Rgb([40, 80, 120]))
            .save(&path)
            .map_err(|error| error.to_string())?;
        let settings = StampImageProofSettings {
            image_path: path,
            box_bounds,
            image_scale_pt_per_pixel,
            options: StampImageOptions::default(),
            image_padding_horizontal_mm: 3.0,
            image_padding_vertical_mm: 3.0,
            text_gap_mm: 2.0,
            heading: None,
            caption: None,
            labels: None,
        };

        let prepared = settings.prepare(&page_layout()?)?;
        let width_mm = prepared.image_bounds.right - prepared.image_bounds.left;
        let height_mm = prepared.image_bounds.top - prepared.image_bounds.bottom;
        assert!((width_mm - expected_width_mm).abs() < 0.01);
        assert!((height_mm - 21.0).abs() < 0.01);
    }
    Ok(())
}

#[test]
fn image_options_control_padding_fit_grayscale_and_visibility() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(100, 50, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let make_settings = |options| StampImageSettings {
        image_path: path.clone(),
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 130.0,
            top: 140.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options,
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: None,
    };
    let mut options = StampImageOptions {
        padding_unit: ImagePaddingUnit::Percent,
        padding_horizontal: 10.0,
        padding_vertical: 10.0,
        ..StampImageOptions::default()
    };

    let natural = make_settings(options).prepare(&page_layout()?)?;
    assert!((natural.image_bounds.right - natural.image_bounds.left - 10.0).abs() < 0.001);
    assert!((natural.image_bounds.top - natural.image_bounds.bottom - 5.0).abs() < 0.001);
    assert_eq!(
        natural
            .image
            .as_ref()
            .ok_or("visible source image missing")?
            .data()
            .len(),
        15_000
    );

    options.stretch_small = true;
    let stretched = make_settings(options).prepare(&page_layout()?)?;
    assert!((stretched.image_bounds.right - stretched.image_bounds.left - 40.0).abs() < 0.001);
    assert!((stretched.image_bounds.top - stretched.image_bounds.bottom - 20.0).abs() < 0.001);

    options.aspect_ratio = ImageAspectRatio::Fit;
    let fitted = make_settings(options).prepare(&page_layout()?)?;
    assert!((fitted.image_bounds.right - fitted.image_bounds.left - 40.0).abs() < 0.001);
    assert!((fitted.image_bounds.top - fitted.image_bounds.bottom - 32.0).abs() < 0.001);

    options.padding_unit = ImagePaddingUnit::Millimetres;
    options.padding_horizontal = 2.0;
    options.padding_vertical = 3.0;
    let padded = make_settings(options).prepare(&page_layout()?)?;
    assert!((padded.image_bounds.right - padded.image_bounds.left - 46.0).abs() < 0.001);
    assert!((padded.image_bounds.top - padded.image_bounds.bottom - 34.0).abs() < 0.001);

    options.grayscale = true;
    let grayscale = make_settings(options).prepare(&page_layout()?)?;
    assert_eq!(
        grayscale
            .image
            .as_ref()
            .ok_or("visible grayscale image missing")?
            .data()
            .len(),
        5_000
    );

    options.visible = false;
    let hidden = make_settings(options).prepare(&page_layout()?)?;
    assert!(hidden.image.is_none());
    Ok(())
}

#[test]
fn image_labels_are_centered_in_whitespace_without_overlapping_the_image() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(100, 50, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 130.0,
            top: 140.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "SG 1137b",
                "HN",
                4.0,
                NamedColour::parse("black")?,
            )),
            below: Some(StampTextSettings::new(
                "SG 1137b",
                "HN",
                4.0,
                NamedColour::parse("black")?,
            )),
            left: None,
            right: None,
            ..StampImageLabels::default()
        }),
    };

    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    let label_metrics = MeasuredText::new("HN", 4.0, "SG 1137b")?;
    assert!(
        prepared.labels[0].lines[0].baseline_mm
            - label_metrics.descent_mm
            - prepared.image_bounds.top
            >= STAMP_IMAGE_LABEL_GAP_MM
    );
    assert!(
        prepared.image_bounds.bottom
            - prepared.labels[1].lines[0].baseline_mm
            - label_metrics.ascent_mm
            >= STAMP_IMAGE_LABEL_GAP_MM
    );
    assert!(prepared.labels.iter().all(|label| {
        label.lines.iter().all(|line| {
            line.left_mm >= settings.box_bounds.left
                && line.left_mm + line.width_mm <= settings.box_bounds.right
        })
    }));
    Ok(())
}

#[test]
fn image_labels_fail_when_the_image_leaves_no_room_inside_the_frame() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(100, 50, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 130.0,
            top: 140.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions {
            stretch_small: true,
            aspect_ratio: ImageAspectRatio::Fit,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "SG 1137b",
                "HN",
                4.0,
                NamedColour::parse("black")?,
            )),
            below: None,
            left: None,
            right: None,
            ..StampImageLabels::default()
        }),
    };

    let error = settings
        .prepare(&page_layout()?)
        .err()
        .ok_or("label overlapped a full-frame image")?;
    assert!(error.contains("does not fit in the whitespace beside the image"));
    Ok(())
}

#[test]
fn side_image_labels_are_centered_outside_the_frame() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(100, 50, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let frame = Bounds {
        left: 80.0,
        bottom: 100.0,
        right: 130.0,
        top: 140.0,
    };
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: frame,
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: None,
            below: None,
            left: Some(StampSideLabelSettings::new(
                "SG 1137b",
                "HN",
                Some(4.0),
                NamedColour::parse("black")?,
            )),
            right: Some(StampSideLabelSettings::new(
                "SG 1137b",
                "HN",
                Some(4.0),
                NamedColour::parse("black")?,
            )),
            ..StampImageLabels::default()
        }),
    };

    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    let text = MeasuredText::new("HN", 4.0, "SG 1137b")?;
    let left = &prepared.labels[0].lines[0];
    let right = &prepared.labels[1].lines[0];
    assert!((left.left_mm + left.width_mm + STAMP_IMAGE_LABEL_GAP_MM - frame.left).abs() < 0.001);
    assert!((right.left_mm - frame.right - STAMP_IMAGE_LABEL_GAP_MM).abs() < 0.001);
    for label in &prepared.labels {
        let baseline = label.lines[0].baseline_mm;
        assert!(
            (baseline
                - text.descent_mm
                - frame.bottom
                - (frame.top - frame.bottom - text.ascent_mm - text.descent_mm) / 2.0)
                .abs()
                < 0.001
        );
    }
    Ok(())
}

#[test]
fn side_image_label_fails_when_it_exceeds_page_content() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp.png");
    image::RgbImage::from_pixel(100, 50, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 20.0,
            bottom: 100.0,
            right: 70.0,
            top: 140.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            left: Some(StampSideLabelSettings::new(
                "SG 1137b",
                "HN",
                Some(4.0),
                NamedColour::parse("black")?,
            )),
            ..StampImageLabels::default()
        }),
    };

    let error = settings
        .prepare(&page_layout()?)
        .err()
        .ok_or("side label outside the page content was accepted")?;
    assert!(error.contains("side label exceeds page content bounds"));
    Ok(())
}

#[test]
fn full_res_preserve_image_reserves_whitespace_for_above_and_below_labels() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("fullres_stamp.png");
    // High-res image whose natural pt size far exceeds the 39x28 mm frame
    image::RgbImage::from_pixel(400, 280, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 119.0,
            top: 128.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            padding_horizontal: 0.7,
            padding_vertical: 0.7,
            padding_unit: ImagePaddingUnit::Millimetres,
            stretch_small: false,
            aspect_ratio: ImageAspectRatio::Preserve,
            grayscale: false,
            visible: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "Top Note",
                "HN",
                8.0,
                NamedColour::parse("black")?,
            )),
            below: Some(StampTextSettings::new(
                "Bottom Note",
                "HN",
                8.0,
                NamedColour::parse("black")?,
            )),
            left: None,
            right: None,
            ..StampImageLabels::default()
        }),
    };

    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    // Image must stay strictly between the above and below labels without overlap
    assert!(prepared.image_bounds.top < settings.box_bounds.top - 2.0);
    assert!(prepared.image_bounds.bottom > settings.box_bounds.bottom + 2.0);
    Ok(())
}

#[test]
fn side_image_label_wraps_to_width_and_caps_max_lines() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp_wrap.png");
    image::RgbImage::from_pixel(100, 80, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 120.0,
            top: 135.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            left: Some(StampSideLabelSettings::new(
                "Perf 14 x 13.5 comb perforation phosphor bands",
                "HN",
                Some(5.0),
                NamedColour::parse("black")?,
            )),
            right: Some(StampSideLabelSettings::new(
                "Watermark Crown CA multiple sideways inverted",
                "HN",
                Some(5.0),
                NamedColour::parse("black")?,
            )),
            wrap_width_mm: Some(12.0),
            max_lines: Some(2),
            ..StampImageLabels::default()
        }),
    };

    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    for label in &prepared.labels {
        assert_eq!(label.lines.len(), 2, "side label should cap at max_lines=2");
        for line in &label.lines {
            assert!(
                line.width_mm <= 12.0 + 1e-6,
                "wrapped line width {} exceeded 12.0 mm",
                line.width_mm
            );
        }
    }
    Ok(())
}

#[test]
fn prepare_box_labels_positions_all_four_labels_without_image() -> Result<()> {
    let box_bounds = Bounds {
        left: 80.0,
        bottom: 100.0,
        right: 120.0,
        top: 135.0,
    };
    let labels = StampImageLabels {
        above: Some(StampTextSettings::new(
            "Top Note",
            "HN",
            6.0,
            NamedColour::parse("black")?,
        )),
        below: Some(StampTextSettings::new(
            "Bottom Note",
            "HN",
            6.0,
            NamedColour::parse("black")?,
        )),
        left: Some(StampSideLabelSettings::new(
            "Perf 14",
            "HN",
            Some(4.0),
            NamedColour::parse("black")?,
        )),
        right: Some(StampSideLabelSettings::new(
            "Wmk Crown",
            "HN",
            Some(4.0),
            NamedColour::parse("black")?,
        )),
        wrap_width_mm: Some(15.0),
        max_lines: Some(2),
        ..StampImageLabels::default()
    };
    let positioned = prepare_box_labels(box_bounds, &labels, 1.5, &page_layout()?)?;
    assert_eq!(positioned.len(), 4);
    // Above label sits below inner top edge; below label sits above inner bottom edge
    assert!(positioned[0].bounds.top <= box_bounds.top - 1.5 + 1e-4);
    assert!(positioned[1].bounds.bottom >= box_bounds.bottom + 1.5 - 1e-4);
    assert!(positioned[2].bounds.right <= box_bounds.left);
    assert!(positioned[3].bounds.left >= box_bounds.right);
    Ok(())
}

#[test]
fn fit_aspect_ratio_with_image_padding_and_inner_border_leaves_room_for_labels() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("sg1104.png");
    image::RgbImage::from_pixel(200, 140, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 80.0,
            bottom: 100.0,
            right: 123.0,
            top: 132.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            padding_unit: ImagePaddingUnit::Millimetres,
            padding_horizontal: 4.4,
            padding_vertical: 5.4,
            stretch_small: false,
            aspect_ratio: ImageAspectRatio::Fit,
            grayscale: false,
            visible: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "neat stuff",
                "TS",
                10.0,
                NamedColour::parse("black")?,
            )),
            below: Some(StampTextSettings::new(
                "Inssue in the past",
                "TS",
                10.0,
                NamedColour::parse("black")?,
            )),
            inner_border_inset_mm: 1.65,
            ..StampImageLabels::default()
        }),
    };
    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    // Labels sit cleanly inside the inner border inset (1.65 mm) and outside the image
    assert!(prepared.image_bounds.top <= settings.box_bounds.top - 5.4 + 1e-4);
    assert!(prepared.image_bounds.bottom >= settings.box_bounds.bottom + 5.4 - 1e-4);
    Ok(())
}

#[test]
fn above_and_below_labels_word_wrap_inside_fixed_box() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("wrapped.png");
    image::RgbImage::from_pixel(120, 80, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 70.0,
            bottom: 80.0,
            right: 120.0,
            top: 145.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 1.0,
        image_padding_vertical_mm: 1.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "Professor E. M. Meijers commemorative issue introducing the New Civil Code",
                "HN",
                6.0,
                NamedColour::parse("black")?,
            )),
            below: Some(StampTextSettings::new(
                "Printed by Joh. Enschede in photogravure on phosphorescent paper",
                "HN",
                6.0,
                NamedColour::parse("black")?,
            )),
            ..StampImageLabels::default()
        }),
    };
    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 2);
    assert!(
        prepared.labels[0].lines.len() >= 2,
        "above label should wrap to multiple lines"
    );
    assert!(
        prepared.labels[1].lines.len() >= 2,
        "below label should wrap to multiple lines"
    );
    for label in &prepared.labels {
        for line in &label.lines {
            assert!(line.left_mm >= settings.box_bounds.left);
            assert!(line.left_mm + line.width_mm <= settings.box_bounds.right);
        }
    }
    Ok(())
}

#[test]
fn side_labels_clamp_to_page_bounds_when_enabled() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("clamped_side.png");
    image::RgbImage::from_pixel(100, 70, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let page = page_layout()?;
    // Place box only 14 mm from the left content margin, while requesting 40 mm wrap width.
    let frame = Bounds {
        left: page.content_bounds.left + 14.0,
        bottom: 100.0,
        right: page.content_bounds.left + 58.0,
        top: 132.0,
    };
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: frame,
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            left: Some(StampSideLabelSettings::new(
                "Very long side annotation describing perforation and phosphor band variety",
                "HN",
                Some(6.0),
                NamedColour::parse("black")?,
            )),
            wrap_width_mm: Some(40.0),
            max_lines: Some(10),
            clamp_to_page_bounds: true,
            ..StampImageLabels::default()
        }),
    };
    let prepared = settings.prepare(&page)?;
    assert_eq!(prepared.labels.len(), 1);
    for line in &prepared.labels[0].lines {
        assert!(
            line.left_mm >= page.content_bounds.left - 1e-4,
            "clamped left side label crossed left page margin"
        );
    }
    Ok(())
}

#[test]
fn max_image_size_mm_keeps_stamp_at_physical_size_inside_expanded_frame() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("showcase.png");
    image::RgbImage::from_pixel(300, 200, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 30.0,
            bottom: 80.0,
            right: 180.0,
            top: 200.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            padding_unit: ImagePaddingUnit::Millimetres,
            padding_horizontal: 2.0,
            padding_vertical: 2.0,
            stretch_small: false,
            aspect_ratio: ImageAspectRatio::Fit,
            grayscale: false,
            visible: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                "Expanded showcase header text above the stamp",
                "TS",
                10.0,
                NamedColour::parse("black")?,
            )),
            below: Some(StampTextSettings::new(
                "Expanded showcase article footer below the stamp",
                "TS",
                10.0,
                NamedColour::parse("black")?,
            )),
            max_image_size_mm: Some((36.0, 25.0)),
            ..StampImageLabels::default()
        }),
    };
    let prepared = settings.prepare(&page_layout()?)?;
    let img_w = prepared.image_bounds.right - prepared.image_bounds.left;
    let img_h = prepared.image_bounds.top - prepared.image_bounds.bottom;
    assert!(
        (img_w - 36.0).abs() < 0.01,
        "expected image width capped at 36mm, got {img_w}"
    );
    assert!(
        (img_h - 25.0).abs() < 0.01,
        "expected image height capped at 25mm, got {img_h}"
    );
    Ok(())
}

#[test]
fn extreme_inside_label_trims_gracefully_with_ellipsis_when_clamped() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("stamp_trim.png");
    image::RgbImage::from_pixel(100, 60, image::Rgb([40, 80, 120]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let huge_essay =
        "Commemorative philatelic monograph sentence with detailed printing history. ".repeat(35);
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 50.0,
            bottom: 80.0,
            right: 130.0,
            top: 150.0,
        },
        image_scale_pt_per_pixel: mm_to_points(0.1),
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 1.0,
        image_padding_vertical_mm: 1.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: Some(StampImageLabels {
            above: Some(StampTextSettings::new(
                &huge_essay,
                "HN",
                10.0,
                NamedColour::parse("black")?,
            )),
            below: None,
            left: None,
            right: None,
            clamp_to_page_bounds: true,
            max_image_size_mm: Some((20.0, 12.0)),
            ..StampImageLabels::default()
        }),
    };

    let prepared = settings.prepare(&page_layout()?)?;
    assert_eq!(prepared.labels.len(), 1);
    let last_line = prepared.labels[0]
        .lines
        .last()
        .ok_or("expected trimmed lines")?;
    assert!(
        last_line.text.ends_with("..."),
        "expected trimmed overflow label to end with '...', got {:?}",
        last_line.text
    );
    Ok(())
}

#[test]
fn rotate_dynamic_image_swaps_cardinal_dimensions_and_fills_arbitrary_corners() {
    let mut src = image::RgbaImage::from_pixel(100, 40, image::Rgba([20, 120, 220, 255]));
    // Mark top-left pixel red so we can verify clockwise direction
    src.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
    let dyn_img = image::DynamicImage::ImageRgba8(src);

    let r90 = rotate_dynamic_image(dyn_img.clone(), 90.0, [255, 255, 255, 255]);
    assert_eq!((r90.width(), r90.height()), (40, 100));
    // Clockwise 90° moves top-left (0, 0) to top-right (39, 0)
    assert_eq!(r90.to_rgba8().get_pixel(39, 0).0, [255, 0, 0, 255]);

    let r180 = rotate_dynamic_image(dyn_img.clone(), 180.0, [255, 255, 255, 255]);
    assert_eq!((r180.width(), r180.height()), (100, 40));
    // 180° moves top-left (0, 0) to bottom-right (99, 39)
    assert_eq!(r180.to_rgba8().get_pixel(99, 39).0, [255, 0, 0, 255]);

    let r270 = rotate_dynamic_image(dyn_img.clone(), -90.0, [255, 255, 255, 255]);
    assert_eq!((r270.width(), r270.height()), (40, 100));
    // 270° clockwise moves top-left (0, 0) to bottom-left (0, 99)
    assert_eq!(r270.to_rgba8().get_pixel(0, 99).0, [255, 0, 0, 255]);

    // 45° expands canvas to ceil((100+40)*sqrt(2)/2) = 99 × 99 and fills corners with fill_rgba
    let fill = [10, 20, 30, 255];
    let r45 = rotate_dynamic_image(dyn_img, 45.0, fill);
    assert_eq!((r45.width(), r45.height()), (99, 99));
    let rgba45 = r45.to_rgba8();
    assert_eq!(rgba45.get_pixel(0, 0).0, fill);
    assert_eq!(rgba45.get_pixel(98, 98).0, fill);
    // Center pixel must remain inside the rotated blue rectangle
    assert_eq!(rgba45.get_pixel(49, 49).0, [20, 120, 220, 255]);
}

#[test]
fn prepare_stamp_image_applies_90_and_45_degree_rotation_without_modifying_source_file()
-> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("berlin_sheet.png");
    image::RgbImage::from_pixel(160, 40, image::Rgb([40, 80, 140]))
        .save(&path)
        .map_err(|error| error.to_string())?;
    let original_bytes = std::fs::read(&path).map_err(|e| e.to_string())?;

    // 90° clockwise swaps aspect ratio from 4:1 landscape to 1:4 portrait
    let settings_90 = StampImageSettings {
        image_path: path.clone(),
        box_bounds: Bounds {
            left: 50.0,
            bottom: 40.0,
            right: 90.0,
            top: 200.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            rotation_deg: 90.0,
            stretch_small: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: None,
    };
    let prepared_90 = settings_90.prepare(&page_layout()?)?;
    let img_90 = prepared_90.image.as_ref().ok_or("expected 90° image")?;
    assert_eq!((img_90.width(), img_90.height()), (40, 160));
    let w90 = prepared_90.image_bounds.right - prepared_90.image_bounds.left;
    let h90 = prepared_90.image_bounds.top - prepared_90.image_bounds.bottom;
    assert!(
        h90 > w90 * 3.5,
        "expected tall portrait bounds after 90° rotation, got {w90}x{h90}"
    );

    // 45° rotation expands into square bounding box with custom black mount fill
    let settings_45 = StampImageSettings {
        image_path: path.clone(),
        box_bounds: Bounds {
            left: 30.0,
            bottom: 40.0,
            right: 172.0,
            top: 182.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            rotation_deg: 45.0,
            rotation_fill_rgb: Some([0, 0, 0]),
            stretch_small: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: None,
    };
    let prepared_45 = settings_45.prepare(&page_layout()?)?;
    let img_45 = prepared_45.image.as_ref().ok_or("expected 45° image")?;
    assert_eq!(img_45.width(), img_45.height());
    assert!(img_45.width() >= 140);

    // Non-destructive guarantee: source file on disk is byte-for-byte untouched
    let after_bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    assert_eq!(original_bytes, after_bytes);
    Ok(())
}

#[test]
fn grayscale_rotated_stamp_preserves_colored_mount_fill() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = temporary.path().join("colorful_stamp.png");
    // Bright saturated red/orange stamp image so grayscale differs sharply from original RGB.
    image::RgbImage::from_pixel(80, 60, image::Rgb([220, 40, 20]))
        .save(&path)
        .map_err(|error| error.to_string())?;

    let ivory = [255u8, 255, 240];
    let decoded = image::open(&path).map_err(|e| e.to_string())?;
    let transformed = apply_grayscale_and_rotation(decoded, true, Some(45.0), Some(ivory));
    let rgba = transformed.to_rgba8();

    // Rotated corner pixels must retain the exact ivory mount RGB (not desaturated gray).
    assert_eq!(rgba.get_pixel(0, 0).0, [255, 255, 240, 255]);
    assert_eq!(
        rgba.get_pixel(rgba.width() - 1, rgba.height() - 1).0,
        [255, 255, 240, 255]
    );
    // Center pixel inside the stamp must be grayscale (R == G == B) and darker than ivory.
    let center = rgba.get_pixel(rgba.width() / 2, rgba.height() / 2).0;
    assert_eq!(center[0], center[1]);
    assert_eq!(center[1], center[2]);
    assert!(
        center[0] < 160,
        "expected grayscale stamp interior luma < 160, got {center:?}"
    );

    // End-to-end prepare() must succeed with RGBA output carrying the ivory mount color
    // (whereas unrotated grayscale stays single-channel grayscale).
    let settings = StampImageSettings {
        image_path: path,
        box_bounds: Bounds {
            left: 40.0,
            bottom: 40.0,
            right: 120.0,
            top: 120.0,
        },
        image_scale_pt_per_pixel: 1.0,
        options: StampImageOptions {
            grayscale: true,
            rotation_deg: 45.0,
            rotation_fill_rgb: Some(ivory),
            stretch_small: true,
            ..StampImageOptions::default()
        },
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: None,
    };
    let prepared = settings.prepare(&page_layout()?)?;
    let img = prepared.image.as_ref().ok_or("expected prepared image")?;
    assert_eq!(img.width(), transformed.width());
    assert_eq!(img.height(), transformed.height());
    let pdf_obj = format!("{:?}", img.to_pdf_object());
    assert!(
        pdf_obj.contains("DeviceRGB"),
        "rotated grayscale stamp must encode as DeviceRGB so mount corners stay colored; got {pdf_obj}"
    );
    Ok(())
}

#[test]
fn prepared_image_cache_deduplicates_repeated_assets_and_evicts_on_final_use() -> Result<()> {
    let temporary = tempfile::tempdir().map_err(|error| error.to_string())?;
    let shared_png = temporary.path().join("shared_placeholder.png");
    let unique_png = temporary.path().join("unique_stamp.png");
    image::RgbImage::from_pixel(64, 48, image::Rgb([180, 180, 180]))
        .save(&shared_png)
        .map_err(|error| error.to_string())?;
    image::RgbImage::from_pixel(64, 48, image::Rgb([40, 90, 160]))
        .save(&unique_png)
        .map_err(|error| error.to_string())?;

    let make_settings = |path: &std::path::Path| StampImageSettings {
        image_path: path.to_path_buf(),
        box_bounds: Bounds {
            left: 40.0,
            bottom: 40.0,
            right: 100.0,
            top: 100.0,
        },
        image_scale_pt_per_pixel: 0.5,
        options: StampImageOptions::default(),
        image_padding_horizontal_mm: 0.0,
        image_padding_vertical_mm: 0.0,
        text_gap_mm: 0.0,
        heading: None,
        caption: None,
        labels: None,
    };

    let s_shared = make_settings(&shared_png);
    let s_unique = make_settings(&unique_png);
    let mut cache = PreparedImageCache::default();
    cache.record_use(&s_shared);
    cache.record_use(&s_shared);
    cache.record_use(&s_shared);
    cache.record_use(&s_unique);

    let layout = page_layout()?;
    let p1 = s_shared.prepare_with_cache(&layout, Some(&mut cache))?;
    let p2 = s_shared.prepare_with_cache(&layout, Some(&mut cache))?;
    assert_eq!(
        cache.entries.len(),
        1,
        "shared asset cached while uses remain"
    );
    let p3 = s_shared.prepare_with_cache(&layout, Some(&mut cache))?;
    assert_eq!(
        cache.entries.len(),
        0,
        "shared asset must be evicted on final use to release memory"
    );
    let pu = s_unique.prepare_with_cache(&layout, Some(&mut cache))?;
    assert_eq!(
        cache.entries.len(),
        0,
        "single-use asset must never be retained in cache"
    );
    assert_eq!(
        cache.load_count, 2,
        "expected exactly 2 disk loads (1 for 3x shared + 1 for 1x unique)"
    );
    assert_eq!(p1.image.as_ref().map(|i| i.width()), Some(64));
    assert_eq!(p2.image.as_ref().map(|i| i.width()), Some(64));
    assert_eq!(p3.image.as_ref().map(|i| i.width()), Some(64));
    assert_eq!(pu.image.as_ref().map(|i| i.width()), Some(64));
    Ok(())
}
