const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { execFileSync } = require("node:child_process");

const rootDir = path.join(__dirname, "..");
const configEditorJs = fs.readFileSync(
  path.join(rootDir, "src/review_ui/config_editor.js"),
  "utf8",
);
const textBlocksJs = fs.readFileSync(
  path.join(rootDir, "src/review_ui/views/text_blocks_modal.js"),
  "utf8",
);
const compareJs = fs.readFileSync(
  path.join(rootDir, "src/review_ui/views/compare.js"),
  "utf8",
);

function makeMockDocument() {
  const elements = new Map();
  const makeNode = (tag) => ({
    tagName: String(tag).toUpperCase(),
    className: "",
    style: {},
    children: [],
    textContent: "",
    value: "",
    checked: false,
    classList: {
      _set: new Set(),
      add(...cls) {
        cls.forEach((c) => this._set.add(c));
      },
      remove(...cls) {
        cls.forEach((c) => this._set.delete(c));
      },
      contains(c) {
        return this._set.has(c);
      },
    },
    appendChild(child) {
      if (child && child.isFragment) {
        this.children.push(...child.children);
      } else {
        this.children.push(child);
      }
      return child;
    },
    append(...nodes) {
      nodes.forEach((n) => this.appendChild(n));
    },
    replaceChildren(...nodes) {
      this.children = [];
      nodes.forEach((n) => this.appendChild(n));
    },
  });
  const doc = {
    createElement: (tag) => makeNode(tag),
    createTextNode: (text) => ({ nodeType: 3, textContent: String(text) }),
    createDocumentFragment: () => ({
      isFragment: true,
      children: [],
      appendChild(child) {
        if (child && child.isFragment) {
          this.children.push(...child.children);
        } else {
          this.children.push(child);
        }
        return child;
      },
    }),
    getElementById: (id) => elements.get(id) || null,
    addEventListener: () => {},
    register: (id, tag = "div", props = {}) => {
      const node = Object.assign(makeNode(tag), props);
      elements.set(id, node);
      return node;
    },
  };
  return doc;
}

function collectText(node) {
  if (!node) return "";
  if (node.nodeType === 3) return node.textContent;
  if (node.children && node.children.length) {
    return node.children.map(collectText).join("");
  }
  return node.textContent || "";
}

function collectTags(node, out = []) {
  if (!node) return out;
  if (node.tagName) out.push(node.tagName);
  if (node.children) node.children.forEach((c) => collectTags(c, out));
  return out;
}

test("config_editor.js uses regex escaping and DOM APIs for header/footer conflict banner (Alert #10)", () => {
  const doc = makeMockDocument();
  const banner = doc.register("cfgConflictBanner", "div");
  let innerHtmlSet = false;
  Object.defineProperty(banner, "innerHTML", {
    set() {
      innerHtmlSet = true;
    },
    get() {
      return "";
    },
  });

  const ctx = vm.createContext({
    document: doc,
    window: { addEventListener: () => {} },
    console,
    URL,
  });
  vm.runInContext(configEditorJs, ctx);

  assert.equal(
    ctx.cfgHtml(`<img src="x" onerror='alert(1)'> &`),
    "&lt;img src=&quot;x&quot; onerror=&#39;alert(1)&#39;&gt; &amp;",
  );

  ctx.collectConfigEditorValues = () => ({});
  ctx.updateConfigConflictBanner();
  assert.equal(
    innerHtmlSet,
    false,
    "empty conflict banner clear must not use innerHTML",
  );
  assert.equal(banner.classList.contains("cfgHidden"), true);

  ctx.collectConfigEditorValues = () => ({
    "runtime.pdf_renderer": "native_pdf",
    "native_pdf.header.enabled": "true",
    "native_pdf.header.position": "L<script>alert(1)</script>",
    "native_pdf.header_date.enabled": "true",
    "native_pdf.header_date.position": "L<script>alert(1)</script>",
  });
  ctx.updateConfigConflictBanner();

  assert.equal(innerHtmlSet, false, "conflict banner must not use innerHTML");
  assert.equal(banner.classList.contains("cfgHidden"), false);
  const tags = collectTags(banner);
  assert.equal(
    tags.includes("SCRIPT"),
    false,
    "injected <script> must never become a DOM element",
  );
  assert.ok(collectText(banner).includes("L<SCRIPT>ALERT(1)</SCRIPT>"));
});

test("text_blocks_modal.js renders live Markdown preview with DOM APIs and blocks CSS/HTML injection (Alert #11)", () => {
  const doc = makeMockDocument();
  const canvas = doc.register("tbPreviewCanvas", "div");
  const meta = doc.register("tbPreviewMeta", "div");
  let innerHtmlSet = false;
  Object.defineProperty(canvas, "innerHTML", {
    set() {
      innerHtmlSet = true;
    },
    get() {
      return "";
    },
  });

  const formValues = {
    tbAnchorTypeSelect: "country_intro",
    tbTitleInput: "Intro",
    tbAnchorSeriesSelect: "",
    tbAnchorYearInput: "",
    tbBodyTextarea:
      "# <img src=x onerror=alert(1)> Title\n\nHello **bold** and *italic* and `<script>bad()</script>`.\n\n1. First\n2. Second",
    tbStyleFont: "TN",
    tbStyleSize: "11",
    tbStyleAlign: "left",
    tbStyleColor: "red; background-image: url(javascript:alert(1))",
    tbStylePadL: "0",
    tbStylePadR: "0",
    tbStyleVspace: "4",
    tbStyleLineSpacing: "1.25",
    tbStyleFormat: "markdown",
    tbStyleColumnsPreset: "1",
    tbStyleColGap: "6",
    tbStyleColFlow: "balanced",
    tbStyleColRule: "0",
    tbStyleColRuleColor: "lightgrey",
    tbStyleBoxBorder: "0.5",
    tbStyleBoxBorderColor: "grey; expression(alert(1))",
    tbStyleBoxFill: "#f8fafc",
    tbStyleBoxPad: "4",
  };
  for (const [id, value] of Object.entries(formValues)) {
    doc.register(id, "input", { value });
  }
  doc.register("tbEnabledCheck", "input", { checked: true });
  doc.register("tbPageBreakBefore", "input", { checked: false });
  doc.register("tbPageBreakAfter", "input", { checked: false });
  doc.register("tbStyleTitleSpan", "input", { checked: false });
  doc.register("tbStyleKeepTogether", "input", { checked: false });

  const ctx = vm.createContext({
    document: doc,
    window: { addEventListener: () => {} },
    console,
    URL,
  });
  vm.runInContext(textBlocksJs, ctx);

  assert.equal(ctx.tbSafeCssColor("#1e293b", "black"), "#1e293b");
  assert.equal(ctx.tbSafeCssColor("darkblue", "black"), "darkblue");
  assert.equal(ctx.tbSafeCssColor("red; position:fixed", "black"), "black");

  ctx.tbRenderLivePreview();

  assert.equal(
    innerHtmlSet,
    false,
    "tbRenderLivePreview must not assign canvas.innerHTML",
  );
  assert.equal(canvas.children.length, 1);
  const previewBox = canvas.children[0];
  assert.equal(
    previewBox.style.color,
    "black",
    "unsafe CSS color must fall back to black",
  );
  assert.ok(
    previewBox.style.border.endsWith("solid grey"),
    "unsafe border color must fall back to grey",
  );
  assert.equal(previewBox.style.background, "#f8fafc");
  const tags = collectTags(previewBox);
  assert.equal(
    tags.includes("IMG"),
    false,
    "raw <img> in markdown must remain inert text",
  );
  assert.equal(
    tags.includes("SCRIPT"),
    false,
    "raw <script> in markdown must remain inert text",
  );
  assert.ok(
    tags.includes("H1") &&
      tags.includes("STRONG") &&
      tags.includes("EM") &&
      tags.includes("CODE") &&
      tags.includes("OL"),
  );
  assert.ok(
    collectText(previewBox).includes("<img src=x onerror=alert(1)> Title"),
  );
  assert.ok(meta.textContent.includes("1 col"));
});

test("compare.js escapes HTML via regex, validates CSS/image URLs, and extracts img src without DOMParser (Alerts #12-#20)", () => {
  assert.equal(
    compareJs.includes("DOMParser"),
    false,
    "compare.js must not call DOMParser on untrusted HTML",
  );
  // Ensure full compare.js parses as valid JavaScript after template placeholder substitution
  new vm.Script(compareJs.replace("{json}", "{}"));

  const extractFn = (name) => {
    const start = compareJs.indexOf(`function ${name}(`);
    assert.notEqual(start, -1, `missing function ${name} in compare.js`);
    let depth = 0;
    let inBody = false;
    for (let i = start; i < compareJs.length; i++) {
      const ch = compareJs[i];
      if (ch === "{") {
        depth += 1;
        inBody = true;
      } else if (ch === "}") {
        depth -= 1;
        if (inBody && depth === 0) {
          return compareJs.slice(start, i + 1);
        }
      }
    }
    throw new Error(`unterminated function ${name}`);
  };

  const snippet = [
    extractFn("b"),
    extractFn("html"),
    extractFn("safeCssColor"),
    extractFn("safeImageSrc"),
    extractFn("extractImageUrlFromHtmlSnippet"),
  ].join("\n");

  const ctx = vm.createContext({});
  vm.runInContext(snippet, ctx);

  assert.equal(ctx.html(`"'<>&`), "&quot;&#39;&lt;&gt;&amp;");
  assert.equal(ctx.safeCssColor("#ff00aa"), "#ff00aa");
  assert.equal(ctx.safeCssColor("navy"), "navy");
  assert.equal(ctx.safeCssColor("red; background:url(x)"), "");

  assert.equal(ctx.safeImageSrc("/image?path=foo"), "/image?path=foo");
  assert.equal(
    ctx.safeImageSrc("https://cdn.example/stamp.jpg"),
    "https://cdn.example/stamp.jpg",
  );
  assert.equal(
    ctx.safeImageSrc("data:image/png;base64,AAAA"),
    "data:image/png;base64,AAAA",
  );
  assert.equal(ctx.safeImageSrc("javascript:alert(1)"), "");
  assert.equal(ctx.safeImageSrc("//evil.example/x.png"), "");

  assert.equal(
    ctx.extractImageUrlFromHtmlSnippet(
      '<div class="wrap"><img alt="x" src="https://example.com/a.jpg?w=1&amp;h=2"></div>',
    ),
    "https://example.com/a.jpg?w=1&h=2",
  );
  assert.equal(
    ctx.extractImageUrlFromHtmlSnippet(
      "<img src='/image?path=Albums%2FNL%2F1.jpg' />",
    ),
    "/image?path=Albums%2FNL%2F1.jpg",
  );
  assert.equal(
    ctx.extractImageUrlFromHtmlSnippet(
      '<img src="javascript:alert(1)" onerror="alert(2)">',
    ),
    "",
  );
  assert.equal(
    ctx.extractImageUrlFromHtmlSnippet(
      '<img alt="value > 1" data-src="https://wrong.example/a.jpg" title="src=https://wrong.example/b.jpg" disabled src="https://example.com/real.jpg?a=1&amp;amp;b=2&amp;c=3">',
    ),
    "https://example.com/real.jpg?a=1&amp;b=2&c=3",
  );
  assert.equal(
    ctx.extractImageUrlFromHtmlSnippet(
      '<img src=https://example.com/unquoted.png alt="x">',
    ),
    "https://example.com/unquoted.png",
  );
});

test("scripts/extract_release_notes.py CLOSES_LINE_RE matches valid lines without ReDoS backtracking (Alert #21)", () => {
  const pyScript = `
import importlib.util, time
spec = importlib.util.spec_from_file_location("extract_release_notes", ${JSON.stringify(path.join(rootDir, "scripts/extract_release_notes.py"))})
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
rx = mod.CLOSES_LINE_RE

for valid in [
    "Fixes #206",
    "Closes #10, #11, #12",
    "Resolves #1, fixes #2, closes #3",
    "  fixes #42,#43  ",
]:
    assert rx.match(valid), f"should match: {valid!r}"

for invalid in [
    "This commit fixes #206 in the middle",
    "fixes #9, " + " #9," * 40 + " trailing",
]:
    t0 = time.perf_counter()
    res = rx.match(invalid)
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    assert res is None, f"should not match: {invalid[:40]!r}"
    assert elapsed_ms < 50.0, f"regex took too long ({elapsed_ms:.2f}ms)"
print("OK")
`;
  const out = execFileSync("python3", ["-c", pyScript], {
    encoding: "utf8",
  }).trim();
  assert.equal(out, "OK");
});
