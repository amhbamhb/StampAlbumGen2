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
- *Generate PDF Now:* Builds a complete, publication-grade vector PDF album directly with the built-in *Native PDF* engine (default) and saves both `.stampalbum` and `.txt` layout files with a single click.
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

=== The Update Preview Dialog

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

=== In-Place Automatic Upgrade & Restart

If you choose to upgrade, click the green *Update & Restart Now* button. Everything happens seamlessly in place:

#ui_box(
  "Figure 2.4: Automatic Download & In-Place Replacement Progress",
  "Figure 2.4: The progress bar tracks downloading, checksum verification, and automatic restart.",
  image_path: "../images/fig2_update_progress.png",
)

1. *Automated Download:* The application connects securely and downloads the new binary package directly from GitHub.
2. *Integrity & Safety Check:* The software automatically verifies the SHA-256 cryptographic checksum of the downloaded file before applying it, guaranteeing that the executable is authentic, complete, and uncorrupted.
3. *In-Place Replacement & Restart:* The existing executable is replaced in place, and the program restarts automatically. Your browser automatically reconnects within seconds—ready to resume work with your databases intact.

=== Configuration File Updates & Compatibility (`config.toml`)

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

=== Confirming Your Active Software Version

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

=== Manual Downloads & Cryptographic Checksums (GitHub Releases)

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

=== Country Review Session Header & Quick-Jump Controls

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

=== Side-by-Side Stamp Matching

#ui_box(
  "Figure 2.8: Side-by-Side Stamp Review & Candidate Matching",
  "Figure 2.8: The left panel shows your album stamps in order; the right panel shows online candidate matches.",
)

- *Collapsible Top Panels:* The *Session Setup & Data Sources* panel (including *Stamp Page Import*), *Album & PDF Generation*, and *Current Review Session Options* all collapse cleanly so you can maximize screen space for comparing stamps. Your open/closed preferences are remembered automatically between sessions.
- *The Left Panel (Your Base Album Stamp):* Shows each stamp in chronological order with matching height and a 1-to-1 aligned detail table—displaying catalog numbers, year, country, series, themes, issued-on date, stamp type, denomination, color, and current mount box size (e.g. $26 times 29 "mm"$).
- *The Right Panel (Colnect Candidate Matches):* Shows matching candidate records with photo, physical measurements, themes, and cross-catalog codes aligned row-for-row with the Left panel.
- *Independent or Synchronized Scrolling:* Moving between stamps keeps your scroll position steady so you never lose your place; enable the *Sync scroll* checkbox whenever you want both tables to scroll together.
- *Confirming a Match:* Select your preferred catalog code and click *Assign Candidate* followed by *Apply Matches To DB* to link the candidate safely to your base stamp.

== 2.4 Checking Details with the High-Resolution Artwork Zoom

Have two stamps that look almost identical, but one is carmine and the other is scarlet? Or an issue with an overprint or secret mark?

#ui_box(
  "Figure 2.9: Zooming In on Stamp Artwork",
  "Figure 2.9: Inspecting high-resolution artwork side-by-side to verify color shades and overprints.",
)

Clicking on any stamp image opens a crystal-clear zoom inspector. You can examine fine engraving details, check perforation counts, and ensure you have linked the exact variety in your physical collection.

== 2.5 Customizing Stamp Box Sizes & Mount Clearances

Every stamp collector knows that stamps need comfortable mounts. If you use *Showgard*, *Hawid*, or *Scott* mounts, you usually want a box that is about 3 mm larger than the actual stamp paper so it slides in smoothly.

#ui_box(
  "Figure 2.10: Setting Stamp Dimensions & Mount Clearances",
  "Figure 2.10: Editing stamp width, height, and mount border clearances in millimetres.",
)

- You can freely type exact measurements in millimetres (like `26.5` wide by `31.0` high).
- You can customize the caption printed underneath the stamp (such as `\"Scott #1040\\nMint Never Hinged\\nPerf 11\"`).

=== Per-Stamp Native PDF Styling ("Stamp Style…")

When using the built-in *Native PDF* engine, you can go beyond global album defaults and customize the look of any individual stamp—or apply your custom style to every stamp in the same series with one click!

#ui_box(
  "Figure 2.10b: Per-Stamp Style Editor & Live Mini-Preview",
  "Figure 2.10b: The 'Stamp Style…' modal showing outer/inner border styles, background tint, side labels, and live mini-preview.",
)

- *Frame & Border Styling:* Pick outer and inner border styles (`SOLID`, `DASHED`, `DOTTED`, `DOT_DASH`, `CORNER`, or `BLANK` / borderless), custom hex or named border colors, and optional recessed inner frames.
- *Background & Image Controls:* Add a subtle tinted background inside the stamp box (e.g. `ivory` or `#F8F5EA`), switch specimen images to grayscale, adjust horizontal/vertical image padding, or toggle image visibility.
- *Top, Bottom & Side Specimen Labels (with Auto-Wrap & Page-Frame Limits):* Add short specimen annotations (such as `"Die I"`, `"Perf 14"`, or `"Watermark Crown"`) or longer collector notes above, below, or alongside any individual stamp box. Above/Below inside labels automatically word-wrap inside the stamp frame, and Left/Right side labels automatically wrap within the remaining space between the stamp box and the page border so they never overflow the page frame.
- *Auto-Assembled Stamp Units & Dedicated Showcase Row (up to Full Page Margins):* Native PDF treats every customized stamp as a single self-contained layout unit (physical stamp photo, Above/Below inside notes, Left/Right side notes, heading, and full `config.toml` caption). Whenever your custom Above/Below notes exceed the standard stamp box—or wide Left/Right side notes would crowd neighboring stamps—Native PDF automatically expands the frame (up to full usable page margins) on its own centered row (starting a fresh page if needed) while keeping the stamp photo crisp at its true physical size, and safely trims any extreme multi-page overflow at the page border so PDF generation never fails. You can also check *Dedicated Showcase Row* in Tab 1 (*Frame & Background*) to center a stamp alone on its own row even with short notes.
- *Live `config.toml` Full-Caption Preview & Fit Check:* The *Live Mini-Preview* displays your exact `config.toml`-formatted heading and complete multi-line caption below the stamp (denomination, print run, description, and enabled Colnect details), along with a live green/amber/red fit meter that warns immediately if long text will not fit in a fixed-size box.
- *Native PDF Feature Only:* Classic AlbumEasy does not support this level of individual per-stamp styling. When you export a `.txt` file, StampAlbumGen2 writes your per-stamp settings only as comments that classic AlbumEasy safely ignores (so `.txt` files still open without errors), and then automatically expands and renders every custom style when generating `.stampalbum` / *Native PDF* albums.
- *Safe, Opt-In Database Backup & Upgrade:* Per-stamp styles are stored inside your country's SQLite database (`native_style_json`). The first time you save a custom stamp style in an older country database, StampAlbumGen2 displays a friendly *Optional Database Upgrade* notice explaining what is being added, creates an automatic timestamped backup of your `.db` file before modifying anything, and restores automatically if an error ever occurs.

== 2.6 Adding a Missing Stamp ("Add Colnect As Stamp")

What if you have a souvenir sheet, miniature sheet, or local variety that wasn't included in the default country listing?

#ui_box(
  "Figure 2.11: The 'Add Colnect As Stamp' Dialog",
  "Figure 2.11: Adding a souvenir sheet or unlisted variety directly into your album with one click.",
)

If you find the item in the candidate list on the right, simply click the *Add Colnect As Stamp* button! It immediately creates a new frame on your album page, complete with dimensions, series title, and photo.

== 2.7 Generating Your PDF Album Pages ("Generate PDF Now")

At the bottom of the Review screen, you have full control over generating your album:

#ui_box(
  "Figure 2.12: Generating Your Custom PDF Album Pages",
  "Figure 2.12: Filter options (Commemoratives, Definitives) and the one-click 'Generate PDF Now' button.",
)

- *Filter by Issue Type:* Want to make an album page containing *only Commemoratives* or *only Air Mails*? Just pick from the *Emission* dropdown.
- *Filter by Format:* Want a separate page for *Souvenir Sheets* or *Blocks of Four*? Use the *Format* filter.
- *Click \"Generate PDF Now\":* Your vector PDF is rendered directly by the built-in *Native PDF* engine in milliseconds—producing both `.stampalbum` and `.pdf` files—and opens automatically on your screen, ready to admire or print!
- *Convert to `.stampalbum` (One-Click Upgrade):* Have an existing AlbumEasy `.txt` layout? Click *Convert to .stampalbum* to upgrade it to `STAMPALBUM 1` format with lossless `# [LEGACY_INFO]` comment preservation and instant dry-run validation.
- *Import External `.txt` or `.stampalbum` Albums:* From the startup dashboard, the *Import & edit external albums* panel accepts both legacy AlbumEasy `.txt` files and modern `.stampalbum` files, allowing you to inspect, edit individual pages, and render fresh PDFs without altering your original folder.

== 2.8 Changing Application Settings Right in the Browser

You never need to edit configuration text files by hand unless you want to. The Review UI includes a friendly settings editor (`Edit Config` for global defaults, or *Album Config* inside a country review session for country-specific overrides) with plain-English descriptions for every option—including all `[native_pdf.*]` header, footer, date, border-color, row-alignment, and stamp-text controls. By default, Native PDF headers and footers are configured so left-aligned dates, centered titles/footers, and right-aligned page numbers share a single line cleanly without overlapping.

#ui_box(
  "Figure 2.13: In-Browser Settings Editor",
  "Figure 2.13: Simple, friendly settings editor with plain-English descriptions for every option.",
)
