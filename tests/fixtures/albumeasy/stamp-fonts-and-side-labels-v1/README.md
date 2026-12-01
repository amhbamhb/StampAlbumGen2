# Stamp Fonts, Point Scales & Side Labels Specification & Fixtures (stamp-fonts-and-side-labels-v1)

This fixture demonstrates and validates font family selections, point scale hierarchies, named and hexadecimal color models, and side-mounted label placement (`NATIVE_STAMP_IMAGE_SIDE_LABEL`) in the native vector PDF engine.

---

## Collector's Guide: Typography, Colors & Side-Label Philatelic Annotation

When presenting a prized stamp collection, typography and annotation layout are just as important as mounting geometry. Clear typography ensures catalog numbers, watermarks, and historical notes can be studied at a glance, while customizable colors and side labels keep album pages dignified, balanced, and uncrowded.

### 1. Philatelic Typography Families
- **Helvetica (`HN`, `HB`, `HI`, `HS`)**: The clean, modern standard for mid-to-late 20th-century definitives, commemoratives, and modern thematic exhibits. Neutral and legible across all point sizes.
- **Times Roman (`TN`, `TB`, `TI`, `TS`)**: Classic serif letterforms ideal for 19th-century classics, Victorian issues, and formal historical albums. Evokes the craftsmanship of early engraved postage stamps.
- **Courier Monospace (`CN`, `CB`, `CI`, `CS`)**: Fixed-pitch typewriter font suited for technical catalog listings, plate flaw tables, perforation measurements, and postal history audit documentation.

### 2. Point Scale Hierarchy
- **Header & Title (14–18 pt)**: Prominently identifies the issuing nation, series, or commemorative milestone.
- **Stamp Headings (7.5–9 pt)**: Positioned above each mounting box for primary catalog references (Stanley Gibbons, Scott, Michel) and perforation counts.
- **Stamp Captions (5–7 pt)**: Positioned below each frame for denominations, printing methods, paper varieties, and issue dates.
- **Side Annotations (3.5–4.5 pt)**: Positioned cleanly beside the frame for auxiliary data such as condition grades, watermark orientations, or historical vignettes.

### 3. Rich Philatelic Color Models
- **Named SVG & Archival Shades**: `navy`, `darkblue`, `forestgreen`, `darkred`, `purple`, `darkslategray`, `royalblue`.
- **Precise Hex Codes**: Standard 6-digit hex (`#1B365D`, `#B22222`) and 3-digit shorthand (`#F80`) allowing exact color matching with stamp inks and national flags.

### 4. Side Labels (`NATIVE_STAMP_IMAGE_SIDE_LABEL`)
Traditional albums force all text below the stamp box, causing tall, crowded vertical stacks. Side labels allow collectors to annotate text to the left, right, or both sides of a mounting frame:
- **Left Side**: Perfect for catalog identification numbers, face values, and emission types.
- **Right Side**: Ideal for historical context, designer credits, and engraver notes.
- **Dual Side**: Fully balances wide or landscape commemoratives by distributing technical details to the left and historical context to the right.
- **Automated Text Wrapping**: Strict width limits (`wrap_width`) and maximum line constraints (`max_lines`) prevent text from spilling into adjacent stamps or page margins.

---

## Authentic Stamp Data & Image Provenance

The fixtures utilize authentic reference stamps from the United States 1954–1968 Liberty Issue archives:
- **1/2¢ Benjamin Franklin** (`images/us-150.png`): 52 × 29 mm physical frame; SG 1125a / Scott 1030; Rotary press printing, perf 11 × 10 1/2.
- **1¢ George Washington** (`images/us-151.png`): 26 × 29 mm physical frame; SG 1137a / Scott 1031; Deep green definitive, Chickering engraving.
- **2¢ Thomas Jefferson** (`images/us-152.png`): 26 × 29 mm physical frame; SG 1137b / Scott 1033; Carmine rose definitive, Monticello author.
- **2 1/2¢ Bunker Hill Monument** (`images/us-156.png`): 52 × 29 mm physical frame; SG 1148a / Scott 1034; Blue definitive, Boston landmark commemorative.

---

## Command Grammar & Parameters

### `NATIVE_STAMP_IMAGE_SIDE_LABEL`
Positions wrapped annotation text beside the preceding stamp mounting frame. Must immediately follow `STAMP_IMAGE` or `NATIVE_STAMP_IMAGE_LABEL`.

```text
NATIVE_STAMP_IMAGE_SIDE_LABEL (font [size] colour [wrap_width max_lines] "left text" "right text")
```

| Parameter | Type | Description |
|---|---|---|
| `font` | Identifier | Font family code (`HN`, `HB`, `HI`, `HS`, `TN`, `TB`, `TI`, `TS`, `CN`, `CB`, `CI`, `CS`). |
| `size` | Number (optional) | Font size in points (default: configured in TOML, e.g. 4.0 pt). |
| `colour` | Identifier / String | Color token (named SVG, hex `#RRGGBB`, `#RGB`). |
| `wrap_width` | Number (optional) | Maximum text column width in millimeters before wrapping. |
| `max_lines` | Integer (optional) | Maximum allowed lines per side; excess lines are safely truncated. |
| `"left text"` | Quoted string | Multiline text rendered to the left of the stamp frame (`\n` separated). |
| `"right text"`| Quoted string | Multiline text rendered to the right of the stamp frame (`\n` separated). |

---

## Fixture Variations & Benchmarks

Each variation includes native `.stampalbum`, raw AlbumEasy `.stampalbum`, vector native PDF, and preview images:

| Variation | Native Album (`.stampalbum`) | Raw Album (`-raw.stampalbum`) | Native PDF | Raw Native PDF | Visual Preview | Description |
|---|---|---|---|---|---|---|
| **Fonts & Sizes** | [fonts-and-sizes.stampalbum](fonts-and-sizes.stampalbum) | [fonts-and-sizes-raw.stampalbum](fonts-and-sizes-raw.stampalbum) | [fonts-and-sizes-native.pdf](fonts-and-sizes-native.pdf) | [fonts-and-sizes-raw-native.pdf](fonts-and-sizes-raw-native.pdf) | [Preview](fonts-and-sizes-preview.png) | Exercises Helvetica, Times, and Courier families across 5pt–9pt scales. |
| **Font Colors** | [font-colors.stampalbum](font-colors.stampalbum) | [font-colors-raw.stampalbum](font-colors-raw.stampalbum) | [font-colors-native.pdf](font-colors-native.pdf) | [font-colors-raw-native.pdf](font-colors-raw-native.pdf) | [Preview](font-colors-preview.png) | Named SVG colors, 6-digit hex (`#1B365D`), shorthand (`#F80`), and custom hues. |
| **Side Labels (Left)** | [side-labels-left.stampalbum](side-labels-left.stampalbum) | [side-labels-left-raw.stampalbum](side-labels-left-raw.stampalbum) | [side-labels-left-native.pdf](side-labels-left-native.pdf) | [side-labels-left-raw-native.pdf](side-labels-left-raw-native.pdf) | [Preview](side-labels-left-preview.png) | Catalog references and issue dates positioned on the left side of stamp frames. |
| **Side Labels (Right)**| [side-labels-right.stampalbum](side-labels-right.stampalbum) | [side-labels-right-raw.stampalbum](side-labels-right-raw.stampalbum) | [side-labels-right-native.pdf](side-labels-right-native.pdf) | [side-labels-right-raw-native.pdf](side-labels-right-raw-native.pdf) | [Preview](side-labels-right-preview.png) | Historical biographies and engraver annotations positioned on the right side. |
| **Side Labels (Both)** | [side-labels-both.stampalbum](side-labels-both.stampalbum) | [side-labels-both-raw.stampalbum](side-labels-both-raw.stampalbum) | [side-labels-both-native.pdf](side-labels-both-native.pdf) | [side-labels-both-raw-native.pdf](side-labels-both-raw-native.pdf) | [Preview](side-labels-both-preview.png) | Comprehensive dual-side annotations balancing technical data and history. |
| **Wrapping & Limits** | [side-labels-wrapping-and-limits.stampalbum](side-labels-wrapping-and-limits.stampalbum) | [side-labels-wrapping-and-limits-raw.stampalbum](side-labels-wrapping-and-limits-raw.stampalbum) | [side-labels-wrapping-and-limits-native.pdf](side-labels-wrapping-and-limits-native.pdf) | [side-labels-wrapping-and-limits-raw-native.pdf](side-labels-wrapping-and-limits-raw-native.pdf) | [Preview](side-labels-wrapping-and-limits-preview.png) | Strict column wrapping widths (16mm, 24mm, 30mm) and line limits (2–4 lines). |
| **All-in-One Showcase**| [all-in-one-compare.stampalbum](all-in-one-compare.stampalbum) | [all-in-one-compare-raw.stampalbum](all-in-one-compare-raw.stampalbum) | [all-in-one-compare-native.pdf](all-in-one-compare-native.pdf) | [all-in-one-compare-raw-native.pdf](all-in-one-compare-raw-native.pdf) | [Preview](all-in-one-compare-preview.png) | 6-page comprehensive sequence combining all variations into a single document. |

---

## Automated Rendering & Verification

To re-render all native PDFs and verify layout dimensions:

```bash
# Render individual native variation
cargo run --example render_stampalbum -- \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/fonts-and-sizes.stampalbum \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/fonts-and-sizes-native.pdf \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/native-settings.toml

# Render all-in-one 6-page showcase
cargo run --example render_stampalbum -- \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/all-in-one-compare.stampalbum \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/all-in-one-compare-native.pdf \
  tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1/native-settings.toml
```
