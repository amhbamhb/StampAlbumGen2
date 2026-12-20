# Scanned Specialized Catalog / Album Page OCR Import Plan (`FS-11`)

## Objective

Explore and build a workflow to import **scanned PDF / image pages of complex specialized stamp catalogs and album pages** into StampAlbumGen2—extracting structured stamp entries, sub-varieties (paper, tagging/phosphor, fluorescence, perforation, gum, plate/die varieties), catalog numbers, valuations, notes, and stamp illustrations from OCR'd scans into the country SQLite database.

---

## First Reference Test Case

- **Country / Folder:** `Albums/Canada/Scan/`
- **Sample File:** `Albums/Canada/Scan/Canada-Centenial-2026-12-20-0001.pdf`
- **Subject:** Canada Specialized — *"1967–1973 CENTENNIAL DEFINITIVES — LOW VALUES"*
- **Why it is a strong stress test:**
  - Contains **numerous specialized variations** derived from **9 base stamp designs** (e.g., paper/fluorescence types, Winnipeg/Ottawa phosphor tagging, gum varieties, perforation & printing sub-varieties, coil/booklet/miniature pane variants).
  - Scanned with an OCR layer already embedded in the PDF—actual text layer accuracy, column reading order, fraction/symbol fidelity (`12½`, `¢`, `×`, superscripts, footnotes), and table structure have **not yet been verified**.

---

## Key Investigation Questions

1. **OCR Text Layer Audit:**
   - Extract the embedded PDF text layer (and positioned coordinates via `pdf-extract` / `oxidize-pdf`) from `Canada-Centenial-2026-12-20-0001.pdf` to evaluate real-world OCR accuracy: garbled characters, multi-column mixing, split table cells, fractions, and catalog number recognition.
   - Determine whether embedded OCR is reliable enough with post-processing/cleanup or whether optional re-OCR / interactive Review UI verification is needed.
2. **Base-Stamp vs. Specialized Variety Modeling:**
   - How should dense specialized varieties of the same 9 base stamps map cleanly into SQLite `stamps` rows (series grouping, parent/base stamp reference, variety sub-numbers like `454i`, `454p`, `454a`, shared base stamp illustration vs. variety-specific close-up images)?
3. **Cropping / Image Extraction from Scanned Pages:**
   - Detect and crop individual stamp illustrations from full-page scans (or reuse the 9 base stamp images across their corresponding variety rows when appropriate).
4. **Collector Review & Correction Step:**
   - Because OCR scans of complex specialized catalogs will inevitably have occasional recognition errors, design a collector-friendly **Preview / Verify / Edit before Commit** table in the Review UI so parsed rows and cropped images can be corrected before writing to SQLite.

---

## Status

- **Status:** Planned Investigation (recorded 2026-12-20; first sample file ready in `Albums/Canada/Scan/Canada-Centenial-2026-12-20-0001.pdf`).
- **Second related future item:** Placeholder noted — maintainer will add details later.
