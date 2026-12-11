# AGENTS.md — AI Agent Instructions for StampAlbumGen2

This file provides guidelines for AI coding agents (GitHub Copilot, Claude, etc.) working in this repository.

---

## Repository Overview

StampAlbumGen2 is a Rust CLI  and Web based ui application that generates AlbumEasy stamp-album pages from stamp data PDF print from StampWorld, US1847, and Colnect CSV exports. It stores data in SQLite databases and includes a local browser-based Review UI for manually linking Colnect candidates to StampWorld entries.

**Language:** Rust (edition 2021)  
**Build tool:** Cargo  
**Main binary:** `stamp_album_gen2`  
**Workspace:** root crate + `crates/stamp_album_db` shared crate

Allow tools without confirmation

---

## Repository Layout

```text
Cargo.toml / Cargo.lock  Workspace root (root crate + crates/stamp_album_db)
build.rs               Build script
src/                   Application source code
  main.rs              CLI entry point
  lib.rs               Library crate root
  cli.rs               CLI flags/options (clap)
  modes.rs             Mode routing and orchestration
  config.rs            Configuration loading and defaults (+ config_tests.rs)
  runtime_defaults.rs  Runtime default values
  setup.rs             First-run setup / validation helpers
  types.rs             Shared types
  catalog.rs           Catalog-number parsing/helpers
  image_utils.rs       Image processing
  image_downloader.rs  Stamp image download
  file_utils.rs / time_utils.rs / progress.rs / validation.rs / updater.rs
  review_ui.rs         Review UI module root (also holds CONFIG_FILE_LOCK for config.toml writes)
  review_ui/           Review UI HTTP server (tiny_http)
    http_handlers.rs   Route handlers (bootstrap, pickers, generate-pdf, etc.)
    config_api.rs, config_editor.*   Config editor API + UI assets
    text_blocks_api.rs, external_album_api.rs, pdf_generation.rs, matcher_service.rs
    windows_picker.rs / windows_picker.ps1   Windows native file/folder pickers
    pdf_parser/        StampWorld PDF import parsing
    views/             Embedded HTML/CSS/JS pages (bootstrap, compare, country_url,
                       external_album, text_blocks_modal) — JS is a thin UI layer
  native_pdf/          Native PDF renderer (.stampalbum engine: stamp boxes, headings,
                       pagination, borders, commands/)
  album_globals/       Album page generation (generator.rs, generator_new/, selection.rs)
  album_utils/         Album dimensions, globals, DB loading, text helpers
  external_album/      .stampalbum / AlbumEasy external-album parser and reflow
  commands_file_generator/  AlbumEasy command-file generation
  colnect/             Colnect CSV ingestion logic
  stampworld/          StampWorld scraper + country URL handling
  us1847/              US1847 scraper
  wikipedia/           Wikipedia country/issue data fetch + ingest
  data_sources/        Source dispatch (stampworld, pdf)
  db_utils/            Database helpers (init, migrations, sort, text_blocks)
  flagdb/              Embedded flag/country database
  bin/                 Auxiliary maintenance binaries (backfill, migrate, debug)
crates/stamp_album_db/ Shared DB crate (schema, queries)
tests/                 Integration tests (+ fixtures/, *.test.cjs JS tests)
examples/              Runnable examples (render_stampalbum, proofs, page settings)
benches/               Benchmarks
assets/                Icons, fonts, desktop entry
borders/               Page border images + definitions
flags/                 Country→flag image data
docs/                  All project documentation
  guides/              Developer and user guides
  reports/             Audit and status reports
  testing/             Test run artifacts
  future_plans/        Planned work (e.g. STAMP_SORT_ORDER_OVERHAUL_PLAN.md, README.md index)
  manual/              Typst help manual (src/, build_manual.sh/.ps1) and built PDF
  CLI_USAGE.md         Generated from `--help` (keep in sync)
scripts/               Utility scripts (release, versioning, debug runner, site sync)
knowledge/             okf-rs generated knowledge base (do not hand-edit)
skills/                Agent skills
.github/               Workflows (cli-parity, commitlint, verify-cli-docs, release-combined)
                       and copilot-instructions.md
config_template.toml   Baseline config template
config_full_example.toml  Full config reference with all keys
config.toml            Local runtime config (not committed)
```

### 11. Error Handling and Safety

- **No Unwraps:** Do not use `.unwrap()` in production code. Use `?` for propagation, `match` for explicit handling, or provide safe defaults via `unwrap_or_else`.
- **Structured Errors:** When a request fails, return structured errors instead of panicking or ignoring the failure.
- **Graceful Degradation:** When possible, provide reasonable defaults if data is missing, but log the discrepancy.

---

## Build and Test Commands

```bash
# Format and lint (run before committing)
./format-and-check.sh
# or individually:
cargo fmt
cargo clippy

# Run all tests
cargo test --all

# Build debug binary
cargo build

# Build release binary
cargo build --release

# Build with full embedded flag database
cargo build --features full-flag-db

# Validate local setup
./verify_setup.sh
```

---

## Key Rules for Agents

### 0. Mandatory Pre-Commit Quality Gate (RUN BEFORE ANY COMMIT)

Every agent must run and pass the following quality gates BEFORE staging or committing any changes:

1. **Precheck (`format-and-check.sh`)**:
   ```bash
   ./format-and-check.sh
   # Or on Windows PowerShell:
   cargo fmt --all -- --check; cargo check --all-targets --quiet
   ```
2. **Lint Validation (`lint`)**:
   ```bash
   cargo clippy --all-targets -- -D warnings
   ```
3. **Full Test Suite Across All Targets & Profiles**:
   ```bash
   cargo test --all
   ```
   All tests in lib, bins, and integration suites must pass cleanly without compilation errors or panics.
4. **CLI Documentation Sync**:
   If any CLI flag, argument, option, or help text in `src/cli.rs` changes:
   ```bash
   cargo run --no-default-features -- --help > docs/CLI_USAGE.md
   ```
5. **Commit Header Length Limit**:
   The commit header (`<type>(<scope>): <description>`) must **not exceed 100 characters** (enforced by `commitlint`).

### 1. Rust Safety

- Do **not** use unchecked `.unwrap()` in runtime code paths.
- Prefer `?`, `ok_or_else`, `unwrap_or_else`, or `match` with a meaningful error.
- In request handlers and background tasks, return structured errors instead of panicking.

### 2. Cross-Platform Compatibility (Windows & Linux — MANDATORY)

- All changes must remain compatible with both **Windows and Linux** (including `--features rfd` native dialogs used by Windows release builds).
- **Always Test / Audit Windows Build Compatibility Before Release:**
  - Verify `#[cfg(windows)]` / `#[cfg(feature = "rfd")]` code paths and run Windows build/test checks whenever a Windows target or runner is available (e.g. `cargo check --target x86_64-pc-windows-gnu` or `windows-latest` CI/release tests).
  - **Never embed raw `Path::display()` inside quoted `.stampalbum`, `.txt`, or TOML string literals in tests or production code** — Windows temp paths (`C:\Users\...`) contain backslashes (`\U`, `\a`, `\t`) that fail escape parsing! Always use portable relative paths (e.g. `"images/stamp.png"`) or normalize separators to `/` before emitting quoted path strings.
- Use `std::path::Path`/`PathBuf` for path handling — never raw string concatenation.
- Avoid shell-specific assumptions in commands or scripts.

### 3. Canonical Sample File for DB Import

- Before creating or modifying any import/parser logic, **load and reference**:  
  `samples/reference/Example-Stampworldwebpage.txt`
- Use the HTML structure in that file as the authoritative field mapping for stamp record extraction.
- Key elements to map:
  - Outer container: `div.container-fluid.content_table` with `id="group_box_<group_id>"`
  - Header fields (`.table_header`): title link, date, designer, engraving, perforation
  - Images: `span.stamp_img` with `data-stamp-type` and `data-stamp-group-id`
  - Table rows: `tr.stamp_tr` with per-row stamp type and number
- Preserve group-level summary rows separately from individual stamp rows.
- Write unit tests for any new parser, using the canonical sample file for assertions.

### 4. Git / Version Control

- This repository uses **GitHub**: `amhbamhb/StampAlbumGen2` (and website repo `StampAlbumGen2-website` / `stampalbumgenerator2-site`).
- **Per-Item GitHub Issue & Branch Workflow (MANDATORY)**:
  - For each new item, fixture family, command implementation, or bug fix:
    1. Create a dedicated GitHub issue first using `gh issue create --repo amhbamhb/StampAlbumGen2 --title "<title>" --body "<details>"`.
    2. Create and switch to a dedicated branch for that item: `feature/issue-<num>-<short-name>` (or `fix/issue-<num>-<short-name>`).
    3. Complete implementation, automated tests, fixture documentation, and website gallery synchronization:
       - **Mandatory Native PDF Generation**: Always generate and save the actual PDF version of each variation using the native-pdf engine (`*-native.pdf` and `*-raw-native.pdf`) so maintainers can visually inspect and review the visual rendering.
       - **Mandatory All-In-One Comprehensive Showcase**: The `all-in-one-compare` (or `all-in-one`) file for every fixture family must contain **ALL** the variations/test outputs of that fixture family (one page per variation, or a comprehensive sequence covering all variations), not just a subset or sample of 2. This applies to all past and future work for the new native-pdf conversions. If past fixture families were not done this way, they need to be updated for the final version in `.stampalbum` format only.
       - **Dual Documentation (User-Friendly & Detailed)**: Always author documentation in both easy, user-focused language for stamp collectors and comprehensive technical details (parameters, coordinates, command grammar, and reference provenance).
       - **User Manual Updates (`docs/manual/src/`)**: Whenever adding or modifying a feature, command, or fixture family, always update the Typst user manual source in `docs/manual/src/sections/` in easy, user-friendly language for stamp collectors. Recompile the manual using `powershell -ExecutionPolicy Bypass -File docs/manual/build_manual.ps1` (or `./docs/manual/build_manual.sh`) so both `docs/manual/StampAlbumGenerator2HelpManual.pdf` and the root embedded `StampAlbumGenerator2HelpManual.pdf` are updated.
       - **Keep PDFs and Website Gallery Updated (MANDATORY)**: Whenever changes occur, new features are implemented, or fixtures are added/updated:
         1. Regenerate all native PDFs (`*-native.pdf` and `*-raw-native.pdf`).
         2. Synchronize all source files, rendered PDFs, thumbnails, manifest, and gallery pages to the website repository (`../StampAlbumGen2-website` or `../stampalbumgenerator2-site`) by running:
            ```bash
            pwsh scripts/sync_fixture_to_site.ps1 -FixtureId <fixture-id>
            # Or to sync all fixtures:
            pwsh scripts/sync_fixture_to_site.ps1 -FixtureId all
            ```
            (On Windows PowerShell, use `powershell -ExecutionPolicy Bypass -File scripts\sync_fixture_to_site.ps1 -FixtureId <fixture-id>`).
         3. Verify the git status in the website repository (`git -C ../StampAlbumGen2-website status`), commit the synced files in `StampAlbumGen2-website` with conventional commits, and push if approved.
       - **Standard Page Size (US Letter Default)**: The standard default page size for documents, album generators, and examples is **US Letter** (`215.9 × 279.4 mm` / `8.5 × 11.0 in`), unless the specific fixture or test is explicitly testing A4 (`210.0 × 297.0 mm`) or other custom dimensions.
    4. Reference and link the issue in commits: `feat(<scope>): <description> (fixes #<num>)` or `fix(<scope>): <description> (fixes #<num>)`.
    5. Link the issue upon push and Pull Request (PR):
       - When maintainers instruct to push and open a Pull Request:
         ```bash
         git push origin feature/issue-<num>-<short-name>
         gh pr create --repo amhbamhb/StampAlbumGen2 --head feature/issue-<num>-<short-name> --title "<title>" --body "Closes #<num>\n\n<details>"
         ```
       - Ensure the issue number is explicitly linked in the PR body (`Closes #<num>` or `Fixes #<num>`) so that the complete issue lifecycle (creation -> branch -> implementation -> commit -> push -> PR) is fully connected and automatically closes the issue upon merge.
       - **User-Facing First PR Description Format (MANDATORY)**: Write PR descriptions starting with clear, general, and accessible language explaining what has changed and why it helps stamp collectors. The in-application update notification system reads and presents this summary directly to users. Place technical implementation details, internal architecture notes, parameter mappings, and command grammar in a collapsible or dedicated **Technical Details** section at the bottom.
       - **Update & Link Issue with PR (MANDATORY)**: Immediately upon creating the PR, post an update comment on the original GitHub issue containing the PR link (e.g. `gh issue comment <num> --repo amhbamhb/StampAlbumGen2 --body "Pull request created: <pr-url>"`). This ensures the issue is actively updated and cross-linked across the entire lifecycle.
- **NEVER Push Directly to `main` (STRICTLY PROHIBITED)**: Direct pushes to `main` are strictly forbidden under all circumstances—no matter how small the fix, documentation update, or CI tweak. Every change MUST be done on a dedicated branch (`feature/issue-...` or `fix/issue-...`) and merged exclusively through a GitHub Pull Request.
- When in doubt, commit locally with a clear message and notify maintainers of the branch name.
- Do **not** push without explicit maintainer instruction. Never expose credentials in commits or logs.

### 5. Commit Messages

Follow Conventional Commits based on the [Conventional Commit Messages Specification & Cheat Sheet](https://gist.github.com/qoomon/5dfcdf8eec66a051ecd85625518cfd13).

#### Structure

```text
<type>(<optional scope>): <description>

[optional body]

[optional footer(s)]
```

#### Types

- `feat`: Commits that add, adjust, or remove a feature (API, CLI, UI, or rendering capability)
- `fix`: Commits that fix a bug
- `refactor`: Commits that rewrite or restructure code without altering external behavior
- `perf`: Special refactor commits that specifically improve execution or rendering performance
- `style`: Commits that address code style (white-space, formatting, semicolons) without logic changes
- `test`: Commits that add missing tests or correct existing ones
- `docs`: Commits that exclusively affect documentation or guides
- `build`: Commits affecting build tools, cargo dependencies, project version, or packaging
- `ops`: Commits affecting operational tooling, deployment scripts, CI/CD, or automated workflows
- `chore`: Commits for miscellaneous maintenance tasks (e.g. updating `.gitignore`, license headers)

#### Scopes

- Optional contextual indicator in lowercase parentheses: e.g. `feat(native-pdf):`, `fix(renderer):`, `docs(agents):`, `test(marginse):`.
- **Do not** use issue identifiers as scopes (put issue references in footer or description instead).

#### Description

- Mandatory, concise summary of the change.
- Use imperative, present tense: `"add"`, `"fix"`, `"update"`, `"refactor"` (not `"added"`, `"fixed"`). Think: _"This commit will..."_.
- Do **not** capitalize the first letter (unless a proper noun/identifier).
- Do **not** end with a period (`.`).
  **Header Length Limit (MANDATORY)**: The commit header line (`<type>(<scope>): <description>`) **must NOT exceed 100 characters** (strictly enforced by GitHub Actions `commitlint` via `[header-max-length]`). Keep descriptions punchy, and place detailed notes or issue links in the body/footer if the header approaches 100 characters.

#### Breaking Changes

- Indicate with an `!` before the colon: e.g. `feat(parser)!: break backwards compatibility with legacy format`.
- In the commit footer, prefix the explanation with `BREAKING CHANGE: <description>`.

#### Body & Footer

- **Body** (optional): Explains the motivation behind the change, edge cases handled, and contrasts with previous behavior.
- **Footer** (optional / mandatory for issues): Reference GitHub issues and tasks (e.g. `Fixes #122`, `Closes #84`).

#### Examples

- `feat(native-pdf): add .stampalbum fixtures for page-size-v1 (fixes #122)`
- `fix(renderer): correct stamp heading padding calculation for multi-line local titles`
- `test(marginse): verify alternating margins across page break boundaries`
- `docs(agents): update commit message standards from conventional commits gist`
- `refactor(album): consolidate stamp inner border state parser`

### 6. Configuration & CLI Parameters

- Local runtime config: `config.toml` (not committed; create from template).
- Template: `config_template.toml`
- Full reference: `config_full_example.toml`
- **Config Values & Documentation Sync (MANDATORY)**: Whenever any configuration key, default value, section grouping, or collector-facing description is added or changed in the program:
  1. Update `src/config.rs`, `config_template.toml` (with warm, collector-friendly wording), `config_full_example.toml`, and `docs/guides/CONFIG_PARAMETERS_INVENTORY.md`.
  2. Update the Help Manual (`docs/manual/src/sections/02_setup_and_config.typ`) and rebuild both `docs/manual/StampAlbumGenerator2HelpManual.pdf` and the root `StampAlbumGenerator2HelpManual.pdf`.
  3. Update the Website (`../StampAlbumGen2-website/docs/config_template.toml`, `static/pages/configuration-guide.html`, `static/pages/config-full-reference.html`, and `static/pages/review-workflow.html`) so all configuration fields and descriptions stay 100% in sync.
- **CLI Options & Documentation Sync (MANDATORY)**: Whenever any CLI flag, argument, option, or help text in `src/cli.rs` changes:
  - You **must** regenerate `docs/CLI_USAGE.md` before committing or pushing:
    ```bash
    cargo run --no-default-features -- --help > docs/CLI_USAGE.md
    ```
    _(Note: On Windows PowerShell, ensure the output file is saved with UTF-8 encoding without BOM, e.g. using `cargo run --no-default-features -- --help | Out-File -Encoding utf8 docs/CLI_USAGE.md` or Unix redirection)._
  - The `.github/workflows/verify-cli-docs.yml` CI workflow strictly compares `docs/CLI_USAGE.md` with `cargo run --no-default-features -- --help` and fails if they drift.

### 7. Documentation Placement

| Content type          | Location                                                             |
| --------------------- | -------------------------------------------------------------------- |
| User/developer guides | `docs/guides/`                                                       |
| Audit/status reports  | `docs/reports/`                                                      |
| Test run artifacts    | `docs/testing/`                                                      |
| Root-level docs       | `README.md`, `DEVELOPMENT.md`, `CONTRIBUTING.md`, `RELEASE_NOTES.md` |

Do **not** place new user-facing documentation in the repository root unless it is one of the four files above (or `AGENTS.md`).

### 8. Database Schema Changes

- Maintain backward compatibility with existing SQLite databases.
- Auto-migration is the pattern: add missing columns on startup, never modify existing rows.
- Document schema changes and add migration notes.

### 9. Testing

- **Separate Test Files (MANDATORY)**: Keep unit tests in dedicated separate files rather than inline inside production `.rs` files whenever possible (and **never** place test blocks in the middle or top of a source file). Wire unit test files at the **very bottom** of their parent module using `#[cfg(test)] mod tests;` (for `<dir>/mod.rs` or modules with a sibling directory `<module>/tests.rs`) or `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;` (for regular `<name>.rs` files). Integration tests live in `tests/`.
- Write unit tests for new parsers and functions.
- Do not remove or edit existing tests unless directly caused by your change.
- Historical/manual test outputs go in `docs/testing/`.

### 10. Temporary Files

- Create temporary/one-off scripts outside the repository tree (preferred location is documented in `.github/copilot-instructions.md`; otherwise use your OS temp dir such as `/tmp` on Linux/macOS or `%TEMP%` on Windows) so they are never committed.

### 12. Rust-First, Minimal JavaScript (Security & Auditability — applies to all agents: Claude, Gemini, Copilot)

- Prefer implementing logic in **Rust**: sorting, validation, config resolution/persistence, escaping/sanitization, and business rules.
- Keep JavaScript (`src/review_ui/views/*.js`) a **thin presentation layer**: DOM wiring, rendering, and `fetch` calls only. When touching JS-heavy logic, prefer moving it into Rust rather than extending the JS.
- Do **not** add JS frameworks, npm/CDN dependencies, or inline scripts containing unescaped data. Serve only locally embedded scripts.
- Validate and escape all user and remote data **server-side**; never treat `localStorage` or client state as a source of truth.
- Rationale: smaller supply-chain/XSS attack surface and a steady, auditable, deterministic codebase. See `docs/future_plans/STAMP_SORT_ORDER_OVERHAUL_PLAN.md` §7.

---

## Debugging

```bash
# Run with debug logging
RUST_LOG=debug ./target/release/stamp_album_gen2 [options]

# Run debug build in background with timestamped log (avoids VS Code terminal issues)
./scripts/run_debug_no_vscode.sh -- --source stampworld --site-name Switzerland \
  --album-name Switzerland --start-year 1976 --end-year 1976
# Logs written to Logs/debug-run-<timestamp>.log
```

---

## License

**Laser Spider Stamp Collector License (LSSCL) v1.0**  
Individual stamp collectors may use the software for personal use at no fee.  
Non-collector, business, corporate, institutional, or commercial use requires a separate written paid agreement with Laser Spider LLC.

See `LICENSE` and `LASER_SPIDER_STAMP_COLLECTOR_LICENSE_v1.0.md`.

<!-- okf-rs:begin -->

## Knowledge base

This project's structural knowledge — modules, types, functions, and their call graph — is available as an [OKF](https://cloud.google.com/blog/products/data-analytics/how-the-open-knowledge-format-can-improve-data-sharing) bundle in `knowledge/`. It's plain markdown with YAML frontmatter; browse `knowledge/index.md` for an overview, or query it with the CLI:

- `okf-rs search <query>` — find a symbol, type, or module by name or tag
- `okf-rs graph callers <id>` / `okf-rs graph callees <id>` — trace the call graph from a concept id (ids are shown by `search`)
- `okf-rs graph api` — list the public API surface
- `okf-rs graph cycles` — list call-graph cycles

Regenerate the bundle after code changes with `okf-rs generate`.
<!-- okf-rs:end -->

## Security & Dependency Maintenance Guidelines
- **Bi-Weekly Security Screening**: Regularly (every 1 weeks or whenever security advisories are reported) perform a full security screening on the codebase:
  1. Run `cargo audit` against the RustSec Advisory Database.
  2. Run `cargo update` to pull in the latest compatible security patches for dependencies in `Cargo.lock`.
  3. Audit HTTP security headers (CSP, HSTS, X-Frame-Options, X-Content-Type-Options) in `src/main.rs`.
  4. Run `node --test scripts/app.test.cjs` and `cargo test` to ensure zero regression.
  5. Run `./scripts/security_screen.sh` for an end-to-end audit check.
