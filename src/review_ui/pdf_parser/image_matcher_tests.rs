use super::*;

fn make_record(series: &str, num: &str) -> PdfStampRecord {
    PdfStampRecord {
        catalog_number: num.to_string(),
        year: "1849".to_string(),
        series: series.to_string(),
        ..Default::default()
    }
}

fn make_img(
    page: usize,
    top_y: f64,
    bottom_y: f64,
    left_x: f64,
    right_x: f64,
    name: &str,
) -> PlacedPdfImage {
    PlacedPdfImage {
        page,
        top_y,
        bottom_y,
        left_x,
        right_x,
        width_px: 120,
        height_px: 150,
        file_path: PathBuf::from(name),
    }
}

#[test]
fn visual_reading_order_clusters_mixed_height_stamps_on_same_row() {
    // Tall stamp on right (top=100, bottom=160) sits in same visual row as
    // shorter horizontal stamp on left (top=115, bottom=150).
    let boxes = vec![
        (100.0, 160.0, 200.0), // index 0: right column of row 1 (starts higher)
        (115.0, 150.0, 50.0),  // index 1: left column of row 1
        (210.0, 260.0, 50.0),  // index 2: row 2 left
        (212.0, 262.0, 180.0), // index 3: row 2 right
    ];
    let order = compute_visual_reading_order(&boxes);
    assert_eq!(order, vec![1, 0, 2, 3]);
}

#[test]
fn assigns_exact_single_image_and_mismatched_series_correctly() {
    let mut records = vec![
        // Series 1: 2 stamps, 2 images -> exact 1-to-1 match in reading order
        make_record("1849 Series A", "1"),
        make_record("1849 Series A", "2"),
        // Series 2: 3 stamps, 1 image -> assign to first row only
        make_record("1852 Series B", "3"),
        make_record("1852 Series B", "4"),
        make_record("1852 Series B", "5"),
        // Series 3: 4 stamps, 2 images -> mismatched, leave all unmatched
        make_record("1853 Series C", "6"),
        make_record("1853 Series C", "7"),
        make_record("1853 Series C", "8"),
        make_record("1853 Series C", "9"),
    ];

    let spans = vec![
        SeriesSpan {
            series: "1849 Series A".to_string(),
            heading_pos: DocPos::new(0, 100.0),
            first_row_pos: Some(DocPos::new(0, 200.0)),
            last_row_pos: Some(DocPos::new(0, 240.0)),
            record_indices: vec![0, 1],
        },
        SeriesSpan {
            series: "1852 Series B".to_string(),
            heading_pos: DocPos::new(0, 300.0),
            first_row_pos: Some(DocPos::new(0, 420.0)),
            last_row_pos: Some(DocPos::new(0, 480.0)),
            record_indices: vec![2, 3, 4],
        },
        SeriesSpan {
            series: "1853 Series C".to_string(),
            heading_pos: DocPos::new(1, 50.0),
            first_row_pos: Some(DocPos::new(1, 180.0)),
            last_row_pos: Some(DocPos::new(1, 260.0)),
            record_indices: vec![5, 6, 7, 8],
        },
    ];

    let placed = vec![
        // Site header logo above Series A heading -> must be ignored
        make_img(0, 10.0, 50.0, 20.0, 140.0, "logo.png"),
        // Series A images given out of order (right first, then left)
        make_img(0, 120.0, 175.0, 150.0, 200.0, "a_second.jpg"),
        make_img(0, 122.0, 174.0, 40.0, 90.0, "a_first.jpg"),
        // Series B: 1 image
        make_img(0, 330.0, 390.0, 40.0, 95.0, "b_single.jpg"),
        // Series C: 2 images for 4 rows
        make_img(1, 80.0, 140.0, 40.0, 90.0, "c_1.jpg"),
        make_img(1, 80.0, 140.0, 110.0, 160.0, "c_2.jpg"),
        // Footer banner below Series C table -> ignored
        make_img(1, 350.0, 410.0, 40.0, 240.0, "footer_ad.jpg"),
    ];

    let stats = assign_images_to_series(&mut records, &spans, &placed);
    assert_eq!(stats.images_extracted, 7);
    assert_eq!(stats.series_matched_exact, 1);
    assert_eq!(stats.series_matched_first_only, 1);
    assert_eq!(stats.series_unmatched, 1);
    assert_eq!(stats.images_matched, 3);

    // Series A matched 1-to-1 in reading order (left then right)
    assert_eq!(
        records[0].matched_source_image.as_deref(),
        Some(Path::new("a_first.jpg"))
    );
    assert_eq!(
        records[1].matched_source_image.as_deref(),
        Some(Path::new("a_second.jpg"))
    );
    assert_eq!(records[0].image_width_px, Some(120));
    assert_eq!(records[0].image_height_px, Some(150));

    // Series B matched first row only
    assert_eq!(
        records[2].matched_source_image.as_deref(),
        Some(Path::new("b_single.jpg"))
    );
    assert!(records[3].matched_source_image.is_none());
    assert!(records[4].matched_source_image.is_none());

    // Series C left unmatched
    for rec in &records[5..9] {
        assert!(rec.matched_source_image.is_none());
    }
}

#[test]
fn handles_series_spanning_pdf_page_break() {
    let mut records = vec![
        make_record("1860 Split Series", "10"),
        make_record("1860 Split Series", "11"),
    ];
    let spans = vec![SeriesSpan {
        series: "1860 Split Series".to_string(),
        heading_pos: DocPos::new(0, 680.0),
        first_row_pos: Some(DocPos::new(1, 140.0)),
        last_row_pos: Some(DocPos::new(1, 180.0)),
        record_indices: vec![0, 1],
    }];
    let placed = vec![
        // First image near bottom of page 0, second image near top of page 1
        make_img(0, 710.0, 760.0, 50.0, 100.0, "split_p0.jpg"),
        make_img(1, 30.0, 80.0, 50.0, 100.0, "split_p1.jpg"),
    ];

    let stats = assign_images_to_series(&mut records, &spans, &placed);
    assert_eq!(stats.series_matched_exact, 1);
    assert_eq!(stats.images_matched, 2);
    assert_eq!(
        records[0].matched_source_image.as_deref(),
        Some(Path::new("split_p0.jpg"))
    );
    assert_eq!(
        records[1].matched_source_image.as_deref(),
        Some(Path::new("split_p1.jpg"))
    );
}
