# Native PDF Rich Text Blocks & Multi-Column Engine (`text-block-v1`)

This fixture family defines, tests, and showcases unified rich text blocks (`NATIVE_TEXT_BLOCK_START` / `NATIVE_TEXT_BLOCK_END`), page text colours (`COLOR_PAGE_TEXT` / `COLOUR_PAGE_TEXT`), and the upgraded true-justified, auto-paginating `PAGE_TEXT_PARAGRAPH_START` in StampAlbumGen2's native PDF engine.

---

## 1. Collector-Friendly Guide

Stamp albums come alive when collectors include rich historical context alongside their stamps — country postal history introductions, era divider pages, technical printing notes above a series, or collector appendices at the end of an album.

With **`NATIVE_TEXT_BLOCK_START` / `NATIVE_TEXT_BLOCK_END`**, you configure typography, Markdown formatting, shaded callout boxes, **and multi-column layouts** in one clean command:

```text
NATIVE_TEXT_BLOCK_START (font=TN size=10.5 align=JUSTIFIED columns=2 column_gap=7.0 column_flow=balanced column_rule=0.15 title_span=true)
# Postal History of Switzerland

Before 1849, each Swiss canton operated its own postal system. The earliest issues — **Zürich 4 & 6 Rappen** (1843) and *Double Geneva* (1843) — remain great philatelic classics.

- **1843**: First cantonal stamps issued.
- **1849**: Federal postal administration established.

> Collector note: Balanced columns end evenly so space below stays neat for stamps.
NATIVE_TEXT_BLOCK_END
```

### What You Can Do

- **Rich Markdown formatting**: Headings (`#`, `##`, `###`), **bold** (`**text**`), *italic* (`*text*`), ***bold italic*** (`***text***`), `monospace` (`` `code` ``), bullet lists (`- ` / `* `), numbered lists (`1. `), blockquotes (`> `), and horizontal divider lines (`---`).
- **True justified paragraphs**: Wrapped lines align smoothly to both left and right edges while final lines remain naturally spaced.
- **Multi-column layouts in the same command**: Choose `columns=1`, `2`, `3`, or custom ratios like `columns=60:40` with `balanced`, `sequential`, or `manual` (`:::column`) flow, optional vertical `column_rule`, and optional full-width `title_span=true` for the main `#` heading.
- **Callout boxes**: Add `box_border`, `box_border_color`, `box_fill`, and `box_pad` to frame historical notes above or below stamp rows; set `keep_together=true` to keep short callout boxes intact across page breaks.
- **Automatic multi-page flow**: Long country introductions flow cleanly onto continuation pages with heading orphan protection and automatically updated `$PAGES$` footers.
- **Page text colour**: Use `COLOR_PAGE_TEXT` / `COLOUR_PAGE_TEXT` to set the default colour for `PAGE_TEXT*`, `PAGE_TEXT_PARAGRAPH_START`, and `NATIVE_TEXT_BLOCK_START`.

---

## 2. Variations Included in `text-block-v1` (US Letter: `215.9 × 279.4 mm`)

| Variation File | Rendered Proof | Features Demonstrated |
| --- | --- | --- |
| `basic-markdown.stampalbum` | `basic-markdown-native.pdf` | `#`/`##`/`###` headings, bold/italic/bold-italic/code spans, bullets, numbered list, blockquote, horizontal rule, WinAnsi diacritics, escapes |
| `justified-and-colours.stampalbum` | `justified-and-colours-native.pdf` | True `JUSTIFIED` alignment, `COLOR_PAGE_TEXT`/`COLOUR_PAGE_TEXT`, inline `color="rgb(...)"` override, upgraded legacy `PAGE_TEXT_PARAGRAPH_START` |
| `two-column-balanced.stampalbum` | `two-column-balanced-native.pdf` | `columns=2`, `column_flow=balanced`, `title_span=true`, `column_rule=0.15`, followed by a featured stamp row |
| `three-column-newsletter.stampalbum` | `three-column-newsletter-native.pdf` | `columns=3`, `column_flow=balanced`, `column_rule=0.15`, `title_span=true` compact reference glossary |
| `manual-split-callout-box.stampalbum` | `manual-split-callout-box-native.pdf` | `columns=60:40`, `column_flow=manual` (`:::column`), framed shaded callout box (`box_border`, `box_fill`, `box_pad`, `keep_together=true`) above stamps |
| `multipage-overflow.stampalbum` | `multipage-overflow-native.pdf` | Multi-page 2-column article with automatic pagination, open-bottom/open-top split callout box borders, heading orphan protection, and `$PAGES$` refresh |
| `all-in-one-compare.stampalbum` | `all-in-one-compare-native.pdf` | Complete showcase combining **all 6 variations** in one US Letter album |

---

## 3. Technical Reference

### Command Syntax

```text
NATIVE_TEXT_BLOCK_START (key=value ...)
<markdown or plain text body>
NATIVE_TEXT_BLOCK_END
```

### Parameter Summary

| Parameter | Default | Accepted Values | Notes |
| --- | --- | --- | --- |
| `font` | `TN` | `HN`, `HB`, `HI`, `HS`, `TN`, `TB`, `TI`, `TS`, `CN`, `CB`, `CI`, `CS` | Bold/italic/code spans resolve onto matching standard PDF fonts |
| `size` | `11.0` | Positive `f64` (pt) | Headings scale `1.45×` (H1), `1.25×` (H2), `1.10×` (H3) |
| `align` | `LEFT` | `LEFT`, `CENTER`/`CENTRE`, `RIGHT`, `JUSTIFIED` | True inter-word justification on wrapped lines filling ≥ 55% width |
| `color` / `colour` | Active `COLOR_PAGE_TEXT` (`black`) | Named, `#RGB`, `#RRGGBB`, `rgb(r, g, b)` | Quote values containing spaces, e.g. `color="rgb(30, 74, 122)"` |
| `line_spacing` | `1.25` | `1.0`–`2.5` | Line-height multiplier over AFM natural advance |
| `format` | `markdown` | `markdown`, `plain` | `plain` preserves literal punctuation without Markdown parsing |
| `pad_l` / `pad_r` | `0.0` / `0.0` | Non-negative `f64` (mm) | Outer inset from page content bounds |
| `vspace` | `4.0` | Non-negative `f64` (mm) | Trailing vertical space after block |
| `columns` | `1` | `1`, `2`, `3`, or ratios summing to `100` (`60:40`, `30:40:30`) | Equal or custom ratio columns |
| `column_gap` | `6.0` | Non-negative `f64` (mm) | Horizontal gutter between columns |
| `column_flow` | `balanced` | `balanced`, `sequential`, `manual` | `balanced` binary-searches equal column bottoms on the final page; `manual` splits on `:::column` |
| `column_rule` | `0.0` | Non-negative `f64` (mm) | Vertical divider stroke centered in each gutter |
| `column_rule_color` / `_colour` | `lightgrey` | Any opaque `Color` | Vertical divider colour |
| `title_span` | `false` | `true`, `false` | Leading `# H1` spans full block width above columns |
| `box_border` | `0.0` | Non-negative `f64` (mm) | Callout border thickness (splits with open bottom/top across pages) |
| `box_border_color` / `_colour` | `grey` | Any opaque `Color` | Callout border colour |
| `box_fill` | `none` | `none` or any opaque `Color` | Shaded callout background |
| `box_pad` | `4.0` | Non-negative `f64` (mm) | Inner callout padding when border or fill is active |
| `keep_together` | `false` | `true`, `false` | Starts a fresh page rather than splitting a short block/callout |

### Escaping Rules

- Prefix a literal body line starting with `NATIVE_TEXT_BLOCK_END` as `\NATIVE_TEXT_BLOCK_END`.
- Prefix a literal body line starting with `:::column` as `\:::column`.
- Escape inline Markdown punctuation with backslashes (`\*`, `\#`, `` \` ``, `\\`).
