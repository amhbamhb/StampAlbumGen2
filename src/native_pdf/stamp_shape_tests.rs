use super::{StampShape, StampShapeSpec, VALID_STAMP_SHAPES};
use crate::native_pdf::document::Bounds;

fn sample_bounds() -> Bounds {
    Bounds {
        left: 20.0,
        right: 50.0,
        bottom: 100.0,
        top: 126.0,
    }
}

#[test]
fn all_canonical_stamp_shapes_roundtrip_parse_and_generate_valid_outlines() {
    let bounds = sample_bounds();
    for &token in VALID_STAMP_SHAPES {
        let shape = StampShape::parse(token).expect("valid shape token");
        assert_eq!(shape.as_canonical_token(), token);
        let pts = StampShapeSpec::new(shape).outline_points(bounds);
        assert!(pts.len() >= 3, "shape {token} must have >= 3 vertices");
        for (x, y) in &pts {
            assert!(
                *x >= bounds.left - 1e-6 && *x <= bounds.right + 1e-6,
                "shape {token} x={x} outside bounds"
            );
            assert!(
                *y >= bounds.bottom - 1e-6 && *y <= bounds.top + 1e-6,
                "shape {token} y={y} outside bounds"
            );
        }
    }
}

#[test]
fn hexagon_flat_and_pointy_produce_six_vertices_and_clean_inset() {
    let bounds = sample_bounds();
    for shape in [StampShape::HexagonFlat, StampShape::HexagonPointy] {
        let spec = StampShapeSpec::new(shape);
        let outer = spec.outline_points(bounds);
        assert_eq!(outer.len(), 6);
        let inner = spec
            .inset_outline_points(bounds, 1.5)
            .expect("1.5mm inset hexagon should succeed");
        assert_eq!(inner.len(), 6);
        for (x, y) in inner {
            assert!(x > bounds.left && x < bounds.right);
            assert!(y > bounds.bottom && y < bounds.top);
        }
    }
}

#[test]
fn flattened_apex_triangle_produces_four_vertices_and_insets_cleanly() {
    let bounds = sample_bounds();
    let up = StampShapeSpec::with_apex(StampShape::TriangleUp, 4.0);
    let pts = up.outline_points(bounds);
    assert_eq!(pts.len(), 4);
    assert!((pts[2].0 - pts[3].0 - 4.0).abs() < 1e-6);
    assert!(up.inset_outline_points(bounds, 1.0).is_some());

    let down = StampShapeSpec::with_apex(StampShape::TriangleDown, 4.0);
    let dpts = down.outline_points(bounds);
    assert_eq!(dpts.len(), 4);
    assert!((dpts[1].0 - dpts[0].0 - 4.0).abs() < 1e-6);
    assert!(down.inset_outline_points(bounds, 1.0).is_some());
}

#[test]
fn excessive_inset_returns_none_without_inverting_polygon() {
    let bounds = sample_bounds();
    assert!(
        StampShapeSpec::new(StampShape::HexagonFlat)
            .inset_outline_points(bounds, 50.0)
            .is_none()
    );
    assert!(
        StampShapeSpec::new(StampShape::TriangleUp)
            .inset_outline_points(bounds, 20.0)
            .is_none()
    );
}

#[test]
fn replace_exterior_matte_replaces_black_diamond_corners_without_affecting_interior() {
    // 40x40 image with black exterior matte corners and a white-bordered red diamond in the center.
    let mut img = image::RgbaImage::from_pixel(40, 40, image::Rgba([0, 0, 0, 255]));
    for y in 0..40i32 {
        for x in 0..40i32 {
            let manhattan = (x - 20).abs() + (y - 20).abs();
            if manhattan <= 12 {
                // Dark ink dot in center must NOT be replaced because it is enclosed!
                let px = if manhattan <= 2 {
                    image::Rgba([5, 5, 5, 255])
                } else {
                    image::Rgba([200, 40, 40, 255])
                };
                img.put_pixel(x as u32, y as u32, px);
            } else if manhattan <= 16 {
                // White perforated stamp edge.
                img.put_pixel(x as u32, y as u32, image::Rgba([250, 250, 250, 255]));
            }
        }
    }

    let linen = [250, 240, 230];
    let out = super::super::stamp_image::replace_exterior_matte_with_fill(
        image::DynamicImage::ImageRgba8(img),
        linen,
    )
    .to_rgba8();

    // All 4 exterior corners must now be linen.
    for (cx, cy) in [(0, 0), (39, 0), (0, 39), (39, 39)] {
        assert_eq!(out.get_pixel(cx, cy).0, [250, 240, 230, 255]);
    }
    // Enclosed dark ink at center (20, 20) and red artwork (20, 14) must be untouched!
    assert_eq!(out.get_pixel(20, 20).0, [5, 5, 5, 255]);
    assert_eq!(out.get_pixel(20, 14).0, [200, 40, 40, 255]);
}

#[test]
fn tiny_rounded_rect_bounds_do_not_panic_and_inset_reduces_radius_concentrically() {
    // Sub-1.111 mm box previously panicked in f64::clamp(0.5, min_dim * 0.45).
    let tiny = Bounds {
        left: 0.0,
        right: 0.6,
        bottom: 0.0,
        top: 0.8,
    };
    let pts = StampShapeSpec::new(StampShape::RoundedRect).outline_points(tiny);
    assert!(pts.len() >= 4);
    for (x, y) in pts {
        assert!(x >= tiny.left - 1e-6 && x <= tiny.right + 1e-6);
        assert!(y >= tiny.bottom - 1e-6 && y <= tiny.top + 1e-6);
    }

    // Concentric RoundedRect inset reduces radius by inset_mm rather than rescaling to 0.14*inner.
    let bounds = Bounds {
        left: 0.0,
        right: 30.0,
        bottom: 0.0,
        top: 30.0,
    };
    // outer rad = 30 * 0.14 = 4.2 mm; with inset = 3.0 mm, inner rad = 1.2 mm
    let inner = StampShapeSpec::new(StampShape::RoundedRect)
        .inset_outline_points(bounds, 3.0)
        .expect("inset rounded rect");
    // Top edge at y = 27.0 should start its arc at x = 3.0 + 1.2 = 4.2 (not 3.0 + 24*0.14 = 6.36).
    let top_min_x = inner
        .iter()
        .filter(|&&(_, y)| (y - 27.0).abs() < 1e-3)
        .map(|&(x, _)| x)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (top_min_x - 4.2).abs() < 0.05,
        "expected concentric rounded corner x ≈ 4.2, got {top_min_x}"
    );

    // Arch, Shield, and Heart insets succeed cleanly and remain strictly inside outer bounds.
    for shape in [StampShape::Arch, StampShape::Shield, StampShape::Heart] {
        let inset = StampShapeSpec::new(shape)
            .inset_outline_points(bounds, 1.5)
            .expect("curved/novelty inset should succeed");
        assert!(inset.len() >= 10);
        for (x, y) in inset {
            assert!(x > bounds.left && x < bounds.right, "{shape:?} x={x}");
            assert!(y > bounds.bottom && y < bounds.top, "{shape:?} y={y}");
        }
    }
}

#[test]
fn shaped_grayscale_preserves_colored_matte_and_handles_right_triangle_and_white_scans() {
    use super::super::stamp_image::prepare_shaped_matte_and_grayscale;

    // 1. Grayscale + linen matte: artwork becomes grayscale, matte stays colored linen.
    let mut diamond = image::RgbaImage::from_pixel(40, 40, image::Rgba([0, 0, 0, 255]));
    for y in 0..40i32 {
        for x in 0..40i32 {
            if (x - 20).abs() + (y - 20).abs() <= 16 {
                diamond.put_pixel(x as u32, y as u32, image::Rgba([220, 30, 30, 255]));
            }
        }
    }
    let linen = [250, 240, 230];
    let out =
        prepare_shaped_matte_and_grayscale(image::DynamicImage::ImageRgba8(diamond), true, linen)
            .to_rgba8();
    assert_eq!(
        out.get_pixel(0, 0).0,
        [250, 240, 230, 255],
        "linen matte must stay colored when artwork is grayscaled"
    );
    let center = out.get_pixel(20, 20).0;
    assert_eq!(center[0], center[1], "artwork center must be grayscale");
    assert_eq!(center[1], center[2], "artwork center must be grayscale");

    // 2. Right-triangle scan: 3 white foreground corners + 1 black exterior corner (top-right).
    let mut rtri = image::RgbaImage::from_pixel(40, 40, image::Rgba([248, 248, 248, 255]));
    for y in 0..40u32 {
        for x in 0..40u32 {
            if x > y + 8 {
                rtri.put_pixel(x, y, image::Rgba([2, 2, 2, 255]));
            } else if x > 6 && y > 14 && x < 22 && y < 34 {
                rtri.put_pixel(x, y, image::Rgba([40, 90, 200, 255]));
            }
        }
    }
    let rtri_out =
        prepare_shaped_matte_and_grayscale(image::DynamicImage::ImageRgba8(rtri), false, linen)
            .to_rgba8();
    assert_eq!(
        rtri_out.get_pixel(39, 0).0,
        [250, 240, 230, 255],
        "single dark exterior corner on right-triangle scan must be recolored"
    );
    assert_eq!(
        rtri_out.get_pixel(0, 39).0,
        [248, 248, 248, 255],
        "white foreground paper corner must NOT be recolored"
    );

    // 3. White stamp paper on white scan (>55% connected white) must be skipped to avoid altering paper.
    let mut white_stamp = image::RgbaImage::from_pixel(40, 40, image::Rgba([252, 252, 252, 255]));
    for y in 14..26u32 {
        for x in 14..26u32 {
            white_stamp.put_pixel(x, y, image::Rgba([30, 80, 180, 255]));
        }
    }
    let white_out = prepare_shaped_matte_and_grayscale(
        image::DynamicImage::ImageRgba8(white_stamp),
        false,
        linen,
    )
    .to_rgba8();
    assert_eq!(
        white_out.get_pixel(10, 10).0,
        [252, 252, 252, 255],
        "ambiguous white-on-white stamp paper must not be overwritten"
    );
}

#[test]
fn polygon_border_preserves_corner_and_sides_selections() {
    use super::super::colour::Color;
    use super::super::stamp_inner_border::{BorderStyleState, InnerBorderPaths, InnerBorderStyle};

    let hex = StampShapeSpec::new(StampShape::HexagonFlat).outline_points(sample_bounds());

    // CORNER mode emits 6 vertex chevrons (each 3 points) instead of a full closed loop.
    let mut corner_state = BorderStyleState::new(InnerBorderStyle::Solid);
    corner_state.apply(&["CORNER"]).expect("apply CORNER");
    let corner_paths =
        InnerBorderPaths::for_closed_polygon(hex.clone(), 0.2, corner_state, Color::BLACK);
    assert!(!corner_paths.uses_full_closed_polygon());
    let strokes = corner_paths.stroke_paths();
    assert_eq!(strokes.len(), 6, "hexagon CORNER should emit 6 chevrons");
    assert!(strokes.iter().all(|p| p.len() == 3));

    // SIDES mode (top-only = T) filters edges rather than drawing all 6 sides.
    let mut top_only = BorderStyleState::new(InnerBorderStyle::Solid);
    top_only.apply(&["SIDES", "T"]).expect("apply SIDES T");
    let top_paths = InnerBorderPaths::for_closed_polygon(hex, 0.2, top_only, Color::BLACK);
    assert!(!top_paths.uses_full_closed_polygon());
    let top_strokes = top_paths.stroke_paths();
    assert!(
        !top_strokes.is_empty() && top_strokes.len() < 6,
        "top-only sides must draw a strict subset of hexagon edges, got {}",
        top_strokes.len()
    );
}
