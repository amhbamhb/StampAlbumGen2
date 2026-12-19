// ==============================================================================
// Section 5: Technical Engine & Command Architecture
// ==============================================================================

#pagebreak()
= 5. Technical Engine & Command Architecture

StampAlbumGen2 is engineered from the ground up in high-performance Rust, combining a lightning-fast vector layout planner with an uncompromising, publication-grade native PDF renderer.

Whether you generate albums through the point-and-click Review Screen or write `.stampalbum` script files directly, this section details the precision mechanics, coordinate models, and native command vocabulary powering the application.

== 5.1 Absolute Precision Geometry & Internal Coordinate Model

Philatelic mounts require exact, millimeter-accurate positioning. Even a fraction of a millimeter error can cause mounts to buckle or crowd neighboring rows.

To deliver uncompromising dimensional precision across platforms and print drivers:
- *Internal Representation:* All lengths, coordinates, offsets, and clearances are represented internally as 64-bit floating-point millimetres (`f64`).
- *PDF Coordinate Translation:* Dimensions are converted to Adobe PostScript / PDF points at output time using the exact standard philatelic conversion ratio:
  $ 1 "pt" = 25.4 / 72 "mm" approx 0.3527777777777778 "mm" $
  $ 1 "mm" = 72 / 25.4 "pt" approx 2.834645669291339 "pt" $
- *Rounding Defense:* All line endings, corner radii, and perimeter offsets are snapped to $0.001 "mm"$ ($1 mu"m"$), eliminating cumulative rounding drift across long multi-column stamp arrays.

== 5.2 Origin Coordinates & Box Placement Paradigms

StampAlbumGen2 supports both flowing stamp rows (including converted AlbumEasy scripts) and explicit native page/row controls in `.stampalbum` files.

#table(
  columns: (1fr, 1.2fr, 2fr),
  stroke: (x, y) => if y == 0 { (bottom: 1.5pt + rgb("#1B365D")) } else { 0.5pt + rgb("#E4E7EC") },
  fill: (x, y) => if y == 0 { rgb("#F0F4F8") } else if calc.even(y) { rgb("#FAFAFA") } else { none },
  inset: 7pt,
  [*Placement Paradigm*], [*Origin Reference*], [*Typical Philatelic Application*],
  [Flowing Stamp Rows (`STAMP_IMAGE` / `STAMP_ADD_IMG`)],
  [Active row container aligned by `NATIVE_ROW_ALIGNMENT` and `NATIVE_ROW_VERTICAL_ALIGNMENT`],
  [Automated flowing catalogs where stamps are added sequentially and balanced cleanly across the usable page width.],

  [Explicit Page & Row Control (`NATIVE_ROW_BREAK`, `NATIVE_PAGE_START_VAR`)],
  [Per-page margin box with optional per-page spacing overrides],
  [Custom series groupings, souvenir sheets, and dedicated centered showcase rows via `NATIVE_STAMP_AUTO_EXPAND (ON)`.],

  [Page-Absolute Coordinates (`NATIVE_PAGE_BACKGROUND_IMAGE`)],
  [Bottom-left corner of the physical page in millimetres (`x y width height`)],
  [Full-bleed or fixed-position page backgrounds, subtle watermarks, and presentation exhibit artwork.],
)

== 5.3 Stamp Frame Hierarchy & Mount Construction

A single stamp placement in StampAlbumGen2 consists of up to four concentric, mathematically aligned bounding frames:

#enum(
  [
    *Outer Cut Perimeter:* The boundary where you cut the mount film. Controlled by mount clearance additions configured in `NATIVE_STAMP_FRAME` (default: stamp width + 3 mm, stamp height + 3 mm) and optional per-stamp deltas via `NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA`.
  ],
  [
    *Frame Border Line:* The solid, dashed, dotted, corner-only, or masked vector stroke printed onto the album page. Configured with `NATIVE_STAMP_FRAME (line_width color [addition_mm])`, `NATIVE_STAMP_BORDER_STYLE`, and `NATIVE_STAMP_OUTLINE (show | hide)`.
  ],
  [
    *Inner Accent Frame:* An optional secondary recessed decorative inner border line, configured via `NATIVE_STAMP_INNER_BORDER (pad_mm thickness_mm style color)` and `NATIVE_STAMP_INNER_BORDER_STYLE`.
  ],
  [
    *Stamp Paper Area:* The exact physical paper boundary of the original postage stamp.
  ],
)

- *Centering & Rotation:* Stamp specimen images are positioned inside the frame according to the active `NATIVE_STAMP_IMAGE_POLICY` and optional non-destructive `NATIVE_STAMP_IMAGE_ROTATE` angle.
- *Mount Padding:* Clearances are distributed symmetrically around the center axis, ensuring the printed frame always frames your stamp perfectly on all four sides.

== 5.4 Page Border Mechanics & Multi-Line Framing Rules

Album page borders provide visual structure and elegance. StampAlbumGen2 offers comprehensive support for single, double, and triple vector framing rules via `NATIVE_PAGE_BORDER (w_outer w_inner1 w_inner2 gap [color])` (plural alias `NATIVE_PAGES_BORDER` and legacy `ALBUM_PAGES_BORDER` are also accepted). Border ink color can be passed inline as an optional final argument or set separately with `NATIVE_BORDER_COLOR (color)`.

#table(
  columns: (1.5fr, 2.2fr, 2.3fr),
  stroke: (x, y) => if y == 0 { (bottom: 1.5pt + rgb("#1B365D")) } else { 0.5pt + rgb("#E4E7EC") },
  fill: (x, y) => if y == 0 { rgb("#F0F4F8") } else if calc.even(y) { rgb("#FAFAFA") } else { none },
  inset: 7pt,
  [*Border Style*], [*Native Command Syntax*], [*Visual Character*],
  [Classic Single Line],
  [`NATIVE_PAGE_BORDER (0.3 0.0 0.0 0.0)`],
  [Clean, understated 0.3 mm perimeter line. Standard for modern definitives.],

  [Double-Line Framing],
  [`NATIVE_PAGE_BORDER (0.5 0.2 0.0 1.0)`],
  [Heavy 0.5 mm outer frame with a delicate 0.2 mm inner rule separated by 1 mm.],

  [Deluxe Triple-Line],
  [`NATIVE_PAGE_BORDER (0.1 0.5 0.2 1.25)`],
  [Ornate presentation framing with a prominent center accent for souvenir sheets and title pages.],

  [Recessed Inner Line],
  [`NATIVE_PAGE_BORDER (0.0 0.3 0.0 1.25)`],
  [Floating inset rule offset from the page margin bounds by the gap distance.],

  [Colored Inline Border],
  [`NATIVE_PAGE_BORDER (0.5 0.1 0.0 1.25 #1B365D)`],
  [Double-line archival frame tinted directly in deep navy using an inline hex, `rgb()`, or named color.],

  [Borderless / Omitted],
  [`NATIVE_PAGE_BORDER (0.0 0.0 0.0 0.0)`],
  [Disables border strokes entirely for modern full-bleed or minimalist page designs.],
)

=== 5.4.1 Automatic Content Inset Calculation
The vector engine dynamically computes the total border occupancy inset ($"occupancy"_"mm"$) reserving spacing only for active border rules:
$ "occupancy" = w_"outer" + sum_(i in {"inner"_1, "inner"_2}, w_i > 0) (w_i + "gap") $
This mathematical guarantee ensures that title blocks, header captions, and stamp mounts never encroach upon or collide with page border strokes.

== 5.5 Decorative Page Borders & Vintage Page Ornaments (`decorative-border-v1`)

For commemorative presentation exhibits, historical classics, and luxury album layouts, StampAlbumGen2 provides full native support for ornate decorative page borders via `NATIVE_PAGE_DECORATIVE_BORDER ("border_file.def")` (legacy alias `ALBUM_PAGES_DECORATIVE_BORDER`).

A decorative border is composed of high-resolution transparent vector or raster page ornaments positioned at page corners and along margin centers, connected by precision vector framing rules defined in an external `.def` border definition file:

- *Corner Ornaments (`IMAGE_CORNER` in `.def`):* Placed at the top-left and automatically rotated / mirrored for top-right, bottom-right, and bottom-left.
- *Edge Ornaments (`IMAGE_EDGE_TOP`, `IMAGE_EDGE_BOTTOM`, `IMAGE_EDGE_LEFT`, `IMAGE_EDGE_RIGHT` in `.def`):* Centered along margins to create classic framed exhibits.
- *Framing Rules (`BORDER_LINES`, `BORDER_PAD`, `BORDER_END_OFFSETS` in `.def`):* Draws connecting perimeter rules with exact offsets around corner and edge artwork.
- *Color Tinting (`NATIVE_DECORATIVE_BORDER_COLOR`):* Re-tints black monochrome decorative border lines and ornaments into any philatelic ink shade (such as `darkblue`, `navy`, `darkred`, or `forestgreen`) at render time. Also accepts `NATIVE_DECORATIVE_BORDER_COLOUR` and legacy `COLOR_ALBUM_DECORATIVE_BORDER` / `COLOUR_ALBUM_DECORATIVE_BORDER`.

== 5.6 Command Vocabulary Quick Reference

Canonical `.stampalbum` files standardize on singular `NATIVE_PAGE_*` names and US `COLOR` spelling. For backward compatibility, the Native PDF engine also accepts plural `NATIVE_PAGES_*`, UK `COLOUR`, and legacy `ALBUM_*` aliases.

#table(
  columns: (1.7fr, 1.3fr, 2.2fr),
  stroke: (x, y) => if y == 0 { (bottom: 1.5pt + rgb("#1B365D")) } else { 0.5pt + rgb("#E4E7EC") },
  fill: (x, y) => if y == 0 { rgb("#F0F4F8") } else if calc.even(y) { rgb("#FAFAFA") } else { none },
  inset: 5.5pt,
  [*Native Command*], [*Arguments*], [*Purpose & Philatelic Function*],
  [`NATIVE_PAGE_SIZE`],
  [`(width height)`],
  [Sets page dimensions in mm (default US Letter `(215.9 279.4)`). Aliases: `NATIVE_PAGES_SIZE`, `ALBUM_PAGES_SIZE`.],

  [`NATIVE_PAGE_MARGINS`],
  [`(left right top bottom)`],
  [Sets printable page margins in mm. Aliases: `NATIVE_PAGES_MARGINS`, `ALBUM_PAGES_MARGINS`.],

  [`NATIVE_PAGE_MARGINSE`],
  [`(left right top bottom)`],
  [Sets alternating even-page margins for duplex/book-bound albums. Aliases: `NATIVE_PAGES_MARGINSE`, `ALBUM_PAGES_MARGINSE`.],

  [`NATIVE_PAGE_SPACING`],
  [`(horizontal vertical)`],
  [Sets default horizontal gap between stamps and vertical gap between rows. Aliases: `NATIVE_PAGES_SPACING`, `ALBUM_PAGES_SPACING`.],

  [`NATIVE_PAGE_BORDER`],
  [`(outer in1 in2 gap [color])`],
  [Configures single, double, or triple vector border rules (globally or per page). Aliases: `NATIVE_PAGES_BORDER`, `ALBUM_PAGES_BORDER`.],

  [`NATIVE_BORDER_COLOR`],
  [`(color)`],
  [Sets page border color (hex, `rgb()`, or named color). Aliases: `NATIVE_BORDER_COLOUR`, `NATIVE_PAGE_BORDER_COLOR`, `COLOR_ALBUM_BORDER`.],

  [`NATIVE_PAGE_CROP_MARKS`],
  [`(line_w pad_x pad_y arms [color])`],
  [Draws corner trim crop marks (`()` uses defaults; `("none")` disables). Aliases: `NATIVE_PAGES_CROP_MARKS`, `ALBUM_PAGES_CROP_MARKS`.],

  [`NATIVE_PAGE_DECORATIVE_BORDER`],
  [`("file.def")`],
  [Loads an external ornate decorative border definition (or `("none")` to disable on a page). Alias: `ALBUM_PAGES_DECORATIVE_BORDER`.],

  [`NATIVE_DECORATIVE_BORDER_COLOR`],
  [`(color)`],
  [Applies a philatelic ink color to decorative border rules. Aliases: `NATIVE_DECORATIVE_BORDER_COLOUR`, `COLOR_ALBUM_DECORATIVE_BORDER`.],

  [`NATIVE_PAGE_BACKGROUND_IMAGE`],
  [`("path" x y width height)`],
  [Places a background image or watermark at explicit page coordinates in mm.],

  [`NATIVE_PAGE_START` / `NATIVE_PAGE_BREAK`],
  [`—` or `(h_gap v_gap)`],
  [Begins a new album page and resets row cursors (optional per-page spacing). Alias: `PAGE_START`.],

  [`NATIVE_PAGE_START_VAR`],
  [`(horizontal vertical)`],
  [Starts a new page with custom horizontal and vertical spacing strictly for that page. Alias: `PAGE_START_VAR`.],

  [`NATIVE_PAGE_NUMBER_SECTION`],
  [`()`],
  [Starts a new independent page-numbering section (e.g. Definitives 1–4, Airmails 1–2).],

  [`NATIVE_PAGE_TITLE`],
  [`(font size "text" gap [color])`],
  [Prints a centered page title block with spacing below. Legacy: `ALBUM_PAGES_TITLE`.],

  [`NATIVE_PAGE_HEADER`],
  [`(font size align "text" pad_mm min_h [color])`],
  [Places running header text at the top of each page. Legacy: `ALBUM_PAGES_HEADER`.],

  [`NATIVE_PAGE_HEADER_NUMBER`],
  [`(font size align start "pre" "suf" pad_mm min_h [color])`],
  [Top-margin automated folio numbering with `$PAGES$` substitution. Legacy: `ALBUM_PAGES_HEADER_NUMBER`.],

  [`NATIVE_PAGE_FOOTER_NUMBER`],
  [`(font size align start "pre" "suf" pad_mm min_h [color])`],
  [Bottom-margin automated folio numbering. _(For custom static footer text, configure `[native_pdf.footer]` in `config.toml` / Config Editor.)_],

  [`NATIVE_PAGE_MARGIN_TEXT`],
  [`(font size "text" pos align dir gap color)`],
  [Draws rotated vertical marginalia along left or right page margins. Legacy: `ALBUM_PAGES_MARGIN_TXT`.],

  [`NATIVE_ROW_ALIGNMENT`],
  [`(left | center | right | justified)`],
  [Controls horizontal distribution of stamps across each row.],

  [`NATIVE_ROW_VERTICAL_ALIGNMENT`],
  [`(TOP | MIDDLE | BOTTOM)`],
  [Aligns stamps of varying heights along a shared top, middle, or bottom baseline. Legacy: `ROW_ALIGN_*`.],

  [`NATIVE_ROW_BREAK`],
  [`()`],
  [Advances to the next vertical row in standalone `.stampalbum` files (converted files also support `ROW_START_FS` / `ROW_START_ES` / `ROW_START_JS`).],

  [`STAMP_IMAGE` / `STAMP_ADD_IMG`],
  [`("path" w h scale ...)`],
  [Appends a stamp mount frame (with specimen image and optional caption) to the current row (`STAMP_ADD` adds a frame without an image).],

  [`NATIVE_STAMP_FRAME`],
  [`(line_w color [addition_mm])`],
  [Sets outer stamp border stroke width, color, and total mount clearance addition in mm.],

  [`NATIVE_STAMP_OUTLINE`],
  [`(show | hide)`],
  [Toggles visibility of the outer stamp frame stroke without changing layout geometry.],

  [`NATIVE_STAMP_BORDER_STYLE`],
  [`(style...)`],
  [Sets outer frame stroke pattern (`SOLID`, `DOTTED`, `DASHED`, `DOT_DASH`, `BLANK`, `CORNER`, or `SIDES L R T B`). Legacy: `STAMP_BORDER_STYLE`.],

  [`NATIVE_STAMP_INNER_BORDER`],
  [`(pad_mm thickness_mm style color)`],
  [Adds a recessed secondary inner accent frame inside the stamp box. Legacy: `STAMP_INNER_BORDER`.],

  [`NATIVE_STAMP_INNER_BORDER_STYLE`],
  [`(style...)`],
  [Customizes line pattern or visible sides on the inner accent frame. Legacy: `STAMP_INNER_BORDER_STYLE`.],

  [`NATIVE_STAMP_BACKGROUND`],
  [`(color | none)`],
  [Applies or clears a shaded background fill inside stamp frames. Legacy: `COLOR_STAMP_BACKGROUND`.],

  [`NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA`],
  [`(delta_mm)`],
  [Adjusts an individual stamp's box clearance relative to the global mount addition.],

  [`NATIVE_STAMP_AUTO_EXPAND`],
  [`(ON | OFF)`],
  [Forces a stamp unit onto its own centered showcase row with automatic width expansion.],

  [`NATIVE_STAMP_IMAGE_POLICY`],
  [`(unit pad_x pad_y stretch aspect color_mode vis)`],
  [Controls specimen stamp image padding, small-image stretching, aspect ratio, grayscale conversion, and visibility.],

  [`NATIVE_STAMP_SHAPE`],
  [`(shape_token)`],
  [Sets the vector mount shape for subsequent stamps (`RECTANGLE`, `ROUNDED_RECT`, `HEXAGON`, `HEXAGON_POINTY`, `TRIANGLE`, `TRIANGLE_INV`, `DIAMOND`, `TRAPEZOID`, `TRAPEZOID_INV`, `PARALLELOGRAM_R`, `PARALLELOGRAM_L`, `OVAL`, `PENTAGON`, `PENTAGON_FLAT`, `OCTAGON`, `OCTAGON_POINTY`, `ARCH`, `SHIELD`, `HEART`, `RT_TRIANGLE_*`) with matching outer/inner borders, background fills, and clipped stamp images.],

  [`NATIVE_STAMP_IMAGE_ROTATE`],
  [`(degrees)`],
  [Rotates a stamp specimen image non-destructively clockwise (exact lossless `90°`/`180°`/`270°` or smooth `45°`/custom angles) without modifying the source image file.],

  [`NATIVE_STAMP_TEXT_POLICY`],
  [`(mode unit limit pad_x pad_y gap)`],
  [Controls caption wrapping, footprint expansion, padding, and text gap beneath stamp boxes.],

  [`NATIVE_STAMP_HEADING` / `..._PADDING`],
  [`(LOCAL|VA font size "text" offset gap color)`],
  [Places a section or stamp heading directly above a stamp (paired with `NATIVE_STAMP_HEADING_PADDING`).],

  [`NATIVE_STAMP_FOOTER_TEXT`],
  [`(font size color "left" "centre" "right")`],
  [Draws three-column sub-mount annotations beneath a stamp (paired with `NATIVE_STAMP_FOOTER_TEXT_ALIGN` and `NATIVE_STAMP_FOOTER_TEXT_PAD`).],

  [`NATIVE_STAMP_IMAGE_LABEL`],
  [`(font size color "above" "below")`],
  [Prints wrapped labels inside the stamp frame directly above and/or below the stamp image.],

  [`NATIVE_STAMP_IMAGE_SIDE_LABEL`],
  [`(font [size] color [wrap max_lines] "L" "R")`],
  [Prints wrapped annotation blocks to the left and/or right sides of the stamp image.],

  [`NATIVE_STAMP_SETTINGS_SAVE` / `..._RESTORE`],
  [`()`],
  [Pushes and pops per-stamp styling state so local overrides never leak to neighboring stamps.],
)

#v(6pt)
*Decorative Border Definition (`.def`) File Directives:* The following commands are used inside external `.def` files loaded by `NATIVE_PAGE_DECORATIVE_BORDER`:

#table(
  columns: (1.7fr, 1.3fr, 2.2fr),
  stroke: (x, y) => if y == 0 { (bottom: 1.5pt + rgb("#1B365D")) } else { 0.5pt + rgb("#E4E7EC") },
  fill: (x, y) => if y == 0 { rgb("#F0F4F8") } else if calc.even(y) { rgb("#FAFAFA") } else { none },
  inset: 5.5pt,
  [*`.def` Directive*], [*Arguments*], [*Purpose Inside Decorative Border Files*],
  [`IMAGE_SCALE`],
  [`(factor)`],
  [Scales ornament graphics (e.g. `0.12` or `0.24` for 300/600 DPI scans at 72 DPI layout).],

  [`IMAGE_CORNER`],
  [`("filename.png")`],
  [Corner ornament PNG placed at the top-left; automatically rotated and mirrored for all 4 corners.],

  [`IMAGE_CORNER_PAD`], [`(dx dy)`], [Horizontal and vertical offsets in mm from corner margin intersections.],
  [`IMAGE_EDGE_TOP` / `IMAGE_EDGE_BOTTOM`],
  [`("filename.png")`],
  [Top and bottom margin ornaments centered horizontally (top flips automatically if bottom is omitted).],

  [`IMAGE_EDGE_LEFT` / `IMAGE_EDGE_RIGHT`],
  [`("filename.png")`],
  [Left and right margin ornaments centered vertically (left flips automatically if right is omitted).],

  [`IMAGE_EDGE_PAD`], [`(dx dy)`], [Shifts edge ornaments outward or inward relative to margin perimeters.],
  [`BORDER_LINES`],
  [`(outer in1 in2 gap)`],
  [Configures the single, double, or triple vector rules connecting decorative ornaments.],

  [`BORDER_PAD`],
  [`(dx dy)`],
  [Expands or contracts the connecting border rules horizontally and vertically relative to page margins.],

  [`BORDER_END_OFFSETS`],
  [`(dx dy)`],
  [Trims rule endpoints near corners so vector lines meet corner ornaments cleanly without overlap.],
)

== 5.7 The `.stampalbum` Format (`STAMPALBUM 1`) & Lossless Conversion

When generating or converting albums under the default Native PDF renderer, StampAlbumGen2 uses `.stampalbum` as your primary album format (with on-demand classic AlbumEasy `.txt` export available anytime from the Review UI):

- *Version Header:* Every native layout begins with `STAMPALBUM 1` on its first non-comment line, identifying the versioned native command grammar.
- *Canonical `NATIVE_*` Upgrades:* Supported legacy commands are automatically upgraded to their canonical `NATIVE_*` equivalents (for example: `ALBUM_PAGES_SIZE` → `NATIVE_PAGE_SIZE`, `ALBUM_PAGES_MARGINS` → `NATIVE_PAGE_MARGINS`, `ALBUM_PAGES_SPACING` → `NATIVE_PAGE_SPACING`, `ALBUM_PAGES_BORDER` → `NATIVE_PAGE_BORDER`, `COLOR_ALBUM_BORDER` → `NATIVE_BORDER_COLOR`, `ALBUM_PAGES_DECORATIVE_BORDER` → `NATIVE_PAGE_DECORATIVE_BORDER`, and `STAMP_BORDER_STYLE` → `NATIVE_STAMP_BORDER_STYLE`) while legacy aliases—including shaped stamp commands (`STAMP_ADD_HEXAGON`, `STAMP_ADD_TRIANGLE`, `STAMP_ADD_TRIANGLE_INV`, `STAMP_ADD_RT_TRIANGLE`, `STAMP_ADD_DIAMOND`, `STAMP_ADD_OVAL`, `STAMP_ADD_ROUND`, `STAMP_ADD_PENTAGON`, and `STAMP_ADD_OCTAGON`)—remain 100% readable by the Native PDF engine.
- *Per-Stamp Scoped Styling & Auto-Assembled Stamp Units:* Customizations configured in the Review UI's *Stamp Style…* modal (including `NATIVE_STAMP_SHAPE`, backgrounds, borders, rotation, and labels) are emitted as clean `NATIVE_STAMP_SETTINGS_SAVE` / `NATIVE_STAMP_*` / `NATIVE_STAMP_SETTINGS_RESTORE` blocks around the affected stamp so style overrides never leak onto neighboring stamps. Native PDF automatically treats stamps with oversized inside labels or colliding side labels as self-contained assembled units—expanding up to usable page margins on their own centered row while keeping the stamp photo at its physical dimensions. Checking *Dedicated Showcase Row* emits `NATIVE_STAMP_AUTO_EXPAND (ON)` to explicitly force a centered showcase row even for short notes.
- *Lossless Legacy Comments (`# [LEGACY_INFO]`):* Informational comments from legacy AlbumEasy files are preserved cleanly with `# [LEGACY_INFO]` tags rather than discarded, and the Conversion Summary dialog provides plain-English explanations plus an inline `.txt` editor if any legacy syntax needs attention.
- *One-Way `.stampalbum` Lifecycle & On-Demand `.txt` Export:* Brand-new countries and themes start directly as `.stampalbum`-only, and legacy `.txt` countries switch to `.stampalbum`-only once converted cleanly in the Review UI (disabling *Convert to `.stampalbum`* and showing the active *Using `.stampalbum`* badge). At any time, collectors can click *Export `.txt`…* (after checking the confirmation box) to export a legacy AlbumEasy `.txt` compatibility snapshot from the current `.stampalbum`: reversible `NATIVE_*` aliases map back to their AlbumEasy equivalents, while native-only directives (`STAMPALBUM 1`, `NATIVE_TEXT_BLOCK_*`, `NATIVE_STAMP_SHAPE`, `NATIVE_STAMP_BORDER_STYLE`, `NATIVE_STAMP_IMAGE_ROTATE`, `NATIVE_STAMP_IMAGE_LABEL`, `NATIVE_STAMP_IMAGE_SIDE_LABEL`, `NATIVE_STAMP_AUTO_EXPAND`, and hex colors) are commented out with `# [OMITTED-NATIVE]`. Existing `.txt` files are backed up automatically (`<Album>.created-<timestamp>.txt`), and the country remains on `.stampalbum` going forward.


== 5.4 Rich Markdown Text Blocks & Multi-Column Page Commands

- *Unified Native Text Blocks (`NATIVE_TEXT_BLOCK_START (...)` ... `NATIVE_TEXT_BLOCK_END`):* Combines Markdown headings (`#`/`##`/`###`), inline *bold* / _italic_ / `code`, lists, blockquotes, horizontal rules, true inter-word `JUSTIFIED` alignment, multi-column layouts (`columns=1|2|3|60:40|30:40:30`, `column_flow=balanced|sequential|manual`, `title_span=true`, `column_rule`), optional callout boxes (`box_border`, `box_fill`, `box_pad`), and automatic multi-page continuation in a single clean command.
- *Page-Level Columns (`PAGE_COLUMN_START` / `PAGE_COLUMN_NEXT` / `PAGE_COLUMN_STOP` & `NATIVE_PAGE_COLUMN_*`):* Full AlbumEasy 4.2.1/4.5.0 compatibility for side-by-side text columns and mixed stamp-row + text column layouts, plus native `NATIVE_PAGE_COLUMN_*` aliases.
- *Page Text Ink Color (`COLOR_PAGE_TEXT` / `COLOUR_PAGE_TEXT`):* Sets active text color for `PAGE_TEXT*`, `PAGE_TEXT_PARAGRAPH_START`, and default `NATIVE_TEXT_BLOCK_START` ink.
