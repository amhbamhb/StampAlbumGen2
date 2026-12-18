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
