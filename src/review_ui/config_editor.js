/*
 * Live JavaScript for the Review UI configuration editor.
 *
 * Formatting guidance:
 * - Keep one statement or logical operation per line.
 * - Use four-space indentation inside functions and conditionals.
 * - Keep DOM lookups near the code that uses them.
 * - Keep user-visible text in template literals when it contains a value.
 * - This file is embedded by config_editor.rs; do not add <script> tags here.
 */

const configEditorState = {
  open: false,
  loading: false,
  saving: false,
  sections: [],
  originalValues: {},
  albumName: "",
  hasAlbumOverride: false,
  showOverridesOnly: false,
  saveTarget: "global",
};
function cfgHtml(v) {
  return String(v)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}
function stripTomlQuotes(v) {
  const s = String(v ?? "").trim();
  if (
    (s.startsWith('"') && s.endsWith('"')) ||
    (s.startsWith("'") && s.endsWith("'"))
  ) {
    return s.slice(1, -1);
  }
  return s;
}
function configEditorBackdrop() {
  return document.getElementById("configEditorBackdrop");
}
function configEditorSectionsHost() {
  return document.getElementById("cfgEditorSections");
}
function configEditorLoadState() {
  return document.getElementById("cfgEditorLoadState");
}
function configEditorStatusBadge() {
  return document.getElementById("cfgEditorStatus");
}
function configEditorFieldCountBadge() {
  return document.getElementById("cfgEditorFieldCount");
}
function configEditorModeBadge() {
  return document.getElementById("cfgRendererModeBadge");
}
function configEditorConflictBanner() {
  return document.getElementById("cfgConflictBanner");
}
function configEditorSearchInput() {
  return document.getElementById("cfgSearchInput");
}
function configEditorTitle() {
  return document.getElementById("cfgEditorTitle");
}
function configEditorAlbumBanner() {
  return document.getElementById("cfgAlbumBanner");
}
function configEditorSaveTargetBlock() {
  return document.getElementById("cfgSaveTargetBlock");
}
function configEditorSaveTargetSelect() {
  return document.getElementById("cfgSaveTarget");
}
function configEditorDeleteAlbumBtn() {
  return document.getElementById("cfgDeleteAlbumBtn");
}

const NATIVE_PDF_SECTION_GROUPS = [
  {
    id: "colnect_fields",
    title: "Colnect & Stamp Fields",
    subtitle:
      "Choose which Colnect details print beneath stamps, caption formatting, and matching options",
    sections: [
      "colnect.fields",
      "colnect.fields.layout",
      "colnect.fields.runtime",
      "colnect",
    ],
  },
  {
    id: "page_borders",
    title: "Page & Borders",
    subtitle:
      "Paper size, margins, border colors, decorative borders, and crop marks",
    sections: [
      "page",
      "native_pdf.border_colours",
      "native_pdf.decorative_border",
      "native_pdf.crop_marks",
    ],
  },
  {
    id: "title_header",
    title: "Title & Header (Left / Center / Right)",
    subtitle:
      "Repeating title plus header date (L), header text (C), and header page numbers (R) on one line",
    sections: [
      "native_pdf.title",
      "header",
      "native_pdf.header",
      "native_pdf.header_number",
      "native_pdf.header_date",
    ],
  },
  {
    id: "footer",
    title: "Footer (Left / Center / Right)",
    subtitle:
      "Footer date (L), footer text (C), and footer page numbers (R) on one line",
    sections: [
      "footer",
      "native_pdf.footer",
      "native_pdf.footer_number",
      "native_pdf.footer_date",
    ],
  },
  {
    id: "stamps_layout",
    title: "Stamps & Native Layout",
    subtitle:
      "Stamp boxes, row alignment, measured stamp text, side labels, and colors",
    sections: [
      "stamps",
      "layout",
      "native_pdf.rows",
      "native_pdf.stamp_text",
      "native_pdf.stamp_image_side_labels",
      "colors",
    ],
  },
  {
    id: "cover_templates",
    title: "Cover, Images & Templates",
    subtitle: "Flag covers, image scaling, text templates, and Wikipedia pages",
    sections: [
      "flag_cover",
      "images",
      "text_templates",
      "header_formatting",
      "wikipedia",
    ],
  },
  {
    id: "sources_app",
    title: "Data Sources & Application",
    subtitle:
      "StampWorld, data sources, Review UI, runtime, diagnostics, and updates",
    sections: [
      "data_sources",
      "stampworld",
      "review_ui",
      "runtime",
      "diagnostics",
      "updates",
      "native_pdf.proof",
    ],
  },
];

function setConfigEditorStatus(message) {
  const badge = configEditorStatusBadge();
  if (badge) badge.innerText = message;
  if (typeof window.setConfigStatus === "function") {
    window.setConfigStatus(message);
    return;
  }
  const statusEl = document.getElementById("status");
  if (statusEl) statusEl.innerText = message;
}
function onConfigSaveTargetChanged() {
  const el = configEditorSaveTargetSelect();
  if (!el) return;
  configEditorState.saveTarget = el.value === "album" ? "album" : "global";
  const targetName =
    configEditorState.saveTarget === "album"
      ? `Album override (${configEditorState.albumName || "current"})`
      : "global config.toml";
  setConfigEditorStatus(`Save target: ${targetName}`);
}
// Keep the editor title, album status, save target, and delete action consistent
// whenever the editor switches between global and album-specific configuration.
function refreshConfigEditorModeUi() {
  const albumName = String(configEditorState.albumName || "").trim();
  const inAlbumMode = albumName.length > 0;

  const titleEl = configEditorTitle();
  if (titleEl) {
    titleEl.innerText = inAlbumMode
      ? `Edit config for ${albumName}`
      : "Edit config.toml";
  }

  const banner = configEditorAlbumBanner();
  if (banner) {
    if (inAlbumMode) {
      banner.style.display = "inline-flex";
      const canFilterOverrides = configEditorState.hasAlbumOverride;
      banner.disabled = !canFilterOverrides;
      banner.classList.toggle(
        "cfgAlbumBannerActive",
        canFilterOverrides && configEditorState.showOverridesOnly,
      );
      banner.setAttribute(
        "aria-pressed",
        canFilterOverrides && configEditorState.showOverridesOnly
          ? "true"
          : "false",
      );
      banner.innerText = canFilterOverrides
        ? `Album override active: ${albumName}${configEditorState.showOverridesOnly ? " (showing overrides)" : ""}`
        : `Using global config for ${albumName}`;
    } else {
      banner.style.display = "none";
      banner.disabled = true;
      banner.classList.remove("cfgAlbumBannerActive");
      banner.setAttribute("aria-pressed", "false");
      banner.innerText = "";
    }
  }

  const saveTargetBlock = configEditorSaveTargetBlock();
  if (saveTargetBlock) {
    saveTargetBlock.style.display = inAlbumMode ? "inline-flex" : "none";
  }

  const saveTargetSelect = configEditorSaveTargetSelect();
  if (saveTargetSelect) {
    if (!inAlbumMode) {
      configEditorState.saveTarget = "global";
      saveTargetSelect.value = "global";
    } else if (
      configEditorState.saveTarget !== "global" &&
      configEditorState.saveTarget !== "album"
    ) {
      configEditorState.saveTarget = "album";
      saveTargetSelect.value = "album";
    } else {
      saveTargetSelect.value = configEditorState.saveTarget;
    }

    const albumOption = saveTargetSelect.querySelector("option[value='album']");
    if (albumOption) {
      albumOption.textContent = `Album override - ${albumName || "current"}`;
    }
  }

  const deleteBtn = configEditorDeleteAlbumBtn();
  if (deleteBtn) {
    deleteBtn.classList.toggle(
      "cfgHidden",
      !(inAlbumMode && configEditorState.hasAlbumOverride),
    );
  }
}
function configFieldInputId(fieldId) {
  return (
    "cfg-input-" +
    String(fieldId || "")
      .replaceAll(".", "__")
      .replaceAll("/", "_")
  );
}
function isBooleanValue(v) {
  const s = String(v ?? "")
    .trim()
    .toLowerCase();
  return s === "true" || s === "false";
}
function isNumericValue(v) {
  return /^-?\d+(\.\d+)?$/.test(String(v ?? "").trim());
}
function isFontField(field) {
  const key = String(field?.key || "").toLowerCase();
  const id = String(field?.id || "").toLowerCase();
  return key === "font" || key.endsWith("_font") || id.endsWith("_font");
}
function configFieldKnownOptions(fieldId, key) {
  const id = String(fieldId || "").toLowerCase();
  const k = String(key || "").toLowerCase();
  if (id === "runtime.pdf_renderer" || k === "pdf_renderer")
    return ["native_pdf", "albumeasy"];
  if (id === "stamps.stamp_detail_layout" || k === "stamp_detail_layout")
    return ["inline", "separate_rows", "minimal"];
  if (
    id === "header.album_pages_header_position" ||
    id === "footer.album_pages_footer_number_position" ||
    k === "position" ||
    k.endsWith("_position")
  )
    return ["L", "C", "R", "LR", "RL"];
  if (id === "native_pdf.footer_number.scope") return ["document", "section"];
  if (
    id === "native_pdf.header_date.format" ||
    id === "native_pdf.footer_date.format"
  )
    return ["YMD", "DMY", "MDY"];
  if (
    id === "native_pdf.header_date.date_source" ||
    id === "native_pdf.footer_date.date_source"
  )
    return ["generation", "fixed"];
  if (id === "native_pdf.rows.alignment")
    return ["center", "left", "right", "justified"];
  if (id === "native_pdf.stamp_text.width_policy")
    return ["wrap_to_frame", "expand_footprint"];
  if (id === "native_pdf.stamp_text.expanded_width_limit")
    return ["percent", "mm"];
  if (
    id === "data_sources.expand_grouped_ranges" ||
    k === "expand_grouped_ranges"
  )
    return ["placeholders", "detail_fetch"];
  if (
    id === "wikipedia.wikipedia_paragraph_alignment" ||
    k.endsWith("_alignment")
  )
    return ["JUSTIFIED", "LEFT", "CENTER", "RIGHT"];
  if (
    id === "wikipedia.wikipedia_pagination_strategy" ||
    k.endsWith("_pagination_strategy")
  )
    return ["balanced", "conservative", "strict"];
  return null;
}
function configFieldType(field) {
  const current = String(field?.current_value ?? "").trim();
  const template = String(field?.template_value ?? "").trim();
  if (isBooleanValue(current) || isBooleanValue(template)) return "bool";
  if (isFontField(field)) return "font";
  if (configFieldKnownOptions(field?.id, field?.key)) return "enum";
  if (isNumericValue(current) || isNumericValue(template)) return "number";
  return "text";
}
function configFieldHelpHtml(field) {
  const comments = Array.isArray(field?.comments) ? field.comments : [];
  const notes = [];
  if (comments.length) notes.push(...comments);
  if (isFontField(field))
    notes.push(
      "Standard font codes: HN (Helvetica), HB (Helvetica Bold), TN (Times), TB (Times Bold), TR, TI, BI, CN, CO.",
    );
  const type = configFieldType(field);
  if (type === "bool") notes.push("Boolean field: choose true or false.");
  if (type === "number")
    notes.push("Numeric field: enter a valid integer or decimal number.");
  if (!notes.length) return "";
  const text = notes.map((line) => cfgHtml(line)).join("\n");
  return `<details class='cfgInfoDetail'><summary>Help</summary><div class='cfgInfoBody'>${text}</div></details>`;
}
function renderConfigValueInput(field) {
  const fieldId = String(field?.id || "");
  const inputId = configFieldInputId(fieldId);
  const current = String(field?.current_value ?? "");
  const type = configFieldType(field);
  const knownOptions = configFieldKnownOptions(field?.id, field?.key);
  const fontOptions = ["HN", "HB", "TN", "TB", "TR", "TI", "BI", "CN", "CO"];
  const normBool =
    String(current).trim().toLowerCase() === "true" ? "true" : "false";
  const changeHandler =
    fieldId === "runtime.pdf_renderer"
      ? "onConfigRendererModeChanged()"
      : "markConfigEditorDirty()";

  if (type === "bool") {
    return `<select id='${cfgHtml(inputId)}' class='cfgValueInput' data-field-id='${cfgHtml(fieldId)}' onchange='${changeHandler}'><option value='true' ${normBool === "true" ? "selected" : ""}>true</option><option value='false' ${normBool === "false" ? "selected" : ""}>false</option></select><div class='cfgHelpText'>Type: boolean</div>`;
  }

  if (type === "font") {
    const rawFont = stripTomlQuotes(current);
    const fallbackFont = fontOptions.includes(rawFont)
      ? ""
      : `<option value='${cfgHtml(rawFont)}' selected>${cfgHtml(rawFont || "(empty)")}</option>`;
    const options = fontOptions
      .map(
        (opt) =>
          `<option value='${cfgHtml(opt)}' ${rawFont === opt ? "selected" : ""}>${cfgHtml(opt)}</option>`,
      )
      .join("");
    return `<select id='${cfgHtml(inputId)}' class='cfgValueInput' data-field-id='${cfgHtml(fieldId)}' onchange='${changeHandler}'>${fallbackFont}${options}</select><div class='cfgHelpText'>Type: font code</div>`;
  }

  if (type === "enum" && Array.isArray(knownOptions) && knownOptions.length) {
    const rawEnum = stripTomlQuotes(current);
    const fallbackOption = knownOptions.includes(rawEnum)
      ? ""
      : `<option value='${cfgHtml(rawEnum)}' selected>${cfgHtml(rawEnum || "(empty)")}</option>`;
    const options = knownOptions
      .map(
        (opt) =>
          `<option value='${cfgHtml(opt)}' ${rawEnum === opt ? "selected" : ""}>${cfgHtml(opt)}</option>`,
      )
      .join("");
    return `<select id='${cfgHtml(inputId)}' class='cfgValueInput' data-field-id='${cfgHtml(fieldId)}' onchange='${changeHandler}'>${fallbackOption}${options}</select><div class='cfgHelpText'>Type: option list</div>`;
  }

  if (type === "number") {
    return `<input id='${cfgHtml(inputId)}' class='cfgValueInput' data-field-id='${cfgHtml(fieldId)}' type='number' step='any' value='${cfgHtml(current)}' oninput='${changeHandler}'/><div class='cfgHelpText'>Type: number</div>`;
  }

  return `<input id='${cfgHtml(inputId)}' class='cfgValueInput' data-field-id='${cfgHtml(fieldId)}' type='text' value='${cfgHtml(current)}' oninput='${changeHandler}'/>`;
}
function showConfigEditorLoading(message) {
  const loadState = configEditorLoadState();
  const host = configEditorSectionsHost();
  if (host) host.innerHTML = "";
  if (loadState) {
    loadState.innerText = message;
    loadState.classList.remove("cfgHidden");
  }
}
function hideConfigEditorLoading() {
  const loadState = configEditorLoadState();
  if (loadState) loadState.classList.add("cfgHidden");
}

function detectConfigEditorRenderer(valueOverrides = null) {
  const fromOverrides = valueOverrides
    ? valueOverrides["runtime.pdf_renderer"]
    : null;
  if (fromOverrides !== null && fromOverrides !== undefined) {
    return stripTomlQuotes(fromOverrides).toLowerCase() === "albumeasy"
      ? "albumeasy"
      : "native_pdf";
  }
  const input = document.getElementById(
    configFieldInputId("runtime.pdf_renderer"),
  );
  if (input) {
    return stripTomlQuotes(input.value).toLowerCase() === "albumeasy"
      ? "albumeasy"
      : "native_pdf";
  }
  const sections = Array.isArray(configEditorState.sections)
    ? configEditorState.sections
    : [];
  for (const sec of sections) {
    for (const f of sec.fields || []) {
      if (f.id === "runtime.pdf_renderer") {
        return stripTomlQuotes(f.current_value).toLowerCase() === "albumeasy"
          ? "albumeasy"
          : "native_pdf";
      }
    }
  }
  return "native_pdf";
}

function updateRendererModeBadge(renderer) {
  const badge = configEditorModeBadge();
  if (!badge) return;
  if (renderer === "albumeasy") {
    badge.innerText = "Mode: AlbumEasy (.txt) — Template Order";
    badge.classList.add("cfgModeBadgeLegacy");
  } else {
    badge.innerText = "Mode: Native PDF (.stampalbum) — Auto-Grouped";
    badge.classList.remove("cfgModeBadgeLegacy");
  }
}

function positionsMayOverlap(posA, posB) {
  const a = String(posA || "")
    .trim()
    .toUpperCase();
  const b = String(posB || "")
    .trim()
    .toUpperCase();
  if (!a || !b) return false;
  if (a === b) return true;
  // LR occupies L on odd pages & R on even pages; RL occupies R on odd & L on even.
  const oddSlot = (p) => (p === "LR" ? "L" : p === "RL" ? "R" : p);
  const evenSlot = (p) => (p === "LR" ? "R" : p === "RL" ? "L" : p);
  return oddSlot(a) === oddSlot(b) || evenSlot(a) === evenSlot(b);
}

function updateConfigConflictBanner() {
  const banner = configEditorConflictBanner();
  if (!banner) return;
  const values = collectConfigEditorValues();
  if (!Object.keys(values).length) {
    banner.classList.add("cfgHidden");
    banner.innerHTML = "";
    return;
  }
  const renderer = detectConfigEditorRenderer(values);
  if (renderer !== "native_pdf") {
    banner.classList.add("cfgHidden");
    banner.innerHTML = "";
    return;
  }
  const isEnabled = (id) =>
    stripTomlQuotes(values[id] ?? "").toLowerCase() === "true";
  const posVal = (id, fallbackId) => {
    const primary = stripTomlQuotes(values[id] ?? "")
      .trim()
      .toUpperCase();
    if (primary) return primary;
    return fallbackId
      ? stripTomlQuotes(values[fallbackId] ?? "")
          .trim()
          .toUpperCase()
      : "";
  };

  const conflicts = [];
  const checkBand = (bandName, items) => {
    const active = items.filter((it) => it.enabled);
    for (let i = 0; i < active.length; i += 1) {
      for (let j = i + 1; j < active.length; j += 1) {
        const a = active[i];
        const b = active[j];
        if (positionsMayOverlap(a.pos, b.pos)) {
          conflicts.push(
            `<strong>${cfgHtml(bandName)} overlap:</strong> <code>${cfgHtml(a.label)}</code> (${cfgHtml(a.pos)}) and <code>${cfgHtml(b.label)}</code> (${cfgHtml(b.pos)}) share the same horizontal slot. Assign distinct <strong>L</strong>, <strong>C</strong>, and <strong>R</strong> positions so all enabled items fit cleanly on one line.`,
          );
        }
      }
    }
  };

  checkBand("Header", [
    {
      label: "native_pdf.header",
      enabled: isEnabled("native_pdf.header.enabled"),
      pos: posVal(
        "native_pdf.header.position",
        "header.album_pages_header_position",
      ),
    },
    {
      label: "native_pdf.header_number",
      enabled: isEnabled("native_pdf.header_number.enabled"),
      pos: posVal("native_pdf.header_number.position", ""),
    },
    {
      label: "native_pdf.header_date",
      enabled: isEnabled("native_pdf.header_date.enabled"),
      pos: posVal("native_pdf.header_date.position", ""),
    },
  ]);

  const footerNumActive =
    isEnabled("native_pdf.footer_number.enabled") &&
    isEnabled("footer.album_pages_footer_number_enabled");
  checkBand("Footer", [
    {
      label: "native_pdf.footer",
      enabled: isEnabled("native_pdf.footer.enabled"),
      pos: posVal("native_pdf.footer.position", ""),
    },
    {
      label: "native_pdf.footer_number",
      enabled: footerNumActive,
      pos: posVal(
        "native_pdf.footer_number.position",
        "footer.album_pages_footer_number_position",
      ),
    },
    {
      label: "native_pdf.footer_date",
      enabled: isEnabled("native_pdf.footer_date.enabled"),
      pos: posVal("native_pdf.footer_date.position", ""),
    },
  ]);

  if (!conflicts.length) {
    banner.classList.add("cfgHidden");
    banner.innerHTML = "";
    return;
  }

  banner.innerHTML =
    `<strong>Native PDF Header / Footer Position Conflict Detected</strong>` +
    `<div>Both Header and Footer support <strong>L</strong> (left), <strong>C</strong> (center), and <strong>R</strong> (right) on the same line, as long as no two enabled items share a slot:</div>` +
    `<ul>${conflicts.map((c) => `<li>${c}</li>`).join("")}</ul>`;
  banner.classList.remove("cfgHidden");
}

function buildSortedConfigRenderItems(
  rawSections,
  renderer,
  valueOverrides = null,
) {
  const startupFieldIds = [
    "runtime.pdf_renderer",
    "runtime.albumeasy_cli_path",
  ];
  const startupFieldSet = new Set(startupFieldIds);
  const startupMap = new Map();
  const normalizedSections = [];

  rawSections.forEach((section) => {
    const fields = Array.isArray(section?.fields) ? section.fields : [];
    const keepFields = [];
    fields.forEach((field) => {
      const hydrated =
        valueOverrides &&
        Object.prototype.hasOwnProperty.call(valueOverrides, field.id)
          ? { ...field, current_value: valueOverrides[field.id] }
          : { ...field };
      const id = String(hydrated.id || "").trim();
      if (startupFieldSet.has(id)) {
        startupMap.set(id, {
          ...hydrated,
          __startup_section_title: "Startup Quick Settings",
        });
      } else {
        keepFields.push(hydrated);
      }
    });
    if (keepFields.length) {
      normalizedSections.push({ ...section, fields: keepFields });
    }
  });

  const startupFields = startupFieldIds
    .map((id) => startupMap.get(id))
    .filter(Boolean);

  const items = [];
  if (startupFields.length) {
    items.push({
      kind: "section",
      section: {
        id: "startup.quick",
        title: "Startup Quick Settings",
        comments: [
          "Choose your PDF renderer (Native PDF or AlbumEasy) and frequently-used startup settings. Expanded by default.",
        ],
        fields: startupFields,
        __defaultOpen: true,
      },
    });
  }

  if (renderer !== "native_pdf") {
    normalizedSections.forEach((section) =>
      items.push({ kind: "section", section }),
    );
    return items;
  }

  // Native PDF (.stampalbum) mode: auto-sort and group related sections logically.
  const byId = new Map();
  normalizedSections.forEach((section) =>
    byId.set(String(section.id || ""), section),
  );
  const placed = new Set();

  NATIVE_PDF_SECTION_GROUPS.forEach((group) => {
    const groupSections = [];
    group.sections.forEach((secId) => {
      const sec = byId.get(secId);
      if (sec && !placed.has(secId)) {
        placed.add(secId);
        groupSections.push(sec);
      }
    });
    if (groupSections.length) {
      items.push({ kind: "group", group });
      groupSections.forEach((section) =>
        items.push({ kind: "section", section, groupId: group.id }),
      );
    }
  });

  const remaining = normalizedSections.filter(
    (sec) => !placed.has(String(sec.id || "")),
  );
  if (remaining.length) {
    items.push({
      kind: "group",
      group: {
        id: "additional",
        title: "Additional & Preserved Settings",
        subtitle: "Custom or preserved sections from your config file",
      },
    });
    remaining.forEach((section) =>
      items.push({ kind: "section", section, groupId: "additional" }),
    );
  }

  return items;
}

function renderConfigEditorSections(valueOverrides = null) {
  const host = configEditorSectionsHost();
  if (!host) return;

  const rawSections = Array.isArray(configEditorState.sections)
    ? configEditorState.sections
    : [];
  const renderer = detectConfigEditorRenderer(valueOverrides);
  updateRendererModeBadge(renderer);

  const renderItems = buildSortedConfigRenderItems(
    rawSections,
    renderer,
    valueOverrides,
  );

  let fieldCount = 0;
  host.innerHTML = renderItems
    .map((item) => {
      if (item.kind === "group") {
        const g = item.group;
        return `<div class='cfgGroupHeading' data-group-id='${cfgHtml(g.id)}'><span>${cfgHtml(g.title)}</span><span class='cfgGroupSub'>${cfgHtml(g.subtitle || "")}</span></div>`;
      }
      const section = item.section;
      const fields = Array.isArray(section.fields) ? section.fields : [];
      fieldCount += fields.length;
      const sectionId = cfgHtml(section.id || section.title || "section");
      const defaultOpen = !!section.__defaultOpen;
      const collapsedClass = defaultOpen ? "" : " collapsed";
      const groupAttr = item.groupId
        ? ` data-group-id='${cfgHtml(item.groupId)}'`
        : "";
      const sectionComments =
        Array.isArray(section.comments) && section.comments.length
          ? `<p>${section.comments.map((line) => cfgHtml(line)).join(" ")}</p>`
          : "";
      const rows = fields
        .map((field) => {
          const searchCorpus = [
            section.title || "",
            field.key || "",
            field.id || "",
            ...(Array.isArray(field.comments) ? field.comments : []),
          ]
            .join(" ")
            .toLowerCase();
          const fieldType = configFieldType(field);
          const albumBadge = field?.is_album_override
            ? "<span class='badge cfgAlbumBadge'>album override</span>"
            : "";
          return `<div class='cfgFieldRow' data-album-override='${field?.is_album_override ? "1" : "0"}' data-config-search='${cfgHtml(searchCorpus)}'><div class='cfgStaticPane'><div class='cfgKeyRow'><strong>${cfgHtml(field.key || "")}</strong><span class='badge'>${cfgHtml(field.from_template === false ? "Preserved key" : "Template key")}</span>${albumBadge}<span class='cfgTypeTag'>${cfgHtml(fieldType)}</span></div><div class='cfgTemplateBox'><div>Template value</div><code>${cfgHtml(field.template_value || "")}</code></div>${configFieldHelpHtml(field)}</div><div class='cfgEditPane'><label class='cfgValueLabel' for='${cfgHtml(configFieldInputId(field.id))}'>Current value</label>${renderConfigValueInput(field)}</div></div>`;
        })
        .join("");
      return `<section class='cfgSection${collapsedClass}' data-section-id='${sectionId}'${groupAttr} data-default-open='${defaultOpen ? "1" : "0"}'><div class='cfgSectionHead' onclick='toggleConfigSection(this.closest(".cfgSection"))'><div style='display:flex;align-items:center;gap:8px;'><button class='cfgSectionToggle' tabindex='-1' aria-label='Toggle section'>▼</button><div><h4>${cfgHtml(section.title || "Section")}</h4>${sectionComments}</div></div><span class='badge'>Fields: ${fields.length}</span></div><div class='cfgSectionBody'>${rows}</div></section>`;
    })
    .join("");

  const badge = configEditorFieldCountBadge();
  if (badge) badge.innerText = `Fields: ${fieldCount}`;
  filterConfigEditorFields();
  updateConfigConflictBanner();
}

function onConfigRendererModeChanged() {
  const currentValues = collectConfigEditorValues();
  renderConfigEditorSections(currentValues);
  markConfigEditorDirty();
}

function toggleConfigSection(sectionEl) {
  if (!sectionEl) return;
  sectionEl.classList.toggle("collapsed");
}
function collectConfigEditorValues() {
  const values = {};
  document.querySelectorAll(".cfgValueInput[data-field-id]").forEach((el) => {
    values[el.getAttribute("data-field-id")] = String(el.value ?? "");
  });
  return values;
}
function configEditorIsDirty() {
  const currentValues = collectConfigEditorValues();
  const originalValues = configEditorState.originalValues || {};
  const currentKeys = Object.keys(currentValues).sort();
  const originalKeys = Object.keys(originalValues).sort();
  if (currentKeys.length !== originalKeys.length) return true;
  for (let idx = 0; idx < currentKeys.length; idx += 1) {
    if (currentKeys[idx] !== originalKeys[idx]) return true;
    if (
      String(currentValues[currentKeys[idx]]) !==
      String(originalValues[currentKeys[idx]])
    )
      return true;
  }
  return false;
}
function markConfigEditorDirty() {
  if (!configEditorState.open) return;
  setConfigEditorStatus(
    configEditorIsDirty() ? "Config changes pending" : "Config unchanged",
  );
  updateConfigConflictBanner();
}
function openConfigEditorBackdrop() {
  const backdrop = configEditorBackdrop();
  if (backdrop) backdrop.style.display = "flex";
  configEditorState.open = true;
}
function closeConfigEditorBackdrop() {
  const backdrop = configEditorBackdrop();
  if (backdrop) backdrop.style.display = "none";
  configEditorState.open = false;
}
async function openConfigEditor() {
  if (configEditorState.loading || configEditorState.saving) return;
  configEditorState.loading = true;
  openConfigEditorBackdrop();
  showConfigEditorLoading(
    "Loading config template, comments, and current values...",
  );
  setConfigEditorStatus("Loading config editor...");
  try {
    const response = await fetch("/api/config-editor");
    const payload = await response.json();
    if (!payload.ok)
      throw new Error(payload.message || "Failed to load config editor data.");
    configEditorState.sections = payload.sections || [];
    configEditorState.albumName = String(payload.album_name || "");
    configEditorState.hasAlbumOverride = !!payload.has_album_override;
    configEditorState.showOverridesOnly = false;
    configEditorState.saveTarget = configEditorState.albumName
      ? "album"
      : "global";
    hideConfigEditorLoading();
    renderConfigEditorSections();
    configEditorState.originalValues = collectConfigEditorValues();
    refreshConfigEditorModeUi();
    const searchInput = configEditorSearchInput();
    if (searchInput) searchInput.value = "";
    setConfigEditorStatus("Config editor ready");
  } catch (error) {
    showConfigEditorLoading("Failed to load config editor: " + error);
    setConfigEditorStatus("Config editor failed to load");
  } finally {
    configEditorState.loading = false;
  }
}
function filterConfigEditorFields() {
  const query = String(configEditorSearchInput()?.value || "")
    .trim()
    .toLowerCase();
  const overridesOnly = configEditorState.showOverridesOnly;
  const sections = document.querySelectorAll(".cfgSection");
  const visibleGroups = new Set();
  sections.forEach((section) => {
    const rows = section.querySelectorAll(".cfgFieldRow[data-config-search]");
    const groupId = section.getAttribute("data-group-id");
    if (!query && !overridesOnly) {
      section.classList.remove("cfgHidden");
      rows.forEach((row) => row.classList.remove("cfgHidden"));
      const isDefaultOpen = section.getAttribute("data-default-open") === "1";
      section.classList.toggle("collapsed", !isDefaultOpen);
      if (groupId) visibleGroups.add(groupId);
      return;
    }
    let anyVisible = false;
    rows.forEach((row) => {
      const corpus = String(row.getAttribute("data-config-search") || "");
      const matchesQuery = !query || corpus.includes(query);
      const matchesOverride =
        !overridesOnly || row.getAttribute("data-album-override") === "1";
      const hidden = !matchesQuery || !matchesOverride;
      row.classList.toggle("cfgHidden", hidden);
      if (!hidden) anyVisible = true;
    });
    section.classList.toggle("cfgHidden", !anyVisible);
    if (anyVisible) {
      section.classList.remove("collapsed");
      if (groupId) visibleGroups.add(groupId);
    } else {
      section.classList.add("collapsed");
    }
  });
  document
    .querySelectorAll(".cfgGroupHeading[data-group-id]")
    .forEach((heading) => {
      const gid = heading.getAttribute("data-group-id");
      heading.classList.toggle(
        "cfgHidden",
        (query || overridesOnly) && !visibleGroups.has(gid),
      );
    });
}
function toggleConfigEditorOverrideFilter() {
  if (!configEditorState.hasAlbumOverride) return;
  configEditorState.showOverridesOnly = !configEditorState.showOverridesOnly;
  refreshConfigEditorModeUi();
  filterConfigEditorFields();
  setConfigEditorStatus(
    configEditorState.showOverridesOnly
      ? "Showing album override fields only"
      : "Showing all config fields",
  );
}
function configEditorSaveTargetLabel() {
  return configEditorState.saveTarget === "album"
    ? `album override (${configEditorState.albumName || "current"})`
    : "global config.toml";
}
function configEditorFieldMetaMap() {
  const fieldMeta = {};
  (Array.isArray(configEditorState.sections)
    ? configEditorState.sections
    : []
  ).forEach((section) => {
    (Array.isArray(section.fields) ? section.fields : []).forEach((field) => {
      fieldMeta[field.id] = {
        key: field.key || field.id || "field",
        comments: Array.isArray(field.comments) ? field.comments : [],
        section: section.title || "Section",
      };
    });
  });
  return fieldMeta;
}
function configEditorChangeList(values = collectConfigEditorValues()) {
  const originalValues = configEditorState.originalValues || {};
  const metaMap = configEditorFieldMetaMap();
  const changes = [];
  Object.keys(values).forEach((fieldId) => {
    const before = String(originalValues[fieldId] ?? "");
    const after = String(values[fieldId] ?? "");
    if (before === after) return;
    const meta = metaMap[fieldId] || {
      key: fieldId,
      comments: [],
      section: "Section",
    };
    let kind = "updated";
    if (!before && after) kind = "added";
    else if (before && !after) kind = "removed";
    const reason = meta.comments.length ? meta.comments[0] : "";
    changes.push({
      fieldId,
      key: meta.key,
      section: meta.section,
      before,
      after,
      kind,
      reason,
    });
  });
  return changes;
}
function configEditorChangeSummaryHtml(values = collectConfigEditorValues()) {
  const changes = configEditorChangeList(values);
  if (!changes.length)
    return '<p class="cfgConfirmBody">No field values have changed yet.</p>';
  const buckets = { added: [], removed: [], updated: [] };
  changes.forEach((change) => {
    buckets[change.kind].push(change);
  });
  const renderItem = (change) => {
    const beforeText = cfgHtml(change.before || "(empty)");
    const afterText = cfgHtml(change.after || "(empty)");
    const reasonText = change.reason
      ? `<div class='cfgConfirmReason'>Reason: ${cfgHtml(change.reason)}</div>`
      : "";
    return `<li><strong>${cfgHtml(change.key)}</strong> <span class='cfgChangeKind'>${cfgHtml(change.kind)}</span> <span class='cfgChangeValue'>${beforeText} → ${afterText}</span>${reasonText}</li>`;
  };
  const sections = [];
  if (buckets.added.length)
    sections.push(
      `<div class='cfgConfirmGroup'><div class='cfgConfirmGroupTitle'>Added</div><ul>${buckets.added.map(renderItem).join("")}</ul></div>`,
    );
  if (buckets.removed.length)
    sections.push(
      `<div class='cfgConfirmGroup'><div class='cfgConfirmGroupTitle'>Removed</div><ul>${buckets.removed.map(renderItem).join("")}</ul></div>`,
    );
  if (buckets.updated.length)
    sections.push(
      `<div class='cfgConfirmGroup'><div class='cfgConfirmGroupTitle'>Updated</div><ul>${buckets.updated.map(renderItem).join("")}</ul></div>`,
    );
  return `<div class='cfgConfirmBody'>${sections.join("")}</div>`;
}
function configEditorSaveConfirmChoice(values = collectConfigEditorValues()) {
  return new Promise((resolve) => {
    const changes = configEditorChangeList(values);
    const targetLabel = configEditorSaveTargetLabel();
    const changeSummary = configEditorChangeSummaryHtml(values);
    const changeCountText = changes.length
      ? `Changed fields (${changes.length})`
      : "No field values have changed yet.";
    const dlg = document.createElement("dialog");
    dlg.className = "cfgConfirmDialog";
    dlg.innerHTML =
      `<h4 class='cfgConfirmTitle'>Save config changes?</h4>` +
      `<p class='cfgConfirmBody'>This will write to ${cfgHtml(targetLabel)} and reload the review UI.</p>` +
      `<p class='cfgConfirmBody'><strong>${cfgHtml(changeCountText)}</strong></p>` +
      changeSummary +
      "<div class='cfgConfirmActions'>" +
      "<button id='_cfg_cancel' class='cfgSecondaryBtn'>Keep Editing</button>" +
      "<button id='_cfg_save' class='cfgPrimaryBtn'>Save</button>" +
      "</div>";
    document.body.appendChild(dlg);
    dlg.showModal();
    const finish = (choice) => {
      dlg.close();
      dlg.remove();
      resolve(choice);
    };
    dlg.querySelector("#_cfg_save").onclick = () => finish("save");
    dlg.querySelector("#_cfg_cancel").onclick = () => finish("cancel");
    dlg.addEventListener("cancel", () => finish("cancel"));
  });
}
function configEditorExitChoice(message) {
  return new Promise((resolve) => {
    const dlg = document.createElement("dialog");
    dlg.className = "cfgConfirmDialog";
    const target =
      configEditorState.saveTarget === "album"
        ? `album override (${configEditorState.albumName || "current"})`
        : "global config.toml";
    dlg.innerHTML =
      `<h4 class='cfgConfirmTitle'>${cfgHtml(message || "Save config changes?")}</h4>` +
      `<p class='cfgConfirmBody'>Save applies changes to ${cfgHtml(target)} and reloads the review UI. Discard closes the editor without saving.</p>` +
      "<div class='cfgConfirmActions'>" +
      "<button id='_cfg_cancel' class='cfgSecondaryBtn'>Continue Editing</button>" +
      "<button id='_cfg_discard' class='cfgDangerBtn'>Discard</button>" +
      "<button id='_cfg_save' class='cfgPrimaryBtn'>Save</button>" +
      "</div>";
    document.body.appendChild(dlg);
    dlg.showModal();
    const finish = (choice) => {
      dlg.close();
      dlg.remove();
      resolve(choice);
    };
    dlg.querySelector("#_cfg_save").onclick = () => finish("save");
    dlg.querySelector("#_cfg_discard").onclick = () => finish("discard");
    dlg.querySelector("#_cfg_cancel").onclick = () => finish("cancel");
    dlg.addEventListener("cancel", () => finish("cancel"));
  });
}
async function requestCloseConfigEditor() {
  if (
    !configEditorState.open ||
    configEditorState.loading ||
    configEditorState.saving
  ) {
    closeConfigEditorBackdrop();
    return;
  }
  if (!configEditorIsDirty()) {
    closeConfigEditorBackdrop();
    setConfigEditorStatus("Config editor closed");
    return;
  }
  const choice = await configEditorExitChoice(
    "Save config changes before closing?",
  );
  if (choice === "save") {
    await saveConfigEditorChanges(true);
    return;
  }
  if (choice === "discard") {
    closeConfigEditorBackdrop();
    setConfigEditorStatus("Config changes discarded");
  }
}
async function saveConfigEditorChanges(skipConfirm = false) {
  if (configEditorState.saving) return false;
  const values = collectConfigEditorValues();
  if (!skipConfirm) {
    const confirmChoice = await configEditorSaveConfirmChoice(values);
    if (confirmChoice !== "save") return false;
  }
  configEditorState.saving = true;
  const saveTarget =
    configEditorState.saveTarget === "album" ? "album" : "global";
  const endpoint =
    saveTarget === "album"
      ? "/api/config-editor-save-album"
      : "/api/config-editor-save";
  const savingLabel =
    saveTarget === "album"
      ? `Saving album override (${configEditorState.albumName || "current"})...`
      : "Saving global config.toml...";
  setConfigEditorStatus(savingLabel);
  if (typeof setBusy === "function") setBusy(true, savingLabel);
  try {
    const response = await fetch(endpoint, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ values }),
    });
    const payload = await response.json();
    if (!payload.ok)
      throw new Error(payload.message || "Failed to save config values.");
    configEditorState.originalValues = { ...values };
    closeConfigEditorBackdrop();
    setConfigEditorStatus(payload.message || "Config saved.");
    if (typeof setBusy === "function") setBusy(false, "");
    if (payload.reload_required) {
      if (typeof setBusy === "function")
        setBusy(true, "Config saved. Reloading review UI...");
      setTimeout(() => {
        window.location.reload();
      }, 1600);
    }
    return true;
  } catch (error) {
    if (typeof setBusy === "function") setBusy(false, "");
    setConfigEditorStatus("Config save failed");
    alert("Config save failed: " + error);
    return false;
  } finally {
    configEditorState.saving = false;
  }
}
function confirmDestructiveConfigAction(
  message,
  title = "Permanent deletion warning",
  confirmLabel = "Delete permanently",
) {
  return new Promise((resolve) => {
    const dlg = document.createElement("dialog");
    dlg.className = "cfgDestructiveDialog";
    dlg.innerHTML =
      "<div class='cfgDestructiveHead'></div>" +
      "<div class='cfgDestructiveBody'></div>" +
      "<div class='cfgDestructiveActions'>" +
      "<button type='button' class='cfgSecondaryBtn cfgDestructiveCancel'>Cancel</button>" +
      "<button type='button' class='cfgDestructiveConfirm'></button>" +
      "</div>";
    dlg.querySelector(".cfgDestructiveHead").textContent = String(title || "");
    dlg.querySelector(".cfgDestructiveBody").textContent = String(
      message || "",
    );
    dlg.querySelector(".cfgDestructiveConfirm").textContent = String(
      confirmLabel || "",
    );
    let settled = false;
    const finish = (confirmed) => {
      if (settled) return;
      settled = true;
      dlg.close();
      dlg.remove();
      resolve(confirmed);
    };
    dlg
      .querySelector(".cfgDestructiveCancel")
      ?.addEventListener("click", () => finish(false));
    dlg
      .querySelector(".cfgDestructiveConfirm")
      ?.addEventListener("click", () => finish(true));
    dlg.addEventListener(
      "cancel",
      (event) => {
        event.preventDefault();
        finish(false);
      },
      { once: true },
    );
    dlg.addEventListener(
      "close",
      () => {
        if (document.body.contains(dlg)) finish(false);
      },
      { once: true },
    );
    document.body.appendChild(dlg);
    dlg.showModal();
  });
}

async function deleteAlbumConfigOverride() {
  if (configEditorState.saving || configEditorState.loading) return;
  if (!configEditorState.albumName) return;
  const ok = await confirmDestructiveConfigAction(
    `Delete album override config for ${configEditorState.albumName}?\n\nThis permanently removes Albums/${configEditorState.albumName}/config.toml and falls back to global config.toml.`,
    "Delete album override warning",
    "Delete Album Override",
  );
  if (!ok) return;
  configEditorState.saving = true;
  setConfigEditorStatus(
    `Deleting album override for ${configEditorState.albumName}...`,
  );
  if (typeof setBusy === "function")
    setBusy(
      true,
      `Deleting album override for ${configEditorState.albumName}...`,
    );
  try {
    const response = await fetch("/api/config-editor-delete-album-override", {
      method: "POST",
    });
    const payload = await response.json();
    if (!payload.ok)
      throw new Error(payload.message || "Failed to delete album override.");
    closeConfigEditorBackdrop();
    setConfigEditorStatus(payload.message || "Album override deleted.");
    if (typeof setBusy === "function") setBusy(false, "");
    if (payload.reload_required) {
      if (typeof setBusy === "function")
        setBusy(true, "Album override deleted. Reloading review UI...");
      setTimeout(() => {
        window.location.reload();
      }, 1600);
    }
  } catch (error) {
    if (typeof setBusy === "function") setBusy(false, "");
    setConfigEditorStatus("Delete override failed");
    alert("Delete override failed: " + error);
  } finally {
    configEditorState.saving = false;
  }
}
window.addEventListener("beforeunload", (event) => {
  if (!configEditorState.open || !configEditorIsDirty()) return;
  event.preventDefault();
  event.returnValue = "";
});
configEditorBackdrop()?.addEventListener("click", (event) => {
  if (event.target === configEditorBackdrop()) requestCloseConfigEditor();
});
