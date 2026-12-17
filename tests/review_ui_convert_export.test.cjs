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

  // After export, Convert remains disabled and badge remains Using .stampalbum.
  assert.equal(elements.get("reviewConvertStampalbumBtn").disabled, true);
  assert.equal(elements.get("reviewExportTxtBtn").disabled, false);
  assert.equal(elements.get("reviewStampalbumStatusBadge").textContent, "Using .stampalbum");
  assert.equal(elements.get("exportTxtResultWrap").classList.contains("initiallyHidden"), false);
  assert.match(elements.get("exportTxtFiles").innerHTML, /Spain\.created-20261216-120000\.txt/);
});
