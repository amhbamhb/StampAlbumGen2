## Unreleased

## 🌟 What's New for Stamp Collectors

### Built-In Native PDF Engine Is Now the Default Renderer (`.stampalbum`)

Stamp Album Generator 2 now renders ready-to-print vector PDF album pages directly out of the box—**no external AlbumEasy installation is required**:

- **Zero-Setup PDF Generation:** Native PDF (`runtime.pdf_renderer = "native_pdf"`) is now the default renderer for new and existing collections. Every album generation produces both a modern `.stampalbum` (`STAMPALBUM 1`) layout file and a crisp vector PDF, while continuing to back up your `.txt` files.
- **Per-Stamp Styling with Live Mini-Preview (`Stamp Style…`):** Customize any individual stamp—or apply your styling to an entire series in one click—directly from the Review UI. Adjust outer and inner frame styles (solid, dashed, dotted, dot-dash, corner accents, or borderless), hex or named colors, background tints, image fit/grayscale/padding, and top/bottom/left/right specimen labels with an instant live preview.
- **Safe, Opt-In Database Upgrades with Automatic Backup:** Per-stamp styles are stored safely inside your country's SQLite database (`native_style_json`). Before adding the column to an existing database, the app explains the optional change in plain English, creates a timestamped backup automatically, and rolls back safely if anything goes wrong.
- **One-Click `.stampalbum` Converter & Validator:** Convert existing `.txt` albums to `.stampalbum` directly from the Review UI with lossless comment preservation (`# [LEGACY_INFO]`), per-album `config.toml` awareness, and dry-run validation.
- **Header & Footer Coexistence on One Line:** Default Native PDF header and footer positions (`L` date, `C` title/text, `R` page number) work cleanly together on a single line without overlapping.
- **Cleaner, Faster Review Workspace:**
  - Collapsible top panels (**Session Setup & Data Sources**, **Album & PDF Generation**, and **Current Review Session Options**) remember your open/closed state across sessions.
  - Renamed *StampWorld Pull* to **Stamp Page Import** and cleaned up redundant URL clutter.
  - Rebuilt the Left (Base Stamp) and Right (Colnect Candidate) panels with matching heights, 1-to-1 aligned detail tables (now including **Themes**, **Issued On**, **Ord Current Catalog**, **Country**, **Stamp Type**, **Denomination**, **StampWorld Color**, **Stamps Issued**, and **Currency**), and an optional **Sync scroll** toggle so scrolling stays right where you put it.
  - Fixed a `UNIQUE constraint failed: stamps.uniq_key` error when linking Colnect candidates to base rows by using collision-free UUID keys.
- **External Album Importer Supports `.stampalbum`:** Import, inspect, edit, reflow, and export both legacy AlbumEasy `.txt` and modern Native `.stampalbum` external albums, now including support for `STAMP_ADD_BLANK`, `STAMP_ADD_BLANK_IMG`, `ALBUM_PAGES_NUMBER`, `ALBUM_STAMP_IMG_SETTING`, and automatic wrapping of long `PAGE_TEXT*` lines.
- **Legacy AlbumEasy CLI Still Supported:** If you ever want to render with an external AlbumEasy binary, simply set `runtime.pdf_renderer = "albumeasy"` in **Edit Config**.

### Technical Highlights

- Promoted `PdfRenderer::NativePdf` to the default renderer across CLI, Review UI, External Album importer, and config templates (`config_template.toml` / `config_full_example.toml`) with collector-friendly inline comments for every `[native_pdf.*]` setting.
- Added full `.stampalbum` (`STAMPALBUM 1` + `NATIVE_*`) parsing, validation, reflow, per-album `config.toml` override, and round-trip export in `external_album`.
- Added Native PDF parity for `STAMP_ADD_BLANK`, `STAMP_ADD_BLANK_IMG`, `ALBUM_PAGES_NUMBER` (including `TL`/`TR`/`TC` header routing and `BL`/`BR`/`BC` footer routing), `ALBUM_STAMP_IMG_SETTING`, and automatic multi-line wrapping for long `PAGE_TEXT` / `PAGE_TEXT_CENTRE` / `PAGE_TEXT_RIGHT` lines.
- Hardened `.stampalbum` conversion fallback so a failed conversion logs clearly and renders the fresh `.txt` instead of any stale `.stampalbum` on disk.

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
