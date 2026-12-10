// ==============================================================================
// Section 4: How Stamp Information Is Gathered & Custom Imports
// ==============================================================================

#pagebreak()
= 4. How Stamp Information Is Gathered & Custom Imports

To save you from typing hundreds of dates and measurements, StampAlbumGen2 connects with reliable public philatelic catalog databases while keeping all your collection data safely on your own computer.

== 4.1 Built-In Catalog Sources

- *StampWorld:* Provides complete, chronological lists of stamp issues by country and year, including series titles, face values, perforation counts, and specimen artwork.
- *Colnect:* Contributes physical stamp measurements (exact width and height in millimetres) along with cross-catalog numbers (Scott, Stanley Gibbons, Michel, and Yvert & Tellier).
- *US1847:* A specialized historical catalog for United States collectors, detailing classic plate varieties, grilled papers, and secret marks.

All retrieved data is saved into your local database file (`stamp_album.db`). Once downloaded, you can generate album pages anytime, even when completely offline without an internet connection!

== 4.2 Adding Custom Stamps with a Simple Spreadsheet (`UserImport/`)

Have local stamps, revenue stamps, family covers, or specialized varieties not found in online catalogs? You can add them in minutes using a simple CSV spreadsheet!

Inside the `UserImport/` folder, you will find:
#align(center)[#text(size: 11pt, font: "Consolas", fill: rgb("#1B365D"))[`UserImport/manual_import_template.csv`]]

You can open this template in Excel, LibreOffice Calc, or Google Sheets.

#block(
  fill: rgb("#F8F9FA"),
  inset: 12pt,
  radius: 4pt,
  stroke: 0.5pt + rgb("#D0D5DD"),
  [
    *Simple Rules for Custom Spreadsheets:* \
    1. *Save as UTF-8 CSV:* When saving your spreadsheet, choose \"CSV (Comma Delimited)\". Do not save as an `.xlsx` workbook. \
    2. *Fill in the Core Columns:* Name, Country, Series, Catalog Codes, and Issue Date. \
    3. *Give Each Stamp a Unique ID:* In the `Catalog Codes` column, create a stable ID starting with `Col:manual-` (for example: `Col:manual-us-1960-flag`). \
    4. *Drop the File in UserImport:* Next time you open the Review UI, your custom stamps will appear in the candidate list ready to match!
  ]
)

== 4.3 Commemorative Title Cover Pages & National Flags

When creating a new country binder, a handsome title cover page sets the tone for the entire volume.

When enabled, StampAlbumGen2 generates a formal introductory cover sheet featuring:
- The country's official name and the years covered by the album.
- A high-resolution full-color reproduction of the national flag or historical coat of arms.
- Your name as collector, copyright notice, and date of compilation.
- The application automatically handles historical territories, protectorates, and former nations (such as Austrian Levant, Saar, or Netherlands Antilles) using its built-in database of 246 postal authorities.


== 4.4 NEW! Rich Markdown Text Blocks, Multi-Column Layouts & Wikipedia/Grokipedia Import

Turn any country album into a museum-quality philatelic narrative! StampAlbumGen2 now lets you author rich, standalone or series-anchored text right inside the visual *Review UI*—no manual layout coding required.

#block(
  fill: rgb("#EFF6FF"),
  stroke: 0.8pt + rgb("#93C5FD"),
  inset: 10pt,
  radius: 4pt,
  width: 100%,
  [
    #text(weight: "bold", fill: rgb("#1E3A8A"))[Where to Open the Text Blocks Manager] \
    - *Album & PDF Generation Toolbar:* Click *Text Blocks…* (shows a live badge with the number of enabled blocks). \
    - *Manual Base Stamp Tools:* Click *Text Blocks…* right alongside *Edit Current* and *Stamp Style…* while reviewing stamps. \
    - *Quick Series Shortcut:* Click *+ Series Note* next to any stamp's `Series=` header to jump straight into a pre-styled callout note anchored above or below that series.
  ],
)

*What You Can Create:*
- *Country Intro Pages (`country_intro`):* Place a polished 1-, 2-, or 3-column postal history introduction immediately after the cover page (works independently of the national flag cover toggle).
- *Standalone & Era Divider Pages (`standalone_page`):* Insert full-page historical dividers (for example, _"Classic Imperforate Issues (1843–1862)"_) at the front of the album or automatically right before a specific year.
- *Series Notes (`series_above` / `series_below`):* Attach concise historical context, watermark keys, or printer notes neatly above or below any stamp series—optionally framed in a shaded callout box.
- *Appendix Pages (`appendix`):* Add bibliographies, reference tables, bilingual notes side-by-side (`:::column` manual split), or exhibition notes at the back of the binder.

*Authoring Made Effortless:*
- *One-Click Wikipedia / Grokipedia Import:* Click *Import Wikipedia…*, confirm the country or topic name (multi-word countries such as *Great Britain*, *United Kingdom*, and *United States* resolve redirects automatically), and load clean, ready-to-edit Markdown directly into the editor. Every import automatically appends a standard source & license attribution footer (Wikipedia *CC BY-SA 4.0* or Grokipedia *xAI Community License* / *Powered by xAI*), and your edits belong to you and are never overwritten automatically.
- *Markdown Formatting Toolbar & Live Preview:* Format headings (`H1`–`H3`), *bold*, _italic_, `monospace`, bullet/numbered lists, blockquotes, horizontal rules, and manual column breaks (`Col Split`) with a live `Edit | Split | Preview` view.
- *Style, Columns & Callout Box Panel:* Pick your font (`TN` Times, `HN` Helvetica, `CN` Courier), size, true *Justified* alignment, ink color, *1 / 2 / 3 / 60:40 / 30:40:30* columns, *Balanced / Sequential / Manual* flow, *Span H1 Title* across columns, optional vertical column divider rule, shaded callout box fills, and *Keep Together on One Page*.
- *Instant PDF Proofing (`Test Render Page`):* Click *Test Render Page* to run a real Native PDF dry-run, check the exact page count and any layout tips, and click *Open Test PDF* to inspect the rendered page in your browser immediately.
- *Safe Database Storage:* Text blocks live in your country's SQLite database (`album_text_blocks`). Existing country databases are never modified silently—clicking *Enable Text Blocks Safely (DB Update #6)* saves a verified `VACUUM INTO` backup in `db_backups/` first before adding the table. When you generate your album, Native PDF renders full Markdown, multi-column, and callout-box fidelity in `.stampalbum`, while your `.txt` backup stays 100% AlbumEasy 4.5.0 compatible (including `PAGE_COLUMN_START/NEXT/STOP` projection for 2-column blocks).


== 4.5 Drag-and-Drop Stamp Images in the Review UI

Need to replace a blurry scan, add artwork to an image-less stamp, or attach a custom photo to a Colnect candidate? Both the *Left (Base Stamp)* and *Right (Colnect Candidate)* image boxes in the Review UI support direct drag-and-drop:

- *Drop Local Image Files:* Drag any PNG, JPEG, WebP, GIF, BMP, or TIFF file straight from your file manager onto either image box, or click *Replace Image…* (or an empty image area) to browse.
- *Drag Directly from Another Browser Tab:* Drag an image right off a web page onto either image box—StampAlbumGen2 downloads, validates, and saves a local copy into your album's `images/` folder automatically.
- *Drag Across Panels:* Drag a stamp image from the Left box onto the Right box (or vice versa) to reuse it without duplicating files.
- *Safe Overwrite Confirmation:* Whenever a stamp or candidate already has an image, you are prompted to confirm before replacing it. Empty image boxes update right away.
- *Automatic Carry-Over:* Images dropped onto a Right (Colnect Candidate) box are saved with that candidate and automatically carry over when you click *Add Candidate to Stamps* (*Use candidate's image*) or link it to a base stamp that does not yet have an image.
- *Modal Upload Drop Zones:* The upload boxes inside *Edit Base Stamp → Image* and *Add Colnect Candidate* also accept dropped image files.
