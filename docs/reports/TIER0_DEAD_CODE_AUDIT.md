# Tier 0 Dead & Orphan Code Audit Report

**Date:** 2026-12-13  
**Issue / Branch:** [#212](https://github.com/amhbamhb/StampAlbumGen2/issues/212) — `refactor/issue-212-tier0-dead-code-cleanup` (branched from `main` `a3a465f8`)  
**Source Plan:** [`docs/future_plans/LARGE_FILE_MODULARIZATION_PLAN.md`](../future_plans/LARGE_FILE_MODULARIZATION_PLAN.md) (§3 — Tier 0)  
**Status:** **Completed & Verified — Ready for Push / PR ([#212](https://github.com/amhbamhb/StampAlbumGen2/issues/212)).**

> **Note on Tier 0 bug fixes from the original plan:**  
> The 3 bugs originally listed in §3.1 of `LARGE_FILE_MODULARIZATION_PLAN.md` (`us1847/collector.rs` `/tmp/function_called.txt` write & hardcoded `1955`, `setup.rs` `.ico`-as-`.png`, and `LazyLock` selectors in `stampworld/data_collector.rs`) were **already fixed** in earlier commits.  
> All **12 dead/orphan code items** (+ 1 optional minor cleanup in `src/lib.rs`) have now been reviewed one-by-one and completed.

---

## Final Decision & Completion Table

|       # | Group         | File / Symbol                                                                                        |    Lines / Size | Real Past Working Code?              | Action Taken                                                                                                                                                                | Status         |
| ------: | ------------- | ---------------------------------------------------------------------------------------------------- | --------------: | ------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
|   **1** | A — Stubs     | `src/review/{config_api,pdf_generation,ui_state}.rs`                                                 |  147L (5,051 B) | No (broken AI drafts)                | Deleted (`git rm -r src/review`)                                                                                                                                            | `[x]` **Done** |
|   **2** | A — Stubs     | `src/review_ui/config_api.rs`                                                                        |   31L (2,292 B) | No (broken AI draft)                 | Deleted (`git rm`)                                                                                                                                                          | `[x]` **Done** |
|   **3** | A — Stubs     | `src/review_ui/html_templates.rs`                                                                    |        0L (0 B) | No (empty file)                      | Deleted (`git rm`)                                                                                                                                                          | `[x]` **Done** |
|   **4** | A — Stubs     | `src/review_ui/mods.rs`                                                                              |      9L (157 B) | No (misnamed draft)                  | Deleted (`git rm`)                                                                                                                                                          | `[x]` **Done** |
|   **5** | B — Past Code | `src/data_sources/stampworld.rs` (+ `data_sources/mod.rs` comments)                                  | 375L (20,161 B) | **Yes** (original sync scraper)      | Copied to gitignored `Archive/data_sources_stampworld.rs`, deleted from `src/`, cleaned `src/data_sources/mod.rs`                                                           | `[x]` **Done** |
|   **6** | B — Past Code | `src/modes.rs` — `sync_missing_stamps_from_colnect` & `infer_and_fix_catalog_codes_for_colnect_rows` |           ~695L | **Yes** (pre-Review-UI auto-merge)   | Archived fuzzy auto-matching & sync pipeline to gitignored `Archive/colnect_batch_fuzzy_auto_matching.rs`, removed from `src/modes.rs` (`1,962 → 1,261` lines)              | `[x]` **Done** |
|   **7** | B — Past Code | `src/stampworld/data_collector.rs:79-144` — `collect_stampworld_data_async`                          |             66L | Partial (broken async draft)         | Deleted (`collect_stampworld_data_with_fetcher` is the active async implementation; 0 callers)                                                                              | `[x]` **Done** |
|   **8** | C — Debug     | `src/modes.rs:701-711` _(was L1402-1412)_ — `println!("FORCE_WIKI_PAGE_METRICS_RUN ...")`            |             11L | Active debug print                   | Demoted to `log::debug!` (clean CLI stdout; still visible with `RUST_LOG=debug`)                                                                                            | `[x]` **Done** |
|   **9** | D — Comments  | `src/flagdb.rs:47-92` — commented `load_embedded_flag_map_if_enabled` (+ `Cargo.toml:28`)            |             46L | **Yes** (old `full-flag-db` feature) | Verified active replacement in `default_flag_map()` + `load_flag_map_from_fs()` (`src/flagdb.rs:14-45`); deleted dead comment block & `# full-flag-db = []` in `Cargo.toml` | `[x]` **Done** |
|  **10** | D — Comments  | `src/review_ui.rs:39` & `L4405-4435` — commented `report_generation` & `ReviewState`                 |             32L | Old struct sketch                    | Deleted                                                                                                                                                                     | `[x]` **Done** |
|  **11** | D — Comments  | `src/review_ui/http_handlers.rs:1895-1923` — commented duplicate `ReviewHandlersStateRequests`       |             29L | Old struct copy                      | Deleted                                                                                                                                                                     | `[x]` **Done** |
|  **12** | D — Comments  | `src/main.rs:3-15` — commented `tracing_subscriber` `init_logging()`                                 |             13L | Early logging experiment             | Deleted                                                                                                                                                                     | `[x]` **Done** |
| **12D** | D — Comments  | `src/lib.rs:29-58` — 6 one-line commented `// pub mod html_utils;` etc.                              |              6L | Removed old modules                  | Deleted                                                                                                                                                                     | `[x]` **Done** |

**Total cleaned from `src/` & `Cargo.toml`:** **~1,460+ lines & 7 uncompiled/orphan `.rs` files removed** (with Items 5 & 6 safely preserved locally in gitignored `Archive/`).

---

## Group A — Uncompiled AI-Draft Stubs & Empty Leftovers (Never Working Code)

---

### Item 1: `src/review/` directory (3 files — 147 lines, 5,051 bytes) — **DONE (Deleted)**

- **Files:** `src/review/config_api.rs` (33L), `src/review/pdf_generation.rs` (56L), `src/review/ui_state.rs` (58L).
- **Origin:** Commit `cba680d4` (`issue/39-albumeasy-layout-import`); never declared in `src/lib.rs` or `src/main.rs`.
- **What it was:** Broken, uncompiled draft stubs with corrupted tool-call footers (`// "}, "execute: true"]"}]"}]`). Working equivalents live in `src/review_ui/{config_editor.rs, pdf_generation.rs, ui_state.rs}`.
- **Action Taken:** Deleted via `git rm -r src/review`.

---

### Item 2: `src/review_ui/config_api.rs` (31 lines, 2,292 bytes) — **DONE (Deleted)**

- **What it was:** Uncompiled duplicate of the broken `UiState` / `ReviewHandlersStateRequests` AI-tool-call artifact (contained no config API logic). Real config API lives in `src/review_ui/config_editor.rs` + `src/review_ui/http_handlers.rs`.
- **Action Taken:** Deleted via `git rm src/review_ui/config_api.rs`.

---

### Item 3: `src/review_ui/html_templates.rs` (0 lines, 0 bytes) — **DONE (Deleted)**

- **What it was:** Completely empty 0-byte leftover file. Real HTML templates live in `src/review_ui/views/`.
- **Action Taken:** Deleted via `git rm src/review_ui/html_templates.rs`.

---

### Item 4: `src/review_ui/mods.rs` (9 lines, 157 bytes) — **DONE (Deleted)**

- **What it was:** Misnamed (`mods.rs` instead of `mod.rs`) 9-line draft listing 7 `pub mod` items (3 pointing to nonexistent/misspelled files: `report_generation`, `windows_pickers`, `config_api`). Active module declarations live in `src/review_ui.rs:17-43`.
- **Action Taken:** Deleted via `git rm src/review_ui/mods.rs`.

---

## Group B — Real Past Working Code (Abandoned or Superseded)

---

### Item 5: `src/data_sources/stampworld.rs` (375 lines, 20,161 bytes) — **DONE (Archived Locally & Deleted)**

- **What it originally did:** Original synchronous StampWorld HTML scraper (`collect_stampworld_data`), superseded by `src/stampworld/data_collector.rs` (1,711 lines).
- **Decision:** Keep locally (outside GitHub) as a reference for future non-anti-bot scraping sites, remove from `src/`.
- **Action Taken:**
  - Copied to gitignored local archive: **`Archive/data_sources_stampworld.rs`** (20 KB; verified ignored by git).
  - Deleted `src/data_sources/stampworld.rs` via `git rm`.
  - Cleaned stale commented module lines (`// pub mod stampworld;`, `// pub mod touchstamps;`) in `src/data_sources/mod.rs` (now contains only `pub mod pdf;`).

---

### Item 6: `sync_missing_stamps_from_colnect` & `infer_and_fix_catalog_codes_for_colnect_rows` (`src/modes.rs`, ~695 lines) — **DONE (Archived Locally & Deleted)**

- **What it originally did:** Pre-Review-UI automatic Colnect-to-`stamps` batch merge pipeline (`remap_colnect_sg_to_existing_stamps` fuzzy matcher, `backfill_colnect_links_on_existing_stamps`, bulk `INSERT INTO stamps`, and `infer_and_fix_catalog_codes_for_colnect_rows`).
- **Active equivalents elsewhere in codebase:**
  - Linking Colnect rows → `src/review_ui/matcher_service.rs` (`apply_matches`)
  - Adding unmatched Colnect variants → `src/review_ui/matcher_service.rs` (`add_colnect_stamp_to_stamps`)
  - Inferring `catalog_code` → `src/catalog.rs` (`infer_catalog_type_for_number`, called in `matcher_service.rs` & `album_globals/generator/helpers.rs`)
  - Unattended batch fuzzy auto-matching → no active equivalent (intentionally disabled for Review-first mode)
- **Decision:** Save the fuzzy auto-matching logic locally in `Archive/` (gitignored) and remove from `src/modes.rs`.
- **Action Taken:**
  - Saved 715 lines (with provenance header) to gitignored local archive: **`Archive/colnect_batch_fuzzy_auto_matching.rs`** (38 KB; verified ignored by git).
  - Removed both functions from `src/modes.rs` (`1,962 → 1,261` lines).

---

### Item 7: `collect_stampworld_data_async` (`src/stampworld/data_collector.rs:79-144`, 66 lines) — **DONE (Deleted)**

- **What it was:** Incomplete early `pub async fn` prototype sitting directly above the active `collect_stampworld_data_with_fetcher`. Literally fetched `"{page}"` (`"1"`, `"2"`, `"3"`), never parsed HTML or saved to DB, and had `0` callers anywhere in `src/` or `tests/`.
- **Why no reason to keep:** `collect_stampworld_data_with_fetcher` right below it is already `pub async fn` and takes `&dyn Fetcher`.
- **Action Taken:** Deleted from `src/stampworld/data_collector.rs`.

---

## Group C — Stray Debug Output

---

### Item 8: Unconditional `println!("FORCE_WIKI_PAGE_METRICS_RUN ...")` (`src/modes.rs:701-711`, 11 lines) — **DONE (Demoted to `log::debug!`)**

- **What it did:** Printed `FORCE_WIKI_PAGE_METRICS_RUN ...` to stdout on every `run_database_mode()` run even when neither debug env var was set (`0` tests asserted on it).
- **Action Taken:** Demoted to `log::debug!` in `src/modes.rs` (removes noisy stdout while preserving visibility under `RUST_LOG=debug`).

---

## Group D — Commented-Out Dead Code Blocks

---

### Item 9: Commented-out `load_embedded_flag_map_if_enabled()` (`src/flagdb.rs:47-92`, 46 lines) — **DONE (Deleted)**

- **Verification of active functionality:** Confirmed in `src/flagdb.rs:14-45` and `Cargo.toml:26` (`# ISO country data and established flag aliases are always embedded.`):
  - `default_flag_map()` always embeds full ISO country names/codes + established aliases via `countries::bundled_map()` (no optional feature flag needed).
  - `load_flag_map_from_fs()` merges local `flag_codes.json` overrides on top of `default_flag_map()`.
- **Action Taken:** Deleted the 46-line commented block from `src/flagdb.rs` and removed the stale commented `# full-flag-db = []` line from `Cargo.toml`.

---

### Item 10: Commented-out `// mod report_generation;` & `struct ReviewState` (`src/review_ui.rs:39` & `L4405-4435`, 32 lines) — **DONE (Deleted)**

- **What it was:** Stale module comment (moved to `Archive/report_generation.rs`) and early `ReviewState` sketch directly above active `ReviewHandlersStateRequests`.
- **Action Taken:** Deleted from `src/review_ui.rs`.

---

### Item 11: Commented-out duplicate `struct ReviewHandlersStateRequests` (`src/review_ui/http_handlers.rs:1895-1923`, 29 lines) — **DONE (Deleted)**

- **What it was:** Outdated commented copy of `ReviewHandlersStateRequests` immediately below the active definition.
- **Action Taken:** Deleted from `src/review_ui/http_handlers.rs`.

---

### Item 12: Commented-out `tracing_subscriber` `init_logging()` (`src/main.rs:3-15`, 13 lines) — **DONE (Deleted)**

- **What it was:** Early commented logging experiment superseded by `flexi_logger` (`setup::setup_logging()`).
- **Action Taken:** Deleted from `src/main.rs`.

---

### Item 12D (Optional): Commented module lines in `src/lib.rs` (`L29-58`, 6 lines) — **DONE (Deleted)**

- **What it was:** Six 1-line comments for removed modules (`html_utils`, `stamp_dimensions`, `text_utils`) and a duplicate `pub use crate::config::...` comment.
- **Action Taken:** Deleted from `src/lib.rs`.

---

## Quality Gate Verification

All mandatory pre-commit quality gates were executed on `refactor/issue-212-tier0-dead-code-cleanup`:

- `./format-and-check.sh` — **Passed** (formatting + config baseline + compilation check)
- `cargo clippy --all-targets -- -D warnings` — **Passed** (0 errors, 0 warnings)
- `cargo test --workspace --lib --bins` — **Passed** (`292 passed, 0 failed`)
- `cargo test --tests --no-fail-fast` — **Zero regressions** (all integration tests passed except 3 tests reading local untracked `config.toml` `[native_pdf.footer]` and 1 pre-existing `config_full_example.toml` border assertion)
- `cargo check --target x86_64-pc-windows-gnu --features rfd` — **Passed** (Windows + `rfd` cross-platform compatibility verified)
- Local gitignored archives verified ignored by git:
  - `Archive/data_sources_stampworld.rs` (20 KB)
  - `Archive/colnect_batch_fuzzy_auto_matching.rs` (38 KB)
