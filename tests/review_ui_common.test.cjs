const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const viewsDir = path.join(__dirname, "../src/review_ui/views");
const reviewCommonJs = fs.readFileSync(
  path.join(viewsDir, "review_common.js"),
  "utf8",
);
const countryUrlJs = fs.readFileSync(
  path.join(viewsDir, "country_url.js"),
  "utf8",
);
const pdfFiltersJs = fs.readFileSync(
  path.join(viewsDir, "pdf_filters.js"),
  "utf8",
);
const swStartErrorJs = fs.readFileSync(
  path.join(viewsDir, "stampworld_start_error.js"),
  "utf8",
);
const textBlocksJs = fs.readFileSync(
  path.join(viewsDir, "text_blocks_modal.js"),
  "utf8",
);
const compareJs = fs.readFileSync(path.join(viewsDir, "compare.js"), "utf8");
const compareStampworldJs = fs.readFileSync(
  path.join(viewsDir, "compare_stampworld.js"),
  "utf8",
);
const compareLeftEditorJs = fs.readFileSync(
  path.join(viewsDir, "compare_left_editor.js"),
  "utf8",
);
const compareConvertJs = fs.readFileSync(
  path.join(viewsDir, "compare_convert.js"),
  "utf8",
);
const compareColnectImportJs = fs.readFileSync(
  path.join(viewsDir, "compare_colnect_import.js"),
  "utf8",
);
const compareStampStyleJs = fs.readFileSync(
  path.join(viewsDir, "compare_stamp_style.js"),
  "utf8",
);
const compareDbAdminJs = fs.readFileSync(
  path.join(viewsDir, "compare_db_admin.js"),
  "utf8",
);

function makeDom() {
  const byId = new Map();
  const docListeners = new Map();
  let innerHtmlTouched = false;

  function createNode(tag) {
    const node = {
      tagName: String(tag).toUpperCase(),
      style: { setProperty(k, v) { this[k] = v; }, removeProperty(k) { delete this[k]; } },
      dataset: {},
      children: [],
      options: [],
      selectedIndex: 0,
      textContent: "",
      innerText: "",
      value: "",
      checked: false,
      open: false,
      disabled: false,
      className: "",
      classList: {
        _set: new Set(),
        add(...c) {
          c.forEach((x) => this._set.add(x));
        },
        remove(...c) {
          c.forEach((x) => this._set.delete(x));
        },
        toggle(c, force) {
          if (force === undefined) {
            if (this._set.has(c)) {
              this._set.delete(c);
              return false;
            }
            this._set.add(c);
            return true;
          }
          if (force) this._set.add(c);
          else this._set.delete(c);
          return !!force;
        },
        contains(c) {
          return this._set.has(c);
        },
      },
      listeners: new Map(),
      _id: "",
      _innerHTML: "",
      _innerHtmlWriteCount: 0,
      get id() {
        return this._id;
      },
      set id(val) {
        this._id = String(val);
        if (this._id) byId.set(this._id, this);
      },
      set innerHTML(v) {
        innerHtmlTouched = true;
        this._innerHtmlWriteCount += 1;
        this._innerHTML = String(v);
      },
      get innerHTML() {
        return this._innerHTML;
      },
      append(...nodes) {
        for (const n of nodes) this.children.push(n);
      },
      appendChild(n) {
        this.children.push(n);
        return n;
      },
      replaceChildren(...nodes) {
        this.children = [...nodes];
      },
      querySelector() {
        return null;
      },
      querySelectorAll() {
        return [];
      },
      addEventListener(ev, fn) {
        if (!this.listeners.has(ev)) this.listeners.set(ev, []);
        this.listeners.get(ev).push(fn);
      },
      removeEventListener() {},
      setAttribute(k, v) {
        this[k] = v;
      },
      removeAttribute(k) {
        delete this[k];
      },
      focus() {},
      select() {},
      setSelectionRange() {},
      showModal() {
        this.open = true;
      },
      close() {
        this.open = false;
      },
    };
    return node;
  }

  const body = createNode("body");
  const document = {
    hidden: false,
    activeElement: null,
    body,
    createElement: createNode,
    createTextNode: (t) => ({ nodeType: 3, textContent: String(t) }),
    getElementById: (id) => byId.get(id) || null,
    querySelector: () => null,
    querySelectorAll: () => [],
    addEventListener(ev, fn) {
      if (!docListeners.has(ev)) docListeners.set(ev, []);
      docListeners.get(ev).push(fn);
    },
    emit(ev) {
      for (const fn of docListeners.get(ev) || []) fn();
    },
  };

  return {
    document,
    byId,
    createNode,
    getInnerHtmlTouched: () => innerHtmlTouched,
  };
}

test("review_common.js builds copyable alert dialog with DOM APIs (zero innerHTML) and escapes text", () => {
  const { document, byId, getInnerHtmlTouched } = makeDom();
  const ctx = vm.createContext({
    document,
    window: { addEventListener() {}, location: { reload() {} } },
    navigator: {},
    localStorage: {
      setItem() {},
      getItem() {
        return null;
      },
    },
    setInterval,
    clearInterval,
    setTimeout,
    clearTimeout,
    fetch: async () => ({
      ok: true,
      async json() {
        return { ok: true };
      },
    }),
  });
  vm.runInContext(reviewCommonJs, ctx);

  const cfg = {
    dialogId: "copyAlertDialog",
    titleId: "copyAlertTitle",
    textId: "copyAlertText",
    copyBtnId: "copyAlertCopyBtn",
    closeBtnId: "copyAlertCloseBtn",
  };
  ctx.reviewShowCopyableAlert(
    cfg,
    "<script>alert(1)</script>",
    "<img src=x onerror=alert(1)>",
  );

  assert.equal(
    getInnerHtmlTouched(),
    false,
    "copyable alert dialog must not touch innerHTML",
  );
  assert.equal(byId.get("copyAlertDialog").open, true);
  assert.equal(
    byId.get("copyAlertTitle").textContent,
    "<img src=x onerror=alert(1)>",
  );
  assert.equal(byId.get("copyAlertText").value, "<script>alert(1)</script>");
});

test("createRuntimeLogController pauses interval when collapsed or tab hidden and refreshes on open", async () => {
  const { document, createNode } = makeDom();
  const cb = createNode("input");
  cb.id = "showRuntimeLog";
  cb.checked = false;
  const bodyEl = createNode("div");
  bodyEl.id = "runtimeLogBody";
  const box = createNode("textarea");
  box.id = "runtimeLog";
  box.scrollTop = 0;
  box.clientHeight = 100;
  box.scrollHeight = 100;

  let activeIntervals = new Map();
  let nextTimerId = 1;
  let fetchCount = 0;

  const ctx = vm.createContext({
    document,
    window: { addEventListener() {}, location: { reload() {} } },
    navigator: {},
    localStorage: {
      setItem() {},
      getItem() {
        return null;
      },
    },
    setInterval(fn, ms) {
      const id = nextTimerId++;
      activeIntervals.set(id, { fn, ms });
      return id;
    },
    clearInterval(id) {
      activeIntervals.delete(id);
    },
    setTimeout,
    clearTimeout,
    fetch: async () => {
      fetchCount += 1;
      return {
        ok: true,
        async json() {
          return { ok: true, lines: [`line-${fetchCount}`] };
        },
      };
    },
  });
  vm.runInContext(reviewCommonJs, ctx);

  const ctrl = ctx.createRuntimeLogController({
    checkboxId: "showRuntimeLog",
    bodyId: "runtimeLogBody",
    textareaId: "runtimeLog",
    storageKey: "test.log",
    intervalMs: 1200,
  });

  // Starts collapsed: must NOT schedule an interval or fetch /runtime-log
  ctrl.applyVisibility();
  ctrl.start();
  assert.equal(
    activeIntervals.size,
    0,
    "collapsed log panel must not start polling timer",
  );
  assert.equal(
    fetchCount,
    0,
    "collapsed log panel must not fetch /runtime-log",
  );
  assert.equal(bodyEl.style.display, "none");

  // Open log drawer: must immediately fetch and start 1 timer
  cb.checked = true;
  ctrl.toggle();
  await new Promise((r) => setImmediate(r));
  assert.equal(
    activeIntervals.size,
    1,
    "expanded log panel should start 1 polling timer",
  );
  assert.equal(
    fetchCount,
    1,
    "expanding log panel should immediately fetch /runtime-log",
  );
  assert.equal(box.value, "line-1");

  // Background tab: must pause polling timer
  document.hidden = true;
  document.emit("visibilitychange");
  assert.equal(
    activeIntervals.size,
    0,
    "background tab must pause polling timer",
  );

  // Return to tab while expanded: resumes timer and refreshes immediately
  document.hidden = false;
  document.emit("visibilitychange");
  await new Promise((r) => setImmediate(r));
  assert.equal(
    activeIntervals.size,
    1,
    "visible tab with open log must resume polling timer",
  );
  assert.equal(fetchCount, 2);

  // Collapse drawer again: stops polling timer
  cb.checked = false;
  ctrl.toggle();
  assert.equal(
    activeIntervals.size,
    0,
    "collapsing log panel must clear polling timer",
  );
});

test("createRuntimeLogController skips overlapping refresh calls while a slow fetch is in flight", async () => {
  const { document, createNode } = makeDom();
  const cb = createNode("input");
  cb.id = "showRuntimeLog";
  cb.checked = true;
  const bodyEl = createNode("div");
  bodyEl.id = "runtimeLogBody";
  const box = createNode("textarea");
  box.id = "runtimeLog";
  box.scrollTop = 0;
  box.clientHeight = 100;
  box.scrollHeight = 100;

  let fetchCount = 0;
  let releaseFirstFetch = null;
  const ctx = vm.createContext({
    document,
    window: { addEventListener() {}, location: { reload() {} } },
    navigator: {},
    localStorage: { setItem() {}, getItem() { return null; } },
    setInterval: () => 1,
    clearInterval: () => {},
    setTimeout,
    clearTimeout,
    fetch: () => {
      fetchCount += 1;
      const callNum = fetchCount;
      return new Promise((resolve) => {
        const finish = () =>
          resolve({
            ok: true,
            async json() {
              return { ok: true, lines: [`line-${callNum}`] };
            },
          });
        if (callNum === 1) releaseFirstFetch = finish;
        else finish();
      });
    },
  });
  vm.runInContext(reviewCommonJs, ctx);

  const ctrl = ctx.createRuntimeLogController({
    checkboxId: "showRuntimeLog",
    bodyId: "runtimeLogBody",
    textareaId: "runtimeLog",
    storageKey: "test.inflight",
  });

  const p1 = ctrl.refresh();
  const p2 = ctrl.refresh();
  const p3 = ctrl.refresh();
  assert.equal(fetchCount, 1, "overlapping ticks must not issue concurrent /runtime-log fetches");
  releaseFirstFetch();
  await Promise.all([p1, p2, p3]);
  assert.equal(box.value, "line-1");

  // Once the first request settles, the next refresh proceeds normally.
  await ctrl.refresh();
  assert.equal(fetchCount, 2);
  assert.equal(box.value, "line-2");
});

test("compare.js leftSearchText caches per object and invalidates cleanly on mutation", () => {
  const start = compareJs.indexOf("const leftSearchTextCache = new WeakMap();");
  const end = compareJs.indexOf("function setRightSearchStatus(", start);
  assert.ok(
    start >= 0 && end > start,
    "locate search cache helpers in compare.js",
  );

  const ctx = vm.createContext({});
  vm.runInContext(compareJs.slice(start, end), ctx);

  const item = { sg_number: "101", series: "Birds", year: 1976, rowid: 7 };
  const first = ctx.leftSearchText(item);
  assert.ok(first.includes("101") && first.includes("birds"));

  // Mutate without invalidation -> hits cache
  item.series = "Ships";
  assert.equal(
    ctx.leftSearchText(item),
    first,
    "should return cached search string before invalidation",
  );

  // Invalidate -> recomputes
  ctx.invalidateLeftSearchCache(item);
  const refreshed = ctx.leftSearchText(item);
  assert.ok(refreshed.includes("ships") && !refreshed.includes("birds"));
});

test("compare.js full boot and render() populates left/right stamp panels and skips unchanged left DOM writes", () => {
  const { document, byId, createNode } = makeDom();
  for (const id of [
    "leftPos",
    "rightPos",
    "leftActionBanner",
    "leftPanel",
    "rightActionBanner",
    "rightPanel",
    "leftSearchInput",
    "leftSearchStatus",
    "rightSearchInput",
    "rightSearchStatus",
    "status",
    "matchActionStatus",
    "statLeftCount",
    "statRightCount",
    "statAssignedCount",
    "showRuntimeLogCompare",
    "runtimeLogCompareBody",
    "runtimeLogCompare",
    "catalogCodeSearchInput",
    "catalogCodeSelect",
    "f_series",
    "f_right_unmatched_only",
  ]) {
    const el = createNode("div");
    el.id = id;
    if (id === "showRuntimeLogCompare") el.checked = false;
  }

  const payload = {
    album_name: "Israel",
    default_catalog_code: "sg",
    default_sort_mode: "year_series_date_catalog",
    show_imageless_left_rows: true,
    left: [
      {
        rowid: 80,
        sg_number: "1",
        catalog_code: "sg",
        year: 1948,
        series: "Doar Ivri",
        country: "Israel",
        description: "3 mils coin",
        image_path: "images/1.jpg",
        image_abs: "/tmp/1.jpg",
        all_db_fields: [],
      },
    ],
    right: [
      {
        colnect_id: "10001",
        sg_number: "1",
        year: 1948,
        series: "Doar Ivri",
        name: "3m Coin",
        country: "Israel",
        catalog_codes_text: "Sg IL 1",
        catalog_code_pairs: [{ catalog_type: "sg", code: "1" }],
        image_url: "https://example.com/10001.jpg",
      },
      {
        colnect_id: "10002",
        sg_number: "2",
        year: 1948,
        series: "Doar Ivri",
        name: "5m Coin",
        country: "Israel",
        catalog_codes_text: "Sg IL 2",
        catalog_code_pairs: [{ catalog_type: "sg", code: "2" }],
        image_url: "https://example.com/10002.jpg",
      },
    ],
    catalog_family_options: ["sg|Stanley Gibbons|706535"],
    catalog_family_registry: [
      { code: "mi", label: "Michel", count: 1127690 },
      { code: "sn", label: "Scott Number", count: 814800 },
      { code: "sg", label: "Stanley Gibbons", count: 706535 },
      { code: "sw", label: "StampWorld", count: 0 },
    ],
    inferred_initial_catalog_code: "sn",
  };

  const fullScript = [
    reviewCommonJs,
    countryUrlJs,
    pdfFiltersJs,
    swStartErrorJs,
    textBlocksJs,
    compareJs
      .replace("{json}", JSON.stringify(payload))
      .replaceAll("{backend_not_responding_message}", "Backend offline"),
    compareStampworldJs,
    compareLeftEditorJs,
    compareConvertJs,
    compareColnectImportJs,
    compareStampStyleJs,
    compareDbAdminJs,
    "initCompareScreen();",
  ].join("\n");

  const storage = new Map();
  const win = {
    addEventListener() {},
    location: { reload() {}, search: "" },
    __reviewPdfRequestInFlight: false,
  };
  const ctx = vm.createContext({
    window: win,
    document,
    navigator: {},
    localStorage: {
      getItem: (k) => (storage.has(k) ? storage.get(k) : null),
      setItem: (k, v) => storage.set(k, String(v)),
    },
    setInterval: () => 1,
    clearInterval: () => {},
    setTimeout: () => 1,
    clearTimeout: () => {},
    requestAnimationFrame: (fn) => fn(),
    encodeURIComponent,
    decodeURIComponent,
    URL,
    URLSearchParams,
    console,
    fetch: async () => ({
      ok: true,
      status: 200,
      async text() {
        return '{"ok":true}';
      },
      async json() {
        return { ok: true, lines: [], backups: [], blocks: [] };
      },
    }),
  });
  win.window = win;

  vm.runInContext(fullScript, ctx);

  // Populated render must fill ALL 4 panels with zero exceptions
  assert.ok(
    byId.get("leftActionBanner").innerHTML.includes("Current rowid=80"),
    "leftActionBanner rendered",
  );
  assert.ok(
    byId.get("leftPanel").innerHTML.includes("Base Stamp"),
    "leftPanel rendered",
  );
  assert.ok(
    byId.get("leftPanel").innerHTML.includes("Doar Ivri"),
    "leftPanel shows stamp series",
  );
  assert.ok(
    byId.get("rightActionBanner").innerHTML.includes("Search Right"),
    "rightActionBanner rendered",
  );
  assert.ok(
    byId.get("rightPanel").innerHTML.includes("Colnect Candidate"),
    "rightPanel rendered",
  );
  assert.ok(
    byId.get("rightPanel").innerHTML.includes("10001"),
    "rightPanel shows first candidate",
  );
  assert.equal(byId.get("leftSearchStatus").innerText, "Matches: 1/1");
  assert.equal(byId.get("rightSearchStatus").innerText, "Matches: 1/2");

  // Navigating right candidate must update rightPanel WITHOUT rewriting unchanged leftPanel
  const leftWritesBefore = byId.get("leftPanel")._innerHtmlWriteCount;
  const rightWritesBefore = byId.get("rightPanel")._innerHtmlWriteCount;
  ctx.nextRight();
  assert.equal(
    byId.get("leftPanel")._innerHtmlWriteCount,
    leftWritesBefore,
    "unchanged leftPanel should not be rebuilt",
  );
  assert.equal(
    byId.get("rightPanel")._innerHtmlWriteCount,
    rightWritesBefore + 1,
    "rightPanel should update on nextRight",
  );
  assert.ok(
    byId.get("rightPanel").innerHTML.includes("10002"),
    "rightPanel shows second candidate",
  );

  // Verify Rust-offloaded catalog registry and initial inference while payload.left is active
  assert.equal(ctx.catalogDisplayName("mi"), "Michel");
  assert.equal(ctx.catalogDisplayName("sn"), "Scott Number");
  assert.equal(ctx.inferInitialCatalogCodeFromLeftRows(), "sn");

  // Empty-left branch must also render cleanly with no ReferenceError and drop back to live inference
  vm.runInContext("left = []; leftIdx = 0; render();", ctx);
  assert.equal(ctx.inferInitialCatalogCodeFromLeftRows(), "");
  assert.ok(
    byId.get("leftActionBanner").innerHTML.includes("No left rows loaded"),
    "empty leftActionBanner rendered",
  );
  assert.ok(
    byId.get("leftPanel").innerHTML.includes("No Base Stamps on Left"),
    "empty leftPanel rendered",
  );
  assert.ok(
    byId.get("rightPanel").innerHTML.includes("Colnect Candidates (2)"),
    "empty-left rightPanel rendered",
  );
  // Verify Rust-precomputed sort keys and all 6 split controllers
  assert.equal(
    ctx.sgSortText({ sg_number: "Sn: CA 454AI", sort_sg_text: "454ai" }),
    "454ai",
  );
  assert.equal(
    ctx.compareIssueDateParts(
      { year: 1950, month_num: 5, day: "bad", sort_issue_day: 3 },
      { year: 1950, month_num: 5, day: "bad", sort_issue_day: 12 },
    ) < 0,
    true,
    "compareIssueDateParts uses Rust-precomputed sort_issue_day",
  );
  for (const fnName of [
    "runReviewStampWorldPull",
    "openAddDialog",
    "openLeftEditor",
    "openConvertStampalbumModal",
    "importColnectFilesReview",
    "openStampStyleModal",
    "checkDbUpgradeStatus",
  ]) {
    assert.equal(
      typeof ctx[fnName],
      "function",
      `extracted controller function ${fnName} must be defined after boot`,
    );
  }
});
