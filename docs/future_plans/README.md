# Future Plans & Upcoming Features

This directory collects design plans, roadmap notes, and deferred feature backlogs for upcoming StampAlbumGen2 capabilities that are **not yet fully implemented** in the current release.

## Planning Documents

| Document                                                           | Focus Area                                                                                                                                                                     | Status                                     |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------ |
| [`NATIVE_TEXT_BLOCK_PLAN.md`](NATIVE_TEXT_BLOCK_PLAN.md)           | Unified Native PDF Rich Text Blocks & Columns (`NATIVE_TEXT_BLOCK_START/END` with Markdown, true justification, 1–3/custom columns, callout boxes, auto-pagination, `PAGE_COLUMN_*` compat, `album_text_blocks` SQLite storage, Wikipedia import, and Review UI manager) | Design Approved — Ready for Implementation |
| [`STAMPWORLD_PDF_IMPORT_PLAN.md`](STAMPWORLD_PDF_IMPORT_PLAN.md)   | StampWorld / Colnect PDF & HTML page import (`oxidize-pdf` parser & Review UI workflow)                                                                                        | In Progress (WIP)                          |
| [`DEFERRED_UX_AND_CLI_BACKLOG.md`](DEFERRED_UX_AND_CLI_BACKLOG.md) | Deferred Review UI UX polish (`FS-01`–`FS-06`), CLI renderer flags (`CR-09`), Wikipedia/Grokipedia modernization, and Cross-Platform expansion (macOS / Linux ARM64)           | Planned Backlog                            |

## Remaining AlbumEasy → Native-PDF Command Backlog

For command-level tracking of unmapped AlbumEasy 4.5.0 features (multi-column mode, non-rectangular stamp shapes, custom TrueType `ALBUM_DEFINE_FONT`, quadrille grids, `PAGE_ADD_BOX`, `PAGE_START_INFO`, preprocessor macros `$INCLUDE`/`$DEFINE`), see the active reference trackers in `docs/guides/`:

- [`ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md`](../guides/ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md)
- [`NATIVE_PDF_COMMAND_CHECKLIST.md`](../guides/NATIVE_PDF_COMMAND_CHECKLIST.md)
