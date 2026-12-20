# StampWorld PDF Import Feature Plan

## 🎯 Objective

Enable data ingestion from StampWorld (and potentially Colnect) via PDF exports, moving away from exclusive web scraping. This will increase stability against site anti-bot measures.

## 🛠 Proposed Workflow

1. **UI Addition**: Add an "Import PDF" trigger in both:
    * Bootstrap (Main) Screen (Country setup/management)
    * Country Review Screen (Data refinement)
2. **File Ingestion**: Open a file picker dialog (using existing `windows_picker` or equivalent) to select a PDF.
3. **Parsing**: Utilize a parsing strategy (to be determined) to extract stamp data mapping to `StampStub` format.
4. **Database Integration**: Import extracted records into the active country database.

---

## 🔍 Investigation & Implementation Checklist

- [x] **Parsing Strategy**: Native Rust parsing via `pdf-extract` (positioned visual text lines) and `oxidize-pdf` (content-stream image coordinates and image decoding) — zero external CLI tools.
- [x] **Data Mapping**: Full mapping of year, series, catalog number, type, denomination, color, description, issued quantity, prices, currency, watermark, designer, engraver, perforation, and matched local stamp images + pixel dimensions.
- [x] **Coordinate-Based Image Matching (Issue #233)**:
  * Extract PDF image placements `(page, x, y, width, height)` in visual reading order (row-clustered top-to-bottom, left-to-right) and keep all extracted files in `stampworld/<pdf_stem>/` as a backup.
  * Group images under their exact series heading across multi-series pages and page breaks, filtering out header/footer chrome and tiny icons.
  * Exact count (`images == rows`): pair 1-to-1, copy into `Albums/<Country>/images/`, and link `image_path` + `image_width_px` / `image_height_px` in SQLite.
  * Single image for multiple rows (`images == 1 && rows > 1`): assign to the first row of the series and leave remaining rows unmatched.
  * Other mismatched counts (e.g. extra variety/block images): leave unmatched rather than guessing wrong.
  * Backfill on re-import: populate `image_path` + dimensions on existing imageless rows without overwriting stamps that already have an image.
- [x] **UI Integration & Refresh (Issue #233)**: Wired into Bootstrap and Review UI (`compare.html`), fixed stale HTML caching on `GET /` and `/api/fresh-left`, and added a **Refresh Stamps** button beside Stamp Page Import.

---

## 📅 Status

* **Completed**: Native Rust PDF text & coordinate-based image matching, album `images/` copy + `stampworld/<stem>/` backup retention, re-import image backfill, and Review UI left-panel refresh (Issue #233).
* **Samples Located**: `download-pdf/` contains sample StampWorld PDFs covered by `tests/pdf_import_tool.rs` and `tests/pdf_extraction_test.rs`.
