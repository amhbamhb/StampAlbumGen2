const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const viewsDir = path.join(__dirname, "../src/review_ui/views");
const compareConvertJs = fs.readFileSync(
  path.join(viewsDir, "compare_convert.js"),
  "utf8",
);

function makeElement(id) {
  const classes = new Set();
  return {
    id,
    disabled: false,
    checked: false,
    textContent: "",
    innerText: "",
    innerHTML: "",
    title: "",
    value: "",
    style: {},
    classList: {
      add(...xs) {
        xs.forEach((x) => classes.add(x));
      },
      remove(...xs) {
        xs.forEach((x) => classes.delete(x));
      },
      contains(x) {
        return classes.has(x);
      },
      toggle(x, force) {
        if (force === undefined) {
          if (classes.has(x)) {
            classes.delete(x);
            return false;
          }
          classes.add(x);
          return true;
        }
        if (force) classes.add(x);
        else classes.delete(x);
        return !!force;
      },
    },
  };
}

function loadConvertContext(initialStatus, fetchImpl) {
  const ids = [
    "reviewStampalbumStatusBadge",
    "reviewConvertStampalbumBtn",
    "reviewExportTxtBtn",
    "reviewPdfActionLogPanel",
    "reviewPdfActionLogBtn",
    "reviewPdfActionLog",
    "reviewPdfRendererBadge",
    "exportTxtModalBackdrop",
    "exportTxtModal",
    "exportTxtPreExportWrap",
    "exportTxtFeedbackBanner",
    "exportTxtOpenFolderBtn",
    "exportTxtAckCheckbox",
    "exportTxtConfirmBtn",
    "exportTxtResultWrap",
    "exportTxtCopyBtn",
    "exportTxtStatusBadge",
    "exportTxtSummaryMsg",
    "exportTxtFiles",
    "exportTxtStats",
    "exportTxtChangesCount",
    "exportTxtChanges",
    "convertStampalbumModalBackdrop",
    "convertModalStatusBadge",
    "convertModalSummaryMsg",
    "convertModalFiles",
    "convertModalStats",
    "convertModalIssuesCount",
    "convertModalIssues",
    "convertModalChangesCount",
    "convertModalChanges",
    "convertModalGeneratePdfBtn",
    "convertModalEditSourceBtn",
    "convertSourceEditorWrap",
    "convertSourceEditorMeta",
    "convertSourceEditorStatus",
    "convertSourceLineNumbers",
    "convertSourceTextarea",
    "convertSourceSaveReconvertBtn",
    "pdfStatusWrap",
    "pdfStatusSpinner",
    "pdfStatus",
  ];
  const elements = new Map(ids.map((id) => [id, makeElement(id)]));
  const ctx = {
    window: {},
    payload: { album_format_status: initialStatus },
    pdfGenerationDefaults: { pdfRenderer: "albumeasy" },
    document: {
      getElementById(id) {
        return elements.get(id) || null;
      },
      addEventListener() {},
    },
    fetch: fetchImpl || (async () => ({ ok: true, json: async () => ({}) })),
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval,
  };
  vm.createContext(ctx);
  vm.runInContext(compareConvertJs, ctx);
  return { ctx, elements };
}

test("applyAlbumFormatStatus disables Convert button and shows Using .stampalbum badge once converted", () => {
  const { ctx, elements } = loadConvertContext(null);

  // Legacy .txt state: Convert enabled, Export disabled.
  ctx.applyAlbumFormatStatus({
    using_stampalbum: false,
    can_convert_to_stampalbum: true,
    can_export_txt: false,
    status_label: "Legacy .txt",
    status_detail: "Legacy AlbumEasy source detected.",
  });
  assert.equal(elements.get("reviewConvertStampalbumBtn").disabled, false);
  assert.equal(elements.get("reviewExportTxtBtn").disabled, true);
  assert.equal(elements.get("reviewStampalbumStatusBadge").textContent, "Legacy .txt");
  assert.equal(elements.get("reviewStampalbumStatusBadge").classList.contains("legacy-txt"), true);

  // Converted .stampalbum state: Convert disabled (greyed out), Export enabled, Using .stampalbum active.
  ctx.applyAlbumFormatStatus({
    using_stampalbum: true,
    can_convert_to_stampalbum: false,
    can_export_txt: true,
    status_label: "Using .stampalbum",
    status_detail: "Using France.stampalbum going forward.",
  });
  assert.equal(elements.get("reviewConvertStampalbumBtn").disabled, true);
  assert.equal(elements.get("reviewExportTxtBtn").disabled, false);
  assert.equal(elements.get("reviewStampalbumStatusBadge").textContent, "Using .stampalbum");
  assert.equal(
    elements.get("reviewStampalbumStatusBadge").classList.contains("using-stampalbum"),
    true,
  );
  assert.equal(ctx.pdfGenerationDefaults.pdfRenderer, "native_pdf");
});

test("Export .txt modal requires confirmation check mark and keeps country on .stampalbum", async () => {
  let lastFetchUrl = null;
  let lastFetchBody = null;
  const { ctx, elements } = loadConvertContext(
    {
      using_stampalbum: true,
      can_convert_to_stampalbum: false,
      can_export_txt: true,
      status_label: "Using .stampalbum",
      status_detail: "Using Spain.stampalbum going forward.",
    },
    async (url, opts) => {
      lastFetchUrl = url;
      lastFetchBody = JSON.parse(opts.body);
      return {
        ok: true,
        json: async () => ({
          ok: true,
          message: "Exported legacy AlbumEasy copy.",
          source_path: "/albums/Spain/Spain.stampalbum",
          output_path: "/albums/Spain/Spain.txt",
          backup_path: "/albums/Spain/Spain.created-20261216-120000.txt",
          preserved_commands: 12,
          mapped_commands: 4,
          omitted_native_commands: 3,
          changes: [
            {
              line: 1,
              kind: "omitted_native",
              before: "STAMPALBUM 1",
              after: "# [OMITTED-NATIVE] STAMPALBUM 1",
              note: "Omitted version header",
            },
          ],
          action_log: [],
          album_format_status: {
            using_stampalbum: true,
            can_convert_to_stampalbum: false,
            can_export_txt: true,
            status_label: "Using .stampalbum",
            status_detail: "Using Spain.stampalbum going forward.",
          },
        }),
      };
    },
  );

  ctx.openExportTxtModal();
  assert.equal(elements.get("exportTxtModalBackdrop").style.display, "flex");
  assert.equal(elements.get("exportTxtAckCheckbox").checked, false);
  assert.equal(elements.get("exportTxtConfirmBtn").disabled, true);

  // Calling export before checking box must not send a request.
  await ctx.runExportStampalbumToTxt();
  assert.equal(lastFetchUrl, null);

  // Checking the acknowledgment check mark enables Export .txt.
  elements.get("exportTxtAckCheckbox").checked = true;
  ctx.onExportTxtAckChange();
  assert.equal(elements.get("exportTxtConfirmBtn").disabled, false);

  await ctx.runExportStampalbumToTxt();
  assert.equal(lastFetchUrl, "/export-stampalbum-to-txt");
  assert.deepEqual(lastFetchBody, { acknowledged: true });

  // After export, prominent feedback banner is visible, pre-export warning collapses,
  // Open Country Folder appears, Convert remains disabled, and badge remains Using .stampalbum.
  assert.equal(elements.get("reviewConvertStampalbumBtn").disabled, true);
  assert.equal(elements.get("reviewExportTxtBtn").disabled, false);
  assert.equal(elements.get("reviewStampalbumStatusBadge").textContent, "Using .stampalbum");
  assert.equal(elements.get("exportTxtFeedbackBanner").classList.contains("initiallyHidden"), false);
  assert.match(elements.get("exportTxtFeedbackBanner").innerHTML, /Export Complete/);
  assert.match(elements.get("exportTxtFeedbackBanner").innerHTML, /Spain\.txt/);
  assert.equal(elements.get("exportTxtPreExportWrap").classList.contains("initiallyHidden"), true);
  assert.equal(elements.get("exportTxtOpenFolderBtn").classList.contains("initiallyHidden"), false);
  assert.equal(elements.get("exportTxtConfirmBtn").textContent, "Export Again");
  assert.equal(elements.get("exportTxtResultWrap").classList.contains("initiallyHidden"), false);
  assert.match(elements.get("exportTxtFiles").innerHTML, /Spain\.created-20261216-120000\.txt/);
});

test("Convert modal shows inline Edit Line button on errors and plain-English [LEGACY_INFO] wording", async () => {
  const { ctx, elements } = loadConvertContext(
    {
      using_stampalbum: false,
      can_convert_to_stampalbum: true,
      can_export_txt: false,
      status_label: "Legacy .txt",
      status_detail: "Legacy .txt detected",
    },
    async (url) => {
      if (url.startsWith("/api/album-convert-source")) {
        return {
          ok: true,
          json: async () => ({
            ok: true,
            file_name: "Nova-Scotia.txt",
            content: "LINE1\nLINE2\nROW_START_FS (HN 6)\n",
            line_count: 3,
          }),
        };
      }
      return { ok: true, json: async () => ({}) };
    },
  );

  ctx.openConvertStampalbumModal({
    ok: false,
    message: "Conversion check found 1 validation issue(s).",
    source_path: "/albums/Nova-Scotia/Nova-Scotia.txt",
    output_path: null,
    supported_commands: 10,
    validated_pages: null,
    issues: [
      {
        severity: "error",
        line: 3,
        command: "ROW_START_FS",
        message: "Line 3 (ROW_START_FS): expects 4 arguments",
        suggestion: "Check parameter count.",
      },
    ],
    changes: [
      {
        line: 2,
        kind: "tagged_legacy_comment",
        before: "#ALBUM_PAGES_BORDER3 (0.1 0.0 0.0 3.0)",
        after: "# [LEGACY_INFO] ALBUM_PAGES_BORDER3 (0.1 0.0 0.0 3.0)",
        note: "Kept 1 already-disabled '#' comment line(s) for reference.",
      },
    ],
  });

  // Inline Edit button appears both on the issue card and in the modal footer.
  assert.match(elements.get("convertModalIssues").innerHTML, /Edit Line 3 in \.txt/);
  assert.equal(elements.get("convertModalEditSourceBtn").classList.contains("initiallyHidden"), false);

  // [LEGACY_INFO] change card uses plain-English label and No Action Needed tag.
  assert.match(elements.get("convertModalChanges").innerHTML, /Old \.txt Comment Kept for Reference/);
  assert.match(elements.get("convertModalChanges").innerHTML, /Informational Only — No Action Needed/);

  // Opening the inline source editor loads the .txt content and updates line numbers.
  await ctx.openConvertSourceEditor(3);
  assert.equal(elements.get("convertSourceEditorWrap").classList.contains("initiallyHidden"), false);
  assert.match(elements.get("convertSourceTextarea").value, /ROW_START_FS/);
  assert.match(elements.get("convertSourceEditorMeta").textContent, /Nova-Scotia\.txt/);
  assert.match(elements.get("convertSourceEditorMeta").textContent, /Line 3/);
});

test("generatePdfFromConvertModal forwards render_existing_stampalbum=true to /generate-pdf-now", async () => {
  let capturedBody = null;
  const { ctx } = loadConvertContext(
    {
      using_stampalbum: true,
      can_convert_to_stampalbum: false,
      can_export_txt: true,
      status_label: "Using .stampalbum",
      status_detail: "Using Customland.stampalbum going forward.",
    },
    async (url, opts) => {
      if (url === "/generate-pdf-now") {
        capturedBody = JSON.parse(opts.body);
        return {
          ok: true,
          json: async () => ({
            ok: true,
            message: "Rendered PDF from active converted .stampalbum.",
            generated_output_path: "/albums/Customland/Customland.stampalbum",
            generated_pdf_path: "/albums/Customland/Customland.pdf",
            action_log: [],
          }),
        };
      }
      return { ok: true, json: async () => ({}) };
    },
  );
  ctx.reviewPdfFilters = {
    refresh: async () => {},
    assertReady: () => {},
    setDisabled: () => {},
    getSelection: () => ({ emissions: [], formats: [] }),
  };
  ctx.pdfGenerationDefaults = { pdfRenderer: "native_pdf" };
  ctx.pdfSortMode = "year_series_date_catalog";
  ctx.reviewLastGeneratedPdfPath = "";
  ctx.persistPdfUiState = () => {};

  ctx.generatePdfFromConvertModal();
  await new Promise((r) => setTimeout(r, 20));
  assert.ok(capturedBody, "expected /generate-pdf-now POST body");
  assert.equal(capturedBody.render_existing_stampalbum, true);
});

test("generatePdfNowReview uses ensureReady() and avoids unconditional refresh() when filters are clean", async () => {
  let refreshCalls = 0;
  let ensureReadyCalls = 0;
  const { ctx } = loadConvertContext(null, async (url) => {
    if (url === "/generate-pdf-now") {
      return {
        ok: true,
        json: async () => ({
          ok: true,
          message: "Generated PDF.",
          generated_pdf_path: "/albums/Test/Test.pdf",
          action_log: [],
        }),
      };
    }
    return { ok: true, json: async () => ({}) };
  });
  ctx.reviewPdfFilters = {
    ready: true,
    dirty: false,
    ensureReady: async () => {
      ensureReadyCalls += 1;
      return true;
    },
    refresh: async () => {
      refreshCalls += 1;
      return true;
    },
    assertReady: () => {},
    setDisabled: () => {},
    getSelection: () => ({ emission: [], format: [] }),
  };
  ctx.pdfGenerationDefaults = { pdfRenderer: "native_pdf" };
  ctx.pdfSortMode = "year_series_date_catalog";
  ctx.reviewLastGeneratedPdfPath = "";
  ctx.updatePdfPreviewControls = () => {};
  ctx.persistPdfUiState = () => {};

  await ctx.generatePdfNowReview();
  assert.equal(ensureReadyCalls, 1, "expected ensureReady() to be called");
  assert.equal(refreshCalls, 0, "expected unconditional refresh() to be skipped while clean");
});
