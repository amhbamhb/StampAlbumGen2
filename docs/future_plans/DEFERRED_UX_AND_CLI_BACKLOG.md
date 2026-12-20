# Deferred UX, CLI, Performance, Wikipedia & Cross-Platform Backlog

This document preserves active future-state backlog items carried forward from the completed v1.16.0 Native PDF integration tracker, performance investigations, and earlier cross-platform / Wikipedia work.

---

## 1. Review UI & Native-PDF UX Enhancements

Carried forward from [`NATIVE_PDF_INTEGRATION_TRACKER.md`](../archive/NATIVE_PDF_INTEGRATION_TRACKER.md):

| ID      | Area                                                                                 | Planned Behavior                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `FS-01` | Convert Button State ([#205](https://github.com/amhbamhb/StampAlbumGen2/issues/205)) | **Completed (PR #229 / v1.16.13):** State-aware `.stampalbum` status & one-way `.stampalbum` workflow with smart button disable, `Using .stampalbum` badge, inline `.txt` validation editor, and one-way compatibility `.txt` export. |
| `FS-02` | Review UI Redesign                                                                   | Full workflow and layout polish centered around `.stampalbum` and `native_pdf` as the default pipeline (continuing beyond the #188 tabbed Edit Stamp & Config dialogs).                                                                                                                                                                                                                                                                                                                                                                          |
| `FS-04` | Smart Text Suggestions                                                               | **Interactive text-overflow suggestions:** When a stamp caption, heading, title, or paragraph exceeds its frame or page bounds, surface actionable collector-friendly fixes (auto-wrap, reduce font size, adjust box/margins, or shorten text).                                                                                                                                                                                                                                                                                                  |
| `FS-05` | Log Visibility                                                                       | Keep runtime/action logs cleanly collapsed/hidden by default with an unobtrusive toggle so normal collector sessions stay uncluttered.                                                                                                                                                                                                                                                                                                                                                                                                           |
| `FS-06` | Config Snapshot Header | Optionally emit a structured summary of effective configuration values in generated `.txt`/`.stampalbum` files for reproducibility, with an opt-out config/UI switch. |
| `FS-07` | Full AlbumEasy Command Conversion & Native `.stampalbum` Enhancements | **Continue converting all remaining AlbumEasy commands and enhancing them with first-class `.stampalbum` (`NATIVE_*`) capabilities:** Systematically implement all remaining AlbumEasy 4.5.0 commands (custom TrueType `ALBUM_DEFINE_FONT`, quadrille grids, `PAGE_ADD_BOX`, `PAGE_START_INFO`, preprocessor `$INCLUDE`/`$DEFINE` macros, etc.) and pair each with enhanced `NATIVE_*` `.stampalbum` syntax (modern colors, richer layout/styling controls), frozen visual fixtures (`all-in-one-compare.stampalbum`), Help Manual sections, and website documentation. See [`ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md`](../guides/ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md) and [`NATIVE_PDF_COMMAND_CHECKLIST.md`](../guides/NATIVE_PDF_COMMAND_CHECKLIST.md). |
| `FS-08` | Full AlbumEasy Album & Pictures Importer (Main Page — Replaces *Import / Edit External Albums*) | **Real end-to-end AlbumEasy album import on the front main page:** Replace the current standalone *Import / Edit External Albums* feature with a full importer that ingests an existing AlbumEasy `.txt` album together with its stamp pictures/images and embedded layout values, converting it into a complete native StampAlbumGen2 album project—generating a populated SQLite `.db` database (stamp entries, dimensions, titles, captions, shapes, borders, styling), `.stampalbum` + preserved `.txt`, organized `images/`, per-album `config.toml` page/margin/spacing/border settings, text blocks, and other album metadata so the collector can manage, edit, style, and regenerate it like any native country album. Validate end-to-end against full real-world sample albums available on the AlbumEasy website. |
| `FS-09` | Full Integrated Custom / Additional TrueType Fonts (`ALBUM_DEFINE_FONT` & `NATIVE_DEFINE_FONT`) | **Integrated custom font import & TrueType embedding for Native PDF:** Implement AlbumEasy's `ALBUM_DEFINE_FONT` alongside an enhanced `NATIVE_DEFINE_FONT` command in Native PDF (currently Native PDF uses only the built-in PDF Standard 14 Type 1 fonts `HN`/`HB`/`HI`/`HBI`, `TN`/`TB`/`TI`/`TBI`, `CN`/`CB`/`CI`/`CBI`, while `placeholder_image.rs` caches `DejaVuSans.ttf` separately for PNG placeholders). Support resolving system & bundled `.ttf`/`.otf` font files, TrueType glyph metrics & Unicode/WinAnsi text measurement, subset embedding in `oxidize-pdf`, per-album font import during AlbumEasy conversion/import, Review UI font selection, and frozen visual fixtures + Help Manual documentation. |
| `FS-10` | Main Page "Import Stamp Album" Duplicate Collapse/Expand & Missing State Persistence | **Main/Bootstrap page collapsible panel fix:** The *Import / Edit External Stamp Album* section on the main page currently shows **two** collapse/expand controls, and collapsing it is not persisted when navigating to country selection and returning to the main page. Deduplicate to a single collapse/expand control and persist its open/closed state cleanly in `localStorage` (similar to `introPanel` / `albumsRootPanel`) — also keep in mind when replacing this panel with `FS-08`. |
| `FS-11` | Scanned Specialized Catalog / Album Page OCR Import | **Import complex scanned/OCR'd specialized catalog pages into SQLite:** Investigate and build a workflow to extract structured stamp data, numerous sub-varieties, notes, and stamp images from scanned PDF/picture catalog pages. First real-world test target: Canada Specialized *"1967–1973 Centennial Definitives — Low Values"* (`Albums/Canada/Scan/Canada-Centenial-2026-12-20-0001.pdf`, scanned with an unverified OCR text layer covering many variations of the 9 base stamps). Includes auditing OCR text/table accuracy, modeling base-stamp vs. specialized varieties, cropping/reusing illustrations, and a collector review/edit preview before committing to SQLite. See [`SCANNED_CATALOG_OCR_IMPORT_PLAN.md`](SCANNED_CATALOG_OCR_IMPORT_PLAN.md). *(A second related item will be added later.)* |

---

## 2. Performance & Optimization

| ID        | Area                                      | Issue                                                         | Planned Investigation & Optimization                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --------- | ----------------------------------------- | ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `PERF-01` | Review UI **"Generate PDF Now"** Pipeline | [#204](https://github.com/amhbamhb/StampAlbumGen2/issues/204) | **Completed (v1.16.14):** Full 5-phase pre-render & Native PDF optimization delivering **100×–200× faster** end-to-end PDF generation on typical albums (**117×** on 71-page Netherlands `18.9 s → 0.16 s`, **199×** on 91-page 540-stamp album `37.6 s → 0.19 s`, **412×** faster layout prep on 134-page Switzerland `25.9 s → 0.06 s` + ~38 MB less peak RAM) with exact `.stampalbum` parity. Full audit & measured timings in [`GENERATE_PDF_PERF_INVESTIGATION_PLAN.md`](GENERATE_PDF_PERF_INVESTIGATION_PLAN.md). |

---

## 3. CLI Renderer Flags

Carried forward from [`V1_16_0_CODE_REVIEW_AND_RELEASE_PLAN.md`](../archive/V1_16_0_CODE_REVIEW_AND_RELEASE_PLAN.md):

| ID      | Area          | Planned Behavior                                                                                                                                                                   |
| ------- | ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CR-09` | CLI Overrides | Optional `--pdf-renderer <native_pdf\|albumeasy>` and `--convert-to-stampalbum` CLI flags for headless/scripted workflows (remember to regenerate `docs/CLI_USAGE.md` when added). |

---

## 4. Wikipedia / Grokipedia Postal History Integration

Current state (`src/wikipedia/` & `src/album_utils/globals.rs`):

- Fetches from Grokipedia with Wikipedia API fallback, caches plain-text `#`-headed sections in `wikipedia_cache.db`, and emits `PAGE_TEXT` + `PAGE_TEXT_PARAGRAPH_START/END` only when `print_flag_cover` is enabled.

Planned enhancements:

- Decouple postal history / country introduction pages from requiring the flag cover page.
- Integrate Wikipedia/Grokipedia content with the upcoming **Native Text Block** system (rich Markdown formatting, true justification, automatic multi-page flow, and Review UI editing/previewing).
- Allow collectors to edit, supplement, or curate fetched postal history text inside Review UI without overwriting their edits on re-fetch.

---

## 5. Cross-Platform Expansion

Current state:

- Linux (`x86_64`) and Windows (`x86_64`, including `--features rfd` native dialogs) are actively supported and built in CI.

Planned future targets:

- **macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`):** Native builds, dialog testing, and release packaging via GitHub Actions macOS runners.
- **Linux ARM64 (`aarch64-unknown-linux-gnu`):** Release binaries / testing for Raspberry Pi and ARM Linux desktops.
- **Containerized CI / Reproducible Build Images:** Optional Docker image for local cross-target verification.
