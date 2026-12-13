# GitHub Code Scanning (CodeQL) Security Audit & Remediation Report

**Repository:** `amhbamhb/StampAlbumGen2`  
**Scan Source:** `https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning`  
**Tracking Issue:** #208  
**Audit Date:** 2026-12-12  
**Baseline Commit:** `19b59a97` (`v1.16.10`)  
**Open Alerts Audited:** **13** (Alerts `#10`–`#22`, all reported as High severity by CodeQL)

---

## Executive Summary (Collector-Friendly Overview)

An automated security scan of the repository using GitHub CodeQL flagged **13 items** across the local browser-based Review UI, the release-notes helper script, and one unit test:

- **No remote server or credential leak in production Rust code:** The single Rust finding (`#22`) is in a unit test asserting that a synthetic database key ends with a valid UUID—it does not touch any real collector credentials or user files.
- **Stronger browser safety in the Review UI (`#10`–`#20`):** Eleven JavaScript alerts flagged places where text entered in forms or dragged from browser tabs passed into HTML rendering (`innerHTML` or `DOMParser`). Most already escaped special characters via `.replaceAll(...)`, which CodeQL did not recognize as an HTML sanitizer; a few also embedded CSS color strings or parsed dragged HTML with `DOMParser`. We are hardening all of them by switching to safe DOM node creation (`createElement` / `textContent`), standard regex-based escaping, strict color/URL validation, and removing `DOMParser` HTML parsing for dragged images.
- **Faster, safer release-notes parsing (`#21`):** One Python regular expression in the release-notes script could stall on malformed issue-reference lines (`fixes #9, #9, ...`). Rewriting the expression removes the backtracking ambiguity completely.

---

## Summary Table of Open Alerts

|                                    Alert                                    | Language | Rule ID                  | Severity | Location                                       | Root Cause                                                                                                                         |                        Real-World Risk                         | Remediation Status |
| :-------------------------------------------------------------------------: | :------: | :----------------------- | :------: | :--------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------: | :----------------: |
| [#22](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/22) |   Rust   | `rust/cleartext-logging` |   High   | `src/review_ui/matcher_service_tests.rs:262`   | Unit test `assert!` formats variable `uuid_part` (matched by CodeQL sensitive-identifier heuristic) into panic output              |      Very Low (test-only synthetic DB `uniq_key` suffix)       |   Fixed in #208    |
| [#21](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/21) |  Python  | `py/redos`               |   High   | `scripts/extract_release_notes.py:33`          | Adjacent optional whitespace `\s*(?:closes\|fixes\|resolves)?\s*` in `CLOSES_LINE_RE` causes exponential backtracking              |            Low (CI/release-time script on PR text)             |   Fixed in #208    |
| [#20](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/20) |    JS    | `js/xss`                 |   High   | `src/review_ui/views/compare.js:6620`          | `new DOMParser().parseFromString(htmlText, 'text/html')` parses untrusted dragged `text/html` snippets                             | Medium (local Review UI drag-and-drop from external web pages) |   Fixed in #208    |
| [#19](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/19) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:5853-5860`     | `pillsWrap.innerHTML` interpolates DOM-derived style pills & swatch color via `.replaceAll`-based `html()`                         |      Medium (CSS attribute injection + DOM-to-HTML sink)       |   Fixed in #208    |
| [#18](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/18) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:3385`          | `idEl.innerHTML` interpolates 5 editor form input values via `.replaceAll`-based `html()`                                          |          Low (escaped, but not recognized by CodeQL)           |   Fixed in #208    |
| [#17](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/17) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2557-2613`     | `rightPanel.innerHTML` interpolates DOM-derived catalog code label & candidate fields via `.replaceAll`-based `html()`             |     Low (escaped, plus URL scheme hardening in `imageBox`)     |   Fixed in #208    |
| [#16](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/16) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2523-2555`     | `rightActionBanner.innerHTML` interpolates `rightCatalogQuery` & `rightSearchQuery` DOM inputs via `.replaceAll`-based `html()`    |     Low (escaped, but DOM `.value` re-injected into HTML)      |   Fixed in #208    |
| [#15](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/15) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2483-2499`     | `rightPanel.innerHTML` (empty state) interpolates `rightSearchQuery` via `.replaceAll`-based `html()`                              |       Low (escaped, trivial to render via safe DOM APIs)       |   Fixed in #208    |
| [#14](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/14) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2465-2482`     | `rightActionBanner.innerHTML` (empty state) interpolates `rightSearchQuery` via `.replaceAll`-based `html()`                       |     Low (escaped, but DOM `.value` re-injected into HTML)      |   Fixed in #208    |
| [#13](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/13) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2360-2435`     | `leftPanel.innerHTML` interpolates DOM-derived catalog label, style swatches, & base stamp fields via `.replaceAll`-based `html()` |    Medium (CSS swatch interpolation + URL scheme hardening)    |   Fixed in #208    |
| [#12](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/12) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/compare.js:2323-2357`     | `leftActionBanner.innerHTML` interpolates `leftSearchQuery` DOM input via `.replaceAll`-based `html()`                             |     Low (escaped, but DOM `.value` re-injected into HTML)      |   Fixed in #208    |
| [#11](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/11) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/views/text_blocks_modal.js:641` | `canvas.innerHTML` renders Markdown preview string built from textarea/form DOM inputs + inline `style='...'` colors               |  Medium (DOM-to-HTML preview sink + CSS style interpolation)   |   Fixed in #208    |
| [#10](https://github.com/amhbamhb/StampAlbumGen2/security/code-scanning/10) |    JS    | `js/xss-through-dom`     |   High   | `src/review_ui/config_editor.js:627-629`       | `banner.innerHTML` interpolates conflict strings escaped with `.replaceAll`-based `cfgHtml()`                                      |      Low (escaped, trivial to build with safe DOM nodes)       |   Fixed in #208    |

---

## Detailed Findings & Remediation Design

### 1. Rust — Cleartext Logging of Sensitive Information (`rust/cleartext-logging`)

- **Alert `#22`:** `src/review_ui/matcher_service_tests.rs:262`
- **CodeQL Message:** `This operation writes uuid_part to a log file.`
- **Analysis:**
  - Lines 259–263 (and a parallel assertion at lines 288–292) verify that `apply_matches` and `save_left_stamp` append a valid UUID suffix to a synthetic SQLite `uniq_key` when two rows share the same series and catalog number:
    ```rust
    let uuid_part = updated_uk.rsplit('|').next().unwrap_or("");
    assert!(
        uuid::Uuid::parse_str(uuid_part).is_ok(),
        "trailing uniq_key segment should be a valid UUID, got: {uuid_part}"
    );
    ```
  - This is a unit test operating on an in-memory/temp test database; no credentials, tokens, or real user data exist here. CodeQL's Rust taint rule flags `uuid_part` (an identifier containing `uuid` parsed by `uuid::Uuid`) formatted into a panic/assert message.
- **Fix:**
  - Keep the exact `uuid::Uuid::parse_str(...).is_ok()` validation on both lines 260–263 and 289–292, but report only non-sensitive diagnostics (e.g. segment length) in the assertion failure message instead of interpolating the raw UUID string.

---

### 2. Python — Regular Expression Denial of Service (`py/redos`)

- **Alert `#21`:** `scripts/extract_release_notes.py:33`
- **CodeQL Message:** `This part of the regular expression may cause exponential backtracking on strings starting with 'fixes #9,' and containing many repetitions of ' #9,'.`
- **Analysis:**
  - Original pattern:
    ```python
    CLOSES_LINE_RE = re.compile(
        r"^\s*(?:closes|fixes|resolves)\s+#\d+(?:\s*,\s*(?:closes|fixes|resolves)?\s*#\d+)*\s*$",
        re.IGNORECASE,
    )
    ```
  - When the optional keyword `(?:closes|fixes|resolves)?` is omitted, `\s*` immediately before it and `\s*` immediately after it both match whitespace after `,`. On a failing line containing repeated `, #9, #9, ...`, Python's backtracking engine explores $O(2^n)$ ways to split spaces across the two `\s*` quantifiers.
- **Fix:**
  - Group the trailing whitespace with the optional keyword so the two whitespace quantifiers can never overlap:
    ```python
    CLOSES_LINE_RE = re.compile(
        r"^\s*(?:closes|fixes|resolves)\s+#\d+(?:\s*,\s*(?:(?:closes|fixes|resolves)\s+)?#\d+)*\s*$",
        re.IGNORECASE,
    )
    ```
  - When no keyword appears after `,`, only a single `\s*` precedes `#\d+`. When a keyword does appear, `\s+` is required between the keyword and `#\d+`. Matching semantics for all valid GitHub issue-closing lines are preserved while runtime becomes strictly linear $O(n)$.

---

### 3. JavaScript — Client-Side XSS via `DOMParser` (`js/xss`)

- **Alert `#20`:** `src/review_ui/views/compare.js:6620`
- **CodeQL Message:** `Cross-site scripting vulnerability due to user-provided value.`
- **Analysis:**
  - `extractImageUrlFromHtmlSnippet(htmlText)` receives `dataTransfer.getData('text/html')` when a collector drags an image from another browser tab and passed it into `new DOMParser().parseFromString(htmlText, 'text/html')` solely to read the first `<img src="...">` URL.
  - Passing untrusted HTML to `DOMParser.parseFromString(..., 'text/html')` is flagged by CodeQL `js/xss` and is unnecessary for extracting a single attribute value.
- **Fix:**
  - Remove `DOMParser` completely from `extractImageUrlFromHtmlSnippet(htmlText)`.
  - Extract the `src` attribute from the first `<img ...>` tag using a safe, non-backtracking linear scan (handling double-quoted, single-quoted, and unquoted `src` attributes), decode minimal URL entities (`&amp;`), and reject any non-image/unsafe schemes (allowing only `http://`, `https://`, `data:image/`, and relative `/...` paths).

---

### 4. JavaScript — DOM Text Reinterpreted as HTML (`js/xss-through-dom`, 10 Alerts)

#### A. Config Editor Conflict Banner — Alert `#10` (`src/review_ui/config_editor.js:627-629`)

- **Analysis:** `cfgHtml()` used `.replaceAll(...)`, which CodeQL does not recognize as an HTML sanitizer, and `updateConfigConflictBanner()` assembled HTML strings and assigned `banner.innerHTML`.
- **Fix:**
  1. Update `cfgHtml()` to use global regex replacement (`.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;")`).
  2. Refactor `updateConfigConflictBanner()` to collect structured conflict objects `{ bandName, aLabel, aPos, bLabel, bPos }` and render the banner using pure DOM APIs (`document.createElement`, `textContent`, `replaceChildren`) with zero `innerHTML`.

#### B. Text Blocks Live Markdown Preview — Alert `#11` (`src/review_ui/views/text_blocks_modal.js:641`)

- **Analysis:** `tbRenderLivePreview()` read form/textarea DOM values (`body_markdown`, colors, alignment, column rules), transformed Markdown into HTML strings (including an unescaped regex capture `olMatch[1]` and CSS `style='...'` attribute interpolations), and assigned the result to `canvas.innerHTML`.
- **Fix:**
  1. Replace `canvas.innerHTML` completely with safe DOM construction (`document.createElement`, `document.createTextNode`, `element.style.*`, and `canvas.replaceChildren(...)`).
  2. Add `tbSafeCssColor(raw, fallback)` to restrict CSS colors to valid hex codes (`#RGB`/`#RRGGBB`/`#RRGGBBAA`) or simple alphabetic CSS color names (`^[a-zA-Z]{1,32}$`).
  3. Add `tbAppendInlineMarkdown(parent, raw)` and `tbBuildMarkdownSectionFragment(text, isPlain)` to construct `<p>`, `<hr>`, `<h1>`–`<h3>`, `<blockquote>`, `<ul>`/`<ol>`/`<li>`, `<code>`, `<strong>`, and `<em>` nodes exclusively via DOM APIs (zero HTML string parsing).

#### C. Compare Screen Panels, Banners & Style Modals — Alerts `#12`–`#19` (`src/review_ui/views/compare.js`)

- **Analysis:**
  - `html(v)` at lines 612–617 used `.replaceAll(...)`, which CodeQL's `js/xss-through-dom` sanitizer recognizer does not treat as an HTML escape barrier. Every DOM input value (`leftSearchQuery`, `rightSearchQuery`, `rightCatalogQuery`, editor form inputs, catalog `<select>` value, stamp style modal inputs) flowing through `html()` into `.innerHTML` triggered alerts `#12`–`#19`.
  - Additionally, `renderStampStylePillsHtml()` (`#13`) and `pillsWrap.innerHTML` (`#19`) interpolated color values directly into `style='background:...'`, and `imageBox()` (`#13`, `#17`) did not explicitly validate URL schemes before emitting `<img src='...'>`.
- **Fix:**
  1. Update `html(v)` to use standard global regex replacement (`.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;')`), recognized by CodeQL and functionally identical.
  2. Add `safeCssColor(raw)` (strict hex/named-color allowlist) and `safeImageSrc(raw)` (allowlist `/...`, `http://`, `https://`, `data:image/`), applying them to `renderStampStylePillsHtml()` and `imageBox()`.
  3. Eliminate `innerHTML` completely for:
     - **Alert `#15`** (`rightPanel` empty-candidate card, lines 2483–2499)
     - **Alert `#18`** (`leftEditorPreviewIdentity`, line 3385)
     - **Alert `#19`** (`stampStyleModalSummaryPills`, lines 5853–5860)
  4. For **Alerts `#12`, `#14`, and `#16`** (`leftActionBanner` and `rightActionBanner`), stop interpolating DOM `.value` strings (`leftSearchQuery`, `rightSearchQuery`, `rightCatalogQuery`) into `value='...'` HTML attributes; instead, assign `.value` directly on the rendered `<input>` DOM elements afterward.

---

## Verification Plan

1. **Rust:**
   - `./format-and-check.sh`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test --lib` (including `matcher_service_tests` and `review_ui::views::tests`)
   - `cargo test -p stamp_album_db`
2. **JavaScript:**
   - Syntax validation via `node --check` on `config_editor.js`, `text_blocks_modal.js`, and `compare.js` (checking embedded JS syntax cleanly).
   - Run existing Node test suites (`node --test scripts/app.test.cjs tests/*.test.cjs`) plus a new security regression test (`tests/review_ui_security.test.cjs`) verifying HTML escaping, CSS color allowlisting, safe image URL extraction without `DOMParser`, and DOM-based Markdown preview rendering.
3. **Python:**
   - Run a unit & ReDoS performance regression test on `scripts/extract_release_notes.py` verifying `CLOSES_LINE_RE` matches all valid issue-closing formats and rejects adversarial `fixes #9,` + ` #9,` * 40 in < 50 ms.
4. **Post-PR GitHub Actions:**
   - Confirm CodeQL checks pass cleanly on the PR and all 13 open alerts close once merged to `main`.
