# Large File Modularization — Progress & Change Log

**Branch:** `refactor/issue-212-tier0-dead-code-cleanup` (stacked commits; full PR to be opened once planned modularization milestones are complete)  
**Master Plan:** [`docs/future_plans/LARGE_FILE_MODULARIZATION_PLAN.md`](../future_plans/LARGE_FILE_MODULARIZATION_PLAN.md)  
**Related Audit:** [`docs/reports/TIER0_DEAD_CODE_AUDIT.md`](TIER0_DEAD_CODE_AUDIT.md)  
**Last Updated:** 2026-12-13

---

## Overall Roadmap Status

| Milestone           | Scope                                                                                   | Issue                                                         | Commit / PR                                                                 | Status                              |
| ------------------- | --------------------------------------------------------------------------------------- | ------------------------------------------------------------- | --------------------------------------------------------------------------- | ----------------------------------- |
| **Prerequisite**    | Consolidate `album_globals::generator` & `generator_new/`                               | [#210](https://github.com/amhbamhb/StampAlbumGen2/issues/210) | [PR #211](https://github.com/amhbamhb/StampAlbumGen2/pull/211) (`a3a465f8`) | `[x]` **Merged to `main`**          |
| **Tier 0**          | Dead & orphan code cleanup (~1,479 lines, 7 files)                                      | [#212](https://github.com/amhbamhb/StampAlbumGen2/issues/212) | `31fd9b8b`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.1**     | Split `src/review_ui/http_handlers.rs` (4,124L)                                         | [#213](https://github.com/amhbamhb/StampAlbumGen2/issues/213) | `9290c066`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.2**     | Split `src/native_pdf/text_block.rs` (2,917L)                                           | [#214](https://github.com/amhbamhb/StampAlbumGen2/issues/214) | `e2455bc3`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.3**     | Split `src/review_ui.rs` (4,455L → 545L + 9 submodules)                                 | [#215](https://github.com/amhbamhb/StampAlbumGen2/issues/215) | `b33455c7`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.4**     | Split `src/config.rs` (3,204L → `src/config/` 7 files)                                  | [#216](https://github.com/amhbamhb/StampAlbumGen2/issues/216) | `56f6a2e9`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.5**     | Split `src/db_utils/migrations.rs` (1,754L → 6 files)                                   | [#217](https://github.com/amhbamhb/StampAlbumGen2/issues/217) | `50d77542`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.6**     | Split `src/review_ui/matcher_service.rs` (2,699L → 8 files)                             | [#218](https://github.com/amhbamhb/StampAlbumGen2/issues/218) | `58a248a2`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 1 §4.7**     | Split `src/modes.rs` (1,256L → 4 files)                                                 | [#219](https://github.com/amhbamhb/StampAlbumGen2/issues/219) | `49c68093`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.1**     | Split `src/native_pdf/albumeasy.rs` (4,915L → 9 files)                                  | [#220](https://github.com/amhbamhb/StampAlbumGen2/issues/220) | `03ec6c06` + `072d86d9`                                                     | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.2**     | Split `src/album_globals/generator/` (4,402L + 1,223L)                                  | [#221](https://github.com/amhbamhb/StampAlbumGen2/issues/221) | `83202317` + `083fdfb6`                                                     | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.3**     | Split `stampworld/data_collector.rs` & `us1847/collector.rs`                            | [#222](https://github.com/amhbamhb/StampAlbumGen2/issues/222) | `6ea91d8f` + `b2c00fb2`                                                     | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.4**     | Split `src/native_pdf/album.rs` (1,799L → `album/` + `lexer` + `numbering_pass`)        | [#223](https://github.com/amhbamhb/StampAlbumGen2/issues/223) | `2aca0fca`                                                                  | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.5a**    | Finish album pipeline splits (`album_globals`, `album_utils/globals`, `external_album`) | [#224](https://github.com/amhbamhb/StampAlbumGen2/issues/224) | `728811ac` + `4b571a3f` + `760d57d9`                                        | `[x]` **Committed & Pushed**        |
| **Tier 2 §5.5b**    | Finish infra & DB splits (`crates/stamp_album_db`, `src/setup.rs`, `src/flagdb.rs`)     | [#225](https://github.com/amhbamhb/StampAlbumGen2/issues/225) | `ca826359` + `5bc21fca` + `89d34b57`                                        | `[x]` **Committed & Pushed**        |
| **Tier 3 §6.1a**    | HTTP security headers, `review_common.js` dedup, search/polling/render speedups         | [#226](https://github.com/amhbamhb/StampAlbumGen2/issues/226) | `39bb8188` + `969d9fc4`                                                                  | `[x]` **Committed (ready to push)** |
| **Tier 3 §6.1b**    | Rust offload (catalog inference + sorting) & `compare.js` modal controller extraction   | [#227](https://github.com/amhbamhb/StampAlbumGen2/issues/227) | `7ff1fd4a`                                                                  | `[x]` **Committed (ready to push)** |
| **Tier 3 §6.2**     | Inline HTML/JS extraction from Rust views, safe DOM migration & strict CSP              | —                                                             | —                                                                           | `[ ]` Next                          |

---

## Detailed Change Log

### 1. Prerequisite — Generator Module Consolidation ([#210](https://github.com/amhbamhb/StampAlbumGen2/issues/210) / [PR #211](https://github.com/amhbamhb/StampAlbumGen2/pull/211))

- **Merged Commit:** `a3a465f8` on `main`.
- **Changes:**
  - Consolidated `src/album_globals/generator.rs` + `src/album_globals/generator_new/` into `src/album_globals/generator/` via `git mv`.
  - Removed the 2 unused `generator_new` no-op stubs.
  - Updated all imports and 4 hardcoded test file paths (`tests/album_stamp_img_new_setting_usage.rs`, `tests/album_stamp_img_integration_test.rs`).
- **Verification:** 8/8 CI checks passed; 0 CodeQL alerts.

---

### 2. Tier 0 — Dead & Orphan Code Cleanup ([#212](https://github.com/amhbamhb/StampAlbumGen2/issues/212))

- **Commit:** `31fd9b8b` (pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `17 files changed, 180 insertions(+), 1,479 deletions(-)` — 7 uncompiled/orphan `.rs` files removed.
- **Changes:**
  - Deleted broken AI-draft stubs & empty files: `src/review/{config_api,pdf_generation,ui_state}.rs`, `src/review_ui/{config_api,html_templates,mods}.rs`.
  - Archived superseded `src/data_sources/stampworld.rs` to gitignored local `Archive/data_sources_stampworld.rs`, deleted from `src/`, and cleaned `src/data_sources/mod.rs`.
  - Archived pre-Review-UI Colnect batch fuzzy auto-matching & sync pipeline (`sync_missing_stamps_from_colnect` + `infer_and_fix_catalog_codes_for_colnect_rows`) to gitignored local `Archive/colnect_batch_fuzzy_auto_matching.rs`, reducing `src/modes.rs` from `1,962 → 1,256` lines.
  - Deleted unused `collect_stampworld_data_async` prototype & its unused imports in `src/stampworld/data_collector.rs`.
  - Demoted unconditional `println!("FORCE_WIKI_PAGE_METRICS_RUN ...")` in `src/modes.rs` to `log::debug!`.
  - Removed obsolete commented blocks in `src/flagdb.rs` (+ stale `# full-flag-db = []` in `Cargo.toml`), `src/review_ui.rs`, `src/review_ui/http_handlers.rs`, `src/main.rs`, and `src/lib.rs`.
  - Full item-by-item audit recorded in [`docs/reports/TIER0_DEAD_CODE_AUDIT.md`](TIER0_DEAD_CODE_AUDIT.md).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), integration test suite (zero regressions), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 3. Tier 1 §4.1 — Modularize `src/review_ui/http_handlers.rs` ([#213](https://github.com/amhbamhb/StampAlbumGen2/issues/213))

- **Commit:** `9290c066` (pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `10 files changed, 3,979 insertions(+), 4,124 deletions(-)` (**net `-145` lines**).
- **New Layout (`src/review_ui/http_handlers/`):**
  - `mod.rs` (49L) — Module wiring, `ReviewHandlersStateRequests`, re-exports (`is_allowed_image_file`, `serve_bootstrap_requests`, `serve_review_requests`), and `#[cfg(test)] mod tests;`.
  - `shared.rs` (860L) — Origin/CSRF guard (`protect_local_request`), shared pre-routes, and deduplicated common status/StampWorld endpoints (~200 lines deduplicated between bootstrap and review loops).
  - `bootstrap.rs` (881L) — Bootstrap-screen endpoints.
  - `review.rs` (541L) — Review-screen dispatch, lifecycle, and config-editor endpoints.
  - `matcher.rs` (753L) — Images, match apply, left CRUD, uploads, previews, Colnect queue, and stamp styles.
  - `db_admin.rs` (253L) — DB upgrades, manual backups, and restore endpoints.
  - `pdf_convert.rs` (511L) — PDF generation, `.txt` → `.stampalbum` conversion (`find_latest_album_txt_for_conversion`), and local folder actions.
  - `release_notes.html` (131L) — Extracted inline Release Notes HTML/CSS/JS loaded via `include_str!("release_notes.html")`.
  - `tests.rs` (216L) — Relocated from `src/review_ui/http_handlers_tests.rs` via `git mv`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), `node --test tests/review_ui_security.test.cjs` (`4 passed`), `node --check` on `release_notes.html` `<script>`, Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 4. Tier 1 §4.2 — Modularize `src/native_pdf/text_block.rs` ([#214](https://github.com/amhbamhb/StampAlbumGen2/issues/214))

- **Commit:** `e2455bc3` (+ progress log `14444bb9`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `9 files changed, 2,958 insertions(+), 2,917 deletions(-)`.
- **New Layout (`src/native_pdf/text_block/`):**
  - `mod.rs` (22L) — Public API re-exports and `#[cfg(test)] mod tests;`.
  - `options.rs` (438L) — Config structs, WinAnsi sanitizer, KV tokenizer, and `parse_header_options`.
  - `metrics.rs` (121L) — Built-in font family specs and glyph width metrics.
  - `markdown.rs` (384L) — Markdown AST, `parse_body`, `parse_markdown`, and `parse_inline_spans`.
  - `wrap.rs` (537L) — Span-aware `WordCluster` tokenization and line wrapping.
  - `paginate.rs` (1,062L) — Multi-column balanced/manual pagination and orphan protection.
  - `render.rs` (394L) — `PagePlan` → PDF primitives emitter.
  - `tests.rs` (399L) — Relocated from `src/native_pdf/text_block_tests.rs` via `git mv`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), `cargo test --test native_pdf_text_block --test album_text_blocks_e2e` (`8 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 5. Tier 1 §4.3 — Modularize `src/review_ui.rs` ([#215](https://github.com/amhbamhb/StampAlbumGen2/issues/215))

- **Commit:** `b33455c7` (+ progress log `19930364`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `10 files changed, 4,174 insertions(+), 4,114 deletions(-)` (`src/review_ui.rs` trimmed from `4,455 → 545` lines).
- **New Layout (`src/review_ui.rs` + 9 domain submodules under `src/review_ui/`):**
  - `src/review_ui.rs` (545L) — Thin module root, public/crate re-exports, `PdfGenerationGuard`, `run_review_ui_bootstrap`, `run_review_ui`, and `#[cfg(test)] mod tests;`.
  - `runtime_log.rs` (143L) — Runtime log ring buffer, `sanitize_credentials_in_text`, `log_runtime_event`, and `tail_current_log`.
  - `models.rs` (864L) — All Review UI & Bootstrap DTO structs/enums (`LeftStamp`, `RightCandidate`, `MatcherPayload`, `Bootstrap*`, `ReviewUi*`, `MatcherPayloadOptions`, etc.).
  - `stampworld_job.rs` (385L) — `StampWorldJobState`, CLI flag/arg builder, and `start_bootstrap_stampworld_job`.
  - `credentials.rs` (276L) — `CONFIG_FILE_LOCK`, `lock_config_file`, `SiteAccountDetail`, `save_site_credentials`, and runtime config writers.
  - `server_bind.rs` (364L) — Loopback `bind_review_server`, `probe_port`, browser launch, `open_local_path`, and `mime_from_path`.
  - `bootstrap.rs` (402L) — Country discovery (`scan_bootstrap_countries`), scaffolding (`create_bootstrap_country_or_theme`), and bundled placeholder JPEG helper.
  - `file_dialogs.rs` (452L) — Cross-platform OS folder/file pickers (`pick_folder_via_dialog`, `pick_csv_file_via_dialog`, `pick_image_file_via_dialog`), `normalize_windows_explorer_path`, and `open_folder_in_file_manager`.
  - `image_uploads.rs` (886L) — `resolve_image_abs`, uploaded/data-URL storage, SSRF-safe remote image fetching, async remote image job registry, and `ingest_dropped_image`.
  - `colnect_import.rs` (198L) — Colnect CSV inbox import (`colnect_import_data`).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), `node --test tests/review_ui_{external_album,security,stampworld_credentials}.test.cjs` (`15 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 6. Tier 1 §4.4 — Modularize `src/config.rs` ([#216](https://github.com/amhbamhb/StampAlbumGen2/issues/216))

- **Commit:** `56f6a2e9` (+ progress log `ca2f53ff`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `10 files changed, 3,197 insertions(+), 3,209 deletions(-)` (**net `-12` lines**; deduplicated 3× parent-directory search paths and eliminated `.unwrap()` in `check_config_staleness`).
- **New Layout (`src/config/`):**
  - `mod.rs` (41L) — Embedded template/manual constants (`../../config_template.toml`, `../../StampAlbumGenerator2HelpManual.pdf`), thread-local override slots, public/crate re-exports, and `#[cfg(test)] mod tests;`.
  - `first_run.rs` (456L) — Embedded asset fallbacks and interactive / `#[cfg(feature = "rfd")]` first-run setup wizard (all `rfd` and `unix` platform code isolated here).
  - `schema.rs` (1,250L) — `Config`, `HeaderFormatting`, `StampworldConfig`, `ColnectConfig`, `ColnectFieldToggles`, `ReviewUiConfig`, `PdfRenderer`, `EffectiveNativePdfConfig`, `UpdatesConfig`, and `impl Config` defaults/getters.
  - `loader.rs` (1,221L) — Deduplicated `candidate_config_search_paths`, `find_config_file_path`, `check_config_staleness`, `create_config_from_template`, `detect_duplicate_keys`, `load_config`, scoped override helpers, `deep_merge_toml_values`, and `load_config_with_override`.
  - `native_pdf_loader.rs` (163L) — Inline-comment TOML sanitizer, border-color detection, and `load_effective_native_pdf_config`.
  - `slug_overrides.rs` (57L) — `load_slug_overrides`, `slug_override_path`, and `try_load_slug_overrides` (reusing `candidate_config_search_paths`).
  - `tests.rs` (421L) — Relocated from `src/config_tests.rs` via `git mv`.
- **Integration Test Path Updates:** Updated hardcoded `src/config.rs` source-reading paths in `tests/config_template_key_usage_audit.rs` and `tests/album_stamp_img_new_setting_usage.rs` to `src/config/schema.rs` (and `src/config` prefix exclusion).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), all 11 config integration test suites (`29 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 7. Tier 1 §4.5 — Modularize `src/db_utils/migrations.rs` ([#217](https://github.com/amhbamhb/StampAlbumGen2/issues/217))

- **Commit:** `50d77542` (+ progress log `2988dd9c`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `7 files changed, 1,796 insertions(+), 1,754 deletions(-)`.
- **New Layout (`src/db_utils/migrations/`):**
  - `mod.rs` (33L) — Thin module root, public re-exports, and `#[cfg(test)] mod tests;`.
  - `schema.rs` (483L) — Canonical/optional/Colnect column lists, `table_has_column`, `check_sqlite_integrity`, `has_pending_required_migrations`, `ensure_schema_migrations_table`, `run_pending_schema_migrations`, migrations 001–004, and runtime schema compatibility.
  - `legacy_repair.rs` (357L) — `migrate_stamps_table` and `migrate_fix_block_metadata`.
  - `backup.rs` (541L) — Timestamped SQLite backup/restore (`VACUUM INTO`, `list_db_backups`, `restore_db_from_verified_backup_live`, `backup_all_country_databases_for_update`, `restore_db_from_backup`).
  - `optional_upgrades.rs` (382L) — `inspect_db_upgrade_status` and `apply_optional_db_upgrades_with_backup_and_restore` (with rollback safety).
  - `tests.rs` (483L) — Relocated from `src/db_utils/migrations_tests.rs` via `git mv`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), `cargo test --test album_text_blocks_e2e` (`2 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 8. Tier 1 §4.6 — Modularize `src/review_ui/matcher_service.rs` ([#218](https://github.com/amhbamhb/StampAlbumGen2/issues/218))

- **Commit:** `58a248a2` (+ progress log `533c96c8`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `9 files changed, 2,627 insertions(+), 2,699 deletions(-)` (**net `-72` lines**; deduplicated the 43-column `RightCandidate` SELECT and row mapper between bulk and single-candidate loaders).
- **New Layout (`src/review_ui/matcher_service/`):**
  - `mod.rs` (32L) — Thin module root, re-exports, and `#[cfg(test)] mod stamp_style_tests;`.
  - `queries.rs` (535L) — Left/right SQLite loaders plus shared `right_candidates_select_columns` and `row_to_right_candidate`.
  - `match_ops.rs` (383L) — `sync_processed_colnect_candidates`, `mark_colnect_candidate_processed`, `apply_matches`, and `clear_left_colnect_link`.
  - `left_crud.rs` (582L) — `LeftEditorImageInput`, `resolve_left_editor_image_path`, `save_left_stamp`, `add_left_stamp`, and `delete_left_stamp`.
  - `colnect_queue.rs` (363L) — `add_colnect_stamp_to_stamps`, `restore_colnect_candidate_to_queue`, `delete_colnect_candidate`, and `undo_colnect_delete`.
  - `stamp_style.rs` (306L) — `save_stamp_native_style` and `save_stamp_field_visibility`.
  - `image_ops.rs` (426L) — Sync/async left and right image upload helpers and job polling.
  - `stamp_style_tests.rs` (1,761L) — Relocated from `src/review_ui/matcher_service_tests.rs` via `git mv`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 9. Tier 1 §4.7 — Modularize `src/modes.rs` ([#219](https://github.com/amhbamhb/StampAlbumGen2/issues/219)) — Tier 1 Complete (7/7)

- **Commit:** `49c68093` (+ progress log `ddeb6ab1`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `5 files changed, 1,269 insertions(+), 1,256 deletions(-)`.
- **New Layout (`src/modes/`):**
  - `mod.rs` (57L) — Shared helpers (`canonical_album_dir_name`, `resolve_runtime_albums_root`, `has_downloaded_images`) and public re-exports.
  - `colnect_inbox.rs` (477L) — Colnect CSV filename parser, SHA-256 import history tracking, country inbox routing, and `run_colnect_inbox_mode`.
  - `database.rs` (257L) — `run_database_mode` and `run_stampworld_file_import`.
  - `scraping.rs` (478L) — `run_scraping_mode` (StampWorld / US1847 / Wikipedia orchestration).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 10. Tier 2 §5.1 — Modularize `src/native_pdf/albumeasy.rs` ([#220](https://github.com/amhbamhb/StampAlbumGen2/issues/220))

- **Commits:** `03ec6c06` (Step A: module split) + `072d86d9` (Step B: `InterpreterState` refactor) + `2929f0fd` (progress log) — pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`.
- **Diff Summary:** Replaced `src/native_pdf/albumeasy.rs` (4,915L) + `src/native_pdf/albumeasy_tests.rs` (1,807L) with `src/native_pdf/albumeasy/` (9 files, 7,155L total including relocated tests), eliminating the 1,800L monolithic `build_pages_with_config` function and its remaining `.unwrap()` call.
- **New Layout (`src/native_pdf/albumeasy/`):**
  - `mod.rs` (124L) — Public entry points (`render_file`, `render_file_with_config`, `validate_file_with_config`, `validate_with_config`, `render`, `render_with_config`, `build_or_render_with_config`), `convert::*` re-exports, and `#[cfg(test)] mod tests;`.
  - `convert.rs` (1,214L) — `.txt` → `.stampalbum` converter, `commented_test_source`, conversion report types, suggestions, and banner helpers.
  - `parser.rs` (596L) — `Command` AST, supported command registry, group macro expansion, and argument helpers.
  - `row_layout.rs` (1,265L) — `Item`, `Row`, `RowMode`, `ColumnModeState`, `StampImageOverload`, row assembly, and pagination flushing.
  - `interpreter/mod.rs` (453L) — `InterpreterState`, `StampSettingsSnapshot`, thin `build_pages_with_config` (~25L), command dispatch, and shared row/page/border helpers (`flush_current_row`, `push_blank_page`, `refresh_active_page_border_strokes`, `parse_page_border_args`, `is_page_start_command`).
  - `interpreter/preamble.rs` (451L) — `PreambleBuilder`, preamble command parsing, `PageSettings` assembly + native config overrides, and shared `parse_page_number_spec`.
  - `interpreter/page_cmds.rs` (420L) — Page start, border, border colour, page size, crop marks, columns, horizontal rules, native text blocks, paragraphs, and vspace/page-text handlers.
  - `interpreter/stamp_cmds.rs` (825L) — Row alignment, save/restore stamp settings, stamp colours, border styles, inner borders, image settings/policy/rotation/labels/side-labels, row start, `STAMP_ADD*`, headings, and deduplicated `build_stamp_captions` & `build_inner_border`.
  - `tests.rs` (1,807L) — Relocated from `src/native_pdf/albumeasy_tests.rs` via `git mv`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --lib --bins` (`292 passed`), all 43 `tests/native_pdf_*.rs` integration suites (`0 failed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 11. Tier 2 §5.2 — Modularize `src/album_globals/generator/` ([#221](https://github.com/amhbamhb/StampAlbumGen2/issues/221))

- **Commits:** `83202317` (Step A: pure subsystems + `helpers/` split) + `083fdfb6` (Step B: `PageGenerationContext` & unified stamp emit) + `0dae671d` (progress log) — pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`.
- **Diff Summary:** `14 files changed, 5,141 insertions(+), 4,983 deletions(-)` — reduced `src/album_globals/generator/mod.rs` from `4,402 → 116` lines and split `src/album_globals/generator/helpers.rs` (`1,223L`) into `helpers/` (4 files), eliminating the 1,383L `for_each_series` closure, deduplicating the 27-col Colnect SELECT, unifying `series_above`/`series_below` text-block emission, and unifying 3× verbatim `EmitContext` + style-marker + `emit_stamp_with_policy` blocks. Zero `.unwrap()` calls across all production files under `src/album_globals/generator/`.
- **New Layout (`src/album_globals/generator/`):**
  - `mod.rs` (116L) — Module declarations, public re-exports, thin entry points (`generate_album_output_conn`, `generate_album_output`, `list_series`, `for_each_series`), and `#[cfg(test)] mod layout_tests;`.
  - `dedupe.rs` (154L) — Deduplication fingerprint builder and audit-record helpers.
  - `stamp_text.rs` (1,106L) — Stamp text/caption formatting, field visibility resolution, and caption geometry helpers.
  - `sorting.rs` (236L) — Stamp and series ordering helpers (`sort_stamps_by_mode`, issue-date ordering).
  - `preview.rs` (936L) — Review UI live single-stamp preview rendering.
  - `helpers/mod.rs` (21L) — Thin re-export root preserving all `helpers::*` paths.
  - `helpers/templates.rs` (218L) — Row-start, diagnostic, and page-text-centre command templates.
  - `helpers/stamp_loader.rs` (655L, `git mv` from `helpers.rs`) — SQLite stamp/series queries + deduplicated 27-col Colnect SELECT (`COLNECT_META_SELECT_COLUMNS` + `row_to_stored_colnect_meta`).
  - `helpers/placeholders.rs` (301L) — Physical stamp size estimation and placeholder image generation.
  - `page_gen/mod.rs` (599L) — `PageGenerationContext`, `TextBlockBuckets`, `generate_album_output_conn_prepared`, US-album detection, output path resolution, computed-values advisory writer, output finalization, and dedupe audit writer.
  - `page_gen/series.rs` (629L) — `process_series`, pre-pass size/placeholder estimation, commemorative subset emission, row partitioning/widening, year-anchored standalone blocks, and unified `emit_series_anchored_blocks` (`series_above` + `series_below`).
  - `page_gen/row_emit.rs` (754L) — `emit_series_rows`, `prepare_series_header`, row-meta diagnostics, `emit_single_stamp`, `emit_us1847_stamp`, unified `emit_standard_stamp`, and row placeholder fallback.
  - Existing sibling modules preserved unchanged: `commemorative_layout.rs` (297L), `emit.rs` (565L), `layout.rs` (159L), `postprocess.rs` (230L), plus external test modules (`generator_tests.rs`, `emit_tests.rs`, `layout_tests.rs`, `postprocess_tests.rs`).
- **Integration Test Path Updates:** Updated `tests/album_stamp_img_integration_test.rs` and `tests/album_stamp_img_new_setting_usage.rs` to scan all non-test `.rs` files recursively under `src/album_globals/generator/` via `read_generator_production_sources()`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`292 passed`), all 24 generator integration test suites (`35 passed, 0 failed, 2 ignored`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 12. Tier 2 §5.3 — Modularize `src/stampworld/data_collector.rs` & `src/us1847/collector.rs` ([#222](https://github.com/amhbamhb/StampAlbumGen2/issues/222))

- **Commits:** `6ea91d8f` (Step A: `src/stampworld/data_collector/` + canonical HTML fixture tests + `parser.rs` unwrap cleanup) + `b2c00fb2` (Step B: `src/us1847/collector/`) + `63a1c8ce` (progress log) — pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`.
- **Diff Summary:** `15 files changed, 3,626 insertions(+), 3,348 deletions(-)` (including 413 lines of new unit tests). Zero `.unwrap()` calls across all production files in `src/stampworld/` and `src/us1847/`, and zero stray `println!`/`eprintln!` in `src/us1847/`.
- **New Layout — StampWorld (`src/stampworld/data_collector/`):**
  - `mod.rs` (427L) — Page-loop orchestrator, `CollectStampworldParams`, public re-exports (`RANGE_RE`, `DAY_MONTH_RE`, `YEAR_RANGE_RE`, `GROUP_URL_RE`, `collect_stampworld_data_with_fetcher`, `collect_stampworld_data`), and `#[cfg(test)] mod tests;`.
  - `slug_fallback.rs` (56L) — Deterministic 404 slug-variant URL generator with deduplicated encoder.
  - `row_extract.rs` (442L) — `LazyLock` selectors/regexes, block/header/table-column parsing, deduplicated `flatten_row_cells`, row image selection, year/date extraction, and deduplicated currency scan/normalization.
  - `range_expand.rs` (291L) — Grouped-range expansion (`detail_fetch` + `placeholders`) reusing `row_extract` and `persistence` helpers.
  - `image_download.rs` (93L) — Per-row image download and canonical filename normalization.
  - `persistence.rs` (379L) — DB path resolution, deduplicated `ensure_sw_catalog_code` (5× → 1), `insert_placeholder_and_record` (3× → 1), and `persist_stamp_row`.
  - `tests.rs` (359L) — Canonical StampWorld HTML fixture tests modeled on `Example-Stampworldwebpage.txt` (`group_box_48742`, `.table_header`, `.images_container`, `thead` icon alt columns, `tr.stamp_tr` rows, SQLite `catalog_code = 'sw'`) plus slug-fallback, currency, and DB-path unit tests.
  - Cleaned remaining 5 `Lazy::new(|| Regex::new(...).unwrap())` in `src/stampworld/parser.rs` to `std::sync::LazyLock` + `.expect(...)`.
- **New Layout — US1847 (`src/us1847/collector/`):**
  - `mod.rs` (274L) — `StampInfo`, `Us1847PageOptions`, `SeriesPageMeta` extraction, `process_1847us_page`, public re-export of `sync_us1847_to_stamps`, and `#[cfg(test)] mod tests;`.
  - `parsers.rs` (677L) — `LazyLock` selectors/regexes, year/glued-quantity helpers, deduplicated `default_stamp_image_url` (3× → 1), HTML table/section/line parsers (dropping deprecated no-op `parse_stamp_lists`).
  - `liberty.rs` (232L) — `extract_design_size` and `parse_liberty_issue_stamp` (replacing stray `println!`/`eprintln!` with `log::debug!`/`info!`/`error!`).
  - `db_sync.rs` (326L) — `insert_stamp_if_not_exists`, `download_stamp_images`, and `sync_us1847_to_stamps`.
  - `tests.rs` (314L) — Relocated from `src/us1847/collector_tests.rs` via `git mv` with new unit tests for `default_stamp_image_url`, ordinary/commemorative line parsing, and `extract_design_size`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`300 passed`), all 5 StampWorld integration suites (`data_collector`, `db_path_unit`, `e2e_collect_stampworld_db`, `fetcher_injection`, `test_stampworld_parsing` — `9 passed, 0 failed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 13. Tier 2 §5.4 — Modularize `src/native_pdf/album.rs` ([#223](https://github.com/amhbamhb/StampAlbumGen2/issues/223))

- **Commits:** `2aca0fca` (+ progress log `5f66f3fa`, pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`).
- **Diff Summary:** `16 files changed, 2,183 insertions(+), 1,815 deletions(-)` — replaced `src/native_pdf/album.rs` (`1,799L`) + `album_tests.rs` (`95L`) with shared `lexer.rs`, `numbering_pass.rs`, and `src/native_pdf/album/` (6 files). Repointed all 6 `src/native_pdf/albumeasy/*` cross-imports away from `album` to `lexer`, introduced `NativeAlbumBuilder` and named `NativeImageSpec` struct (replacing the 7-tuple), deduplicated `ensure_frame_style()` (4× → 1), and eliminated `unreachable!()`. Zero `.unwrap()` calls across all touched production files.
- **New Layout:**
  - `src/native_pdf/lexer.rs` (236L) — Shared `Argument`, `strip_comment`, `parse_command`, argument validators (`numbers`, `integer`, `number`, `boolean`, `words`, `unquoted`, `quoted`, `quoted_text`, `set_once`), and `save_stamp_settings`/`restore_stamp_settings`.
  - `src/native_pdf/numbering_pass.rs` (87L) — Post-pagination `apply_footer_numbering` and `same_bounds`.
  - `src/native_pdf/album/mod.rs` (79L) — Public `NativeAlbum` struct and entry points (`load`, `parse`, `write_pdf`, `write_pdf_with_config`), plus `#[cfg(test)] mod tests;`.
  - `src/native_pdf/album/builder.rs` (320L) — `NativeAlbumBuilder`, `NativeImageSpec`, `SavedStampSettings`, `ensure_frame_style`, `parse_source`, command dispatch, and `finish`.
  - `src/native_pdf/album/page_cmds.rs` (636L) — Document metadata, page size/margins/spacing/borders/crop-marks/decorative-border, titles, headers/footers/numbering, margin text, page background, and page/row/section break handlers.
  - `src/native_pdf/album/stamp_cmds.rs` (625L) — Stamp frame, text policy, save/restore, background/outline/inner-border/border-style, image policy/rotate, heading/footer-text, image/side labels, and `STAMP_IMAGE` handlers.
  - `src/native_pdf/album/render.rs` (151L) — `write_pdf_with_numbering` and `resolve_side_labels`.
  - `src/native_pdf/album/tests.rs` (126L) — Relocated from `src/native_pdf/album_tests.rs` via `git mv` + new unit tests for `lexer` comment stripping, escape parsing, and save/restore invariants.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`302 passed`), all 43 `tests/native_pdf_*.rs` integration suites (`0 failed`; `tests/fixtures/` restored cleanly), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 14. Tier 2 §5.5a — Album Pipeline Cleanups ([#224](https://github.com/amhbamhb/StampAlbumGen2/issues/224))

- **Commits:** `728811ac` (`album_globals::pdf_runner`) + `4b571a3f` (`album_utils::globals/`) + `760d57d9` (`external_album/`, `Fixes #224`) + `a9a53489` (progress log) — pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`.
- **Diff Summary:** `15 files changed, 3,375 insertions(+), 3,450 deletions(-)` (**net `-75` lines**, including `-214` lines in `album_utils/globals/` via deduplication). Zero `.unwrap()` calls across all touched production files.
- **New Layout — `src/album_globals/`:**
  - `mod.rs` (180L, down from 629L) — Thin module root preserving all public and `#[cfg(test)]` re-exports.
  - `pdf_runner.rs` (449L) — `PDF_DX_LOGGING_ENABLED`, `GeneratedAlbumArtifacts`, `wait_for_generated_pdf*`, `albumeasy_diagnostics`, `albumeasy_reported_error`, `maybe_generate_album_pdf_with_settings`, and `generated_artifacts_from_path`.
- **New Layout — `src/album_utils/globals/`:**
  - `mod.rs` (430L, down from 1,469L) — `build_album_metadata_header`, `write_globals`, `build_header_title_body`, `pub use wikipedia_section::balance_pages;`, and `#[cfg(test)] mod tests;`.
  - `cover_page.rs` (223L) — `cover_image_reference`, `emit_cover_page`, and deduplicated `emit_fallback_cover_title`.
  - `wikipedia_section.rs` (602L) — `init_force_metrics_runlog`, `add_wikipedia_section`, `emit_optional_wiki_metrics`, `parse_content_into_sections`, `create_balanced_pages` delegating to `create_greedy_pages`, `balance_pages`, and deduplicated `WIKI_PAGE_PAGINATION_SUMMARY` log emission.
  - `tests.rs` (12L) — Relocated from `src/album_utils/globals_tests.rs` via `git mv`.
- **New Layout — `src/external_album/`:**
  - `mod.rs` (78L, down from 1,522L) — Public DTOs, `Result`, `err`, `json`, and public/`pub(crate)` re-exports alongside existing `parser.rs`, `reflow.rs`, and `reflow_tests.rs`.
  - `fs_assets.rs` (357L) — Slug validation, Windows reserved-name checks, portable paths, symlink guards, inventory hashing, and uploaded-asset copying.
  - `db.rs` (501L) — SQLite schema/migrations, album/page persistence, source/layout/upload digest verification, and render-state transitions.
  - `render.rs` (221L) — `NATIVE_PDF_RENDERER_MARKER`, `Rendered`, `render_pair`, PDF validation, and renderer invocation.
  - `workflow.rs` (493L) — `inspect`, `import_album`, `retry_album`, `approve_album`, `edit_page`, `export_layout`, and `generate_artifacts`.
- **Integration Test Path Updates:** Updated hardcoded `src/album_utils/globals.rs` source-reading paths in `tests/album_stamp_img_integration_test.rs` and `tests/album_stamp_img_new_setting_usage.rs` to `src/album_utils/globals/mod.rs`.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`302 passed`), `tests/album_stamp_img_integration_test.rs` (`5 passed`), `tests/album_stamp_img_new_setting_usage.rs` (`4 passed`), `tests/album_text_blocks_e2e.rs` (`2 passed`), `tests/external_album_backend.rs` (`24 passed, 3 ignored`), `tests/flag_pipeline.rs` (`1 passed`), `node --test tests/review_ui_external_album.test.cjs` (`6 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 15. Tier 2 §5.5b — Infrastructure & Shared Crate Cleanups ([#225](https://github.com/amhbamhb/StampAlbumGen2/issues/225)) — Tier 2 Complete (5/5)

- **Commits:** `ca826359` (`crates/stamp_album_db/`) + `5bc21fca` (`src/setup/`) + `89d34b57` (`src/flagdb/`, `Fixes #225`) + `d6a9ea44` (progress log) — pushed to `origin/refactor/issue-212-tier0-dead-code-cleanup`.
- **Diff Summary:** `19 files changed, 2,816 insertions(+), 3,116 deletions(-)` (**net `-300` lines**: `-225L` in `stamp_album_db`, `-8L` in `setup`, `-67L` in `flagdb`). Zero `.unwrap()` calls across all touched production files.
- **New Layout — `crates/stamp_album_db/src/`:**
  - `lib.rs` (12L, down from 1,213L) — Thin crate root re-exporting all public APIs.
  - `models.rs` (82L) — `StampInsert`, `StampStub`, `StampCountrySeriesRow`.
  - `insert.rs` (473L) — `insert_stamp_from_struct`, legacy 26-arg `insert_stamp` now delegating cleanly to `insert_stamp_from_struct` (~330L deduplicated), `load_existing_stamp`, and URL/image predicates.
  - `queries.rs` (98L) — `get_stamps_by_series`, `get_all_series`, `get_stamps_by_country_series`.
  - `sorting.rs` (73L) — `leading_int_and_suffix`, `sort_stampstubs_inplace`.
  - `migrations.rs` (250L) — `init_db`, `migrate_stamps_table`, `migrate_fix_block_metadata`.
- **New Layout — `src/setup/`:**
  - `mod.rs` (82L, down from 994L) — `SetupError`, `get_operating_system_type`, `validate_os`, public & `#[cfg(test)]` re-exports, and `#[cfg(test)] mod tests;`.
  - `logging.rs` (106L) — `setup_logging`, `startup_probe_path`, `write_startup_probe`, `write_startup_probe_snapshot`.
  - `runtime_root.rs` (92L) — Deduplicated ancestor runtime-root search, `looks_like_runtime_root`, `find_runtime_root_from`, `align_process_working_dir_to_runtime_layout`.
  - `desktop_linux.rs` (430L) — Linux `.desktop` launcher, icon installation, GIO trust marking, cache refresh, install/uninstall flows.
  - `desktop_windows.rs` (155L) — Windows `.lnk` shortcuts and deduplicated `query_windows_special_folder`.
  - `first_run.rs` (121L) — `FirstRunDecision`, `first_run_decision`, `ensure_first_run_installation` (preserving Linux and `#[cfg(feature = "rfd")]` picker branches), `copy_first_run_executable`.
  - `tests.rs` (139L) — Relocated from `src/setup_tests.rs` via `git mv`.
- **New Layout — `src/flagdb/`:**
  - `mod.rs` (153L, down from 910L) — ISO country map (`std::sync::LazyLock`), override loading, region fallback, flag asset wrappers, and re-exports alongside existing `assets.rs`, `countries.rs`, and `tests.rs`.
  - `coat_of_arms.rs` (400L) — `ensure_coat_of_arms`, `ensure_coat_of_arms_with_fetcher`, `copy_coa_for_album`.
  - `svg_raster.rs` (196L) — Deduplicated `write_placeholder_png` (3× → 1), `compute_svg_render_dims` (2× → 1), and `try_rasterize_svg_to_png`.
  - `nexperts.rs` (94L) — `cache_country_info`, `extract_country_name_from_nexperts_html`, and deduplicated `extract_nexperts_asset_url` (4× → 1).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`302 passed`), `cargo test -p stamp_album_db` (`4 passed`), `tests/{e2e_collect_stampworld_db,embedded_flags,flag_pipeline,flagdb,stamp_flags_dir_lookup}.rs` (`9 passed`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 16. Tier 3 §6.1a — HTTP Security Headers, `review_common.js` Deduplication & UI Speedups ([#226](https://github.com/amhbamhb/StampAlbumGen2/issues/226))

- **Commits:** `39bb8188` + `969d9fc4` (`render()` variable placement fix + full VM boot/render test) — committed locally on `refactor/issue-212-tier0-dead-code-cleanup`, ready to push.
- **Diff Summary:** `17 files changed, 1,202 insertions(+), 978 deletions(-)` (including 202L of new JS unit tests). Zero `.unwrap()` calls across all touched production files.
- **Security Hardening (Rust HTTP Layer):**
  - Added `REVIEW_UI_HTML_CSP`, `with_security_headers`, `with_html_security_headers`, `respond_secure`, and `respond_html_secure` in `src/review_ui/http_handlers/shared.rs`.
  - Routed **100%** of Review UI `request.respond(...)` calls across all 8 handler modules (`http_handlers/{shared,bootstrap,review,matcher,db_admin,pdf_convert}.rs`, `external_album_api.rs`, `text_blocks_api.rs`) through `respond_secure` / `respond_html_secure` — guaranteeing `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, and `Referrer-Policy: no-referrer` on every response, plus incremental `Content-Security-Policy` on all HTML routes (`/`, `/release-notes`).
  - Added `review_ui_responses_emit_security_headers_and_html_csp` live loopback HTTP test in `src/review_ui/http_handlers/tests.rs`.
- **Shared Client Module (`src/review_ui/views/review_common.js`, 429L):**
  - Extracted duplicated helpers from `bootstrap.js` (`1,477L → 1,239L`, `-238L`) and `compare.js` (`7,187L → 7,037L`, `-150L`):
    - `copyTextToClipboard` (also removed a 3rd duplicate in `copyReviewStampWorldCommand`).
    - Pure-DOM `reviewEnsureCopyableAlertDialog` / `reviewShowCopyableAlert` (eliminated 2 `innerHTML` sinks via `createElement` + `textContent`).
    - `reviewFetchBackendHealth` + `createBackendHealthMonitor` (pauses background-tab health fetches and rechecks immediately on tab focus / `online`).
    - `createRuntimeLogController` (visibility-aware polling: clears `setInterval` when the log drawer is collapsed or browser tab is hidden, fetches immediately when opened/focused).
    - Deduplicated verbatim 124-line Site Accounts dialog (`readSiteAccountResponse`, `loadAccountAuthStatus`, `openSiteAccountsDialog`, `closeSiteAccountsDialog`, `submitSiteAccounts`).
- **Review UI Performance (`src/review_ui/views/compare.js`):**
  - Added `WeakMap` search text caches (`leftSearchTextCache`, `rightSearchTextCache`, with invalidation on in-place match mutation) and 80ms search input debouncing (`onLeftSearchInput`, `onRightSearchInput`, flushed immediately on Back/Forward step).
  - Cached pre-sorted right candidates (`getSortedRightAll()`) keyed by `(rightAll, rightAll.length, sortMode)` and eliminated 3× redundant `availableCandidatesForCurrentLeft()` calls inside `render()`.
  - Skipped redundant `innerHTML` rebuilds for `leftActionBanner`, `leftPanel`, and `rightPanel` when rendered markup is unchanged (prevents image/table re-parse flicker while browsing/searching candidates).
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`303 passed`), `node --check` / `vm.Script` on all 9 Review UI `.js` files, `node --test tests/*.test.cjs` (`23 passed`, including full `compare.js` VM boot & `render()` test in `tests/review_ui_common.test.cjs`), Windows `x86_64-pc-windows-gnu --features rfd` build check.

---

### 17. Tier 3 §6.1b — Rust Offload (Catalog Registry & Sort Keys) & `compare.js` Controller Extraction ([#227](https://github.com/amhbamhb/StampAlbumGen2/issues/227))

- **Commit:** `7ff1fd4a` (`Fixes #227`) — committed locally on `refactor/issue-212-tier0-dead-code-cleanup`, ready to push alongside §6.1a (#226).
- **Diff Summary:** `17 files changed, 4,342 insertions(+), 4,021 deletions(-)` (`compare.js` reduced from `7,037L → 3,412L`, **`-3,625 lines` / `-51.5%`**). Zero `.unwrap()` calls across all touched production files.
- **Rust-First Offload (`AGENTS.md` §12):**
  - Added `CatalogFamilyOption`, `default_catalog_family_options()` (canonical 68-entry catalog table), `parse_configured_catalog_family_options()`, `build_catalog_family_registry()`, `sort_sg_text()`, `parse_issue_day_value()`, and `infer_initial_catalog_code()` to `src/catalog.rs` (+ unit tests in `src/catalog_tests.rs`).
  - Added `catalog_family_registry` and `inferred_initial_catalog_code` to `MatcherPayload` (populated in `src/review_ui.rs::build_matcher_payload`) and precomputed `sort_sg_text` + `sort_issue_day` on `LeftStamp` and `RightCandidate` (populated in `src/review_ui/matcher_service/queries.rs`), removing hardcoded 68-entry catalog data from JS and avoiding repeated regex sort-key normalization during UI sorting.
- **Split `src/review_ui/views/compare.js` (`7,037L → 3,412L`) into 6 Dedicated Controllers (Embedded by `compare.rs`):**
  - `src/review_ui/views/compare_stampworld.js` (326L) — StampWorld pull runner, polling, country folder open, and file import.
  - `src/review_ui/views/compare_left_editor.js` (1,044L) — Add Candidate dialog & Tabbed Base Stamp Editor modal with live preview and print toggles.
  - `src/review_ui/views/compare_convert.js` (503L) — PDF Action Log & Convert-to-`.stampalbum` preview/validation modal.
  - `src/review_ui/views/compare_colnect_import.js` (265L) — Colnect inbox import, file picker copy, and candidate refresh.
  - `src/review_ui/views/compare_stamp_style.js` (1,027L) — Per-Stamp Native PDF Style modal (UI-07).
  - `src/review_ui/views/compare_db_admin.js` (419L) — Optional Database Update & Auto-Backup/Restore modal (DB-01).
  - Wrapped screen startup into `initCompareScreen()` invoked at the end of `compare.rs`'s concatenated `<script>` after all 6 controllers evaluate their top-level declarations, eliminating TDZ ordering hazards.
- **Verification:** `./format-and-check.sh`, `cargo clippy --all-targets -- -D warnings` (`0 warnings`), `cargo test --workspace --lib --bins` (`306 passed`), `node --check` / `vm.Script` on all 15 Review UI `.js` files, `node --test tests/*.test.cjs` (`23 passed`, expanded full 12-script VM boot/`render()`/offload/controller suite in `tests/review_ui_common.test.cjs` and updated `tests/review_ui_stampworld_credentials.test.cjs`), Windows `x86_64-pc-windows-gnu --features rfd` build check.
