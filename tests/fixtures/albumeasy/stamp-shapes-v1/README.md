# Unusual Stamp Shapes Fixture Family (`stamp-shapes-v1`)

## Collector Overview

StampAlbumGen2's built-in **Native PDF** engine renders **23 vector stamp mount shapes**—so hexagonal, triangular, diamond, trapezoidal, parallelogram, oval/circle, pentagonal, octagonal, arched, shield/crest, heart, and right-triangle stamps print with crisp matching frames, optional concentric inner borders, tinted backgrounds, and cleanly clipped stamp images. You can pick any shape right from the Review UI's **Stamp Style…** dialog (Tab 1: *Stamp Mount Shape*) with an instant live preview, or write `NATIVE_STAMP_SHAPE (<shape>)` directly in `.stampalbum` files.

## Files in This Fixture Family

- **`all-in-one-compare.stampalbum` → `all-in-one-compare-native.pdf`** *(3 pages, US Letter `215.9 × 279.4 mm`)*:
  - **Page 1**: Classic, Polygons & Triangles (`RECTANGLE`, `ROUNDED_RECT`, `OVAL`, `DIAMOND`, `HEXAGON`, `HEXAGON_POINTY`, `PENTAGON`, `PENTAGON_FLAT`, `OCTAGON`, `OCTAGON_POINTY`, `TRIANGLE`, `TRIANGLE_INV`) with tinted backgrounds and concentric inner borders.
  - **Page 2**: Trapezoids, Parallelograms, Right Triangles & Novelty Shapes (`TRAPEZOID`, `TRAPEZOID_INV`, `PARALLELOGRAM_R`, `PARALLELOGRAM_L`, `RT_TRIANGLE_CU_L`, `RT_TRIANGLE_CU_R`, `RT_TRIANGLE_CD_L`, `RT_TRIANGLE_CD_R`, `ARCH`, `SHIELD`, `HEART`).
  - **Page 3**: Legacy AlbumEasy shaped commands (`STAMP_ADD_DIAMOND`, `STAMP_ADD_OVAL`, `STAMP_ADD_ROUND`, `STAMP_ADD_HEXAGON`, `STAMP_ADD_PENTAGON`, `STAMP_ADD_OCTAGON`, `STAMP_ADD_TRIANGLE` with flattened apex, `STAMP_ADD_TRIANGLE_INV`).
- **`album.txt` → `album-native.pdf`** *(2 pages)*: Frozen AlbumEasy 4.5.0 reference input rendered natively by StampAlbumGen2.
- **`album.pdf`**: External AlbumEasy 4.5.0 reference output for side-by-side comparison.

## Technical Reference & Provenance

`album.txt` is a frozen AlbumEasy 4.5.0 input. It exercises every documented
stamp shape in the current matrix, side-up/corner-up polygon orientation,
right-triangle options, flattened triangle apexes, a blank box, and modern and
legacy `STAMP_ADD` text forms. The only commands in the input are documented
AlbumEasy commands; no application-specific extensions are used.

Supported `NATIVE_STAMP_SHAPE` canonical tokens (`src/native_pdf/stamp_shape.rs`):
`RECTANGLE`, `ROUNDED_RECT`, `HEXAGON`, `HEXAGON_POINTY`, `TRIANGLE`, `TRIANGLE_INV`,
`DIAMOND`, `TRAPEZOID`, `TRAPEZOID_INV`, `PARALLELOGRAM_R`, `PARALLELOGRAM_L`,
`OVAL`, `PENTAGON`, `PENTAGON_FLAT`, `OCTAGON`, `OCTAGON_POINTY`, `ARCH`, `SHIELD`,
`HEART`, `RT_TRIANGLE_CU_L`, `RT_TRIANGLE_CU_R`, `RT_TRIANGLE_CD_L`, `RT_TRIANGLE_CD_R`.

Regenerate Native PDF outputs via:

```sh
UPDATE_STAMP_SHAPES_PDFS=1 cargo test --test native_pdf_stamp_shapes
```

The reference run and verified coverage limits are recorded in
[`docs/testing/ALBUMEASY_STAMP_COMMANDS_V1.md`](../../../../docs/testing/ALBUMEASY_STAMP_COMMANDS_V1.md).
Do not edit the frozen `album.txt` input after reference acceptance; create a new fixture version for intentional changes.
