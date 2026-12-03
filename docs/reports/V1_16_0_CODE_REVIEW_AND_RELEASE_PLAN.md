# v1.16.0 Code Review, Outstanding Issues & Minor Release Plan

**Branch Audited:** `feature/native-pdf-integration` (`HEAD`: `335a0faf`, 18 commits ahead of `origin/main`)  
**Current Package Version:** `1.15.14` → **Target Minor Release:** `v1.16.0`  
**Audit Date:** 2026-12-02  
**Scope:** Full code review of all 40 changed files (`+11,032 / -1,426` lines), `.stampalbum` / `native_pdf` parity gap analysis, verification status, User Help Manual update plan, Website update plan, and `v1.16.0` Major Announcement & Release Execution Plan.

---

## 1. Executive Summary

The `feature/native-pdf-integration` branch is in strong shape overall—core Native PDF rendering, `.stampalbum` generation/conversion, per-stamp SQLite styling, safe backup/restore DB upgrades, and the Review UI overhaul all pass formatting, Clippy (`-D warnings`), `--no-default-features --locked`, library unit tests (`165/165`), `stamp_album_db` tests (`4/4`), CLI docs parity, and all 27 release-workflow Node tests, with **zero** `.unwrap()` / `panic!()` additions and **zero** commitlint header violations.

However, this audit identified **5 concrete pre-release code bugs/cleanups (P1)**, **4 `.stampalbum` / `native_pdf` parity gaps (P2)** to decide on before or right after `v1.16.0`, and a **required Documentation / Help Manual / Website update wave** (most urgently, `README.md` still displays a giant banner saying *"does not have the native PDF support yet"*, and `release-combined.yml` ships `StampAlbumGenerator2HelpManual.pdf` directly to collectors via the in-app auto-updater).

---

## 2. Verification & Automated Gate Snapshot

| Check / Suite | Result | Details |
| --- | --- | --- |
| Branch hygiene (`origin/main..HEAD`) | **PASS** | 18 commits, 40 files changed; **0** commit headers > 100 chars (`commitlint.yml` compliant) |
| Rust safety scan (`origin/main..HEAD`) | **PASS** | **0** added `.unwrap()`, `panic!()`, `todo!()`, `unimplemented!()`, or `dbg!()` in `src/` & `crates/` |
| `./format-and-check.sh` & `cargo clippy --all-targets -- -D warnings` | **PASS** | Clean |
| `cargo check --workspace --lib --no-default-features --locked` | **PASS** | Matches `ubuntu-latest` headless release build |
| `cargo test --lib` | **PASS** | **165 passed, 0 failed** |
| `cargo test -p stamp_album_db` | **PASS** | **4 passed, 0 failed** |
| Release Node suite (`release_publication_shell.cjs`, `cli_workflows.test.cjs`, `cargo_targets.test.cjs`) | **PASS** | **27 passed, 0 failed** |
| `docs/CLI_USAGE.md` vs `cargo run --no-default-features -- --help` | **PASS** | 0 diff (`verify-cli-docs.yml` compliant) |
| Review UI HTTP same-origin / CSRF guard | **PASS** | `protect_local_request` guards both `serve_bootstrap_requests` (`http_handlers.rs:752`) and `serve_review_requests` (`http_handlers.rs:1837`) |
| DB backup/restore Windows file-lock safety | **PASS** | `VACUUM INTO` snapshot + `std::mem::replace` with in-memory connection + `drop(old_conn)` before `restore_db_from_backup` (`migrations.rs:1244-1250`) |
| Core integration suites (`album_globals`, `config_*`, `external_album_backend`, 12 `native_pdf_*` suites) | **PASS** | All passed |
| `tests/native_pdf_explicit_settings.rs` (`proof_options_are_validated_without_output_or_secret_echoes`) | **FAIL (Pre-existing `WL-07`)** | Expects `#F80` to fail; conflicts with shorthand CSS hex color support already on `main` |
| `tests/native_pdf_footer_import.rs` (`native_footer_rejects_invalid_settings_duplicates_and_overflow`) | **FAIL (Pre-existing `WL-07`)** | Expects 8-arg `NATIVE_PAGE_FOOTER_NUMBER` (omitting trailing color) to fail |

---

## 3. Code Review Findings & Missing `.stampalbum` / `native_pdf` Features

### 3.1 P1 — Concrete Bugs & Release Blockers (Recommend Fixing Before `v1.16.0`)

#### [CR-01] `POST /convert-to-stampalbum` ignores per-album `config.toml` overrides
- **Location:** `src/review_ui/http_handlers.rs:3214`
- **Issue:** The dry-run Native PDF check calls `crate::config::load_effective_native_pdf_config("config.toml")` **without** wrapping it in `crate::config::with_album_config_override(&album_dir, || ...)`. In contrast, `Generate PDF Now` (`http_handlers.rs:3089`) and `modes.rs` (`514`, `1418`, `1908`) all wrap generation in `with_album_config_override_async`.
- **Impact:** If a collector configures custom `[native_pdf.*]` settings in `Albums/<Country>/config.toml` (e.g., Canada-specific header/footer/margins), **Convert to `.stampalbum`** validates against global `config.toml` instead of the country's actual config, giving false positives or false negatives.
- **Fix:** Wrap lines `3214–3251` in `crate::config::with_album_config_override(&album_dir, || ...)`.

#### [CR-02] `POST /convert-to-stampalbum` converts stale `<AlbumName>.txt` instead of newest year-range `.txt`
- **Location:** `src/review_ui/http_handlers.rs:3175-3201`
- **Issue:** `candidates.into_iter().find(|p| p.is_file())` unconditionally prefers `<AlbumName>.txt` (e.g. an old `Canada.txt`) before scanning by `mtime`. If a user just generated `Canada-1967-1967.txt` or `Canada-1964-1968.txt`, clicking **Convert to `.stampalbum`** converts the stale `Canada.txt`.
- **Impact:** Confusing collector experience when working with year-filtered albums.
- **Fix:** Pick the most recently modified `.txt` file in `album_dir` (and optionally accept an explicit filename/year range from the UI request body when the user has just generated a specific year-range album).

#### [CR-03] Silent stale-`.stampalbum` render if `convert_txt_to_stampalbum` fails
- **Location:** `src/album_globals/mod.rs:120-125` & `368-371`; `src/external_album.rs:1473-1485`
- **Issue:** `generated_artifacts_from_path` runs `convert_txt_to_stampalbum(&output_txt_path, &stampalbum_path).ok()` and discards the `Err`. Then `maybe_generate_album_pdf_with_settings` checks `if stampalbum_path.exists()` and renders it. If conversion fails on a new run while an **older** `.stampalbum` already exists on disk, the renderer silently renders the **stale old `.stampalbum`** instead of the freshly generated content (and never logs why conversion failed).
- **Impact:** A user could edit stamps, regenerate, and silently receive a PDF from an older `.stampalbum` with zero warning.
- **Fix:**
  1. Log any `Err` from `convert_txt_to_stampalbum` to both `log::warn!` and `review_ui::log_runtime_event`.
  2. Pass `use_stampalbum: conversion_report.is_some()` (or remove stale `stampalbum_path` before converting) so `maybe_generate_album_pdf_with_settings` never renders an outdated `.stampalbum`.
  3. Do the same in `src/external_album.rs:1474-1485`.

#### [CR-04] Two pre-existing failing integration tests (`WL-07`)
- **Locations:**
  - `tests/native_pdf_explicit_settings.rs` → `proof_options_are_validated_without_output_or_secret_echoes`
  - `tests/native_pdf_footer_import.rs` → `native_footer_rejects_invalid_settings_duplicates_and_overflow`
- **Impact:** Although `release-combined.yml` currently runs `--lib` (not `--all`), `AGENTS.md §0` requires `cargo test --all` to pass cleanly, and any contributor running `cargo test` hits immediate failures.
- **Fix:** Update the two obsolete negative assertions (or confirm intended strictness for `#F80` and 8-arg `NATIVE_PAGE_FOOTER_NUMBER`) so `cargo test --all` is 100% green.

#### [CR-05] Stale "AlbumEasy" UI strings on Compare, Bootstrap & External Album screens
- **Locations:**
  - `src/review_ui/views/compare.js:1864` → `reviewPdfBtn.title = "Generate the AlbumEasy PDF for ${currentCountry}."` (should reflect active renderer / "Generate the album PDF").
  - `src/review_ui/views/external_album.html:20` → `"Configure AlbumEasy using the existing setup controls before importing."` (no longer required under `native_pdf` default).
  - `src/review_ui/views/bootstrap.html` → Add a friendly callout highlighting that built-in **Native PDF** is active by default (no AlbumEasy install needed, while keeping AlbumEasy attribution & optional toggle).

---

### 3.2 P2 — `.stampalbum` / `native_pdf` Feature Gaps (Decide: `v1.16.0` vs `v1.16.1`)

#### [CR-06] External Album Importer & Editor rejects `.stampalbum` files and `NATIVE_*` commands
- **Locations:** `src/external_album.rs:276-281`, `src/external_album/parser.rs`, `src/review_ui/external_album_api.rs`
- **Issue:**
  1. `entry_relative()` strictly requires `.txt` (`"Entry must be an AlbumEasy TXT file"`), rejecting `.stampalbum` entry files.
  2. `external_album/parser.rs` does not recognize `STAMPALBUM 1` or `NATIVE_*` commands.
  3. `external_album::render` (`src/external_album.rs:1091`) calls `load_effective_native_pdf_config("config.toml")` without per-album config override when invoked directly via `external_album_api.rs`.
- **Recommendation:** Either allow `.stampalbum` + `STAMPALBUM 1` / `NATIVE_*` in `external_album` now, or clearly label External Album Import as `.txt`-only in `v1.16.0` and schedule full `.stampalbum` editor support for `v1.16.1`.

#### [CR-07] 4 Legacy AlbumEasy Commands Used by Imported Albums Are Missing in `src/native_pdf/albumeasy.rs`
- **Audit finding:** Comparing every AlbumEasy command emitted/parsed across `src/` against `src/native_pdf/albumeasy.rs` shows 4 commands accepted by `src/external_album/parser.rs` that are **not yet implemented** in `native_pdf`:
  1. `STAMP_ADD_BLANK` (blank spacer box in a stamp row)
  2. `STAMP_ADD_BLANK_IMG` (blank spacer box with image slot geometry)
  3. `ALBUM_PAGES_NUMBER` (legacy AlbumEasy page-number command, distinct from `ALBUM_PAGES_FOOTER_NUMBER`)
  4. `ALBUM_STAMP_IMG_SETTING` (legacy 0.35mm-unit image padding command)
- **Impact:** Standard StampAlbumGen2 generated albums (`StampWorld`, `Colnect`, `US1847`, `Wikipedia`, `Commemorative`) do **not** emit these 4 commands (all emitted commands are covered!). However, collectors importing legacy hand-written AlbumEasy `.txt` albums (like community templates) will see these 4 commented out with `# NATIVE-TODO:`.
- **Recommendation:** Implementing `STAMP_ADD_BLANK`, `STAMP_ADD_BLANK_IMG`, and `ALBUM_PAGES_NUMBER` is high-value and low-risk if you want stronger out-of-the-box compatibility for existing AlbumEasy `.txt` files.

#### [CR-08] Strict Layout Overflow Hard Errors (`WL-01`, `WL-02`, `WL-03`)
- **Location:** `src/native_pdf/albumeasy.rs` (`lines 1482, 1499, 1526, 2974, 3051, 3094`)
- **Issue:** Currently, Native PDF returns a hard render error (producing no PDF) when:
  - A long `PAGE_TEXT` / `PAGE_TEXT_CENTRE` / `PAGE_TEXT_RIGHT` line exceeds content width (`WL-01`).
  - A `PAGE_VSPACE` or last row slightly exceeds `content_bounds.bottom` (`WL-02`).
  - A stamp row (e.g., wide souvenir/miniature sheet) exceeds page width (`WL-03`).
- **Recommendation:** Auto-wrapping `PAGE_TEXT*` lines (or logging a warning in Action Log) dramatically lowers the chance of first-time collectors hitting a PDF failure on long series titles or wide descriptions. Decide whether to address `WL-01` in `v1.16.0` or keep as `v1.16.1`.

#### [CR-09] Optional CLI Flags for Native PDF / `.stampalbum` Headless Power Users
- **Location:** `src/cli.rs`
- **Status:** Headless CLI mode (`stamp_album_gen2 --source ...`) **already** uses `native_pdf` by default via `config.toml`, writes `.stampalbum`, and renders PDF automatically.
- **Gap:** There are no explicit CLI override flags (e.g., `--pdf-renderer native_pdf|albumeasy` or `--convert-to-stampalbum <path>`). Adding them is optional for `v1.16.0` (remember to regenerate `docs/CLI_USAGE.md` if `src/cli.rs` changes!).

#### [CR-10] `docs/guides/CONFIG_PARAMETERS_INVENTORY.md` Is Out of Sync with `config_template.toml`
- **Audit finding:** `config_template.toml` and `config_full_example.toml` are in sync with each other (and every `[native_pdf.*]` key now has collector-friendly inline comments), **but** `docs/guides/CONFIG_PARAMETERS_INVENTORY.md` is missing `runtime.pdf_renderer`, all `[native_pdf.*]` keys, and newer `[review_ui]` / `[colnect]` keys (`AGENTS.md §6`).

---

## 4. Major Announcement & Documentation Update Plan (`v1.16.0`)

Because `v1.16.0` makes **Native PDF the default renderer** and introduces the **`.stampalbum`** format, **Per-Stamp Native PDF Styling**, **Safe Opt-In Database Backups**, and the **Modernized Review UI**, four documentation surfaces need coordinated updates before publishing.

### 4.1 Repository Docs (`StampAlbumGen2`)

| File | Required Updates | Priority |
| --- | --- | --- |
| `README.md` | **Remove** `# Please note this is a beta version and does not have the native PDF support yet.` (line 10). Replace with a prominent **`v1.16.0` Native PDF Default Announcement** callout: zero external tools required, built-in vector PDF engine, `.stampalbum` format, per-stamp styling, and seamless fallback to AlbumEasy `.txt` anytime. Update intro paragraph and website examples note. | **MUST DO** |
| `RELEASE_NOTES.md` | Add a collector-friendly `## Unreleased` section (auto-promoted to `v1.16.0` by `release-combined.yml` and displayed inside the **in-app Auto-Update dialog**!). Lead with plain-English collector benefits, followed by a concise Technical Highlights block. | **MUST DO** |
| `docs/guides/CONFIG_PARAMETERS_INVENTORY.md` | Document `[runtime].pdf_renderer` and all 14 `[native_pdf.*]` sections (matching `config_template.toml`). | **SHOULD DO** |
| `docs/reports/NATIVE_PDF_INTEGRATION_TRACKER.md` | Mark final status of `CR-01`..`CR-05` and record `v1.16.0` release link. | **SHOULD DO** |

### 4.2 Embedded User Help Manual (`docs/manual/src/` → `StampAlbumGenerator2HelpManual.pdf`)

> **Important:** `release-combined.yml` packages the root `StampAlbumGenerator2HelpManual.pdf` (plus `.sha256`) directly into the GitHub Release, and the in-app updater automatically downloads it to every user's machine. Local tools verified available: `typst` (`/home/ray/.cargo/bin/typst`), `pdftoppm`, `pwsh`. Rebuild via `./docs/manual/build_manual.sh`.

| Manual Section (`docs/manual/src/sections/`) | Planned Collector-Friendly Updates |
| --- | --- |
| `01_introduction.typ` | Announce **Built-In Native PDF Engine (Default in v1.16.0)** — no third-party AlbumEasy install required to print publication-quality vector PDFs; explain `.stampalbum` vs classic `.txt` (both kept automatically). |
| `02_setup_and_config.typ` | Update Review UI walkthrough with new features & fresh screenshots: **(1)** Collapsible sections (`Session Setup & Data Sources`, `Album & PDF Generation`, `Current Review Session Options`); **(2)** **Stamp Page Import (PDF/HTML)**; **(3)** Side-by-side aligned Left/Right panels (`Themes`, `Issued On`, `Sync Scroll`, `Scroll Top`); **(4)** **Convert to `.stampalbum`** + Conversion Summary Dialog + live **Action Log**; **(5)** **Stamp Style…** 3-tab modal with Live Mini-Preview (frames, backgrounds, labels, grayscale, Copy/Paste, Apply-to-Series); **(6)** **Optional DB Update** dialog explaining automatic timestamped backup & rollback; **(7)** Native-grouped **Config Editor** with L/C/R header & footer positioning and live overlap warnings. |
| `05_command_reference.typ` | Document the `STAMPALBUM 1` version header, canonical `NATIVE_*` command upgrades, automatic page banners (`### Page N - <Series> ###`), `# [LEGACY_INFO]` comment preservation, and `# NATIVE-TODO:` migration notes. |
| `06_command_catalog.typ` | Verify all new `NATIVE_*` / per-stamp style commands (`NATIVE_STAMP_SETTINGS_SAVE/RESTORE`, `NATIVE_STAMP_BACKGROUND`, `NATIVE_STAMP_BORDER_STYLE`, `NATIVE_STAMP_INNER_BORDER_STYLE`, `NATIVE_STAMP_IMAGE_LABEL`, `NATIVE_STAMP_IMAGE_SIDE_LABEL`, `NATIVE_PAGE_START_VAR`) appear in the visual catalog. |
| `07_troubleshooting_and_appendix.typ` | Add plain-English guides for: switching `[runtime].pdf_renderer` between `"native_pdf"` and `"albumeasy"`, reading the Action Log & Conversion Summary suggestions, resolving header/footer L/C/R overlap warnings, and locating/restoring `<Country>.db.bak.<timestamp>` backups. |

### 4.3 Official Website (`../StampAlbumGen2-website`)

Current website `APP_VERSION` is `1.15.12` (clean repo aside from 2 untracked scratch notes in `docs/`).

| Website File(s) | Planned Updates |
| --- | --- |
| `APP_VERSION` & `static/APP_VERSION` | Bump from `1.15.12` → `1.16.0` upon release. |
| `static/index.html` | Add a **v1.16.0 Major Release Announcement Banner / Section**: *"Native PDF Engine Now Built-In & Default — Print Ready-to-Mount Vector Stamp Albums with Zero External Setup"*, highlighting `.stampalbum`, Per-Stamp Styling, Safe DB Backups, and AlbumEasy compatibility. Update meta descriptions & OpenGraph/Twitter tags. |
| `static/pages/overview.html` & `getting-started.html` | Remove "install AlbumEasy to make PDFs" prerequisite; present Native PDF as the instant out-of-the-box experience (with AlbumEasy as an optional toggle). |
| `static/pages/review-workflow.html` | Add the new Review UI workflow: Stamp Page Import, Convert to `.stampalbum`, Action Log, Per-Stamp **Stamp Style…** modal, Sync Scroll, and Optional DB Update safety dialog. |
| `static/pages/configuration-guide.html`, `config-full-reference.html`, `config-parameters-inventory.html` | Sync with updated `config_template.toml` / `config_full_example.toml` (`[runtime].pdf_renderer`, all 14 `[native_pdf.*]` tables, L/C/R header & footer defaults). |
| `static/pages/native-pdf-commands.html` & `albumeasy-compatibility.html` | Move Native PDF from "upcoming / preview" status to **"Default Engine (v1.16.0)"**; update command status table (`PAGE_TEXT_PARAGRAPH_START/END`, `STAMP_ADD`, `PAGE_RULE_H`, `ROW_START_JS`, `PAGE_START_VAR`, per-stamp style commands). |
| `static/pages/documentation.html` & `examples.html` | Update Help Manual download link to v1.16.0 PDF; run `pwsh scripts/sync_fixture_to_site.ps1 -FixtureId all` if any fixture PDFs/thumbnails changed; run `scripts/security_screen.sh` & `node --test scripts/app.test.cjs` before committing/deploying. |

---

## 5. Step-by-Step `v1.16.0` Release Execution Plan

1. **Phase 1 — Code Fixes (P1 + Chosen P2 Items)**
   - Fix `CR-01` (per-album config override in `/convert-to-stampalbum`), `CR-02` (newest `.txt` selection), `CR-03` (prevent stale `.stampalbum` fallback + log conversion errors), `CR-04` (resolve 2 pre-existing integration tests), and `CR-05` (update stale UI "AlbumEasy" strings).
   - *(Optional based on maintainer decision)*: Add `CR-06` (External Album `.stampalbum` support), `CR-07` (`STAMP_ADD_BLANK` / `ALBUM_PAGES_NUMBER`), and/or `CR-08` (`PAGE_TEXT*` auto-wrapping).
   - Run full quality gates: `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`, `node --test tests/release_publication_shell.cjs tests/cli_workflows.test.cjs tests/cargo_targets.test.cjs`, and verify `docs/CLI_USAGE.md`.
2. **Phase 2 — Documentation & User Help Manual**
   - Update `README.md`, `RELEASE_NOTES.md` (`## Unreleased` collector announcement), and `docs/guides/CONFIG_PARAMETERS_INVENTORY.md`.
   - Update Typst sections in `docs/manual/src/sections/`, capture any updated screenshots if desired, and compile via `./docs/manual/build_manual.sh` (verifying both `docs/manual/StampAlbumGenerator2HelpManual.pdf` and root `StampAlbumGenerator2HelpManual.pdf`).
3. **Phase 3 — GitHub Issue, PR & Merge (Per `AGENTS.md §4`)**
   - Create tracking GitHub issue on `amhbamhb/StampAlbumGen2` for the `v1.16.0` Native PDF default release.
   - Push `feature/native-pdf-integration` (or rename/push dedicated release branch), open PR with **User-Facing First** description (`Closes #<num>`), and comment the PR link back on the issue.
   - Confirm CI passes (`commitlint.yml`, `verify-cli-docs.yml`, `cli-parity.yml`), then merge PR to `main`.
4. **Phase 4 — Cut Minor Release (`v1.16.0`)**
   - Trigger GitHub Actions **`Release next minor version`** (`release-combined.yml`, `version_type: minor`) from `main`.
   - Verify draft release `v1.16.0` includes: Linux `.tar.gz`, Windows `.exe`, `StampAlbumGenerator2HelpManual.pdf`, `.sha256` files, Sigstore attestations, and clean collector release notes.
   - Publish the release on GitHub.
5. **Phase 5 — Website Announcement & Sync (`../StampAlbumGen2-website`)**
   - Apply Section 4.3 website updates (`v1.16.0` hero announcement, updated guides, `APP_VERSION`, synced gallery/manual), run `node --test scripts/app.test.cjs` & `./scripts/security_screen.sh`, commit, push, and deploy!

---

## 6. Decisions / Questions for Maintainer Before Starting Fixes

1. **Scope of P2 `.stampalbum` gaps for `v1.16.0`:** Should we include any of `CR-06` (External Album `.stampalbum` import/edit), `CR-07` (`STAMP_ADD_BLANK` / `STAMP_ADD_BLANK_IMG` / `ALBUM_PAGES_NUMBER` in `native_pdf`), or `CR-08` (auto-wrap long `PAGE_TEXT*` lines instead of hard-erroring) in **`v1.16.0`**, or fix only **P1 (`CR-01`–`CR-05`)** now and schedule P2 for **`v1.16.1`**?
2. **Manual Screenshots:** Would you like us to update the Typst manual text & rebuild `StampAlbumGenerator2HelpManual.pdf` right away using existing screenshots (plus any new screenshots you capture), or also capture fresh headless screenshots of the modernized Review UI & Stamp Style modal?
3. **Website Release Timing:** Should we prepare the `../StampAlbumGen2-website` updates on a local branch right alongside the app PR so both go live together the moment `v1.16.0` is published?

---

## 7. Resolution Log (Local Branch `feature/native-pdf-integration`)

| Item | Status | Commit / Verification |
| --- | --- | --- |
| `CR-01` | **RESOLVED** | `54e561f6` — Wrapped `/convert-to-stampalbum` dry-run validation in `with_album_config_override`. |
| `CR-02` | **RESOLVED** | `54e561f6` — `find_latest_album_txt_for_conversion` picks newest `.txt` by mtime + unit test. |
| `CR-03` | **RESOLVED** | `54e561f6` — `use_stampalbum` flag prevents stale `.stampalbum` fallback + conversion failure logging + unit test. |
| `CR-04` | **RESOLVED** | `65d661fa` — Updated 2 obsolete negative test assertions (`native_pdf_explicit_settings`, `native_pdf_footer_import`); both suites pass 100%. |
| `CR-05` | **RESOLVED** | `54e561f6` — Updated stale AlbumEasy strings in `compare.js`, `external_album.html`, and added Native PDF default callout in `bootstrap.html`. |
| `CR-06` | **RESOLVED** | `f3d2a3ab` — External Album importer/parser/reflow/API/UI now supports `.stampalbum`, `STAMPALBUM 1`, `NATIVE_*`, and per-album `config.toml` override (`24/24` `external_album_backend` tests passing). |
| `CR-07` | **RESOLVED** | `5ba5807f` — Added `STAMP_ADD_BLANK`, `STAMP_ADD_BLANK_IMG`, `ALBUM_PAGES_NUMBER` (`TL`/`TR`/`TC` + `BL`/`BR`/`BC` + `L`/`C`/`R`/`LR`/`RL`), and `ALBUM_STAMP_IMG_SETTING` in `src/native_pdf/albumeasy.rs` + unit test. |
| `CR-08` | **RESOLVED** | `5ba5807f` — Auto-wrap long `PAGE_TEXT`, `PAGE_TEXT_CENTRE`, and `PAGE_TEXT_RIGHT` lines gracefully using `wrapped_to_width` + unit test. |
| `CR-09` | **DEFERRED** | Optional headless CLI override flags (`--pdf-renderer` / `--convert-to-stampalbum`) deferred as non-blocking (CLI already defaults to `native_pdf`). |
| `CR-10` | **RESOLVED** | `c68eecc5` — Synced `docs/guides/CONFIG_PARAMETERS_INVENTORY.md`, updated `README.md`, `RELEASE_NOTES.md` (`## Unreleased`), and rebuilt Typst Help Manual (`StampAlbumGenerator2HelpManual.pdf`). |
