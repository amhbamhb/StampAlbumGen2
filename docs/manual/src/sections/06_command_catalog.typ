// ==============================================================================
// Section 6: Comprehensive Illustrated Command Catalog (All 43 Families)
// ==============================================================================

#pagebreak()
= 6. Comprehensive Illustrated Command Catalog

This chapter catalogs the command families featured on the official website gallery (#link("https://stampalbumgenerator2.com/pages/examples.html")[`stampalbumgenerator2.com`]). Each entry provides exact syntax, philatelic intent, legacy AlbumEasy vs. canonical Native PDF code examples, and visual layout specifications.

Canonical `.stampalbum` examples standardize on singular `NATIVE_PAGE_*` names and US `COLOR` spelling. Plural `NATIVE_PAGES_*`, UK `COLOUR`, and legacy `ALBUM_*` aliases remain accepted by the Native PDF parser for full backward compatibility.

#let command_entry(name, category, syntax_str, desc, albumeasy_code, native_code, thumb_name: "") = {
  v(12pt)
  block(
    fill: rgb("#FFFFFF"),
    stroke: 0.5pt + rgb("#D0D5DD"),
    inset: 12pt,
    radius: 4pt,
    width: 100%,
    [
      #grid(
        columns: (3fr, 1.5fr),
        gutter: 10pt,
        [
          #text(size: 13pt, weight: "bold", fill: rgb("#1B365D"))[#name] \
          #text(size: 8.5pt, fill: rgb("#2B5B84"), weight: "bold")[Category: #category]
          #v(4pt)
          #text(size: 9.5pt)[#desc]
          #v(6pt)
          #text(size: 8.5pt, weight: "bold", fill: rgb("#344054"))[Syntax Specification:] \
          #text(size: 8.5pt, font: "Consolas", fill: rgb("#027A48"))[`#syntax_str`]
        ],
        [
          #align(center + horizon)[
            #rect(
              width: 100%,
              height: 85pt,
              stroke: 0.5pt + rgb("#CBD5E1"),
              fill: rgb("#F8FAFC"),
              radius: 3pt,
              inset: 2pt,
              [
                #if thumb_name != "" [
                  #align(center + horizon)[
                    #image("../images/thumbs/" + thumb_name, width: 100%, height: 100%, fit: "contain")
                  ]
                ] else [
                  #align(center + horizon)[
                    #text(size: 7.5pt, fill: rgb("#64748B"), weight: "bold")[Visual Proof]
                  ]
                ]
              ],
            )
          ]
        ],
      )

      #v(6pt)
      #grid(
        columns: (1fr, 1fr),
        gutter: 8pt,
        [
          #text(size: 8pt, weight: "bold", fill: rgb("#475467"))[AlbumEasy Format (.txt)] \
          #block(fill: rgb("#F8F9FA"), inset: 6pt, radius: 3pt, width: 100%)[
            #text(size: 7.5pt, font: "Consolas")[#albumeasy_code]
          ]
        ],
        [
          #text(size: 8pt, weight: "bold", fill: rgb("#475467"))[Native Vector Format (.stampalbum)] \
          #block(fill: rgb("#F8F9FA"), inset: 6pt, radius: 3pt, width: 100%)[
            #text(size: 7.5pt, font: "Consolas")[#native_code]
          ]
        ],
      )
    ],
  )
}

== 6.1 Category 1: Page Setup & Layout

#command_entry(
  "Page Dimensions (page-size-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_SIZE (width_mm height_mm)  [aliases: NATIVE_PAGES_SIZE, ALBUM_PAGES_SIZE]",
  [Defines the global MediaBox dimensions in millimetres (US Letter default is 215.9 x 279.4 mm; A4 is 210.0 x 297.0 mm). Orientation is determined directly by width vs. height values and can be overridden per page after a page break.],
  "ALBUM_PAGES_SIZE (210.0 297.0)\nPAGE_START",
  "STAMPALBUM 1\nNATIVE_PAGE_SIZE (210.0 297.0)",
  thumb_name: "page-size-v1--a4-portrait.png",
)

#command_entry(
  "Page Margins & Clearances (margins-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_MARGINS / NATIVE_PAGE_MARGINSE (left right top bottom)  [aliases: NATIVE_PAGES_MARGINS, ALBUM_PAGES_MARGINS]",
  [Defines printable page boundaries and independent alternating margins for odd and even pages in duplex or book-bound albums.],
  "ALBUM_PAGES_MARGINS (25.0 12.0 18.0 21.0)\nALBUM_PAGES_MARGINSE (12.0 25.0 18.0 21.0)",
  "NATIVE_PAGE_MARGINS (25.0 12.0 18.0 21.0)\nNATIVE_PAGE_MARGINSE (12.0 25.0 18.0 21.0)",
  thumb_name: "margins-v1--even-override.png",
)

#command_entry(
  "Row & Stamp Spacing (spacing-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_SPACING (horizontal_mm vertical_mm)  [aliases: NATIVE_PAGES_SPACING, ALBUM_PAGES_SPACING]",
  [Sets standard clearance between adjacent stamps in a row and vertical spacing between successive rows.],
  "ALBUM_PAGES_SPACING (4.0 8.0)",
  "NATIVE_PAGE_SPACING (4.0 8.0)",
  thumb_name: "spacing-v1--combined.png",
)

#command_entry(
  "Page Breaks & Group Templates (page-start-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_START / NATIVE_PAGE_BREAK [()]  [alias: PAGE_START]",
  [Triggers explicit physical page boundaries, group template parameter expansions, and deliberate blank pages.],
  "PAGE_START\nPAGE_START (\"United States\" 1959 \"Liberty Issue\")",
  "NATIVE_PAGE_START ()\nNATIVE_PAGE_BREAK (4.0 14.0)",
  thumb_name: "page-start-v1--two-pages.png",
)

#command_entry(
  "Variable Page Spacing (page-start-var-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_START_VAR (horizontal_mm vertical_mm)  [alias: PAGE_START_VAR]",
  [Overrides horizontal stamp and vertical row spacing on a single target page without modifying global album defaults.],
  "PAGE_START_VAR (12.0 6.0)\nPAGE_START_VAR (0.0 0.0)",
  "NATIVE_PAGE_START_VAR (12.0 6.0)\nNATIVE_PAGE_BREAK (0.0 0.0)",
  thumb_name: "page-start-var-v1--album.png",
)

#command_entry(
  "Printer Crop Marks (crop-marks-v1)",
  "Page Setup & Layout",
  "NATIVE_PAGE_CROP_MARKS (line_w pad_x pad_y arms [color])  [aliases: NATIVE_PAGES_CROP_MARKS, ALBUM_PAGES_CROP_MARKS]",
  [Renders professional corner crop marks aiding collectors in trimming custom sheets to binder specifications. Accepts `()` for defaults (0.1 mm line, 1.0 mm padding, 5.0 mm arms, black) or `("none")` to disable on a page.],
  "ALBUM_PAGES_CROP_MARKS (0.2 1.0 1.0 5.0 black)",
  "NATIVE_PAGE_CROP_MARKS (0.2 1.0 1.0 5.0 black)",
  thumb_name: "crop-marks-v1--crop-default.png",
)

== 6.2 Category 2: Page Borders & Decorative Framing

#command_entry(
  "Single, Double & Triple Borders (border-v1)",
  "Page Borders & Decorative Framing",
  "NATIVE_PAGE_BORDER (outer_w middle_w inner_w gap_mm [color])  [aliases: NATIVE_PAGES_BORDER, ALBUM_PAGES_BORDER]",
  [Renders elegant single, double, or triple framing rules around page margins with exact line weights and separation gaps. Ideal for classic double-frame archival pages or deluxe triple-line commemorative presentation pages. Supports optional inline color in hex (`#RRGGBB`, `#RGB`), `rgb()`, or SVG named color. Can be set globally or overridden per page.],
  "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.25)",
  "NATIVE_PAGE_BORDER (0.5 0.1 0.0 1.25 #1B365D)\n# or per-page override:\nNATIVE_PAGE_BORDER (0.1 0.5 0.2 1.25 darkred)",
  thumb_name: "border-v1--double.png",
)

#command_entry(
  "Border Colors & Tints (border-colour-v1)",
  "Page Borders & Decorative Framing",
  "NATIVE_BORDER_COLOR (color)  [aliases: NATIVE_BORDER_COLOUR, NATIVE_PAGE_BORDER_COLOR, COLOR_ALBUM_BORDER, COLOUR_ALBUM_BORDER]",
  [Applies rich philatelic colors or subtle grayscale tints to page perimeter borders. Supports 6-digit hex (`#RRGGBB`), 3-digit shorthand hex (`#RGB`), `rgb()`, and SVG named colors. Can be applied globally or per page following a page break.],
  "COLOUR_ALBUM_BORDER (darkblue)",
  "NATIVE_BORDER_COLOR (#1B365D)\n# or per-page override:\nNATIVE_PAGE_BORDER_COLOR (crimson)",
  thumb_name: "border-colour-v1--named.png",
)

#command_entry(
  "Decorative Ornate Borders (decorative-border-v1)",
  "Page Borders & Decorative Framing",
  "NATIVE_PAGE_DECORATIVE_BORDER (\"border_definition_file\")  [alias: ALBUM_PAGES_DECORATIVE_BORDER]",
  [Embeds intricate vintage corner flourishes, margin edge ornaments, and vector framing rules around the album perimeter defined in an external `.def` border specification (or `("none")` to disable on a page).],
  "ALBUM_PAGES_DECORATIVE_BORDER (\"Classic.txt\")",
  "NATIVE_PAGE_DECORATIVE_BORDER (\"borders/ImperialExhibition.def\")\nNATIVE_DECORATIVE_BORDER_COLOR (navy)",
  thumb_name: "decorative-border-v1--classic-showcase.png",
)

#command_entry(
  "Decorative Border Color (decorative-border-colour-v1)",
  "Page Borders & Decorative Framing",
  "NATIVE_DECORATIVE_BORDER_COLOR (color)  [aliases: NATIVE_DECORATIVE_BORDER_COLOUR, COLOR_ALBUM_DECORATIVE_BORDER, COLOUR_ALBUM_DECORATIVE_BORDER]",
  [Specifies the stroke color for vector framing lines drawn within decorative borders (defaults to black). Supports all standard named philatelic ink colors.],
  "COLOUR_ALBUM_DECORATIVE_BORDER (darkblue)",
  "NATIVE_DECORATIVE_BORDER_COLOR (darkblue)",
  thumb_name: "decorative-border-v1--edge-mixed.png",
)

#command_entry(
  "Color Formats & Hex/RGB Support (color-formats-v1)",
  "Page Borders & Decorative Framing",
  "NATIVE_BORDER_COLOR (color)  [universal color parser across border, text, and stamp commands]",
  [Universal color parser supporting 6-digit hex (`#RRGGBB`), 3-digit shorthand hex (`#RGB`), bare hex (`RRGGBB`), integer RGB `rgb(r,g,b)`, percentage RGB `rgb(r%,g%,b%)`, and SVG/CSS named colors across border, text, and stamp commands.],
  "COLOR_ALBUM_BORDER (\"#1E4A7A\")",
  "NATIVE_BORDER_COLOR (#1E4A7A)\nNATIVE_STAMP_FRAME (0.5 \"rgb(30, 74, 122)\" 2.0)",
  thumb_name: "color-formats-v1--hex-6digit.png",
)

== 6.3 Category 3: Headers, Footers & Titles

#command_entry(
  "Album & Page Titles (title-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_TITLE (font size \"text\" gap_mm [color])  [legacy: ALBUM_PAGES_TITLE]",
  [Generates bold commemorative series titles positioned above stamp content with explicit spacing below and optional ink color.],
  "ALBUM_PAGES_TITLE (TB 16 \"UNITED STATES - LIBERTY ISSUE\" 5)",
  "NATIVE_PAGE_TITLE (TB 16 \"UNITED STATES - LIBERTY ISSUE\" 5)",
  thumb_name: "title-v1--album.png",
)

#command_entry(
  "Running Page Headers (header-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_HEADER (font size align \"text\" pad_mm min_height_mm [color])  [legacy: ALBUM_PAGES_HEADER]",
  [Repeating top running header text supporting Left (`L`), Center (`C`), Right (`R`), or Alternating parity (`LR` / `RL`), with explicit border padding and minimum band height in mm.],
  "ALBUM_PAGES_HEADER (HN 9 C \"1959 COMMEMORATIVES\")",
  "NATIVE_PAGE_HEADER (HN 9 C \"1959 COMMEMORATIVES\" 0 0)",
  thumb_name: "header-v1--centre.png",
)

#command_entry(
  "Header Page Numbering (header-number-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_HEADER_NUMBER (font size align start \"prefix\" \"suffix\" pad_mm min_height_mm [color])  [legacy: ALBUM_PAGES_HEADER_NUMBER]",
  [Top-margin automated folio numbering with total page count substitution (`$PAGES$`).],
  "ALBUM_PAGES_HEADER_NUMBER (HN 8 R 1 \"Page \" \" of $PAGES$\")",
  "NATIVE_PAGE_HEADER_NUMBER (HN 8 R 1 \"Page \" \" of $PAGES$\" 0 0 black)",
  thumb_name: "header-number-v1--header-number-basic.png",
)

#command_entry(
  "Running Page Footers (footer-v1)",
  "Headers, Footers & Titles",
  "Config: [native_pdf.footer]  (or NATIVE_PAGE_FOOTER_NUMBER for numbered footers)  [legacy: ALBUM_PAGES_FOOTER]",
  [Bottom-margin annotations and publisher notices. In Native PDF, custom static page footers are configured under `[native_pdf.footer]` in `config.toml` / Config Editor (there is no standalone `NATIVE_PAGE_FOOTER` script command); numbered footers use `NATIVE_PAGE_FOOTER_NUMBER`.],
  "ALBUM_PAGES_FOOTER (HN 8 C \"Laser Spider LLC / Collector Edition\")",
  "# Configured in config.toml / Config Editor:\n[native_pdf.footer]\nenabled = true\nfont = \"HN\"\nsize_pt = 8.0\nposition = \"C\"\ntext = \"Laser Spider LLC / Collector Edition\"",
  thumb_name: "footer-v1--centre.png",
)

#command_entry(
  "Footer Page Numbering (footer-number-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_FOOTER_NUMBER (font size align start \"prefix\" \"suffix\" pad_mm min_height_mm [color])  [legacy: ALBUM_PAGES_FOOTER_NUMBER / ALBUM_PAGES_NUMBER]",
  [Bottom-of-page automated folio numbering with custom prefixes, suffixes, and `$PAGES$` total-page substitution.],
  "ALBUM_PAGES_FOOTER_NUMBER (HN 8 C 1 \"Sheet \" \"\")",
  "NATIVE_PAGE_FOOTER_NUMBER (HN 8 C 1 \"Sheet \" \"\" 0 0 navy)",
  thumb_name: "footer-number-v1--normal.png",
)

#command_entry(
  "Vertical Margin Text (margin-text-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_MARGIN_TEXT (font size \"text\" position align dir gap_mm color)  [legacy: ALBUM_PAGES_MARGIN_TXT]",
  [Rotated vertical marginalia (90° and 270°) along left or right page edges for country or collection branding.],
  "ALBUM_PAGES_MARGIN_TXT (HN 8 \"UNITED STATES\" L CENTRE UP)",
  "NATIVE_PAGE_MARGIN_TEXT (HN 8 \"UNITED STATES\" L CENTRE UP 3.0 darkblue)",
  thumb_name: "margin-text-v1--top-down.png",
)

#command_entry(
  "Album Author & Metadata (album-author-v1)",
  "Headers, Footers & Titles",
  "ALBUM_AUTHOR (\"name\") / ALBUM_TITLE (\"title\")",
  [Embeds formal collector copyright and title metadata directly into the PDF document dictionary properties (identical command syntax in both `.txt` and `.stampalbum` files).],
  "ALBUM_AUTHOR (\"John Doe\")\nALBUM_TITLE (\"Liberty Issue\")",
  "ALBUM_AUTHOR (\"John Doe\")\nALBUM_TITLE (\"Liberty Issue\")",
  thumb_name: "album-author-v1--basic.png",
)

#command_entry(
  "Section Page Numbering (native-section-numbering-v1)",
  "Headers, Footers & Titles",
  "NATIVE_PAGE_NUMBER_SECTION ()",
  [Resets page numbering counters for independent sections (e.g. Definitives 1–4, Airmails 1–2).],
  "# Native feature",
  "NATIVE_PAGE_NUMBER_SECTION ()",
  thumb_name: "native-section-numbering-v1--section-demo.png",
)

== 6.4 Category 4: Stamp Frames, Shapes & Rows

#command_entry(
  "Stamp Mount Clearances (stamp-frame-v1)",
  "Stamp Frames, Shapes & Rows",
  "NATIVE_STAMP_FRAME (line_w color [addition_mm]) / NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (delta_mm)",
  [Draws precision outer mount borders, adding uniform millimeter clearances for mount strips. Use `NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA` for per-stamp clearance adjustments and `NATIVE_STAMP_OUTLINE (show | hide)` to toggle frame visibility.],
  "STAMP_BOXES_SIZE_ADJUST (3.0)",
  "NATIVE_STAMP_FRAME (0.25 black 3.0)",
  thumb_name: "stamp-frame-v1--portrait.png",
)

#command_entry(
  "Non-Rectangular Stamp Shapes (stamp-shapes-v1)",
  "Stamp Frames, Shapes & Rows",
  "NATIVE_STAMP_SHAPE (HEXAGON | HEXAGON_POINTY | TRIANGLE | TRIANGLE_INV | DIAMOND | TRAPEZOID | TRAPEZOID_INV | PARALLELOGRAM_R | PARALLELOGRAM_L | OVAL | ROUNDED_RECT | PENTAGON | OCTAGON | ARCH | SHIELD | HEART | RT_TRIANGLE_*)",
  [Renders crisp vector non-rectangular stamp mounts—including outer frames, concentric inner borders, shaped background fills, and clipped stamp images. Supports both per-stamp `NATIVE_STAMP_SHAPE (...)` (configurable directly in the Review UI *Stamp Style…* dialog) and legacy AlbumEasy `STAMP_ADD_HEXAGON`, `STAMP_ADD_TRIANGLE`, `STAMP_ADD_TRIANGLE_INV`, `STAMP_ADD_RT_TRIANGLE`, `STAMP_ADD_DIAMOND`, `STAMP_ADD_OVAL`, `STAMP_ADD_ROUND`, `STAMP_ADD_PENTAGON`, and `STAMP_ADD_OCTAGON` commands.],
  "STAMP_ADD_TRIANGLE (28.0 20.0 \"TRIANGLE\" \"\" \"apex 4 mm\" \"\" 4.0)\nSTAMP_ADD_HEXAGON (28.0 CU \"HEXAGON CU\" \"\" \"corner up\" \"\")\nSTAMP_ADD_DIAMOND (28.0 20.0 \"DIAMOND\" \"\" \"\" \"\")",
  "NATIVE_STAMP_SETTINGS_SAVE\nNATIVE_STAMP_SHAPE (HEXAGON)\nNATIVE_STAMP_BACKGROUND (#faf6ea)\nSTAMP_INNER_BORDER (1.2 0.15)\nSTAMP_ADD_IMG (32.0 28.0 \"images/hex.jpg\" \"\" \"Hexagon\" \"\")\nNATIVE_STAMP_SETTINGS_RESTORE",
  thumb_name: "stamp-shapes-v1--all-in-one-compare-native.png",
)

#command_entry(
  "Horizontal Row Alignment (row-alignment-v1)",
  "Stamp Frames, Shapes & Rows",
  "NATIVE_ROW_ALIGNMENT (left | center | right | justified) / NATIVE_ROW_BREAK ()",
  [Controls how stamp items are distributed across the horizontal row width. Use `NATIVE_ROW_BREAK ()` to start a new row in standalone `.stampalbum` files.],
  "ROW_START_FS (HN 8 0.25 4.0)",
  "NATIVE_ROW_ALIGNMENT (center)",
  thumb_name: "row-alignment-v1--center.png",
)

#command_entry(
  "Vertical Row Alignment (row-vertical-alignment-v1)",
  "Stamp Frames, Shapes & Rows",
  "NATIVE_ROW_VERTICAL_ALIGNMENT (TOP | MIDDLE | BOTTOM)  [legacy: ROW_ALIGN_TOP / ROW_ALIGN_MIDDLE / ROW_ALIGN_BOTTOM]",
  [Aligns stamps of varying physical heights along a common top, middle, or bottom baseline.],
  "ROW_ALIGN_BOTTOM",
  "NATIVE_ROW_VERTICAL_ALIGNMENT (BOTTOM)",
  thumb_name: "row-vertical-alignment-v1--bottom.png",
)

== 6.5 Category 5: Stamp Images & Placement

#command_entry(
  "Image Scaling, Policy & Rotation (stamp-image-controls-v1)",
  "Stamp Images & Placement",
  "NATIVE_STAMP_IMAGE_POLICY (unit pad_x pad_y stretch aspect color_mode visibility) / NATIVE_STAMP_IMAGE_ROTATE (degrees)",
  [Fine-grained control over stamp image padding, small-image stretching, aspect ratio, grayscale conversion, visibility, and non-destructive clockwise image rotation.],
  "ALBUM_STAMP_IMG_NEW_SETTING (0 0 false)\nALBUM_STAMP_IMG_ASPECT_RATIO (true)",
  "NATIVE_STAMP_IMAGE_POLICY (millimetres 0 0 false preserve colour show)\nNATIVE_STAMP_IMAGE_ROTATE (90)",
  thumb_name: "stamp-image-controls-v1--album.png",
)

#command_entry(
  "Aspect Ratio Preservation (stamp-aspect-ratio-v1)",
  "Stamp Images & Placement",
  "STAMP_IMAGE (\"path\" width height scale [font size \"caption\"])",
  [Places a stamp specimen image inside its physical mount frame without non-uniform stretching or aspect distortion when paired with `NATIVE_STAMP_IMAGE_POLICY (... preserve ...)`.],
  "ALBUM_STAMP_IMG_ASPECT_RATIO (true)\nSTAMP_ADD_IMG (52 29 \"us-150.png\" \"\" \"\" \"\")",
  "NATIVE_STAMP_IMAGE_POLICY (millimetres 0 0 false preserve colour show)\nSTAMP_IMAGE (\"us-150.png\" 52 29 0.05)",
  thumb_name: "stamp-aspect-ratio-v1--preserve.png",
)

== 6.6 Category 6: Text, Headings & Captions

#command_entry(
  "Stamp Captions & Sizing (stamp-text-v1)",
  "Text, Headings & Captions",
  "NATIVE_STAMP_TEXT_POLICY (mode limit_unit limit_val pad_x pad_y gap_mm)",
  [Formats descriptive text lines beneath stamps, handling multi-line wrapping, footprint expansion, and line spacing.],
  "STAMP_ADD (35 26 \"1c Washington\\nGreen\" \"\" \"\" \"\")",
  "NATIVE_STAMP_TEXT_POLICY (wrap_to_frame percent 100 0 0 1.2)",
  thumb_name: "stamp-text-v1--multi-line.png",
)

#command_entry(
  "Section & Set Headings (stamp-headings-v1)",
  "Text, Headings & Captions",
  "NATIVE_STAMP_HEADING (LOCAL|VA font size \"text\" offset baseline_gap color) / NATIVE_STAMP_HEADING_PADDING (pad_mm)",
  [Places prominent section headings directly above individual stamp rows with optional vertical alignment and explicit padding.],
  "STAMP_HEADING_PADDING (0)\nSTAMP_HEADING (TB 10 \"1959 ISSUES\" 0)",
  "NATIVE_STAMP_HEADING_PADDING (0)\nNATIVE_STAMP_HEADING (LOCAL TB 10 \"1959 ISSUES\" 0 3.175 darkred)",
  thumb_name: "stamp-headings-v1--alignment.png",
)

#command_entry(
  "Sub-Mount Annotation Text (stamp-footer-text-v1)",
  "Text, Headings & Captions",
  "NATIVE_STAMP_FOOTER_TEXT (font size color \"left\" \"centre\" \"right\") / NATIVE_STAMP_FOOTER_TEXT_ALIGN / NATIVE_STAMP_FOOTER_TEXT_PAD",
  [Draws structured three-column annotation text directly beneath stamp mounts for catalog, mint state, and perforation data.],
  "STAMP_FOOTER_TXT_ALIGN (C)\nSTAMP_FOOTER_TXT_PAD (1.0)",
  "NATIVE_STAMP_FOOTER_TEXT_ALIGN (C)\nNATIVE_STAMP_FOOTER_TEXT_PAD (1.0)\nNATIVE_STAMP_FOOTER_TEXT (HN 8 darkblue \"Scott #1040\" \"Mint NH\" \"Perf 11\")",
  thumb_name: "stamp-footer-text-v1--footer-text.png",
)

#command_entry(
  "Stamp Inside & Side Labels (stamp-fonts-and-side-labels-v1)",
  "Text, Headings & Captions",
  "NATIVE_STAMP_IMAGE_LABEL (font size color \"above\" \"below\") / NATIVE_STAMP_IMAGE_SIDE_LABEL (font [size] color [wrap_mm max_lines] \"left\" \"right\")",
  [Renders wrapped annotation text directly above/below inside the mount frame or to the left/right sides of stamp frames, preventing vertical crowding while supporting custom fonts and colors. Combine with `NATIVE_STAMP_AUTO_EXPAND (ON)` for a dedicated showcase row.],
  "# Native feature",
  "NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.0 darkblue 22 4 \"Catalog: SG 1137a\\nFace Value: 1c\" \"Patriot & General\\nFirst President\")",
  thumb_name: "stamp-fonts-and-side-labels-v1--side-labels-both.png",
)

== 6.7 Category 7: Settings & Pagination

#command_entry(
  "Push & Pop Settings (stamp-settings-save-restore-v1)",
  "Settings & Pagination",
  "NATIVE_STAMP_SETTINGS_SAVE () / NATIVE_STAMP_SETTINGS_RESTORE ()  [legacy: ALBUM_STAMP_SETTINGS_SAVE / ..._RESTORE]",
  [Saves and restores framing, font, and padding states to isolate custom per-stamp layouts without global side effects.],
  "ALBUM_STAMP_SETTINGS_SAVE\n# ... custom style ...\nALBUM_STAMP_SETTINGS_RESTORE",
  "NATIVE_STAMP_SETTINGS_SAVE ()\n# ... custom style ...\nNATIVE_STAMP_SETTINGS_RESTORE ()",
  thumb_name: "stamp-settings-save-restore-v1--album.png",
)

#command_entry(
  "Stamp Frame Shading & Fills (stamp-background-colours-v1)",
  "Settings & Pagination",
  "NATIVE_STAMP_BACKGROUND (color | none)  [legacy: COLOR_STAMP_BACKGROUND / COLOUR_STAMP_BACKGROUND]",
  [Applies subtle shaded background fills inside stamp boxes to distinguish missing stamps or special varieties.],
  "COLOR_STAMP_BACKGROUND (lightgrey)",
  "NATIVE_STAMP_BACKGROUND (lightgrey)",
  thumb_name: "stamp-background-colours-v1--album.png",
)

#command_entry(
  "Outer & Inner Mount Border Styles (stamp-inner-borders-v1)",
  "Settings & Pagination",
  "NATIVE_STAMP_INNER_BORDER (pad_mm thickness_mm style color) / NATIVE_STAMP_BORDER_STYLE / NATIVE_STAMP_INNER_BORDER_STYLE",
  [Renders solid, dashed, dotted, corner-only, or side-masked outer and recessed inner accent lines inside stamp mount frames.],
  "STAMP_BORDER_STYLE (SOLID)\nSTAMP_INNER_BORDER (2.0 0.3)\nSTAMP_INNER_BORDER_STYLE (DASHED)",
  "NATIVE_STAMP_BORDER_STYLE (SOLID)\nNATIVE_STAMP_INNER_BORDER (2.0 0.3 DASHED navy)\nNATIVE_STAMP_INNER_BORDER_STYLE (DASHED)",
  thumb_name: "stamp-inner-borders-v1--album.png",
)

== 6.8 Category 8: Real Stamp Collections

#command_entry(
  "Denmark Commemoratives (denmark-txt-native-v1)",
  "Real Stamp Collections",
  "Full Commemorative Collection",
  [16-page complete commemorative issue demonstration verifying 41 real image placements and multi-stamp set layouts.],
  "AlbumEasy Denmark 1989 Script",
  "STAMPALBUM 1 Denmark 1989 Vector Layout",
  thumb_name: "denmark-txt-native-v1--Denmark-1989-1989.png",
)


== 6.9 Category 9: Rich Markdown Text Blocks & Multi-Column Layouts

#command_entry(
  "Unified Rich Markdown Text Blocks (text-block-v1)",
  "Text Blocks & Columns",
  "NATIVE_TEXT_BLOCK_START (font=TN size=11 align=JUSTIFIED columns=2 column_flow=balanced title_span=true box_border=0.25 box_fill=#F8FAFC) ... NATIVE_TEXT_BLOCK_END",
  [Unified Native PDF rich text engine supporting Markdown headings, bold/italic/code spans, lists, blockquotes, horizontal rules, true inter-word justification, 1–3 or custom ratio columns (balanced, sequential, or manual `:::column` splits), shaded callout boxes, and automatic multi-page continuation. Managed visually via Review UI *Text Blocks…* with Wikipedia/Grokipedia import.],
  "PAGE_TEXT (HB 14 \"Postal History\" 3.0)\nPAGE_COLUMN_START (50 6.0 3.0 3.0 6.0)\nPAGE_TEXT_PARAGRAPH_START (TN 11 JUSTIFIED 0 3 0)\nColumn 1 text...\nPAGE_TEXT_PARAGRAPH_END\nPAGE_COLUMN_NEXT\nPAGE_TEXT_PARAGRAPH_START (TN 11 JUSTIFIED 0 3 0)\nColumn 2 text...\nPAGE_TEXT_PARAGRAPH_END\nPAGE_COLUMN_STOP",
  "NATIVE_TEXT_BLOCK_START (font=TN size=11 align=JUSTIFIED columns=2 column_gap=6.0 column_flow=balanced column_rule=0.15 title_span=true)\n# Postal History\n\nRich **Markdown** with *italics*, lists, and balanced columns.\nNATIVE_TEXT_BLOCK_END",
  thumb_name: "text-block-v1--all-in-one-compare.png",
)

#command_entry(
  "Page-Level Multi-Column Regions (columns-v1)",
  "Text Blocks & Columns",
  "NATIVE_PAGE_COLUMN_START ([left_pct [pad_l [pad_il [pad_ir [pad_r]]]]]) / NATIVE_PAGE_COLUMN_NEXT / NATIVE_PAGE_COLUMN_STOP  [legacy: PAGE_COLUMN_*]",
  [Scopes text blocks, paragraphs, horizontal rules, and stamp rows into side-by-side left and right page regions—ideal for placing tall stamps alongside two rows of smaller stamps or pairing commentary beside stamp rows.],
  "PAGE_COLUMN_START (60 6.0 3.0 3.0 6.0)\n# Left column stamps or text\nPAGE_COLUMN_NEXT\n# Right column stamps or text\nPAGE_COLUMN_STOP",
  "NATIVE_PAGE_COLUMN_START (60 6.0 3.0 3.0 6.0)\n# Left column stamps or NATIVE_TEXT_BLOCK_START\nNATIVE_PAGE_COLUMN_NEXT\n# Right column stamps or commentary\nNATIVE_PAGE_COLUMN_STOP",
  thumb_name: "columns-v1--all-in-one-compare.png",
)
