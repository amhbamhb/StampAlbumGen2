# Deferred UX, CLI, Wikipedia & Cross-Platform Backlog

This document preserves active future-state backlog items carried forward from the completed v1.16.0 Native PDF integration tracker and earlier cross-platform / Wikipedia work.

---

## 1. Review UI & Native-PDF UX Enhancements

Carried forward from [`NATIVE_PDF_INTEGRATION_TRACKER.md`](../archive/NATIVE_PDF_INTEGRATION_TRACKER.md):

| ID | Area | Planned Behavior |
|---|---|---|
| `FS-01` | Convert Button State | **State-aware `.stampalbum` status & smart grey-out:** Once an album is cleanly converted (`.stampalbum` newer than `.txt` and `0` `# NATIVE-TODO:` markers), show a `Using .stampalbum` badge and disable the primary Convert button with an optional secondary *Re-convert…* action; re-enable as *Update `.stampalbum`* when `.txt` changes or an app upgrade resolves previously unsupported commands. |
| `FS-02` | Review UI Redesign | Full workflow and layout polish centered around `.stampalbum` and `native_pdf` as the default pipeline (continuing beyond the #188 tabbed Edit Stamp & Config dialogs). |
| `FS-04` | Smart Text Suggestions | **Interactive text-overflow suggestions:** When a stamp caption, heading, title, or paragraph exceeds its frame or page bounds, surface actionable collector-friendly fixes (auto-wrap, reduce font size, adjust box/margins, or shorten text). |
| `FS-05` | Log Visibility | Keep runtime/action logs cleanly collapsed/hidden by default with an unobtrusive toggle so normal collector sessions stay uncluttered. |
| `FS-06` | Config Snapshot Header | Optionally emit a structured summary of effective configuration values in generated `.txt`/`.stampalbum` files for reproducibility, with an opt-out config/UI switch. |

---

## 2. CLI Renderer Flags

Carried forward from [`V1_16_0_CODE_REVIEW_AND_RELEASE_PLAN.md`](../archive/V1_16_0_CODE_REVIEW_AND_RELEASE_PLAN.md):

| ID | Area | Planned Behavior |
|---|---|---|
| `CR-09` | CLI Overrides | Optional `--pdf-renderer <native_pdf\|albumeasy>` and `--convert-to-stampalbum` CLI flags for headless/scripted workflows (remember to regenerate `docs/CLI_USAGE.md` when added). |

---

## 3. Wikipedia / Grokipedia Postal History Integration

Current state (`src/wikipedia/` & `src/album_utils/globals.rs`):
- Fetches from Grokipedia with Wikipedia API fallback, caches plain-text `#`-headed sections in `wikipedia_cache.db`, and emits `PAGE_TEXT` + `PAGE_TEXT_PARAGRAPH_START/END` only when `print_flag_cover` is enabled.

Planned enhancements:
- Decouple postal history / country introduction pages from requiring the flag cover page.
- Integrate Wikipedia/Grokipedia content with the upcoming **Native Text Block** system (rich Markdown formatting, true justification, automatic multi-page flow, and Review UI editing/previewing).
- Allow collectors to edit, supplement, or curate fetched postal history text inside Review UI without overwriting their edits on re-fetch.

---

## 4. Cross-Platform Expansion

Current state:
- Linux (`x86_64`) and Windows (`x86_64`, including `--features rfd` native dialogs) are actively supported and built in CI.

Planned future targets:
- **macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`):** Native builds, dialog testing, and release packaging via GitHub Actions macOS runners.
- **Linux ARM64 (`aarch64-unknown-linux-gnu`):** Release binaries / testing for Raspberry Pi and ARM Linux desktops.
- **Containerized CI / Reproducible Build Images:** Optional Docker image for local cross-target verification.
