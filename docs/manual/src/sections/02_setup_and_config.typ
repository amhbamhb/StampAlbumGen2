// ==============================================================================
// Section 2: The Visual Review Workspace (Your Primary Tool)
// ==============================================================================

#pagebreak()
= 2. The Visual Review Workspace (Your Primary Tool)

The *Review Screen* is the heart of Stamp Album Generator 2. This is where you will spend 95% of your time: browsing your stamps, comparing color varieties, checking that mount dimensions give your stamps proper breathing room, and printing your album pages.

#let ui_box(title, caption_text, image_path: none, height_val: 160pt, width_val: 95%) = {
  v(8pt)
  if image_path != none {
    align(center)[
      #block(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 2pt,
        [
          #image(image_path, width: width_val)
        ],
      )
    ]
  } else {
    rect(
      width: 100%,
      height: height_val,
      stroke: (paint: rgb("#2B5B84"), dash: "dashed", thickness: 1pt),
      fill: rgb("#F0F4F8"),
      radius: 4pt,
      [
        #align(center + horizon)[
          #text(size: 13pt, fill: rgb("#2B5B84"), weight: "bold")[#title] \
          #v(4pt)
          #text(
            size: 9pt,
            fill: rgb("#667085"),
            style: "italic",
          )[Screenshot Placeholder — Insert User Interface Image Here] \
          #text(size: 8pt, fill: rgb("#98A2B3"))[Recommended: Capture from your browser at 1200 x 600 px]
        ]
      ],
    )
  }
  v(2pt)
  align(center)[#text(size: 9pt, weight: "bold", fill: rgb("#344054"))[#caption_text]]
  v(8pt)
}

#let config_row(title, fig_label, image_path, body, img_width: 48%) = {
  v(5pt)
  block(
    breakable: false,
    width: 100%,
    fill: rgb("#F8FAFC"),
    stroke: 0.6pt + rgb("#CBD5E1"),
    radius: 5pt,
    inset: 8pt,
    [
      #grid(
        columns: (img_width, 1fr),
        gutter: 10pt,
        align: top,
        [
          #block(
            stroke: 0.5pt + rgb("#CBD5E1"),
            radius: 4pt,
            clip: true,
            fill: rgb("#FFFFFF"),
            inset: 2pt,
            width: 100%,
            [#image(image_path, width: 100%)],
          )
          #v(2pt)
          #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[#fig_label]]
        ],
        [
          #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[#title]
          #v(3pt)
          #set text(size: 8.6pt, fill: rgb("#1F2A37"))
          #set par(justify: false, leading: 0.55em)
          #body
        ],
      )
    ],
  )
  v(4pt)
}

== 2.1 The Collection Dashboard: Choosing Your Country & Control Center

When you first open `http://127.0.0.1:7878` in your web browser, you arrive at the main Collection Dashboard. This central control room gives you instant access to all your stamp albums, configuration tools, and collection management options.

#ui_box(
  "Figure 2.1: The Start Review Dashboard & Main Controls",
  "Figure 2.1: The main startup workspace showing the Country dropdown, action toolbar, update notification, and collection tools.",
  image_path: "../images/fig2_1_dashboard.png",
)

*Everything on the Main Dashboard Explained:*

- *About this app & setup hints:* A helpful collapsible banner at the top providing quick orientation notes and crediting AlbumEasy by Bundu Technology Ltd. Clicking anywhere on the banner expands or collapses it. The program automatically remembers whether you left it open or closed from one session to the next (as it does for all expandable panels across the application).
- *Country Dropdown:* Your primary collection picker. Click this menu to select whichever country or album you wish to work on (such as *Norway*). All actions and buttons on the screen immediately apply to your selected country.
- *Open Review:* Opens the interactive, side-by-side stamp matching and mount sizing workspace for the chosen country.
- *Refresh:* Re-scans your local database and album directories, instantly refreshing counts and candidate lists without needing to restart the application.
- *Edit Config:* Opens the global baseline configuration editor. Changes made here establish the default baseline settings (such as page margins, font selections, and mount clearances) used whenever a new country or album is created. Setting your personal preferences here ensures every new collection follows your standards without having to reconfigure each country individually.
- *Generate PDF Now:* Builds a complete, publication-grade vector PDF album directly with the built-in *Native PDF* engine (default) and saves your `.stampalbum` layout file with a single click (classic AlbumEasy `.txt` export remains available on demand anytime).
- *Import Colnect - User Created Files:* Runs an in-place import of your custom or downloaded Colnect CSV spreadsheets from the active country's Colnect folder (e.g. your *Norway* folder) directly into the database, instantly making those stamps available for review, matching, and sizing.
- *Help Manual:* Opens this comprehensive, illustrated guide directly in your computer's default PDF viewer.
- *Update Notification Badge:* StampAlbumGen2 automatically checks for new releases on startup, and once every 6 hours if kept running continuously. When a newer version is available, a friendly badge appears (e.g. *✨ Update to v1.15.11 Available*). Clicking it displays release highlights and enables a one-click automatic download, verification, and restart.
- *Logout:* Cleanly stops the local web server and safely closes the application.
- *Countries Current Count:* Displays the total number of distinct countries and thematic collections currently stored and managed in your Albums folder.
- *+ Create New Country or Theme:* Opens a guided setup dialog to start an entirely new country or specialized stamp theme, automatically creating its dedicated folder structure and SQLite database.

#ui_box(
  "Figure 2.2: Albums Root Directory & Country Status Card",
  "Figure 2.2: The Albums Root directory banner and the active country's database status card.",
  image_path: "../images/fig2_2_country_status.png",
)

*Understanding the Albums Root & Country Status:*

- *Albums Root:* Shows the master folder path on your computer where all country folders, stamp databases, scraped artwork, and generated album PDFs are saved (such as `Documents/StampAlbumGen2/Albums` on Linux/macOS or `Documents\\StampAlbumGen2\\Albums` on Windows). You can customize this folder if needed, though keeping all your albums inside this central directory ensures your entire collection stays neatly organized and easy to back up. Clicking the header expands or collapses the path view, and your preference is remembered.
- *Active Country Card (e.g. Norway):* Summarizes the health and readiness of your selected collection:
  - *Database File (`DB`):* Shows the path to the local SQLite database storing your stamp catalog records, mount sizes, and page layouts (e.g. `Albums/Norway/Norway.db`).
  - *Colnect Files:* Indicates how many external Colnect catalog CSV files are available for cross-referencing and automatic measurement lookups.
  - *DB Candidates:* Reports the number of candidate stamps ready for visual review and matching.

== 2.2 One-Click In-App Software Updates & Version Verification

StampAlbumGen2 includes a seamless, safe update system designed to keep your software current without disrupting your work.

*How the Automatic Check Works:*
- When the application starts up, it quietly contacts GitHub in the background to see if a newer version has been published.
- If you keep the application running continuously, it automatically checks again once every 6 hours. Results are cached so it never slows down your album work.
- When an update is detected, a pulsating yellow badge appears on the main toolbar: *✨ Update to v1.15.11 Available*.

=== 2.2.1 The Update Preview Dialog

Clicking the update badge opens the *Software Update Available* modal window. The dialog is presented in a balanced, side-by-side view with clear details on the new release:

#v(6pt)
#grid(
  columns: (1fr, 1.25fr),
  gutter: 14pt,
  [
    #align(center + horizon)[
      #block(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 2pt,
        [
          #image("../images/fig2_update_modal.png", width: 100%)
        ],
      )
      #v(3pt)
      #text(size: 8pt, weight: "bold", fill: rgb("#344054"))[Figure 2.3: Software Update Modal]
    ]
  ],
  [
    *What You See in the Update Window:*
    - *Version Comparison:* Clearly displays your current installed version alongside the new release (e.g. *CURRENT v1.15.10 $arrow.r$ LATEST v1.15.11*).
    - *What's New for Stamp Collectors:* A scrollable summary highlighting new features, layout enhancements, bug fixes, and philatelic improvements in accessible language.
    - *Full Release Notes on GitHub:* Clicking the blue *Full Release Notes ↗* link at the top-right of the notes box opens the complete, detailed changelog on GitHub in your web browser.
    - *Help Manual Synchronization:* A prominent notification confirms that the latest Help Manual PDF (`StampAlbumGenerator2HelpManual.pdf`) is automatically updated at the same time, ensuring your documentation always matches your software.
    - *Upgrading is Completely Optional:* You are never forced to upgrade. If you are in the middle of a project, simply click *Remind Me Later* or close the dialog. The update button remains quietly in the toolbar so you can upgrade whenever you are ready.
  ],
)
#v(8pt)

=== 2.2.2 In-Place Automatic Upgrade & Restart

If you choose to upgrade, click the green *Update & Restart Now* button. Everything happens seamlessly in place:

#ui_box(
  "Figure 2.4: Automatic Download & In-Place Replacement Progress",
  "Figure 2.4: The progress bar tracks downloading, checksum verification, and automatic restart.",
  image_path: "../images/fig2_update_progress.png",
)

1. *Automated Download:* The application connects securely and downloads the new binary package directly from GitHub.
2. *Integrity & Safety Check:* The software automatically verifies the SHA-256 cryptographic checksum of the downloaded file before applying it, guaranteeing that the executable is authentic, complete, and uncorrupted.
3. *In-Place Replacement & Restart:* The existing executable is replaced in place, and the program restarts automatically. Your browser automatically reconnects within seconds—ready to resume work with your databases intact.

=== 2.2.3 Configuration File Updates & Compatibility (`config.toml`)

When a new software version introduces new album styling options, margin controls, or layout flags, StampAlbumGen2 checks whether your existing `config.toml` includes those new settings immediately upon startup and restart.

If newer options are available, a dedicated *Configuration Update Notification* dialog appears:

#v(6pt)
#grid(
  columns: (1fr, 1.25fr),
  gutter: 14pt,
  [
    #align(center + horizon)[
      #block(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 2pt,
        [
          #image("../images/fig2_config_staleness_dialog.png", width: 100%)
        ],
      )
      #v(3pt)
      #text(size: 8pt, weight: "bold", fill: rgb("#344054"))[Figure 2.5: Configuration Update Notification]
    ]
  ],
  [
    *Understanding the Configuration Notice:*
    - *Why config.toml is Never Overwritten Automatically:* StampAlbumGen2 treats your `config.toml` as your personal file. It intentionally avoids silently editing or overwriting it on startup so that your custom album directories, margins, fonts, and personal preferences are never erased or altered.
    - *Built-In Defaults Apply in Memory:* You do *not* have to update your file. Even though `config.toml` does not list the new options, the software automatically applies safe built-in default values in memory. The app runs completely normally without any configuration loss.
    - *Your Update Options:*
      - *Keep Current Settings & Don't Ask Again:* Dismisses the alert and permanently retains your existing file.
      - *Open Config Editor:* Opens the visual settings editor so you can customize options interactively.
      - *Update config.toml Now:* Safely appends the new keys with recommended defaults to your file.
  ],
)
#v(8pt)

=== 2.2.4 Confirming Your Active Software Version

Once restarted, you have two immediate visual confirmations that you are running the latest version:

#align(center)[
  #block(
    stroke: 0.5pt + rgb("#CBD5E1"),
    radius: 4pt,
    clip: true,
    fill: rgb("#FFFFFF"),
    inset: 6pt,
    [
      #image("../images/fig2_buttons_after_update.png", width: 90%)
      #v(6pt)
      #image("../images/fig2_version_footer.png", width: 45%)
    ],
  )
  #v(2pt)
  #text(
    size: 9pt,
    weight: "bold",
    fill: rgb("#344054"),
  )[Figure 2.6: The main toolbar after update (yellow update button removed) and the persistent version indicator in the page footer.]
]

- *Update Button Disappears:* Because your system is fully up to date, the yellow update badge is automatically removed from the action button row.
- *Page Footer Indicator:* You can always verify your active version at a glance. The bottom of every screen permanently displays the current version string (e.g. *Stamp Album Generator 2 | Version 1.15.11*).

=== 2.2.5 Manual Downloads & Cryptographic Checksums (GitHub Releases)

If you prefer not to use the automated in-app updater, or if your computer is on an air-gapped network without a direct internet connection, you can always download releases manually:

#v(6pt)
#grid(
  columns: (1.2fr, 1fr),
  gutter: 14pt,
  [
    #block(
      fill: rgb("#F8FAFC"),
      stroke: 0.5pt + rgb("#CBD5E1"),
      inset: 10pt,
      radius: 4pt,
      [
        #text(weight: "bold", fill: rgb("#1B365D"))[Manual Download & Verification Notice] \
        #v(4pt)
        #text(size: 9pt)[
          If you do not feel comfortable using the automated in-app upgrade, or wish to verify files before installation, all official releases and cryptographic signatures are publicly available on GitHub: \
          #v(2pt)
          #link("https://github.com/amhbamhb/StampAlbumGen2/releases") \
          #v(4pt)
          *Every GitHub Release includes:*
          - Native precompiled binaries for Windows (`stamp_album_gen2.exe`) and Linux (`stamp_album_gen2`).
          - The latest complete User Manual (`StampAlbumGenerator2HelpManual.pdf`).
          - Cryptographic SHA-256 hash files (`.sha256`) for every binary and document to verify byte-for-byte integrity.
          - Sigstore tamper-proof release attestations (`.sigstore.json`).
        ]
      ],
    )
  ],
  [
    #align(center + horizon)[
      #block(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 2pt,
        [
          #image("../images/fig2_github_releases.png", width: 95%)
        ],
      )
      #v(2pt)
      #text(
        size: 7.5pt,
        fill: rgb("#64748B"),
        style: "italic",
      )[Figure 2.7: Official GitHub Release Assets, Checksums & Attestations]
    ]
  ],
)
#v(8pt)

== 2.3 The Two-Panel Review Screen: Matching Stamps Easily

Once you click *Open Review* on your chosen country, you enter the convenient side-by-side workspace.

=== 2.3.1 Country Review Session Header & Quick-Jump Controls

At the very top of the Review Screen, a clear navigation bar and color-coded session summary card keep your bearings and give you one-click access to every area of the workspace:

#ui_box(
  "Figure 2.7b: Country Review Session Header & Quick-Jump Toolbar",
  "Figure 2.7b: The top navigation bar, country status counts, and distinct color-coded quick-jump buttons for reviewing stamps, display options, session setup, folder access, help, and exiting.",
  image_path: "../images/fig2_7b_country_review_header.png",
)

- *Top Navigation Bar:* Click *Back To Country Selection* on the top left at any time to return to the main screen and pick a different country without closing the app. Live status updates appear in the blue badge beside it, with *Help Manual* (sky blue, opens this PDF guide) and *Close & Exit* (crimson red) on the top right.
- *Current Country & Status Counts:* Displays the country you are actively editing (for example, *Canada*) along with live counts:
  - *Album Stamps (for PDF):* The number of stamps recorded in this country's database and ready for PDF album printing.
  - *Importable Candidates:* The number of catalog items not yet in your database that can be matched or imported right from this page.
  - *Pending Matches:* Matches assigned in this session that are waiting to be saved with *Apply Matches To DB*.
- *Start Reviewing (Emerald Green):* Jumps straight down to the Left / Right stamp comparison panels while keeping the top session header intact.
- *Stamp Display & Filter Options (Royal Purple):* Expands and jumps directly to the display toggles, filters, and sort order controls that govern which details and stamps appear on the left side.
- *Jump To Session Setup (Warm Amber):* Expands and jumps directly to *Session Setup & Data Sources* (Configuration, Colnect Import, and Stamp Page Import).
- *Open Country Folder (Chestnut Bronze):* Opens this country's album folder directly in your computer's file explorer (Windows File Explorer or Linux File Manager) so you can inspect saved PDFs, `.stampalbum` files, images, and database backups.
- *Help Manual (Sky Blue — reserved exclusively for Help across the app):* Opens the complete Stamp Album Generator 2 Help Manual PDF in a new browser tab.
- *Close & Exit Program (Crimson Red):* Opens a clear confirmation dialog with three plain-English choices:
  - *Generate & Close:* Builds your updated album files (and creates/opens the PDF if the *Generate PDF* checkbox is selected), then exits the program.
  - *Close Without Generating:* Exits the program immediately without generating new album files (any matches already applied to your database stay safely saved).
  - *Cancel:* Closes the window and returns to your review session.

#ui_box(
  "Figure 2.7c: Close Review UI & Exit Confirmation Dialog",
  "Figure 2.7c: Confirmation dialog letting you choose Generate & Close, Close Without Generating, or Cancel.",
  image_path: "../images/fig2_7c_close_exit_dialog.png",
  width_val: 62%,
)

=== 2.3.2 Session Setup & Data Sources

Clicking *Jump To Session Setup* (or expanding the *Session Setup & Data Sources* bar below the session header) reveals the four workspace cards that prepare your country's configuration, catalog imports, and database backups:

#ui_box(
  "Figure 2.7d: Session Setup & Data Sources Overview",
  "Figure 2.7d: The collapsible Session Setup & Data Sources panel containing Configuration, Import Colnect - User Created Files, Stamp Page Import, and Database Backups.",
  image_path: "../images/fig2_7d_session_setup_overview.png",
)

#pagebreak()
==== 2.3.2.1 Configuration (Per-Country Settings & Override Editor)

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#EFF6FF"),
  stroke: (left: 3pt + rgb("#1D4ED8"), rest: 0.5pt + rgb("#BFDBFE")),
  radius: 4pt,
  inset: 9pt,
  [
    #text(size: 9.4pt, weight: "bold", fill: rgb("#1E3A8A"))[How Per-Country Configuration Works (Read This First)]
    #v(3pt)
    #set text(size: 8.9pt, fill: rgb("#1F2A37"))
    #set par(justify: false, leading: 0.58em)
    - *Saved Per Country / Theme:* Settings edited here are created from the master configuration template (`config_template.toml`) and apply *only to this country or theme*—so you can give Canada, Netherlands, or a topical album its own margins, borders, catalog family, or caption style without affecting any other album.
    - *Lookup Order (Main File First, Then Country Override):* Every time you generate pages, Stamp Album Generator 2 loads your *main `config.toml` first*, then layers any additional overrides saved in this country's `.toml` file on top. The country file stores only a compact subset of settings that differ from your global defaults.
    - *Want All Countries to Share a Setting?* Click *Back To Country Selection* and edit the *main config file* from the startup dashboard instead.
    - *Instant Keyword Search (`Filter`):* Use the *Filter* box at the top of the editor to search by any keyword, section name, or option name—matching settings appear immediately as you type.
    - *Reset Back to Defaults Anytime:* Click *Delete Album Override* at the top of the editor to remove this country's override file and revert cleanly to your main `config.toml` defaults.
  ],
)
#v(4pt)

The side-by-side visual guide below walks through the *Configuration* card and every collapsible group inside the Config Editor, based directly on `config_template.toml`:

#config_row(
  "Configuration Card (Quick Country Controls)",
  "Figure 2.7e: Configuration card inside Session Setup & Data Sources.",
  "../images/fig2_7e_config_card.png",
  img_width: 42%,
  [
    - *Edit Local Config:* Opens the full visual Config Editor modal for this country's override file.
    - *Local Catalog Dropdown:* Pick the preferred stamp catalog family for this country (for example *Scott Number (SN)*, *Stanley Gibbons (SG)*, *Michel (MI)*, or *Yvert et Tellier (YT)*).
    - *Update Local Config Default:* Saves your chosen *Local Catalog* directly into this country's `[stamps].default_catalog_code` override so every heading and review view starts with your preferred catalog.
    - *Status Banner:* Confirms when local settings are loaded or saved (e.g. *Saved local catalog default…*).
  ],
)

#config_row(
  "Tabbed Config Editor Top Bar & Startup Tab",
  "Figure 2.7f: Horizontal color-coded category tabs, cross-tab live search box, and Startup Quick Settings.",
  "../images/fig2_7f_config_startup.png",
  img_width: 48%,
  [
    - *Horizontal Color-Coded Category Tabs:* Settings are organized into clean category tabs (*Startup*, *Colnect & Fields*, *Page & Borders*, *Title & Header*, *Footer*, *Stamps & Layout*, *Cover & Templates*, *Sources & App*, and *Additional*), each showing its field count badge and an amber dot whenever that tab contains country-specific overrides.
    - *One-Click On/Off Toggle Switches:* Every true/false option uses a single-click *On (true)* / *Off (false)* switch instead of a dropdown so you can enable or disable album features in one click.
    - *Cross-Tab Search Box:* Type any keyword (such as `margin`, `border`, `watermark`, `footer`, or `date`) to filter across every tab at once—tab badges update to show match counts per tab, empty tabs dim automatically, and the editor jumps straight to the first matching tab if needed.
    - *Status Badges & Startup Tab (`[runtime]`):* Displays total editable fields, active mode (*Mode: Native PDF*), active album override, and *Delete Album Override*. Pick between built-in *Native PDF* (`native_pdf`, default—no external software needed) or optional external *AlbumEasy CLI* (`albumeasy`).
  ],
)

#config_row(
  "Page & Borders",
  "Figure 2.7g: Page geometry, border colours, decorative borders, and crop marks.",
  "../images/fig2_7g_config_page_borders.png",
  img_width: 48%,
  [
    - *Page (`[page]`, 13 fields):* Paper width and height in millimetres (default US Letter `216.0 × 279.4 mm`; A4 is `210.0 × 297.0 mm`), top/bottom/left/right margins (`10.0 mm`), three page-border line widths (`outer`, `inner1`, `inner2`), border line gap, horizontal/vertical spacing, and `max_page_vspace_mm`.
    - *Native Pdf / Border Colours (`[native_pdf.border_colours]`, 3 fields):* Color each of the three page border lines (`outer`, `inner1`, `inner2`) independently using named colors or `#rrggbb` hex values.
    - *Native Pdf / Decorative Border (`[native_pdf.decorative_border]`, 16 fields):* Optional custom PNG corner and edge artwork borders with artwork scale, corner/line/edge padding, connecting line thicknesses, and color.
    - *Native Pdf / Crop Marks (`[native_pdf.crop_marks]`, 6 fields):* Optional corner trim marks drawn outside the page border for cutting printed sheets to size (line thickness, horizontal/vertical gap, arm length, and color).
  ],
)

#config_row(
  "Title & Header (Left / Center / Right)",
  "Figure 2.7h: Repeating page titles, issue header toggles, and top-margin bands.",
  "../images/fig2_7h_config_title_header.png",
  img_width: 48%,
  [
    - *Native Pdf / Title (`[native_pdf.title]`, 4 fields):* Optional repeating title drawn inside the top of every page (e.g. country or album name), plus vertical spacing below and minimum reserved height.
    - *Header (`[header]`, 13 fields):* Title font (`HN`), size (`10.0 pt`), alignment (`L`/`C`/`R`), spacing before/after each issue heading, and simple on/off toggles for *Designer*, *Engraver*, *Watermark*, *Perforation*, *Catalog Numbers*, *Series*, *Country*, and *Issue Date*.
    - *Native Pdf / Header (`[native_pdf.header]`, 7 fields):* Custom top-margin header text (default Center `C`), font, size, padding, and minimum band height.
    - *Native Pdf / Header Number (`[native_pdf.header_number]`, 7 fields):* Optional automatic page numbers in the top margin (default Right `R`, supporting `$PAGES$` for total pages).
    - *Native Pdf / Header Date (`[native_pdf.header_date]`, 10 fields):* Optional build date (`generation`) or fixed date (`fixed`) in the top margin (default Left `L`, `YMD`/`DMY`/`MDY` with custom separator and prefix/suffix). Because Date (`L`), Header (`C`), and Number (`R`) use distinct slots, all three share one clean line without colliding.
  ],
)

#config_row(
  "Footer (Left / Center / Right)",
  "Figure 2.7i: Bottom-margin footer text, page numbering, and date controls.",
  "../images/fig2_7i_config_footer.png",
  img_width: 48%,
  [
    - *Footer (`[footer]`, 7 fields):* Classic/shared page number settings—enable toggle, font (`HN`), size (`8.0 pt`), position (`L`, `C`, `R`, `LR`, or `RL`), starting number (`1`), and prefix/suffix text (`Page ` / ` of $PAGES$`).
    - *Native Pdf / Footer (`[native_pdf.footer]`, 7 fields):* Custom text printed in the bottom margin (default Center `C`, for example your collection name), with font, size, border padding, and minimum height.
    - *Native Pdf / Footer Number (`[native_pdf.footer_number]`, 4 fields):* Automatic bottom-margin page numbers (default Right `R`) with `document` (continuous) or `section` (restarts per section) scope.
    - *Native Pdf / Footer Date (`[native_pdf.footer_date]`, 10 fields):* Optional build date or fixed date in the bottom margin (default Left `L`), sharing color and spacing cleanly with the centered footer text and right-aligned page number.
  ],
)

#config_row(
  "Stamps & Native Layout",
  "Figure 2.7j: Stamp box sizes, mount clearances, row alignment, wrapping, and colors.",
  "../images/fig2_7j_config_stamps_layout.png",
  img_width: 48%,
  [
    - *Stamps (`[stamps]`, 35 fields):* Base and target box sizes, `stamp_box_adjust`, global mount clearances (`extra_width_mm` / `extra_height_mm`, default `3.0 mm`), `max_stamps_per_row` & `max_rows_per_page`, detail layout (`separate_rows`, `inline`, or `minimal`), caption toggles (*Denomination*, *Stamps Issued*, *Description*, *Color*, *Mint/Unused*, *Used*), `global_scale`, `default_catalog_code`, and heading font/size.
    - *Layout (`[layout]`, 15 fields):* Font spacing, page-fit safety buffer, `ROW_START_*` layout markers, and `series_order` (`first_date`, `first_sg`, `first_sg_desc`, `alpha`).
    - *Native Pdf / Rows (`[native_pdf.rows]`, 1 field):* Horizontal row alignment—`center` (balanced default), `left`, `right`, or `justified`.
    - *Native Pdf / Stamp Text (`[native_pdf.stamp_text]`, 7 fields):* Caption wrapping policy (`wrap_to_frame` vs `expand_footprint`), width limit (`percent` or `mm`), padding, and `text_gap_mm`.
    - *Native Pdf / Stamp Image Side Labels (`[native_pdf.stamp_image_side_labels]`, 7 fields):* Default font size (`3.5 pt`), wrap width (`20.0 mm`), and max lines (`4`) for left/right specimen annotations beside stamp boxes.
    - *Colors (`[colors]`, 9 fields):* Default named colors for page borders, title, header, footer, margin text, stamp frames, headings, text, and backgrounds.
  ],
)

#config_row(
  "Cover, Images & Templates",
  "Figure 2.7k: Flag cover pages, image DPI sizing, text templates, and Wikipedia style.",
  "../images/fig2_7k_config_cover_images.png",
  img_width: 48%,
  [
    - *Flag Cover (`[flag_cover]`, 17 fields):* Toggle the optional country title cover page, set flag and coat-of-arms dimensions, choose a cover background tint, reorder elements (`["coat", "flag", "name"]`), and tune title font size and spacing for image-based or text-only covers.
    - *Images (`[images]`, 3 fields):* `force_dpi` (`96.0`) for pixel-to-millimetre conversion, `sizing_mode` (`fit_box` recommended default vs `real_world` physical DPI size), and `placeholder_always_overwrite`.
    - *Text Templates (`[text_templates]`, 32 fields):* Fonts, point sizes, vertical spacing, and optional full `PAGE_TEXT*` command templates for general page text, series names, dates, watermarks, and engraving notes.
    - *Header Formatting (`[header_formatting]`, 2 fields):* Custom issue-date pattern (`{month} {day}, {year}`, `{year}-{month_num}-{day}`, etc.) plus legacy `date_format` fallback.
    - *Wikipedia (`[wikipedia]`, 16 fields):* Fonts, sizes, justification, left/right padding, and pagination strategy (`balanced` or `conservative`) when optional Wikipedia history pages are enabled.
  ],
)

#config_row(
  "Colnect & Fields Tab (Per-Field On/Off Switches)",
  "Figure 2.7l: Colnect & Fields tab with one-click On/Off switches for every printed Colnect metadata field.",
  "../images/fig2_7l_config_data_sources_1.png",
  img_width: 48%,
  [
    - *Colnect / Fields (`[colnect.fields]`, 39 fields):* Dedicated tab placed right next to *Startup* for fast access. Flip individual one-click *On (true)* / *Off (false)* switches for every Colnect detail printed beneath stamps—catalog codes, issue & expiry dates, size, themes, printing, paper, gum, designers, printers, colors, watermark, format, emission, perforation, face value, print run, score, and description. Toggles here take priority over `detail_fields`.
    - *Colnect (`[colnect]`, 4 fields):* Master `include_details` switch to show/hide all Colnect captions at once, fallback comma-separated `detail_fields` list, and Colnect matching options.
    - *Per-Stamp Override Tip:* Need to hide or show a specific field for just one stamp or series without changing the whole album? Open *Edit Stamp* on that stamp and use its per-field *Print* checkboxes.
  ],
)

#config_row(
  "Sources & App Tab (Data Sources, Review UI, Runtime & Updates)",
  "Figure 2.7m: Sources & App tab covering Data Sources, StampWorld, Review UI, Runtime, Diagnostics, Updates, and Proof.",
  "../images/fig2_7m_config_data_sources_2.png",
  img_width: 48%,
  [
    - *Data Sources (`[data_sources]`, 7 fields) & Stampworld (`[stampworld]`, 2 fields):* Toggle optional Wikipedia fetch/caching, fallback Wikipedia ingest, grouped stamp range handling (`placeholders`, `expand`, or `keep`), and optional account settings (never share passwords).
    - *Review Ui (`[review_ui]`, 19 fields):* Alternating table row and column colors for the side-by-side comparison workspace, initial `default_sort_mode` (`year_series_date_catalog`, `catalog`, etc.), which metadata checkboxes start ticked on load, and the `catalog_family_options` list powering catalog dropdowns.
    - *Runtime (`[runtime]`, 6 fields) & Diagnostics (`[diagnostics]`, 4 fields):* Terminal progress indicator, default `colnect_inbox_path`, optional `bootstrap_albums_root_path` override, AlbumEasy auto-PDF toggle and timeout, `pdf_dx_logging`, and optional verbose trace logs or printer DPI `calibration_csv`.
    - *Updates (`[updates]`, 1 field) & Native Pdf / Proof (`[native_pdf.proof]`, 4 fields):* `check_on_startup` toggles automatic release checks on launch, and proof guides are used only for internal layout self-tests.
  ],
)

#config_row(
  "Additional & Preserved Settings & Save Target Bar",
  "Figure 2.7n: Preserved legacy keys and the bottom Save target selector.",
  "../images/fig2_7n_config_preserved.png",
  img_width: 48%,
  [
    - *Additional & Preserved Settings:* Any custom or legacy keys carried forward from earlier versions (such as `Updates / Page (Preserved)`, `Updates / Review Ui (Preserved)`, or `Updates / Stamps (Preserved)`) are kept visible and editable here so your existing files are never silently altered or stripped.
    - *Save Target Selector (Bottom Left):* Confirms where your edits will be written—*Album Override* (this country only, recommended while working inside a country review session) or *Main Config* (global default for all countries).
    - *OK / Save & Cancel:* Click *OK / Save* to review and confirm your changes, or *Cancel* to close the editor without changing any files.
  ],
)

#config_row(
  "Confirming & Saving Your Changes",
  "Figure 2.7o: Save config changes confirmation prompt.",
  "../images/fig2_7o_config_save_dialog.png",
  img_width: 38%,
  [
    - Clicking *OK / Save* opens a quick confirmation dialog telling you exactly which configuration file will be updated.
    - Click *Save* to write your settings immediately—your very next *Generate PDF Now* run picks them up automatically.
    - Click *Keep Editing* to return right back to the Config Editor without saving yet.
  ],
)

#pagebreak()
==== 2.3.2.2 Import Colnect - User Created Files

Need richer stamp metadata—such as cross-catalog numbers (Scott, Michel, Stanley Gibbons, Yvert), designers, paper type, print runs, or unlisted varieties? Use the *Import Colnect - User Created Files* card to bring your downloaded Colnect CSV exports (or your own custom CSV stamp sheets) straight into the active country's database.

#config_row(
  "Import Colnect - User Created Files Card",
  "Figure 2.7p: The Import Colnect card showing Browse & Copy, Import, Refresh, live file count, destination folder, and status banner.",
  "../images/fig2_7p_colnect_import_card.png",
  img_width: 46%,
  [
    - *Browse & Copy Colnect File…:* Opens your computer's file browser so you can pick a downloaded Colnect CSV export or a custom CSV file and copy it into this country's album folder automatically.
    - *Import Colnect - User Created Files:* Reads all CSV files inside this country's `colnect` folder and imports their stamp records directly into this country's database.
    - *Refresh Colnect:* Reloads the Colnect file list and candidate panel immediately if newly imported stamps do not appear right away.
    - *Files Counter & Destination Box:* Shows how many CSV files are stored for this country along with the exact destination folder (`<YourFolder>/StampAlbumGen2/Albums/<Country>/colnect`).
  ],
)

#config_row(
  "Step 1: Choose Your Country CSV File",
  "Figure 2.7q: The 'Select Colnect CSV for current country' file dialog.",
  "../images/fig2_7q_select_colnect_csv_dialog.png",
  img_width: 48%,
  [
    - Clicking *Browse & Copy Colnect File…* opens a standard file chooser titled *Select Colnect CSV for current country*.
    - Navigate to where you saved your downloaded Colnect export or custom stamp CSV file. Colnect downloads usually include both the *country* and the *year* in the filename (for example `en_stamps_csv_list_country_151-Netherlands_year_1972.csv`).
    - Select the file and click *OK*—Stamp Album Generator 2 automatically copies it straight into this country's `colnect` folder (or click *Cancel* to close without copying).
  ],
)

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #grid(
      columns: (44%, 1fr),
      gutter: 10pt,
      align: top,
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 5pt,
          width: 100%,
          [#align(center)[#image("../images/fig2_7r_colnect_file_count.png", width: 72%)]],
        )
        #v(2pt)
        #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[Figure 2.7r: Updated total file count beside Refresh Colnect.]]
        #v(6pt)
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 4pt,
          width: 100%,
          [#image("../images/fig2_7s_colnect_copied_filename.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[Figure 2.7s: Confirmation banner displaying the copied filename.]]
      ],
      [
        #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Steps 2 & 3: Import Into Database & Confirm Feedback]
        #v(3pt)
        #set text(size: 8.6pt, fill: rgb("#1F2A37"))
        #set par(justify: false, leading: 0.55em)
        - *Automatic Copy & Live Confirmation:* Once you click *OK*, the file is automatically copied into the *Destination* folder displayed on the card (`<YourFolder>/StampAlbumGen2/Albums/<Country>/colnect`). The *Files* counter increments to show the total number of files ready (Figure 2.7r), and the green status banner displays the exact filename that was copied (Figure 2.7s).
        - *Step 2 — Import Into Database:* Click *Import Colnect - User Created Files*. Stamp Album Generator 2 automatically imports the CSV records into this country's SQLite database so every stamp is immediately available for matching or adding to your album.
        - *Step 3 — Refresh If Needed:* If your newly imported candidates do not show up immediately in the right-hand panel below, click *Refresh Colnect* to reload the candidate list right away.
      ],
    )
  ],
)
#v(6pt)

==== 2.3.2.3 Stamp Page Import (PDF/HTML)

The *Stamp Page Import* card lets you import saved stamp catalog web pages (`.html`) or browser-printed PDF stamp pages (`.pdf`) directly into the active country's database—now with automatic per-series image matching, missing-image backfill on re-import, and one-click *Refresh Stamps*.

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#FFFBEB"),
  stroke: (left: 3pt + rgb("#D97706"), rest: 0.5pt + rgb("#FDE68A")),
  radius: 4pt,
  inset: 8pt,
  [
    #text(size: 9.1pt, weight: "bold", fill: rgb("#92400E"))[Active Development — StampWorld PDF & HTML Support]
    #v(2pt)
    #set text(size: 8.7pt, fill: rgb("#1F2A37"))
    #set par(justify: false, leading: 0.55em)
    *Stamp Page Import (PDF/HTML)* fully supports browser-printed StampWorld PDF pages—including automatic image extraction, per-series image-to-stamp matching, album `images/` copying, and re-import image backfill—as well as StampWorld HTML exports. Support for additional stamp catalog websites and custom PDF layouts is tracked in GitHub Issue `#174`.
  ],
)
#v(4pt)

#config_row(
  "Stamp Page Import Card",
  "Figure 2.7t: The Stamp Page Import card confirming the active country, launching the PDF/HTML importer with automatic image matching, and offering one-click Refresh Stamps.",
  "../images/fig2_7t_stamp_page_import_card.png",
  img_width: 46%,
  [
    - *Current Country Display:* Confirms which country database will receive the imported stamps (for example *Netherlands*) so you never import a page into the wrong country by mistake.
    - *Stamp Page Import (PDF/HTML)…:* Opens a file picker where you select a saved `.pdf` or `.html` stamp page. Stamp Album Generator 2 copies the file into the country's `stampworld/` folder, extracts stamp rows, and adds new entries directly into this country's SQLite database while skipping duplicates.
    - *Automatic PDF Image Matching & Backfill:* For browser-printed StampWorld PDFs, extracted stamp images are grouped under each series in visual reading order (left-to-right, top-to-bottom). When a series has the same number of images as stamp rows, each image is matched 1-to-1, copied into the album's `images/` folder, and linked in SQLite; when a series has 1 image for multiple rows, that image is assigned to the first row; series with other mismatched counts (such as extra variety images or blocks) are left unlinked so nothing is mis-assigned. Re-importing a PDF automatically backfills missing images on existing stamps without overwriting images you already linked, while keeping all extracted originals in `stampworld/<pdf-name>/` as a backup.
    - *Refresh Stamps:* Reloads the left-side stamp list and newly imported images immediately from the country database without leaving the Review UI.
    - *Live Status Line:* Reports progress and displays a summary once complete (stamps found, imported, skipped, images linked/backfilled, and exact vs. unmatched series counts). If a particular website or PDF format is not yet supported, you can always use *Import Colnect - User Created Files* (Section 2.3.2.2) or a simple CSV spreadsheet instead.
  ],
)

#pagebreak()
==== 2.3.2.4 Database Backups (Manual, Verified & Automatic Protection)

Your stamp collection database represents hours of careful matching, custom captions, mount sizes, and per-stamp styles. The *Database Backups* card gives you one-click manual backups, direct folder access, easy restore, and full visibility into the automatic safety backups created before program and database updates.

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #grid(
      columns: (46%, 1fr),
      gutter: 10pt,
      align: top,
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 2pt,
          width: 100%,
          [#image("../images/fig2_7u_db_backups_card.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[Figure 2.7u: Database Backups card showing Backup, Open Folder, Restore, count, and folder path.]]
        #v(6pt)
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 4pt,
          width: 100%,
          [#image("../images/fig2_7v_db_backup_verified.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[Figure 2.7v: Verified backup confirmation showing file size and timestamped filename.]]
      ],
      [
        #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Manual Backups, Verification & Restore]
        #v(3pt)
        #set text(size: 8.6pt, fill: rgb("#1F2A37"))
        #set par(justify: false, leading: 0.55em)
        - *Backup Database Now (Quick & Verified):* Even though clicking *Backup Database Now* finishes in a moment, behind the scenes Stamp Album Generator 2 safely copies your active database into this country's `db_backups/` folder, runs a full *SQLite integrity check* to verify the backup file is healthy and complete, updates the *Backups* count, and confirms the saved file size and timestamped name (Figure 2.7v).
        - *Open Backups Folder & Viewing Your Data:* Click *Open Backups Folder* to open `<YourFolder>/StampAlbumGen2/Albums/<Country>/db_backups` directly in your computer's file explorer. Every backup is a standard SQLite file that you can browse or export anytime using free tools such as *DB Browser for SQLite* (Windows/Linux/macOS), *SQLiteStudio*, *DBeaver*, or the *SQLite Viewer* extension for VS Code.
        - *Restore Backup…:* Made an accidental change and want to step back? Click *Restore Backup…* to choose any saved snapshot. Before restoring, the program automatically saves a fresh *pre-restore safety backup* of your current database, restores your chosen snapshot, verifies integrity, and reloads the workspace cleanly.
      ],
    )
  ],
)
#v(4pt)

#config_row(
  "Automatic Backups Before Program & Database Updates",
  "Figure 2.7w: Optional Database Update dialog showing Automatic Backup & Auto-Restore Protection.",
  "../images/fig2_7w_db_upgrade_dialog.png",
  img_width: 45%,
  [
    - *Always Backed Up Automatically:* Whenever a new release of Stamp Album Generator 2 introduces an optional database upgrade (or runs a program update), the *Optional Database Update Available* dialog explains in plain English exactly what is being added—and nothing is changed without your permission.
    - *Built-In Auto-Restore Safety Net:* Before touching a single table, Stamp Album Generator 2 automatically writes a verified, timestamped backup into this country's `db_backups/` folder, validates SQLite integrity, and confirms your exact stamp count. If anything ever goes wrong, your database is *automatically restored from that backup* so you cannot lose any data.
    - *Skip Anytime Without Worry:* Clicking *Not Now (Keep Current Database)* lets you keep working normally with your existing database; you can return and apply the update later whenever you choose.
  ],
)

#pagebreak()
=== 2.3.3 Album & PDF Generation

The *Album & PDF Generation* panel is where your matched stamps turn into crisp, print-ready album pages. From here you control page ordering, year ranges, Emission and Format filters, classic AlbumEasy conversion, live logs, and one-click PDF preview.

#ui_box(
  "Figure 2.7x: Album & PDF Generation Panel",
  "Figure 2.7x: The Album & PDF Generation bar showing Generate PDF Now, Preview Last PDF, Convert to .stampalbum, Action Log, sort order, year range, Emission/Format filters, auto-open checkbox, and live status bar.",
  image_path: "../images/fig2_7x_album_pdf_generation.png",
)

- *Generate PDF Now & Preview Last PDF:* Click *Generate PDF Now* to build your album files and render your PDF. Until you generate at least one PDF for this country, the *Preview Last PDF* button stays *greyed out and unclickable*; as soon as generation completes, it lights up so you can open your latest pages anytime.
  #v(2pt)
  #block(
    fill: rgb("#FFFBEB"),
    stroke: 0.7pt + rgb("#F59E0B"),
    inset: 8pt,
    radius: 4pt,
    width: 100%,
    [
      #text(weight: "bold", fill: rgb("#92400E"))[⚡ Up to 100×–200× Faster PDF Generation:] \
      Behind the scenes, Stamp Album Generator 2 now prepares your database records, filter choices, placeholder images, and row layouts in milliseconds (up to *400×+ faster* layout preparation—turning 19–37 second waits into ~0.16–0.20 seconds on typical albums, and saving ~38 MB of memory on large photo-rich albums) with zero change to your printed layouts. See the full benchmark report on GitHub (#link("https://github.com/amhbamhb/StampAlbumGen2/blob/main/docs/future_plans/GENERATE_PDF_PERF_INVESTIGATION_PLAN.md")[`GENERATE_PDF_PERF_INVESTIGATION_PLAN.md`]) if you would like the technical details.
    ],
  )
- *Automatic Background Backup:* Every time you generate a new version of your album, Stamp Album Generator 2 automatically saves a backup copy of your previous album files in the background before writing the new files—so your earlier work is always protected.
- *Using `.stampalbum` & One-Way Conversion:* Brand-new countries and themes start directly in `.stampalbum`-only format (showing the green *Using `.stampalbum`* badge with *Convert to `.stampalbum`* greyed out). For older legacy AlbumEasy `.txt` countries, click *Convert to `.stampalbum`* once to upgrade to the modern `.stampalbum` format with plain-English explanations of every change, `# [LEGACY_INFO]` comment preservation, and an inline `.txt` editor if any legacy line needs adjustment. Once conversion succeeds, *Convert to `.stampalbum`* greys out automatically, the *Using `.stampalbum`* indicator turns active, and all future *Generate PDF Now* runs generate and render `.stampalbum` directly without reverting to `.txt` (preserving your original `.txt` file untouched).
- *Export Legacy `.txt` Anytime:* Whenever a `.stampalbum` file exists for this country, click *Export `.txt`…* to create a one-way legacy AlbumEasy `.txt` compatibility copy from your current `.stampalbum`. A confirmation checkbox reminds you that native `.stampalbum` values and styling (such as unusual stamp shapes, per-stamp styles, image rotations, native Markdown text blocks, custom border styles, hex colors, and in-frame/side labels) are omitted so the exported `.txt` will not look identical—and any existing `.txt` file is automatically backed up first. Exporting `.txt` never converts your country back to legacy `.txt` mode; your country continues using `.stampalbum` going forward.
- *Action Log:* Click *Action Log* (for example `Action Log (78)`) to view step-by-step details of this panel—including image checks, layout counts, renderer timings, and any helpful messages or warnings.
- *Always Open PDF After Generation:* Tick this checkbox if you prefer every freshly generated PDF to open automatically in a separate browser tab as soon as it finishes.
- *Bottom Progress & Completion Bar:* Tracks live generation progress and turns green with a clear message (`Album text and PDF generation completed. Use Preview Last PDF to open it.`) the moment your updated PDF is ready to view.

#config_row(
  "Stamp Sort Order & Year Range",
  "Figure 2.7y: Choosing how stamps are ordered across your printed album pages.",
  "../images/fig2_7y_pdf_sort_order.png",
  img_width: 46%,
  [
    - *Flexible Page Sorting:* Sort your album pages by *Year then issue date in series then catalog number* (default), *Catalog number*, *Year then catalog number*, *Series then catalog number*, *Series then issue date then catalog number*, *DB row id*, or *Colnect ID*.
    - *Collector Tip:* Keep these sort options in mind when entering or editing stamp dates, series names, and catalog numbers so your collection always prints in the exact order you want.
    - *Smart Year Range & Automatic Memory:* New countries default to a 2-year spread from the current year (or leave both blank to print all years), and Stamp Album Generator 2 automatically remembers the last year range you used. Picking the *same start and end year* (e.g. `1970`–`1970`) prints a clean single year (`1970`) at the top of the page by default, while a span (e.g. `1960`–`1965`) prints the year group (`1960–1965`)—both customizable in Section 2.3.2.1 (*Configuration*).
  ],
)

#config_row(
  "Country Filters: Emission & Format",
  "Figure 2.7z: Dynamic Emission and Format multi-select filters populated directly from your country database.",
  "../images/fig2_7z_emission_format_filters.png",
  img_width: 46%,
  [
    - *Built Dynamically From Your Database:* Every choice listed under *Emission* (such as *Commemorative*, *Definitive*, *Semi-Postal*) and *Format* (such as *Booklet*, *Se-tenant*, *Souvenir Sheet*, *Stamp*) comes straight from the values present in this country's SQLite database.
    - *Colnect + Your Own Custom Categories:* Most values arrive automatically when you link Colnect records (see Section 2.4), but you are never limited to imported values—add any custom Emission or Format label to a stamp's details, click *Refresh filter choices*, and your new category appears right here.
    - *Select One, Several, or All:* Tick any combination you want—for example, checking only *Definitive* prints an album containing strictly definitive stamps, or checking *Booklet* + *Souvenir Sheet* prints a dedicated specialty album. (Emission/Format filters apply to *Generate PDF Now*; *Generate & Close* uses the year range without these filters.)
  ],
)

#pagebreak()
=== 2.3.4 Current Review Session for `<Country>` Options

Before you dive into side-by-side matching, the collapsible *Current Review Session Options* bar (which you can also jump to anytime with the purple *Stamp Display & Filter Options* button at the top) lets you control *which fields are copied when matching stamps*, *which rows are visible on screen*, and *how the Left panel is ordered*.

#ui_box(
  "Figure 2.7aa: Current Review Session Options Panel",
  "Figure 2.7aa: Field overwrite checkboxes, Left/Right display filters, and Left-panel display Order dropdown (auto-saved).",
  image_path: "../images/fig2_7aa_review_session_options.png",
  width_val: 92%,
)

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#EFF6FF"),
  stroke: (left: 3pt + rgb("#1D4ED8"), rest: 0.5pt + rgb("#BFDBFE")),
  radius: 4pt,
  inset: 7pt,
  [
    #text(size: 9.0pt, weight: "bold", fill: rgb("#1E3A8A"))[How These Checkboxes Protect Your Existing Data]
    #v(2pt)
    #set text(size: 8.7pt, fill: rgb("#1F2A37"))
    #set par(justify: false, leading: 0.55em)
    When you link a Right-side candidate (from Colnect or a user-created CSV) to a Left-side stamp and click *Apply Matches To DB*, only the *checked* fields are copied over from the Right side. For example, if you already have careful *perforation* measurements on the Left side that you want to keep untouched, simply *uncheck `perforation`*—your Left-side perforation values will stay safe while the other checked details update. Every choice you make here is *automatically saved* for your next session!
  ],
)
#v(2pt)

#block[
#set text(size: 9.7pt)
#set par(leading: 0.6em)
- *Stamp Detail Overwrite Toggles (`series`, `description`, `watermark`, `design`, `engraving`, `perforation`, `themes / context`):* Check each field you want imported/updated from the Right side when applying a match; uncheck any field whose existing Left-side data you want to preserve.
- *Colnect Data & Link Toggles:*
  - *`colnect links`:* Saves the direct catalog link back to the stamp's Colnect page.
  - *`colnect image url`:* Saves the Colnect image reference URL for viewing/comparison.
  - *`colnect metadata fields`:* Copies the extra rich Colnect details (paper, gum, print run, emission, format, printers, colors, cross-catalog codes, and more) that appear in captions and power the *Emission* and *Format* PDF filters.
- *`replace catalog number`:* When checked, updates the Left stamp's catalog number with the matched candidate's preferred catalog number (for example your selected Scott or Stanley Gibbons catalog). Uncheck this if you prefer to keep your existing catalog numbering exactly as-is while still importing descriptions and metadata.
- *Screen Display Filters (View Only — Never Changes Your Database):*
  - *`right unmatched only`:* Hides Right-side candidates that are already linked to a Left stamp so you can focus strictly on remaining unmatched items.
  - *`show left rows without images`:* Keeps Left-side stamps visible even when they do not have a photo yet. Uncheck this temporarily if you want to scroll only through stamps that already have images.
- *`Order` Dropdown (Left-Panel Review Order):* Sets the display order of stamps shown on the Left side while you review (defaults to *Year then issue date in series then catalog number*). Note that this controls the *on-screen review order* in the Left panel, whereas *Stamp Sort Order* in Section 2.3.3 controls the order printed in your generated PDF album. Startup defaults for these options can also be customized globally under `[review_ui]` in Section 2.3.2.1 (*Configuration*).
]

#pagebreak()
== 2.4 Side-by-Side Stamp Matching

This is the heart of Stamp Album Generator 2—the workspace where you inspect your country's stamps, link them to Colnect or custom CSV records for richer details, edit individual stamp measurements or descriptions, and customize how individual stamps look on your printed album pages.

Think of the screen as two simple halves working together:
- *Left Side — Your Album Database (Base Stamps):* The stamps that will actually print in your album pages, shown with their current catalog number, photo, measurements, and metadata.
- *Right Side — Colnect / User-Created Candidates:* Imported candidate records waiting to be matched to a Left-side stamp (or added directly as brand-new stamps).

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#EFF6FF"),
  stroke: (left: 3pt + rgb("#1D4ED8"), rest: 0.5pt + rgb("#BFDBFE")),
  radius: 4pt,
  inset: 8pt,
  [
    #text(size: 9.2pt, weight: "bold", fill: rgb("#1E3A8A"))[The 3-Step Everyday Matching Rhythm]
    #v(2pt)
    #set text(size: 8.7pt, fill: rgb("#1F2A37"))
    #set par(justify: false, leading: 0.55em)
    + *Compare:* Pick a base stamp on the Left and browse the matching candidate on the Right.
    + *Stage (`Assign Candidate`):* Choose your preferred *Catalog code to assign* (if desired) and click *Assign Candidate*. This *stages* the match safely in memory—nothing changes in your database yet, and the *Pending matches* counter ticks up by 1.
    + *Save (`Apply Matches To DB`):* Stage one match or a whole series, then click *Apply Matches To DB* to save them all to your country's SQLite database at once (respecting the field checkboxes you chose in Section 2.3.4). If you accidentally try to close or refresh the browser tab with unsaved pending matches, the browser warns you first!
  ],
)
#v(4pt)

#ui_box(
  "Figure 2.8a: Side-by-Side Matching Action Bars & Navigation Controls",
  "Figure 2.8a: Top Candidate Management and Match Actions bars, live status strip with Sync Scroll / Scroll Top, Left Manual Base Stamp Tools, and Right Candidate Search & Navigation.",
  image_path: "../images/fig2_8a_matching_toolbars.png",
  width_val: 98%,
)

#ui_box(
  "Figure 2.8b: Side-by-Side Stamp Comparison Cards",
  "Figure 2.8b: Left Base Stamp card (StampWorld #944, 1970 Queen Juliana) displayed directly beside a Right Colnect Candidate card with matched image heights and row-by-row metadata.",
  image_path: "../images/fig2_8b_side_by_side_cards.png",
  width_val: 94%,
)

- *Row-by-Row Aligned Fields:* Notice how every metadata row (*Colnect ID*, *Catalog Type*, *Catalog \#*, *Year*, *Issued On*, *Series*, *Description*, *Themes*, *Watermark*, and more) lines up horizontally across both panels so differences jump out instantly.
- *Direct Colnect Reference Links:* Blue clickable links in the Right card (such as `https://colnect.com/stamps/stamp/1427283`) open the original Colnect listing in a new browser tab anytime you want to double-check a variety online.
- *Collapsible Top Panels:* Remember that *Session Setup & Data Sources*, *Album & PDF Generation*, and *Current Review Session Options* above all collapse cleanly—and stay collapsed between sessions—to give these two comparison cards maximum screen height.

#pagebreak()
=== 2.4.1 Navigating, Searching & Synced vs. Independent Scrolling

When a country database holds hundreds or thousands of stamps, quick navigation and steady scrolling keep matching comfortable and fast:

- *Live Status Bar:* Right beneath the top action bars, the status strip always tells you exactly where you are—for example `Matching left row 48/110 (SW #944, Year 1970) | Base: 110 | Candidates: 64 | Pending matches: 0 | Matched in DB: 20`—so you can watch your progress grow without losing track.
- *Step & Jump Buttons (`First`, `-50`, `-10`, `Prev`, `Next`, `+10`, `+50`, `Last`):* Both Left and Right panels have identical step and fast-jump buttons so you can step one stamp at a time or leap ahead across decades in a single click.
- *Instant Search (`Search Left` & `Search Right`):* Type a catalog number, year, series name, or keyword into either search box to filter that side immediately.
- *`Filtered by current left row` Badge:* On the Right header bar, this blue badge confirms that the Right candidate list is automatically narrowed to candidates relevant to the Left stamp currently on screen (combined with *right unmatched only* if enabled in Section 2.3.4).

#config_row(
  "Sync Scroll, Scroll Top & Candidate Counter",
  "Figure 2.8c: Sync Scroll toggle, one-click Scroll Top button, and live Candidate position counter.",
  "../images/fig2_8c_sync_scroll_controls.png",
  img_width: 34%,
  [
    - *`Sync Scroll` (Checked):* Locks both Left and Right tables together so scrolling down one side scrolls the other side to the exact same metadata row—ideal for comparing *Perforation*, *Watermark*, *Design*, and *Engraving* line-by-line.
    - *`Sync Scroll` (Unchecked):* Lets each side scroll independently (shown in Figure 2.8d below) so you can keep the Left stamp's artwork parked at the top while scrolling deep into the Right candidate's extra Colnect metadata.
    - *`Scroll Top`:* Immediately snaps both Left and Right comparison panels back to the very top.
    - *Candidate Counter (`Candidate 1/64`):* Shows which candidate you are viewing out of the currently filtered Right-hand list.
  ],
)

#ui_box(
  "Figure 2.8d: Independent Scrolling for Deep Metadata Checks",
  "Figure 2.8d: With Sync Scroll unchecked, the Left stamp artwork stays visible while the Right panel scrolls down to inspect Colors, Perforation, Print Run, Expiry Date, Variant, Score, and Accuracy.",
  image_path: "../images/fig2_8d_independent_scroll.png",
  width_val: 94%,
)

#pagebreak()
=== 2.4.2 Picking Your Catalog Code & Matching Workflow

Before clicking *Assign Candidate*, you can tell Stamp Album Generator 2 *which* catalog number from the Right candidate you want to use (such as *Stanley Gibbons*, *Michel*, *Scott*, *Yvert*, or *NVPH*).

#config_row(
  "Choosing the Catalog Code to Assign",
  "Figure 2.8e: The 'Catalog code to assign' dropdown puts available codes for the current stamp at the top, followed by all other supported catalogs.",
  "../images/fig2_8e_catalog_code_dropdown.png",
  img_width: 30%,
  [
    - *`For this stamp` (Top Group):* Automatically highlights every catalog number actually present on the current Right candidate (for example `Michel (MI): NL HB13` and `Stanley Gibbons (SG): NL 939a`) so you can pick your preferred catalog with one click.
    - *`Other catalogs` & `-- none --`:* Lists all additional catalog families configured in `[review_ui]` (`Yvert`, `Scott`, `Colnect`, `Unificato`, `AFA`, `WNS`, `NVPH`, `Sassone`, `Edifil`, `Sakura`, and more), or pick `-- none --` to link metadata without assigning a catalog code.
    - *Remembering Your Choice:* Works hand-in-hand with the `replace catalog number` checkbox in Section 2.3.4—when checked, applying the match updates your Left stamp's catalog number to your chosen catalog code.
  ],
)

#block[
#set text(size: 9.3pt)
#set par(leading: 0.55em)
*Using the Match Actions Bar:*
- *`Assign Candidate` (Green):* Stages the displayed Right candidate to the current Left stamp and increments *Pending matches*.
- *`Clear Assignment` (Amber):* Cancels a *staged (pending)* assignment on the current Left stamp before saving.
- *`Apply Matches To DB` (Blue):* Saves all staged assignments into SQLite at once, copying only fields checked in Section 2.3.4.
]

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#FFFBEB"),
  stroke: (left: 3pt + rgb("#D97706"), rest: 0.5pt + rgb("#FDE68A")),
  radius: 4pt,
  inset: 7pt,
  [
    #text(size: 9.0pt, weight: "bold", fill: rgb("#92400E"))[Quick Tip: `Clear Assignment` vs. `Clear Colnect Link`]
    #v(2pt)
    #set text(size: 8.6pt, fill: rgb("#1F2A37"))
    #set par(justify: false, leading: 0.55em)
    - Use *`Clear Assignment`* (top *Match Actions* bar) to undo a *staged* match *before* clicking *Apply Matches To DB*.
    - Use *`Clear Colnect Link`* (in the Left *Manual Base Stamp Tools* bar) to unlink a Colnect match that was *already saved* into your database (for example, if an earlier import or match landed on the wrong stamp). When a Left stamp has no saved Colnect link yet, *Clear Colnect Link* stays safely greyed out.
  ],
)

=== 2.4.3 Managing Candidates (Add, Delete & Undo Delete)

#block[
#set text(size: 9.3pt)
#set par(leading: 0.55em)
At the top-left of the workspace, the *Candidate Management* bar lets you promote missing items from Colnect or tidy up duplicate candidates:
- *`Add Colnect As Stamp` (Purple):* Found a souvenir sheet, booklet pane, se-tenant pair, or variety on the Right side that was not in your Left base list? Click *Add Colnect As Stamp* to copy it directly into your country's database as a brand-new Left album stamp—complete with catalog code, series, dimensions, and artwork!
- *`Delete Candidate` (Red):* Removes an unwanted or duplicate Right-hand candidate (warns you first if it is currently staged to a Left stamp).
- *`Undo Delete` (Blue):* Restores deleted Right-hand candidates one by one in reverse order right back into your candidate pool.
]

#pagebreak()
== 2.5 Editing Stamps, Dimensions & Manual Tools ("Edit Current")

Directly above the Left stamp card, the *Manual Base Stamp Tools* bar gives you full hands-on control over your country's album database:

- *`Edit Current` (Blue):* Opens the tabbed *Edit Base Stamp* dialog (shown in Figures 2.9a and 2.9b below) with a real-time *Live Album Text Stream*, per-field *Print* checkboxes, physical dimensions, Colnect metadata, and image tools. When a stamp has custom per-field print overrides saved, a small badge count appears right on the button.
- *`Stamp Style…` (Purple):* Opens the per-stamp *Native PDF* styling editor—complete with a live mini-preview, border and background styles, side labels, and one-click *Apply to Entire Series*. The badge number on the button (for example `Stamp Style… 9`) tells you how many custom style overrides are active on the current stamp. See *Section 2.6* for a complete step-by-step walkthrough.
- *`Add Base / Watermark Item` (Teal):* Opens the editor in *Add* mode so you can create a brand-new stamp, souvenir sheet, or special watermark/perforation variety completely from scratch—even if it does not appear in Colnect or StampWorld.
- *`Clear Colnect Link` (Amber):* Safely removes a previously saved Colnect link from the current Left stamp so you can re-match it to a different candidate.
- *`Delete Current` (Red):* Permanently removes the current Left-hand stamp from this country's SQLite database. *(Tip: Remember you can always take a quick one-click safety snapshot in Section 2.3.2.4 Database Backups before doing major cleanup!)*

=== 2.5.1 Tab 1: Stamp & Series Details, Per-Field Print Toggles & Live Album Text Stream

#ui_box(
  "Figure 2.9a: Edit Base Stamp — Tab 1 (Stamp & Series) with Live Album Text Stream",
  "Figure 2.9a: The tabbed Edit Base Stamp dialog showing the real-time Live Album Text Stream on the left (Series Header, Stamp Heading, Left/Centre/Right Caption, and clickable override pills) alongside Tab 1 fields and inline Print checkboxes.",
  image_path: "../images/fig2_9a_edit_current_details.png",
  width_val: 94%,
)

- *Left Column — Always-On Live Album Text Stream:* As you type in any field or click any *Print* checkbox across Tabs 1–4, the left preview updates live with the exact *Series Header* (top of series), *Stamp Heading* (above frame), and *Left / Centre / Right Stamp Caption* (below frame) that will print in your album—working for both *Native PDF* and classic *AlbumEasy* output.
- *Smart Per-Field `Print` Checkboxes:* Every printable field starts pre-filled from your active `config.toml` settings. Uncheck *Print* on a single field (such as *Watermark* or *Paper*) to hide it for this stamp, or check *Print* on a normally hidden field (such as *Catalog \#*) to show it just for this stamp. Only the fields you toggle differently from `config.toml` are saved as per-stamp overrides—shown as color-coded pills below the preview—so future `config.toml` changes still flow cleanly to untouched fields. Click any pill to reset that single field, or click *Reset Print Toggles to Config* to clear all print overrides.
- *`Apply Print Toggles to Series` vs. `Save Stamp`:* Click *Save Stamp* to save both your text edits and print checkboxes for the current stamp. Want the same *Print* checkboxes across the entire series without overwriting each stamp's unique text or face value? Click *Apply Print Toggles to Series*!
- *Catalog \# / Ref Code, Catalog Type & Core Fields:* Edit *Catalog \# / Ref Code*, search and pick the *Catalog Type* family, and update *Year*, *Series*, *Description*, *Watermark*, *Design*, *Engraving*, *Perforation*, and *Themes / Context*. Use the bottom *Additional Stamp Caption Print Toggles* strip to toggle *Denomination / Face Value*, *Stamp Color*, *Stamps Issued / Print Run*, *Mint / Unused*, and *Used*.

#pagebreak()
=== 2.5.2 Tabs 2–4: Colnect Metadata, Physical Dimensions & Image Handling

Switch across Tabs 2, 3, and 4 inside the *Edit Base Stamp* modal while keeping the *Live Album Text Stream* pinned on the left:

#ui_box(
  "Figure 2.9b: Edit Base Stamp — Tab 2 (Colnect Metadata) with Filter & Print Toggles",
  "Figure 2.9b: Tab 2 (Colnect Metadata) showing the live field filter, Populated only toggle, Print All / Hide All quick buttons, and per-field Print checkboxes with live caption updates on the left.",
  image_path: "../images/fig2_9b_edit_current_dimensions_meta.png",
  width_val: 94%,
)

- *Tab 2 — Colnect Metadata (`Filter`, `Populated only`, `Print All` / `Hide All`):* Quickly filter all Colnect fields by name or value, check *Populated only* to focus strictly on fields that have data for this stamp, or click *Print All* / *Hide All* to bulk-toggle Colnect caption fields. Every printable field (*Colnect Name*, *Catalog Codes*, *Format*, *Emission*, *Printing*, *Paper*, *Gum*, *Face Value*, *Currency*, *Ord MI/SN/YT/Catalog*, *Expiry Date*, *Print Run*, *Colors*, *Variant*, *Notes*, and more) has its own inline *Print* checkbox.
  - *Collector Tip:* Adding a new label in *Emission* or *Format* here immediately makes it available as a selectable PDF filter category in *Section 2.3.3 (Album & PDF Generation)*!
- *Tab 3 — Dimensions (`Width`, `Height`, `Colnect Width`, `Colnect Height`):* Enter exact stamp measurements in millimetres (such as `25` × `36`) and optionally toggle whether *Colnect Width*, *Colnect Height*, or *Combined Size (W × H mm)* print in the caption. Keep your stamp's true physical measurements here and let your album's global stamp-box padding (Section 2.3.2.1) or per-stamp *Box Size Adjust* (Section 2.6.2) add consistent mount clearance automatically for *Showgard*, *Hawid*, or *Scott* mounts!
- *Tab 4 — Image (`Keep current image` / `Upload image`):* Leave *Keep current image* selected to preserve your existing stamp photo, or switch to *Upload image* to attach your own scanned stamp image directly into this country's album folder.

#pagebreak()
== 2.6 Per-Stamp Native PDF Styling ("Stamp Style…")

When using Stamp Album Generator 2's built-in *Native PDF* engine, you are never locked into a one-size-fits-all layout. Click the purple *`Stamp Style…`* button on any Left-side stamp to customize that single stamp's frame, background tint, box size, surrounding collector notes, grayscale mode, or image padding—watch every tweak update in real time—and optionally apply your design to the *entire series* in one click!

=== 2.6.1 Opening the Editor, Live Mini-Preview & Copy / Paste / Reset

#ui_box(
  "Figure 2.10a: Stamp Style — Native PDF Editor (Tab 1: Stamp Mount Shape, Frame & Background)",
  "Figure 2.10a: The Stamp Style modal opened on Row #1 (South Korea #3344, 2019 Stamp Design Contest), showing the live vector Hexagon preview, Quick Rotate bar, live dimensions readout, green fit-check meter, Copy/Paste/Reset buttons, and Tab 1 Stamp Mount Shape & Frame controls.",
  image_path: "../images/fig2_10a_stamp_style_tab1.png",
  width_val: 76%,
)

#block[
#set text(size: 9.4pt)
#set par(leading: 0.56em)
- *Left Column — Always-On Live Mini-Preview, Quick Rotate & Fit Check:* As you adjust any setting across Tabs 1–3, the left pane updates immediately with your stamp's mount shape, background fill, outer and inner borders, rotation angle, labels, grayscale mode, and `config.toml` caption. Directly underneath, the *Rotate* toolbar (`↺ 90°`, `↻ 90°`, `180°`, `45°`, `0°`), live *Stamp & Frame Box* millimeter readout, and *Fit Check* badge verify that your stamp fits cleanly inside your usable page frame (`193×256 mm`) and turn green, amber, or red if text or padding gets too tight.
- *`Copy Style`, `Paste Style` & `Reset to Defaults`:* Built a look you love for key values, hexagonal issues, or varieties? Click *Copy Style*, move to another stamp, and click *Paste Style*. Click *Reset to Defaults* anytime to clear all overrides and return to your album's global defaults.
- *Native PDF Feature Only (`.stampalbum` Format):* Per-stamp styles are saved in SQLite (`stamps.native_style_json`) and rendered automatically in `.stampalbum` / *Native PDF* albums. If you later use *Export `.txt`…* for classic AlbumEasy, custom per-stamp styles and unusual shapes are omitted or written harmlessly as comments while your `.stampalbum` layout keeps all Native PDF styling intact. On older databases, the first save offers the safe backup-and-upgrade dialog from Section 2.3.2.4.
]

#pagebreak()
=== 2.6.2 Tab 1: Stamp Mount Shapes, Background, Color Picker & Box Sizing

Tab 1 (*1. Frame & Background*) controls the stamp mount's *shape*, background tint, outer border, optional decorative inner border, box size adjustment, and dedicated showcase row placement.

- *Unusual Stamp Shapes (`Mount Frame Shape`):* Choose from *23 philatelic mount shapes* using either the grouped *Mount Frame Shape* dropdown or the one-click quick-pick chips (`Rect`, `Hex Flat`, `Hex Pointy`, `Triangle`, `Diamond`, `Trapezoid`, `Oval/Circle`, `Octagon`, `Arch`, `Heart`). The *Live Mini-Preview* updates immediately, and Native PDF automatically clips the stamp illustration cleanly inside the selected shape while drawing matching vector outer and concentric inner borders.

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Visual Guide to All 23 Supported Stamp Mount Shapes (Native PDF)]
    #v(5pt)
    #align(center)[
      #box(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 3pt,
        [#image("../images/fig2_10m_stamp_shapes_page1.png", height: 2.35in)],
      )
    ]
    #v(2pt)
    #align(center)[#text(size: 7.5pt, fill: rgb("#475569"), style: "italic")[Figure 2.10m: Classic, Polygons & Triangles — Rectangle, Rounded Rect, Oval/Circle, Diamond, Hexagon (Flat & Pointed), Pentagon (Pointed & Flat), Octagon (Flat & Pointed), Triangle Up & Down.]]
    #v(6pt)
    #align(center)[
      #box(
        stroke: 0.5pt + rgb("#CBD5E1"),
        radius: 4pt,
        clip: true,
        fill: rgb("#FFFFFF"),
        inset: 3pt,
        [#image("../images/fig2_10n_stamp_shapes_page2.png", height: 2.25in)],
      )
    ]
    #v(2pt)
    #align(center)[#text(size: 7.8pt, fill: rgb("#475569"), style: "italic")[Figure 2.10n: Trapezoids, Parallelograms, Right Triangles & Novelty — Trapezoid & Inverted, Parallelogram Right & Left, all 4 Right Triangles, Arch/Dome, Shield/Crest, and Heart.]]
  ],
)
#v(6pt)

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #grid(
      columns: (46%, 1fr),
      gutter: 10pt,
      align: top,
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 3pt,
          width: 100%,
          [#image("../images/fig2_10b_stamp_style_color_picker.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.7pt, fill: rgb("#475569"), style: "italic")[Figure 2.10b: Interactive color picker with eyedropper and RGB inputs.]]
        #v(6pt)
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 3pt,
          width: 100%,
          [#image("../images/fig2_10c_stamp_style_border_dotted.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.7pt, fill: rgb("#475569"), style: "italic")[Figure 2.10c: Selecting DOTTED outer border style with quick color chips.]]
      ],
      [
        #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Picking Backgrounds, Colors & Border Styles]
        #v(3pt)
        #set text(size: 8.6pt, fill: rgb("#1F2A37"))
        #set par(justify: false, leading: 0.55em)
        - *Stamp Box Background:* Click any quick-pick pastel chip (`white`, `ivory`, `linen`, `beige`, `aliceblue`, `cornsilk`, `mistyrose`), type a CSS name or hex code (like `#FAF6EA`), click the color square to open the visual *Color Picker* (Figure 2.10b) with eyedropper and RGB sliders, or click *Inherit* to return to the album default.
        - *Outer Frame Border:* Tick *No Frame (`NO_FRAME`)* for a clean borderless look, or pick a *Border Style* (`SOLID`, `DASHED`, `DOTTED`, `DOT_DASH`, `CORNER`, `BLANK`—Figure 2.10c) and color (`black`, `navy`, `darkred`, `darkgreen`, `dimgray`, `gold`, or any custom color).
        - *Inner Decorative Border:* Check *Enable custom inner border (`STAMP_INNER_BORDER`)* to add a classic recessed inner frame with custom offset (`mm`), line width (`mm`), style, and color.
      ],
    )
  ],
)
#v(6pt)

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #grid(
      columns: (24%, 25%, 1fr),
      gutter: 8pt,
      align: top,
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 2pt,
          width: 100%,
          [#image("../images/fig2_10d_stamp_style_preview_bg_border.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.4pt, fill: rgb("#475569"), style: "italic")[Figure 2.10d: Live preview after picking `mistyrose` + `DOTTED`.]]
      ],
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 2pt,
          width: 100%,
          [#image("../images/fig2_10e_stamp_style_preview_box_plus10.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.4pt, fill: rgb("#475569"), style: "italic")[Figure 2.10e: After `Box Size Adjust: +10mm` (`35.6×48.7 mm`) & active pills.]]
      ],
      [
        #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Watch the Preview & Box Sizing Update Live]
        #v(3pt)
        #set text(size: 8.5pt, fill: rgb("#1F2A37"))
        #set par(justify: false, leading: 0.55em)
        - *Instant Visual Feedback:* Picking `mistyrose` + `DOTTED` updates the preview right away (Figure 2.10d).
        - *`Box Size Adjust (mm)`:* Adds or subtracts millimetres relative to your album's default stamp box (positive values enlarge the box, e.g. `+10` expands `25.6×38.7 mm` to `35.6×48.7 mm` in Figure 2.10e to make generous room for top/bottom notes or oversized mounts; negative values tighten the frame).
        - *Active Override Pills:* Each non-default choice adds a neat blue summary pill beneath the fit check (`BG: mistyrose`, `Border: DOTTED`, `Box: +10mm`) so you always know exactly what differs from your album defaults.
        - *Dedicated Showcase Row:* Tick this box at the bottom of Tab 1 whenever you want this stamp centered alone on its own showcase row (even with short notes).
      ],
    )
  ],
)

#pagebreak()
=== 2.6.3 Tab 2: Side & Image Labels (Above, Below, Left & Right)

Tab 2 (*2. Side & Image Labels*) makes it effortless to annotate die varieties, watermarks, perforations, or short historical notes right around an individual stamp—arranged visually around a `STAMP` diagram so you never have to guess where each label prints.

#ui_box(
  "Figure 2.10f: Tab 2 — Visual Label Positions & Label Typography",
  "Figure 2.10f: Placing Above ('Die 1'), Below ('Issued in the past'), Left ('Perf 12'), and Right ('Wmk Crown') labels with independent font, size, color (#a2073d), and side-label wrapping controls.",
  image_path: "../images/fig2_10f_stamp_style_tab2_labels.png",
  width_val: 94%,
)

- *Four Visual Label Slots:* Type directly into *Above Stamp (inside/top)* (e.g. `Die 1`), *Below Stamp (inside/bottom)* (e.g. `Issued in the past`), *Left Side Label* (e.g. `Perf 12`), and *Right Side Label* (e.g. `Wmk Crown`)—and watch all four appear live in the preview!
- *Independent Typography Controls:* Customize *Font*, *Size (pt)*, and *Color* separately for *Above / Below Labels* (e.g. `TN (Times Regular)`, `7 pt`, `#a2073d` crimson) and *Left / Right Side Labels* (e.g. `HN (Helvetica Regular)`, `3.5 pt`, `black`), plus optional *Side Label Wrap Width (mm)* and *Side Label Max Lines*.
- *Smart Auto-Wrap & Self-Contained Showcase Layout:* Above/Below inside labels wrap cleanly inside the stamp box, while Left/Right side labels automatically wrap within the available margin space so they never spill over the page border. If you enter longer notes that need more room than a standard row allows, Native PDF automatically gives the stamp its own centered showcase row (keeping the stamp photo at its true physical size!).

#pagebreak()
=== 2.6.4 Tab 3: Image Rotation, Appearance, Padding & Built-In Safety Guard

Tab 3 (*3. Image & Text*) lets you rotate sideways, inverted, or angled stamp scans non-destructively, switch individual stamp photos to classic black-and-white, hide an image to print a blank mount box, fine-tune inside image padding, and tweak heading or caption spacing for that single stamp.

#ui_box(
  "Figure 2.10g: Tab 3 — Image Appearance, Inside Padding & Caption Spacing",
  "Figure 2.10g: Choosing Force Grayscale (classic B&W), Hide Image, Padding Unit (MM or PERCENT), Stretch Small Images, Aspect Ratio, and Per-Stamp Heading & Caption Spacing.",
  image_path: "../images/fig2_10g_stamp_style_tab3_image_text.png",
  width_val: 94%,
)

- *Non-Destructive Image Rotation & Auto-Updated Box Dimensions:* Use the quick-rotate bar right beneath the Live Mini-Preview—or the full *Image Rotation & Orientation* panel at the top of Tab 3—to click *`↺ 90°`*, *`↻ 90°`*, *`180°`*, *`45°`*, or *`0°`* Reset, or type any custom angle (`-360°` to `360°`). With *Auto-swap / update stamp width & height for rotation* enabled (on by default), `90°` and `270°` automatically swap the stamp box width and height, `180°` preserves them, and `45°` or custom angles expand the bounding box so row packing, page fit, and corner background fills all stay accurate—while your original image file on disk stays completely untouched!
- *Stamp Image Appearance:* Set *Color Mode* to *Force Grayscale (classic B&W)* (great for a classic vintage look or saving color ink on reference photos) or tick *Hide Image (blank mount box)* if you prefer an empty frame waiting for your physical stamp.
- *Image Fit & Inside Padding:* Choose *Padding Unit* (`MM` or `PERCENT`), set *Horizontal Pad* and *Vertical Pad* to control breathing room between the stamp image and its border, and optionally override *Stretch Small Images* or *Aspect Ratio*.
- *Per-Stamp Heading & Caption Spacing:* Fine-tune *Heading Padding (mm)*, *Caption Alignment*, and *Caption Pad (mm)* for this stamp without altering the rest of your album.

#config_row(
  "Built-In Live Validation Guard",
  "Figure 2.10h: Red validation banner preventing invalid percentage padding before saving.",
  "../images/fig2_10h_stamp_style_padding_warning.png",
  img_width: 48%,
  [
    - *Catches Typos Before Saving:* Because percentage padding is applied to *both* sides of the stamp box (left + right, top + bottom), entering `80%` (as in Figure 2.10g) would exceed `100%` of the frame!
    - *Plain-English Guidance:* Stamp Album Generator 2 immediately blocks the save and shows a clear red message—*`Percent image padding must be less than 45% (since padding is applied to both sides of the stamp box)`*—so you simply lower the value (for example to `40%`) and save cleanly.
  ],
)

#pagebreak()
=== 2.6.5 Saving, Applying to Entire Series & Final PDF Output

#block(
  breakable: false,
  width: 100%,
  fill: rgb("#F8FAFC"),
  stroke: 0.6pt + rgb("#CBD5E1"),
  radius: 5pt,
  inset: 8pt,
  [
    #grid(
      columns: (45%, 1fr),
      gutter: 10pt,
      align: top,
      [
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 4pt,
          width: 100%,
          [#image("../images/fig2_10i_stamp_style_save_actions.png", width: 100%)],
        )
        #v(2pt)
        #align(center)[#text(size: 7.5pt, fill: rgb("#475569"), style: "italic")[Figure 2.10i: Cancel, Apply to Entire Series, or Save Stamp Style.]]
        #v(5pt)
        #block(
          stroke: 0.5pt + rgb("#CBD5E1"),
          radius: 4pt,
          clip: true,
          fill: rgb("#FFFFFF"),
          inset: 6pt,
          width: 100%,
          [#align(center)[#image("../images/fig2_10j_stamp_style_button_badge.png", width: 58%)]],
        )
        #v(2pt)
        #align(center)[#text(size: 7.5pt, fill: rgb("#475569"), style: "italic")[Figure 2.10j: Purple Stamp Style… button badge displaying active override count (9).]]
      ],
      [
        #text(size: 9.8pt, weight: "bold", fill: rgb("#1B365D"))[Saving One Stamp—or an Entire Series at Once]
        #v(3pt)
        #set text(size: 8.6pt, fill: rgb("#1F2A37"))
        #set par(justify: false, leading: 0.55em)
        - *`Save Stamp Style` (Blue):* Saves your custom style directly to this single stamp in SQLite.
        - *`Apply to Entire Series` (Slate):* Want every stamp in the same series (e.g., all values of *1970 Queen Juliana - New Values*) to share your matching frame, background, or grayscale style? Click *Apply to Entire Series* to save your settings across the entire series in one click!
        - *`Cancel`:* Closes the modal without modifying the database.
        - *At-a-Glance Badge Counter:* Back on the main review screen, the purple *`Stamp Style…`* button displays a live pill badge (such as `9` in Figure 2.10j) whenever the current stamp has custom Native PDF overrides.
      ],
    )
  ],
)
#v(4pt)

#config_row(
  "Active Style Summary Strip on the Review Card",
  "Figure 2.10k: Saved Native PDF Style summary pills displayed right beneath the stamp photo, with a quick Edit… button.",
  "../images/fig2_10k_stamp_style_summary_pills.png",
  img_width: 50%,
  [
    - *Always Visible While Reviewing:* Whenever a Left-side stamp has custom Native PDF styling saved, a compact *`Native PDF Style:`* summary bar appears right underneath its photo listing every active override (`BG: mistyrose`, `Border: DOTTED`, `Box: +10mm`, `Above: "Die 1"`, `Below: "Issued in the past"`, `Left: "Perf 12"`, `Right: "Wmk Crown"`, `Grayscale`, `Img Pad: 40/40%`).
    - *One-Click Re-Edit:* Click the blue *`Edit…`* button on the right end of the summary bar (or the purple *`Stamp Style…`* button above) anytime to jump straight back into the Style Editor.
  ],
)

#pagebreak()
#block(breakable: false)[
#ui_box(
  "Figure 2.10l: Final Native PDF Output — Default vs. Custom-Styled Stamp",
  "Figure 2.10l: Actual rendered Native PDF album page for '1970 Queen Juliana - New Values' showing the default 5 Gulden stamp right beside the custom-styled 10 Gulden stamp (mistyrose fill, dotted border, +10mm box, 40% image padding, grayscale artwork, and four surrounding labels).",
  image_path: "../images/fig2_10l_stamp_style_pdf_output.png",
  width_val: 82%,
)
]

== 2.7 Generating Your PDF Album Pages ("Generate PDF Now")

Your complete *Album & PDF Generation* controls—including *Generate PDF Now*, *Preview Last PDF*, *Convert to `.stampalbum`*, *Action Log*, *Stamp Sort Order*, *Year Range*, *Emission & Format* multi-select filters, automatic background backups, and *Always open PDF after generation*—are walked through in full visual detail in *Section 2.3.3 (Album & PDF Generation)* (Figures 2.7x through 2.7z).

- *Import External `.txt` or `.stampalbum` Albums:* From the startup dashboard, the *Import & edit external albums* panel also accepts both legacy AlbumEasy `.txt` files and modern `.stampalbum` files, allowing you to inspect, edit individual pages, and render fresh PDFs without altering your original folder.

== 2.8 Changing Application Settings Right in the Browser

You never need to edit configuration text files by hand unless you want to. Both the startup dashboard (*Edit Config* for global defaults applied to all countries) and every country review session (*Session Setup & Data Sources -> Edit Local Config* for country-specific overrides) open the same interactive 353-field Config Editor with plain-English descriptions and instant keyword search.

- *Global vs. Country Override Lookup Order:* Stamp Album Generator 2 always loads your main `config.toml` first and then applies any extra values saved in the active country's override `.toml` file on top.
- *Full Illustrated Walkthrough:* See *Section 2.3.2.1 (Configuration)* (Figures 2.7e through 2.7o) for a section-by-section visual tour of every setting group, including *Startup Quick Settings*, *Page & Borders*, *Title & Header*, *Footer*, *Stamps & Native Layout*, *Cover, Images & Templates*, *Data Sources & Application*, *Additional & Preserved Settings*, and saving or resetting album overrides.
