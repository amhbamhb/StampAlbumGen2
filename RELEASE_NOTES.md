# Stamp Album Generator v1.16.14 Release Notes

## 🌟 What's New for Stamp Collectors

### ⚡ Blazing-Fast PDF Generation — Up to 100×–200× Faster! (#204)

Generating your stamp album PDFs is now **dramatically faster** across the board! Whether you are tweaking captions on a single year or rebuilding a full multi-decade country binder, clicking **Generate PDF Now** now feels nearly instantaneous—while producing the exact same millimeter-accurate pages as before.

- **From ~20–37 Seconds Down to Under a Quarter of a Second:**
  - **Netherlands (408 stamps, 71 pages):** Dropped from **18.9 seconds → 0.16 seconds** (**117× faster**!)
  - **Large 540-stamp album (91 pages):** Dropped from **37.6 seconds → 0.19 seconds** (**199× faster**!)
  - **Switzerland (618 stamps, 134 pages, 38 MB high-res PDF):** Dropped from **27.3 seconds → 1.44 seconds** (**18.9× faster overall**, with album layout preparation **412× faster** — from **25.9 s down to 0.06 s** — and ~38 MB less peak memory!)
- **Instant Filter Choices & Smoother Review UI:** Country Emission/Format filter dropdowns load instantaneously, repeated **Generate PDF Now** clicks skip redundant work, and long renders no longer trigger false "Connection lost" banners.
- **Smarter Local Caching:** National coat-of-arms PNGs and unchanged placeholder images are reused from disk automatically (while still refreshing automatically whenever a stamp number, year, or box size changes).
- **Unicode Safety Fix:** Fixed a crash when scanning `.stampalbum` files containing accented European letters (such as `ü` in *Zürich* Wikipedia text blocks) right after PDF rendering.
- **Want the full technical breakdown and per-stage benchmarks?** See [`docs/future_plans/GENERATE_PDF_PERF_INVESTIGATION_PLAN.md`](docs/future_plans/GENERATE_PDF_PERF_INVESTIGATION_PLAN.md).

### Technical Details

- Replaced 11 uncached `Regex::new()` compilations in `clean_text()` with a single-pass O(n) zero-regex scanner (`layout_emit` **81×–90×** faster immediately).
- Eliminated thousands of per-stamp/per-series `config.toml` disk reloads, redundant `.stampalbum` validation passes, dead Bootstrap `.tmpimg` image decoding, and live CoA network refetches on cached PNGs.
- Added additive SQLite indexes (`idx_stamps_series_year_sg`, `idx_stamps_year`) and collapsed ~2,000+ per-stamp/per-series SQLite queries into a <=3-query bulk loader (`db_fetch` **11×–47×** faster; `colnect_pdf_options` **>100×** faster).
- Replaced O(R²) row partitioning with strict O(N) incremental layout & single-build `StampText` reuse, batched placeholder DB updates into a single SQLite `SAVEPOINT`, streamlined in-memory `.stampalbum` staging, added occurrence-counted Native PDF image caching, eliminated `image.clone()` in `save_pdf()`, and upgraded `MeasuredText::wrapped_to_width()` to O(W).

---

# Stamp Album Generator v1.16.0 Release Notes

## 🌟 What's New for Stamp Collectors

### 🎉 Built-In Native PDF Engine Is Now Active & Default (`.stampalbum`)

**Stamp Album Generator 2 v1.16.0** is a milestone release: our built-in vector **Native PDF** engine is now active by default right out of the box—**no separate AlbumEasy installation is required!**

- **Ready-to-Print Vector PDFs Out of the Box:** Click **Generate PDF Now** in the Review UI (or run from the CLI) and Stamp Album Generator 2 creates both a modern `.stampalbum` (`STAMPALBUM 1`) layout file and a crisp, millimeter-accurate vector PDF directly—while still saving compatible `.txt` backups automatically.
- **Per-Stamp Visual Styling with Live Mini-Preview (`Stamp Style…`):** Make special issues, die varieties, or key high-value stamps stand out—or apply your custom design to an **entire series** in one click! Customize outer/inner borders (solid, dashed, dotted, dot-dash, corner accents, or borderless), pastel or custom colors with a visual color picker, box size adjustments, grayscale mode, image padding (with live safety guards), and Above/Below/Left/Right specimen labels with automatic wrapping and smart **Dedicated Showcase Rows** so longer notes never overflow page margins.
- **One-Click Database Backups, Verification & Restore:** Protect hours of stamp matching with the new **Database Backups** card in the Review UI. Take verified one-click snapshots into `db_backups/`, open the folder anytime, or restore an earlier snapshot (with an automatic pre-restore safety backup). Whenever a new release adds optional database features, an automatic backup and auto-restore safety net protects your data before anything changes.
- **Upgraded Side-by-Side Review Workspace:**
  - Collapsible top panels (**Session Setup & Data Sources**, **Album & PDF Generation**, and **Current Review Session Options**) remember your open/closed state between sessions.
  - Matching Left (Base Stamp) and Right (Colnect Candidate) panels with row-by-row aligned metadata, optional **Sync Scroll** / **Scroll Top**, dynamic **Emission & Format** PDF filters, and unmistakable crimson-red warning dialogs on all delete actions.
  - Renamed *StampWorld Pull* to **Stamp Page Import** (PDF/HTML work-in-progress) and added a cleaner **Country Review** header.
- **Color-Coded Config Editor & Easier Colnect Fields:** Every Config Editor section group now has its own distinct color scheme for effortless scanning, **Colnect & Stamp Fields** has been moved right near the top below *Startup Quick Settings*, and all 350+ settings feature warm, collector-friendly plain-English help.
- **One-Click `.stampalbum` Converter & External Album Importer:** Convert existing AlbumEasy `.txt` albums to `.stampalbum` with lossless comments, or import, inspect, edit, and render external `.txt` and `.stampalbum` files right from the dashboard.
- **59-Page Illustrated User Help Manual (Auto-Updated):** Your local `StampAlbumGenerator2HelpManual.pdf` now includes complete, screenshot-by-screenshot walkthroughs of the entire Review UI, Config Editor, Database Backups, PDF Generation, Side-by-Side Matching, and `Stamp Style…`—and updates automatically when you upgrade!
- **Classic AlbumEasy Still Supported:** Prefer the external AlbumEasy binary? You can switch `runtime.pdf_renderer = "albumeasy"` anytime in **Edit Config**.

### Technical Details

- Promoted `PdfRenderer::NativePdf` to the default renderer across CLI, Review UI, External Album importer, and config templates (`config_template.toml` / `config_full_example.toml`).
- Added per-stamp `stamps.native_style_json` SQLite storage with opt-in DB schema upgrade, live preview endpoint, auto-assembled single-stamp showcase rows, and label auto-wrapping/clamping.
- Added manual SQLite backup (`VACUUM INTO` / integrity check), restore with pre-restore safety backup, and `db_backups/` management APIs.
- Added `.stampalbum` (`STAMPALBUM 1` + `NATIVE_*`) parsing, validation, reflow, per-album `config.toml` awareness, and legacy command parity (`STAMP_ADD_BLANK`, `STAMP_ADD_BLANK_IMG`, `ALBUM_PAGES_NUMBER`, `ALBUM_STAMP_IMG_SETTING`, auto-wrapped `PAGE_TEXT*`).
- Hardened `uniq_key` collision safety with UUID suffixes, repaired `confirmDestructiveActionCompare` cancel wiring, and standardized crimson-red warning dialogs across all destructive Review UI delete/clear actions.
---

# Stamp Album Generator v1.15.13 Release Notes

## 🌟 What's New for Stamp Collectors

### Align decorative border rules and add classical artwork (#168)

This update refines the presentation of vintage and exhibition album pages using decorative page borders (`ALBUM_PAGES_DECORATIVE_BORDER`):

- **Clean Border Alignment**: Border rules and corner ornaments now meet cleanly without overlapping lines cutting through ornaments or margin decorations.
- **Improved Side & Margin Accents**: Side pillars and top/bottom page ornaments are positioned with proper breathing room, preventing border frame lines from obscuring delicate ornamental artwork.
- **Classical Philatelic Engravings**: Replaced crude placeholder blocks with elegant, high-resolution classical acanthus scrollwork, floral corner volutes, and laurel friezes inspired by 19th-century philatelic albums.

### Add native page-start-var commands and showcase (#164)

This update adds full support for **Variable Page Spacing** (`PAGE_START_VAR` and `NATIVE_PAGE_START_VAR`) across both our modern native vector PDF renderer and raw AlbumEasy format.

#### Why Variable Page Spacing Helps Collectors

- **Custom Spacing Per Page**: Real-world stamp albums often require customized spacing on specific pages—such as accommodating large souvenir sheets, miniature sheets, or varied stamp sizes—without altering your entire album's global spacing.
- **Automatic Spacing Restoration**: When you customize the spacing on one page using `PAGE_START_VAR (12 6)` (widening horizontal gaps and tightening row gaps), subsequent ordinary pages automatically restore your album's default spacing. Spacing overrides are strictly page-local and never leak into following sheets.
- **Zero-Gap Layouts**: Supports setting horizontal and vertical spacing to zero (`0 0`) for adjacent stamp displays, gutter pairs, and specialized mounting formats.
- **Interactive Website Showcase**: Added interactive variations and vector PDFs for all variable spacing modes to the online gallery with downloadable PDFs and source templates.

---

# Stamp Album Generator v1.15.12 Release Notes

## 🌟 What's New for Stamp Collectors

### Update user manual with screenshots, clean startup UI and button palette (#162)

This update introduces comprehensive visual illustrations, screenshots, and step-by-step guidance directly into the official StampAlbumGen2 User Help Manual (`StampAlbumGenerator2HelpManual.pdf`), alongside an updated and streamlined startup dashboard:

- **Desktop Launchers & Quick Start:** Clear illustrated guide on launching StampAlbumGen2 directly from Windows or Linux desktop shortcuts and automatically opening your default web browser to the dashboard.
- **In-Place Software Updates:** Detailed visual walkthrough of the software update modal, reviewing release highlights ("What's New for Stamp Collectors"), clicking full release notes on GitHub, automatic download progress, and application restart.
- **Configuration Compatibility Dialog:** Visual explanation of newly introduced configuration settings, detailing safe in-memory defaults so collectors never lose their customized settings.
- **Precompiled Release Verification:** Step-by-step guidance on downloading official standalone releases, complete with SHA-256 checksums and Sigstore verification signatures.
- **Streamlined Startup Dashboard:** Removed redundant panels from the startup screen (such as duplicate StampWorld and Colnect import boxes), focusing the main screen on choosing your collection and launching directly into the Review UI.
- **Distinct & Harmonious Button Colors:** Refreshed all dashboard buttons with distinct, elegant, philatelic colors so each action (Open Review, Refresh, Edit Config, Generate PDF Now, Import Colnect, Help Manual, and Create Country) is instantly recognizable.
- **Interactive Links:** The official website footer link (`stampalbumgenerator2.com`) is now directly clickable across every page of the manual.

---

# Stamp Album Generator v1.15.11 Release Notes

## 🌟 What's New for Stamp Collectors

### Add native page-start commands and all-in-one showcase (#160)

This update brings complete support and visual showcases for **Page Breaks, Group Header Templates, and Intentional Blank Pages** (`page-start-v1`), helping stamp collectors organize album sets cleanly and professionally:

- **Clean Set & Series Boundaries**: An explicit page break (`PAGE_START`, `NATIVE_PAGE_START`, or `NATIVE_PAGE_BREAK`) ensures that definitive issues, commemorative sets, or thematic topics always begin on a fresh, dedicated album page—even when empty vertical space remains on the preceding leaf.
- **Automatic Row Completion**: Any stamp row currently in progress is cleanly completed and rendered on the active page before the renderer advances to the next sheet, eliminating awkward stamp overflows.
- **Reusable Header Templates**: Collectors can define a common page header structure once (`PAGE_START_GROUP_BEGIN` / `PAGE_START_GROUP_END`) and reuse it across pages with dynamic placeholders (`$$1`, `$$2`, etc.) for issue years, series titles, or country names.
- **Intentional Blank Pages**: Consecutive or leading page breaks now cleanly produce blank, bordered, and numbered pages. This is ideal for inserting glassine interleaving sheets or reserving facing (verso) pages for mounting postal covers, souvenir cards, and research notes.
- **Comprehensive All-In-One Showcase**: Added a 9-page all-in-one showcase (`all-in-one-compare.stampalbum` and `all-in-one-compare-raw.stampalbum`) demonstrating all variations across consecutive pages, complete with rendered native PDFs and website gallery integration.

---

# Stamp Album Generator v1.15.10 Release Notes

## 🌟 What's New for Stamp Collectors

### Render formatted markdown in update dialog & notes (#158)

When opening the **Software Update Available** dialog, the release notes now display cleanly formatted and styled text instead of raw Markdown formatting characters (like `##`, `**`, and bullet dashes):

- **Clean Typography & Headings**: Section titles and highlights render as clean, distinct headings with balanced margins.
- **Bulleted Lists & Highlights**: Feature summaries and improvements display as clean bullet lists with bold terms highlighted.
- **Direct Web Links**: Documentation and changelog links remain fully interactive and clickable.
- **Dedicated Release Notes Page (`/release-notes`)**: The full release notes page now defaults to formatted HTML documentation, and includes a handy **"View Raw Markdown"** button if you ever prefer to inspect the raw Markdown source.

---

# Stamp Album Generator v1.15.7 Release Notes

## 🌟 What's New for Stamp Collectors

This release introduces comprehensive page layout, binding margin, and custom dimension enhancements for creating stamp album pages:

### 📐 Printer Crop Marks & Cutting Guides (`crop-marks-v1`)

- **Precise Trimming Guides**: Easily add crosshair crop marks to all four corners of your pages, making it simple to trim printed pages to exact album dimensions with a paper trimmer or guillotine cutter.
- **Custom Color Accents**: Set crop mark colors using hex codes (`#1E4A7A`), functional RGB, or named colors (`forestgreen`, `darkred`, etc.) to match page borders or stand out against cream/textured archival paper.
- **Flexible Styling**: All dimensions (hairline thickness, padding, arm lengths) are fully customizable or can be safely omitted for standard defaults.

### 📖 Binding Margins & Facing Pages (`margins-v1`)

- **Binder Clearance**: Set custom left, right, top, and bottom margins to provide ample clearance for 3-ring, 4-ring, spring-back, or screw-post binders so stamps and borders never get clipped.
- **Book-Binding / Facing Pages (`ALBUM_PAGES_MARGINSE` / `NATIVE_PAGES_MARGINSE`)**: Configure independent odd and even page margins. Right-hand (recto) pages expand the left binding clearance, while left-hand (verso) pages expand the right clearance automatically across page breaks.

### 📄 Page Dimensions & Orientations (`page-size-v1`)

- **Standard & International Formats**: Full support for North American **US Letter** (8.5 × 11 in), international ISO **A4** (210 × 297 mm), and custom millimeter dimensions for European specialty albums (Lindner, Schaubek, Davo).
- **Automatic Orientation**: Pages automatically render in Portrait (upright) or Landscape (horizontal) based on width and height without manual flags.
- **Mixed Orientations in a Single Album**: Seamlessly include both portrait and landscape pages within the same album—ideal for mounting wide souvenir sheets or postal history covers on dedicated landscape pages!

---

# Stamp Album Generator v1.15.0 Release Notes

## Overview

This release introduces the built-in Auto-Update Application System alongside earlier page numbering fixes and the embedded reference stamp sizing system from v0.5.0.

## 🚀 New Features

### Auto-Update Application System (Issue #124)

- **Review UI Update Notification Badge**: Background check against GitHub Releases (`amhbamhb/StampAlbumGen2`) displays a pulsing notification in the top navigation header whenever a newer version is available.
- **One-Click In-Browser Upgrade**: Clicking the notification opens an update modal showing version comparison (`v1.15.0 -> v1.X.X`), release highlights, and a one-click **"Update & Restart Now"** button.
- **Cryptographic Verification**: Automatically downloads the release binary, matches its SHA256 checksum against `.sha256` asset, and performs atomic self-replacement across Windows and Linux.
- **CLI Commands**: Added `--check-update` and `--update` flags for headless/terminal management.
- **Configurable**: Configured via `[updates].check_on_startup` (default: `true`).

### Page Numbering System Fixes

- **Sequential page numbering**: Fixed inconsistent page numbering (1, 3, 5, 7, 8, 10, 13...) to proper sequential order (1, 2, 3, 4, 5...)
- **Eliminated blank pages**: Removed duplicate `PAGE_START` commands that created empty pages
- **Centralized page management**: Created helper functions for consistent page header writing and page creation
- **Improved album generation reliability**: All pages now contain proper content with no blank pages

### Embedded Reference System (Maintained from v0.5.0)

- **Embedded B4-s.jpg reference image** using `include_bytes!` macro
- Eliminates dependency on external reference files
- Consistent sizing across all countries and installations
- Automatic mm-per-pixel ratio calculation (0.208x0.107)

### Series-Specific Scaling Factors

- **L-series stamps**: 49.0mm x 21.0mm target (1.25x, 2.45x scaling)
- **M-series stamps**: 31.1mm x 24.1mm (1.15x, 1.45x scaling)
- **N-series stamps**: 26.1mm x 21.0mm (1.10x, 1.40x scaling)
- Precise control over stamp dimensions for optimal album layout

### Global Settings Integration

- Seamless integration with `ALBUM_STAMP_IMG_ASPECT_RATIO` settings
- Dynamic row layout that accounts for actual stamp widths
- Maintains 180mm page width constraints

## 🔧 Technical Improvements

### Code Architecture

- New `sample_images` module for centralized scaling logic
- Enhanced `image_utils.rs` with embedded reference processing
- Updated `album_globals.rs` with series-specific dimension calculations
- Modular design for easy maintenance and extension

### Performance Optimizations

- Release build optimizations for production deployment
- Embedded assets reduce I/O operations
- Efficient scaling factor calculations

### Build System

- Production-ready release binary (12MB)
- Cross-platform compatibility (Linux x86-64)
- Minimal runtime dependencies

## 📊 Stamp Dimension Results

| Series   | Target Dimensions | Actual Dimensions  | Scaling Factors |
| -------- | ----------------- | ------------------ | --------------- |
| L-series | 49.0mm x 21.0mm   | 49.0mm x 21.0mm ✅ | (1.25, 2.45)    |
| M-series | ~31mm x ~24mm     | 31.1mm x 24.1mm ✅ | (1.15, 1.45)    |
| N-series | ~26mm x ~21mm     | 26.1mm x 21.0mm ✅ | (1.10, 1.40)    |

## 🛠️ Installation & Usage

### Production Deployment

```bash
# Copy the portable binary to target system
cp target/release/stamp_album_gen2 stamp_album_gen2_portable

# Run on any compatible Linux system
./stamp_album_gen2_portable --help
```

### Dependencies

- SQLite3 library
- OpenSSL libraries
- Standard C libraries (usually pre-installed on Linux)

## 📁 File Structure

```
src/
├── sample_images/
│   ├── mod.rs              # Series-specific scaling system
│   ├── large_stamps/       # L-series reference images
│   ├── medium_stamps/      # M-series reference images
│   └── small_stamps/       # N-series reference images
├── album_globals.rs        # Main album generation logic
├── image_utils.rs          # Image processing utilities
├── B4-s.jpg               # Embedded reference image
└── [other modules...]
```

## 🔄 Migration Notes

### From Previous Versions

- No breaking changes to command-line interface
- Existing configuration files remain compatible
- Automatic fallback to embedded reference system

### Configuration

- All existing global settings work unchanged
- New embedded system provides consistent results
- No manual reference file management required

## 🐛 Bug Fixes

- Fixed oversized stamp dimensions hitting 50mm width limit
- Resolved inconsistent sizing across stamp series
- Eliminated external file dependency issues

## 📈 Performance Improvements

- Faster album generation with embedded assets
- Reduced I/O operations
- Optimized scaling calculations

## 🔮 Future Enhancements

- Additional stamp series support
- Configurable scaling factors per country
- Enhanced image processing options

## 📞 Support

For issues or questions, please check the embedded documentation in the source code or create an issue in the project repository.

---

## Earlier Patch Notes

This patch fixes a header aggregation bug and improves placeholder image sizing so that generated AlbumEasy output uses a representative real-image size when available (falls back to 22.0 x 25.0 mm otherwise). It also adds tests to prevent regressions and minor cleanup.

### Bug fixes & improvements

- Aggregate header fields (Design, Engraving, Watermark, Perforation) across all stamps in a year group instead of taking values only from the first stamp. This fixes missing header entries when present on later stamps in the group.
- Placeholder sizing: if a real image exists in the same series/year, placeholders now inherit that image's measured mm dimensions so page layout remains consistent. If no representative image is available, placeholders default to 22.0 × 25.0 mm.
- Added unit tests covering header aggregation and direct emission checks for `write_page_header` to ensure fields are written into AlbumEasy output.
- Page-fit robustness: added a new configuration key `page_fit_conservative_buffer_mm` (default 11.0 mm) to reserve extra vertical space at the bottom of each page to avoid footer overlap. Also added a regression test (`tests/page_fit_regression.rs`) to prevent regressions to page-fit behavior.
