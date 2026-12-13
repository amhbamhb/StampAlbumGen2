// ===== Album Text Blocks Manager Modal Controller =====
const tbState = {
    tableReady: true,
    country: '',
    blocks: [],
    seriesChoices: [],
    yearChoices: [],
    selectedId: null, // null = editing new unsaved draft
    draftSource: 'manual',
    dirty: false,
    viewMode: 'split',
    loaded: false,
};

function tbEsc(str) {
    return String(str ?? '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

function tbDefaultStyle() {
    return {
        font: 'TN',
        size_pt: 11.0,
        align: 'LEFT',
        color: 'black',
        pad_l_mm: 0.0,
        pad_r_mm: 0.0,
        vspace_mm: 4.0,
        line_spacing: 1.25,
        format: 'markdown',
        columns: '1',
        column_gap_mm: 6.0,
        column_flow: 'balanced',
        column_rule_mm: 0.0,
        column_rule_color: 'lightgrey',
        title_span: false,
        box_border_mm: 0.0,
        box_border_color: 'grey',
        box_fill: 'none',
        box_pad_mm: 4.0,
        keep_together: false,
    };
}

function tbSetStatus(msg, level) {
    const el = document.getElementById('tbModalStatus');
    if (!el) return;
    el.textContent = msg;
    el.className = 'tbModalStatus' + (level ? ` is-${level}` : '');
}

function tbUpdateBadgeCount(count) {
    const n = Number(count) || 0;
    const badge = document.getElementById('reviewTextBlocksBadge');
    if (badge) badge.textContent = String(n);
    const leftBadge = document.getElementById('leftTextBlocksBadge');
    if (leftBadge) {
        leftBadge.textContent = String(n);
        leftBadge.style.display = n > 0 ? 'inline-flex' : 'none';
    }
    const hdr = document.getElementById('tbHeaderCountBadge');
    if (hdr) hdr.textContent = `${n} Enabled`;
}

async function refreshTextBlocksBadge() {
    try {
        const res = await fetch('/api/text-blocks');
        if (!res.ok) return;
        const data = await res.json();
        if (data && data.ok) {
            tbState.tableReady = !!data.table_ready;
            tbState.country = data.country || (typeof payload !== 'undefined' ? payload.album_name : '');
            tbState.blocks = Array.isArray(data.blocks) ? data.blocks : [];
            tbState.seriesChoices = Array.isArray(data.series_choices) ? data.series_choices : [];
            tbState.yearChoices = Array.isArray(data.year_choices) ? data.year_choices : [];
            tbState.loaded = true;
            tbUpdateBadgeCount(data.enabled_count || 0);
        }
    } catch (_err) {
        // Silent background badge refresh
    }
}

async function tbLoadFromServer() {
    tbSetStatus('Loading text blocks\u2026');
    const res = await fetch('/api/text-blocks');
    const data = await res.json();
    if (!res.ok || !data.ok) {
        tbSetStatus((data && data.error) || 'Failed loading text blocks.', 'err');
        return false;
    }
    tbState.tableReady = !!data.table_ready;
    tbState.country = data.country || (typeof payload !== 'undefined' ? payload.album_name : '');
    tbState.blocks = Array.isArray(data.blocks) ? data.blocks : [];
    tbState.seriesChoices = Array.isArray(data.series_choices) ? data.series_choices : [];
    tbState.yearChoices = Array.isArray(data.year_choices) ? data.year_choices : [];
    tbState.loaded = true;

    const countryEl = document.getElementById('tbCountryName');
    if (countryEl) countryEl.textContent = tbState.country || 'Country';
    const topicInput = document.getElementById('tbImportTopic');
    if (topicInput && !topicInput.value.trim()) {
        topicInput.value = tbState.country || '';
    }

    const upgradeBanner = document.getElementById('tbUpgradeBanner');
    if (upgradeBanner) {
        upgradeBanner.style.display = tbState.tableReady ? 'none' : 'flex';
    }
    const saveBtn = document.getElementById('tbSaveBtn');
    if (saveBtn) saveBtn.disabled = !tbState.tableReady;

    tbUpdateBadgeCount(data.enabled_count || 0);
    tbPopulateAnchorPickers();
    tbRenderBlockList();
    tbSetStatus(tbState.tableReady ? 'Ready' : 'Enable DB Update #6 above to save text blocks.', tbState.tableReady ? '' : 'warn');
    return true;
}

function tbPopulateAnchorPickers() {
    const seriesSelect = document.getElementById('tbAnchorSeriesSelect');
    if (seriesSelect) {
        const cur = seriesSelect.value;
        let opts = `<option value=''>-- Select a Series --</option>`;
        for (const s of tbState.seriesChoices) {
            opts += `<option value="${tbEsc(s)}">${tbEsc(s)}</option>`;
        }
        seriesSelect.innerHTML = opts;
        if (cur) seriesSelect.value = cur;
    }
    const yearList = document.getElementById('tbYearDatalist');
    if (yearList) {
        yearList.innerHTML = tbState.yearChoices
            .map(y => `<option value="${tbEsc(y)}"></option>`)
            .join('');
    }
}

function tbPlacementLabel(anchorType) {
    switch (String(anchorType || '')) {
        case 'country_intro': return 'Country Intro';
        case 'standalone_page': return 'Standalone Page';
        case 'series_above': return 'Above Series';
        case 'series_below': return 'Below Series';
        case 'appendix': return 'Appendix';
        default: return anchorType || 'Block';
    }
}

function tbColumnSummaryTag(style) {
    const cols = String((style && style.columns) || '1').trim();
    if (!cols || cols === '1') return '';
    if (cols.includes(':')) return `${cols} Cols`;
    return `${cols}-Col`;
}

function tbRenderBlockList() {
    const listEl = document.getElementById('tbBlockList');
    const countEl = document.getElementById('tbBlockListCount');
    if (countEl) countEl.textContent = String(tbState.blocks.length);
    if (!listEl) return;

    if (!tbState.blocks.length) {
        listEl.innerHTML = `<div class='tbEmptyList'>No saved text blocks yet.<br/>Click <strong>+ New</strong> or <strong>Import Wikipedia&#8230;</strong> to get started.</div>`;
        return;
    }

    listEl.innerHTML = tbState.blocks.map((blk, idx) => {
        const selected = tbState.selectedId !== null && blk.id === tbState.selectedId;
        const colTag = tbColumnSummaryTag(blk.style);
        const hasBox = blk.style && ((Number(blk.style.box_border_mm) > 0) || (blk.style.box_fill && blk.style.box_fill !== 'none'));
        const anchorNote = (blk.anchor_type === 'series_above' || blk.anchor_type === 'series_below' || blk.anchor_type === 'standalone_page') && blk.anchor_key
            ? ` (${blk.anchor_key})`
            : '';
        return `
            <div class='tbBlockItem ${selected ? 'is-selected' : ''} ${blk.enabled ? '' : 'is-disabled'}'
                 role='option' aria-selected='${selected ? 'true' : 'false'}'
                 onclick='tbSelectBlock(${idx})'>
                <div class='tbBlockItemTop'>
                    <span class='tbBlockStatusDot ${blk.enabled ? 'on' : 'off'}' title='${blk.enabled ? 'Enabled in album' : 'Disabled'}'>${blk.enabled ? '&#10003;' : '&ndash;'}</span>
                    <span class='tbBlockItemTitle' title='${tbEsc(blk.title)}'>${tbEsc(blk.title)}</span>
                </div>
                <div class='tbBlockItemMeta'>
                    <div class='tbBlockItemBadges'>
                        <span class='tbMiniTag tbMiniTagAccent'>${tbEsc(tbPlacementLabel(blk.anchor_type) + anchorNote)}</span>
                        ${colTag ? `<span class='tbMiniTag'>${tbEsc(colTag)}</span>` : ''}
                        ${hasBox ? `<span class='tbMiniTag'>Box</span>` : ''}
                    </div>
                    <div class='tbReorderBtns'>
                        <button type='button' class='tbReorderBtn' title='Move up' ${idx === 0 ? 'disabled' : ''} onclick='event.stopPropagation(); tbMoveBlock(${idx}, -1)'>&#8593;</button>
                        <button type='button' class='tbReorderBtn' title='Move down' ${idx === tbState.blocks.length - 1 ? 'disabled' : ''} onclick='event.stopPropagation(); tbMoveBlock(${idx}, 1)'>&#8595;</button>
                    </div>
                </div>
            </div>
        `;
    }).join('');
}

function tbPopulateEditor(block) {
    const b = block || {
        id: null,
        title: '',
        anchor_type: 'country_intro',
        anchor_key: '',
        enabled: true,
        page_break_before: true,
        page_break_after: true,
        body_markdown: '',
        style: tbDefaultStyle(),
        source: 'manual',
    };
    const st = Object.assign(tbDefaultStyle(), b.style || {});

    tbState.selectedId = b.id != null ? b.id : null;
    tbState.draftSource = b.source || 'manual';
    tbState.dirty = false;

    const setVal = (id, val) => { const el = document.getElementById(id); if (el) el.value = val; };
    const setChk = (id, val) => { const el = document.getElementById(id); if (el) el.checked = !!val; };

    setVal('tbTitleInput', b.title || '');
    setChk('tbEnabledCheck', b.enabled !== false);
    setVal('tbAnchorTypeSelect', b.anchor_type || 'country_intro');
    setChk('tbPageBreakBefore', b.page_break_before !== false);
    setChk('tbPageBreakAfter', b.page_break_after !== false);

    // Ensure target series exists as an option even if series isn't currently in choices
    const seriesSelect = document.getElementById('tbAnchorSeriesSelect');
    if (seriesSelect && b.anchor_key && (b.anchor_type === 'series_above' || b.anchor_type === 'series_below')) {
        const exists = Array.from(seriesSelect.options).some(o => o.value === b.anchor_key);
        if (!exists) {
            const opt = document.createElement('option');
            opt.value = b.anchor_key;
            opt.textContent = b.anchor_key;
            seriesSelect.appendChild(opt);
        }
        seriesSelect.value = b.anchor_key;
    } else if (seriesSelect) {
        seriesSelect.value = '';
    }
    setVal('tbAnchorYearInput', b.anchor_type === 'standalone_page' ? (b.anchor_key || '') : '');
    tbUpdatePlacementVisibility();

    const srcBadge = document.getElementById('tbSourceBadge');
    if (srcBadge) srcBadge.textContent = `Source: ${tbState.draftSource}`;

    // Style fields
    setVal('tbStyleFont', st.font || 'TN');
    setVal('tbStyleSize', String(st.size_pt ?? 11));
    setVal('tbStyleAlign', String(st.align || 'LEFT').toLowerCase());
    setVal('tbStyleColor', st.color || 'black');
    const colPicker = document.getElementById('tbStyleColorPicker');
    if (colPicker && /^#[0-9a-fA-F]{6}$/.test(st.color || '')) {
        colPicker.value = st.color;
    } else if (colPicker) {
        colPicker.value = '#000000';
    }
    setVal('tbStyleFormat', st.format || 'markdown');
    setVal('tbStyleLineSpacing', String(st.line_spacing ?? 1.25));
    setVal('tbStylePadL', String(st.pad_l_mm ?? 0));
    setVal('tbStylePadR', String(st.pad_r_mm ?? 0));
    setVal('tbStyleVspace', String(st.vspace_mm ?? 4));

    const knownPresets = ['1', '2', '3', '60:40', '40:60', '30:40:30'];
    const colVal = String(st.columns || '1').trim();
    if (knownPresets.includes(colVal)) {
        setVal('tbStyleColumnsPreset', colVal);
        setVal('tbStyleColumnsCustom', '');
    } else {
        setVal('tbStyleColumnsPreset', 'custom');
        setVal('tbStyleColumnsCustom', colVal);
    }
    tbUpdateColumnsCustomVisibility();

    setVal('tbStyleColGap', String(st.column_gap_mm ?? 6));
    setVal('tbStyleColFlow', st.column_flow || 'balanced');
    setChk('tbStyleTitleSpan', !!st.title_span);
    setVal('tbStyleColRule', String(st.column_rule_mm ?? 0));
    setVal('tbStyleColRuleColor', st.column_rule_color || 'lightgrey');

    setVal('tbStyleBoxBorder', String(st.box_border_mm ?? 0));
    setVal('tbStyleBoxBorderColor', st.box_border_color || 'grey');
    setVal('tbStyleBoxFill', st.box_fill || 'none');
    setVal('tbStyleBoxPad', String(st.box_pad_mm ?? 4));
    setChk('tbStyleKeepTogether', !!st.keep_together);

    setVal('tbBodyTextarea', b.body_markdown || '');

    const delBtn = document.getElementById('tbDeleteBtn');
    if (delBtn) delBtn.disabled = (tbState.selectedId === null);

    const pdfLink = document.getElementById('tbOpenPreviewPdfLink');
    if (pdfLink) pdfLink.style.display = 'none';

    tbRenderBlockList();
    tbRenderLivePreview();
}

function tbReadDraftFromForm() {
    const getVal = (id, fallback = '') => {
        const el = document.getElementById(id);
        return el ? String(el.value) : fallback;
    };
    const getNum = (id, fallback) => {
        const n = Number(getVal(id, String(fallback)));
        return Number.isFinite(n) ? n : fallback;
    };
    const getChk = (id) => !!document.getElementById(id)?.checked;

    const anchorType = getVal('tbAnchorTypeSelect', 'country_intro');
    let anchorKey = '';
    if (anchorType === 'series_above' || anchorType === 'series_below') {
        anchorKey = getVal('tbAnchorSeriesSelect', '').trim();
    } else if (anchorType === 'standalone_page') {
        anchorKey = getVal('tbAnchorYearInput', '').trim();
    }

    const colPreset = getVal('tbStyleColumnsPreset', '1');
    const columns = colPreset === 'custom'
        ? (getVal('tbStyleColumnsCustom', '50:50').trim() || '1')
        : colPreset;

    const existing = tbState.blocks.find(b => b.id === tbState.selectedId);

    return {
        id: tbState.selectedId,
        country: tbState.country || (typeof payload !== 'undefined' ? payload.album_name : ''),
        title: getVal('tbTitleInput', '').trim(),
        anchor_type: anchorType,
        anchor_key: anchorKey,
        sort_order: existing ? existing.sort_order : 0,
        enabled: getChk('tbEnabledCheck'),
        page_break_before: getChk('tbPageBreakBefore'),
        page_break_after: getChk('tbPageBreakAfter'),
        body_markdown: getVal('tbBodyTextarea', ''),
        source: tbState.draftSource || 'manual',
        style: {
            font: getVal('tbStyleFont', 'TN'),
            size_pt: getNum('tbStyleSize', 11.0),
            align: getVal('tbStyleAlign', 'left').toUpperCase(),
            color: getVal('tbStyleColor', 'black').trim() || 'black',
            pad_l_mm: getNum('tbStylePadL', 0.0),
            pad_r_mm: getNum('tbStylePadR', 0.0),
            vspace_mm: getNum('tbStyleVspace', 4.0),
            line_spacing: getNum('tbStyleLineSpacing', 1.25),
            format: getVal('tbStyleFormat', 'markdown'),
            columns,
            column_gap_mm: getNum('tbStyleColGap', 6.0),
            column_flow: getVal('tbStyleColFlow', 'balanced'),
            column_rule_mm: getNum('tbStyleColRule', 0.0),
            column_rule_color: getVal('tbStyleColRuleColor', 'lightgrey').trim() || 'lightgrey',
            title_span: getChk('tbStyleTitleSpan'),
            box_border_mm: getNum('tbStyleBoxBorder', 0.0),
            box_border_color: getVal('tbStyleBoxBorderColor', 'grey').trim() || 'grey',
            box_fill: getVal('tbStyleBoxFill', 'none').trim() || 'none',
            box_pad_mm: getNum('tbStyleBoxPad', 4.0),
            keep_together: getChk('tbStyleKeepTogether'),
        },
    };
}

function tbUpdatePlacementVisibility() {
    const anchorType = document.getElementById('tbAnchorTypeSelect')?.value || 'country_intro';
    const seriesWrap = document.getElementById('tbAnchorSeriesWrap');
    const yearWrap = document.getElementById('tbAnchorYearWrap');
    if (seriesWrap) {
        seriesWrap.style.display = (anchorType === 'series_above' || anchorType === 'series_below') ? 'flex' : 'none';
    }
    if (yearWrap) {
        yearWrap.style.display = (anchorType === 'standalone_page') ? 'flex' : 'none';
    }
}

function tbOnPlacementChange() {
    const anchorType = document.getElementById('tbAnchorTypeSelect')?.value || 'country_intro';
    tbUpdatePlacementVisibility();
    // Apply sensible page-break defaults when switching between standalone vs inline series notes
    if (tbState.selectedId === null) {
        const isInline = (anchorType === 'series_above' || anchorType === 'series_below');
        const pbBefore = document.getElementById('tbPageBreakBefore');
        const pbAfter = document.getElementById('tbPageBreakAfter');
        if (pbBefore) pbBefore.checked = !isInline;
        if (pbAfter) pbAfter.checked = !isInline;
    }
    tbMarkDirty();
}

function tbUpdateColumnsCustomVisibility() {
    const preset = document.getElementById('tbStyleColumnsPreset')?.value || '1';
    const customWrap = document.getElementById('tbStyleColumnsCustomWrap');
    if (customWrap) customWrap.style.display = (preset === 'custom') ? 'flex' : 'none';
}

function tbOnColumnsPresetChange() {
    tbUpdateColumnsCustomVisibility();
    tbOnStyleChange();
}

function tbSyncColorInput(pickerId, textId) {
    const p = document.getElementById(pickerId);
    const t = document.getElementById(textId);
    if (p && t) {
        t.value = p.value;
        tbOnStyleChange();
    }
}

function tbApplyBoxPreset(fillColor, borderMm) {
    const fillEl = document.getElementById('tbStyleBoxFill');
    const borderEl = document.getElementById('tbStyleBoxBorder');
    if (fillEl) fillEl.value = fillColor;
    if (borderEl) borderEl.value = String(borderMm);
    tbOnStyleChange();
}

function tbMarkDirty() {
    tbState.dirty = true;
}

function tbOnStyleChange() {
    tbMarkDirty();
    tbRenderLivePreview();
}

function tbOnBodyInput() {
    tbMarkDirty();
    tbRenderLivePreview();
}

function tbSetViewMode(mode) {
    tbState.viewMode = mode;
    const ws = document.getElementById('tbWorkspace');
    if (ws) {
        ws.className = `tbWorkspace mode-${mode}`;
    }
    for (const m of ['edit', 'split', 'preview']) {
        const btn = document.getElementById(`tbViewBtn_${m}`);
        if (btn) btn.classList.toggle('is-active', m === mode);
    }
    if (mode !== 'edit') tbRenderLivePreview();
}

function tbSafeCssColor(raw, fallback) {
    const val = String(raw || '').trim();
    if (/^(#[0-9a-f]{3}|#[0-9a-f]{6}|#[0-9a-f]{8}|[a-z]{1,32})$/i.test(val)) {
        return val;
    }
    return fallback;
}

function tbAppendInlineMarkdown(parent, raw) {
    const text = String(raw ?? '');
    const tokenRe = /`([^`]+)`|\*\*\*([^*]+)\*\*\*|\*\*([^*]+)\*\*|\*([^*]+)\*/g;
    let lastIdx = 0;
    let match;
    while ((match = tokenRe.exec(text)) !== null) {
        if (match.index > lastIdx) {
            parent.appendChild(document.createTextNode(text.slice(lastIdx, match.index)));
        }
        if (match[1] !== undefined) {
            const codeEl = document.createElement('code');
            codeEl.textContent = match[1];
            parent.appendChild(codeEl);
        } else if (match[2] !== undefined) {
            const strongEl = document.createElement('strong');
            const emEl = document.createElement('em');
            emEl.textContent = match[2];
            strongEl.appendChild(emEl);
            parent.appendChild(strongEl);
        } else if (match[3] !== undefined) {
            const strongEl = document.createElement('strong');
            strongEl.textContent = match[3];
            parent.appendChild(strongEl);
        } else if (match[4] !== undefined) {
            const emEl = document.createElement('em');
            emEl.textContent = match[4];
            parent.appendChild(emEl);
        }
        lastIdx = tokenRe.lastIndex;
    }
    if (lastIdx < text.length) {
        parent.appendChild(document.createTextNode(text.slice(lastIdx)));
    }
}

function tbBuildMarkdownSectionFragment(text, isPlain) {
    const frag = document.createDocumentFragment();
    const normalized = String(text || '').replace(/\r\n/g, '\n');
    if (isPlain) {
        const paras = normalized.trim().split(/\n\s*\n/).filter(Boolean);
        paras.forEach(p => {
            const pEl = document.createElement('p');
            const pLines = p.split('\n');
            pLines.forEach((ln, idx) => {
                if (idx > 0) pEl.appendChild(document.createElement('br'));
                pEl.appendChild(document.createTextNode(ln));
            });
            frag.appendChild(pEl);
        });
        return frag;
    }

    const lines = normalized.split('\n');
    let currentList = null;
    let currentListTag = '';
    let paraBuf = [];
    const flushPara = () => {
        if (paraBuf.length) {
            const pEl = document.createElement('p');
            tbAppendInlineMarkdown(pEl, paraBuf.join(' '));
            frag.appendChild(pEl);
            paraBuf = [];
        }
    };
    const closeLists = () => {
        if (currentList) {
            frag.appendChild(currentList);
            currentList = null;
            currentListTag = '';
        }
    };

    for (const rawLine of lines) {
        const trimmed = rawLine.trim();
        if (!trimmed) {
            flushPara();
            closeLists();
            continue;
        }
        if (/^(---|___|\*\*\*)$/.test(trimmed)) {
            flushPara();
            closeLists();
            frag.appendChild(document.createElement('hr'));
            continue;
        }
        const hMatch = trimmed.match(/^(#{1,3})\s+(.+)$/);
        if (hMatch) {
            flushPara();
            closeLists();
            const lvl = hMatch[1].length;
            const hEl = document.createElement(`h${lvl}`);
            tbAppendInlineMarkdown(hEl, hMatch[2]);
            frag.appendChild(hEl);
            continue;
        }
        if (trimmed.startsWith('> ')) {
            flushPara();
            closeLists();
            const bqEl = document.createElement('blockquote');
            tbAppendInlineMarkdown(bqEl, trimmed.slice(2));
            frag.appendChild(bqEl);
            continue;
        }
        const ulMatch = trimmed.match(/^[-*]\s+(.+)$/);
        if (ulMatch) {
            flushPara();
            if (currentListTag !== 'ul') {
                closeLists();
                currentList = document.createElement('ul');
                currentListTag = 'ul';
            }
            const liEl = document.createElement('li');
            tbAppendInlineMarkdown(liEl, ulMatch[1]);
            currentList.appendChild(liEl);
            continue;
        }
        const olMatch = trimmed.match(/^(\d+)\.\s+(.+)$/);
        if (olMatch) {
            flushPara();
            if (currentListTag !== 'ol') {
                closeLists();
                currentList = document.createElement('ol');
                currentListTag = 'ol';
            }
            const liEl = document.createElement('li');
            const numVal = Number.parseInt(olMatch[1], 10);
            if (Number.isFinite(numVal)) {
                liEl.value = numVal;
            }
            tbAppendInlineMarkdown(liEl, olMatch[2]);
            currentList.appendChild(liEl);
            continue;
        }
        closeLists();
        paraBuf.push(trimmed);
    }
    flushPara();
    closeLists();
    return frag;
}

function tbParseColumnRatios(colsStr) {
    const raw = String(colsStr || '1').trim();
    if (raw === '1' || !raw) return [100];
    if (raw === '2') return [50, 50];
    if (raw === '3') return [33.33, 33.33, 33.34];
    const parts = raw.split(':').map(x => Number(x.trim())).filter(x => Number.isFinite(x) && x > 0);
    if (parts.length >= 2) {
        const sum = parts.reduce((a, b) => a + b, 0);
        return parts.map(p => (p / sum) * 100);
    }
    return [100];
}

function tbRenderLivePreview() {
    const canvas = document.getElementById('tbPreviewCanvas');
    const metaEl = document.getElementById('tbPreviewMeta');
    if (!canvas) return;
    const draft = tbReadDraftFromForm();
    const st = draft.style;
    const ratios = tbParseColumnRatios(st.columns);
    const colCount = ratios.length;

    if (metaEl) {
        const colInfo = colCount > 1 ? `${colCount} cols (${st.column_flow})` : '1 col';
        metaEl.textContent = `${colInfo} \u00b7 ${st.font} ${st.size_pt}pt \u00b7 ${st.align}`;
    }

    const body = String(draft.body_markdown || '');
    if (!body.trim()) {
        const emptyEl = document.createElement('p');
        emptyEl.className = 'tbPreviewEmpty';
        emptyEl.textContent = 'Start typing Markdown on the left to see a live preview.';
        canvas.replaceChildren(emptyEl);
        return;
    }

    const fontMap = {
        TN: 'Georgia, "Times New Roman", serif',
        HN: '-apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif',
        CN: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
    };
    const alignMap = {
        LEFT: 'left',
        CENTER: 'center',
        CENTRE: 'center',
        RIGHT: 'right',
        JUSTIFIED: 'justify',
    };
    const fontFamily = fontMap[st.font] || fontMap.TN;
    const textAlign = alignMap[String(st.align || 'LEFT').toUpperCase()] || 'left';
    const textColor = tbSafeCssColor(st.color, 'black');
    const isPlain = String(st.format || 'markdown').toLowerCase() === 'plain';

    const boxEl = document.createElement('div');
    boxEl.className = 'tbPreviewBox';
    boxEl.style.fontFamily = fontFamily;
    boxEl.style.fontSize = `${Math.max(10, Math.min(22, Number(st.size_pt) || 11) * 1.12)}px`;
    boxEl.style.lineHeight = String(Math.max(1.05, Math.min(2.4, Number(st.line_spacing) || 1.25)));
    boxEl.style.textAlign = textAlign;
    boxEl.style.color = textColor;

    const hasBox = (Number(st.box_border_mm) > 0) || (st.box_fill && st.box_fill.toLowerCase() !== 'none');
    if (hasBox) {
        const padPx = Math.max(6, (Number(st.box_pad_mm) || 4) * 3);
        boxEl.style.padding = `${padPx}px`;
        if (Number(st.box_border_mm) > 0) {
            const borderColor = tbSafeCssColor(st.box_border_color, 'grey');
            boxEl.style.border = `${Math.max(1, Number(st.box_border_mm) * 3)}px solid ${borderColor}`;
        }
        if (st.box_fill && st.box_fill.toLowerCase() !== 'none') {
            const fillColor = tbSafeCssColor(st.box_fill, '');
            if (fillColor) {
                boxEl.style.background = fillColor;
            }
        }
    }

    // Optional spanned H1 heading when title_span is enabled in multi-column mode
    let remainingBody = body;
    if (colCount > 1 && st.title_span && !isPlain) {
        const lines = body.split(/\r?\n/);
        const firstIdx = lines.findIndex(l => l.trim().length > 0);
        if (firstIdx >= 0) {
            const m = lines[firstIdx].trim().match(/^#\s+(.+)$/);
            if (m) {
                const h1El = document.createElement('h1');
                h1El.style.marginBottom = '10px';
                tbAppendInlineMarkdown(h1El, m[1]);
                boxEl.appendChild(h1El);
                lines.splice(firstIdx, 1);
                remainingBody = lines.join('\n');
            }
        }
    }

    const hasManualSplits = remainingBody.split(/\r?\n/).some(l => l.trim().toLowerCase() === ':::column');
    if (colCount > 1 && (st.column_flow === 'manual' || hasManualSplits)) {
        const segments = remainingBody.split(/^\s*:::column\s*$/im);
        const gridCols = ratios.map(r => `${r.toFixed(2)}fr`).join(' ');
        const gapPx = Math.max(8, (Number(st.column_gap_mm) || 6) * 2.8);
        const ruleColor = tbSafeCssColor(st.column_rule_color, 'lightgrey');
        const hasRule = Number(st.column_rule_mm) > 0;

        const colsWrap = document.createElement('div');
        colsWrap.className = 'tbPreviewManualCols';
        colsWrap.style.gridTemplateColumns = gridCols;
        colsWrap.style.gap = `${gapPx}px`;
        segments.forEach((seg, idx) => {
            const colEl = document.createElement('div');
            colEl.className = 'tbPreviewManualCol';
            if (idx > 0 && hasRule) {
                colEl.style.borderLeft = `1px solid ${ruleColor}`;
                colEl.style.paddingLeft = `${(gapPx / 2).toFixed(0)}px`;
            }
            colEl.appendChild(tbBuildMarkdownSectionFragment(seg, isPlain));
            colsWrap.appendChild(colEl);
        });
        boxEl.appendChild(colsWrap);
    } else if (colCount > 1) {
        const gapPx = Math.max(8, (Number(st.column_gap_mm) || 6) * 2.8);
        const colsWrap = document.createElement('div');
        colsWrap.style.columnCount = String(colCount);
        colsWrap.style.columnGap = `${gapPx}px`;
        if (Number(st.column_rule_mm) > 0) {
            const ruleColor = tbSafeCssColor(st.column_rule_color, 'lightgrey');
            colsWrap.style.columnRule = `${Math.max(1, Number(st.column_rule_mm) * 2.5)}px solid ${ruleColor}`;
        }
        colsWrap.appendChild(tbBuildMarkdownSectionFragment(remainingBody, isPlain));
        boxEl.appendChild(colsWrap);
    } else {
        boxEl.appendChild(tbBuildMarkdownSectionFragment(remainingBody, isPlain));
    }

    canvas.replaceChildren(boxEl);
}

function tbApplyMarkdownAction(kind) {
    const ta = document.getElementById('tbBodyTextarea');
    if (!ta) return;
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? start;
    const val = ta.value;
    const selected = val.slice(start, end);

    let insert = '';
    let cursorOffset = 0;

    switch (kind) {
        case 'h1':
            insert = `# ${selected || 'Section Title'}`;
            cursorOffset = insert.length;
            break;
        case 'h2':
            insert = `## ${selected || 'Subsection Title'}`;
            cursorOffset = insert.length;
            break;
        case 'h3':
            insert = `### ${selected || 'Topic Heading'}`;
            cursorOffset = insert.length;
            break;
        case 'bold':
            insert = `**${selected || 'bold text'}**`;
            cursorOffset = selected ? insert.length : 2;
            break;
        case 'italic':
            insert = `*${selected || 'italic text'}*`;
            cursorOffset = selected ? insert.length : 1;
            break;
        case 'code':
            insert = `\`${selected || 'catalog code'}\``;
            cursorOffset = selected ? insert.length : 1;
            break;
        case 'ul':
            insert = selected
                ? selected.split('\n').map(l => `- ${l}`).join('\n')
                : '- Bullet item';
            cursorOffset = insert.length;
            break;
        case 'ol':
            insert = selected
                ? selected.split('\n').map((l, i) => `${i + 1}. ${l}`).join('\n')
                : '1. First item';
            cursorOffset = insert.length;
            break;
        case 'quote':
            insert = selected
                ? selected.split('\n').map(l => `> ${l}`).join('\n')
                : '> Collector note: ';
            cursorOffset = insert.length;
            break;
        case 'hr':
            insert = `\n---\n`;
            cursorOffset = insert.length;
            break;
        case 'colsplit':
            insert = `\n:::column\n`;
            cursorOffset = insert.length;
            // Helpfully switch column flow to manual if user inserts :::column
            const flowEl = document.getElementById('tbStyleColFlow');
            if (flowEl && flowEl.value !== 'manual') {
                flowEl.value = 'manual';
            }
            const colEl = document.getElementById('tbStyleColumnsPreset');
            if (colEl && colEl.value === '1') {
                colEl.value = '2';
            }
            break;
        default:
            return;
    }

    ta.value = val.slice(0, start) + insert + val.slice(end);
    ta.focus();
    ta.setSelectionRange(start + cursorOffset, start + cursorOffset);
    tbOnBodyInput();
}

function tbSelectBlock(idx) {
    const blk = tbState.blocks[idx];
    if (!blk) return;
    if (tbState.dirty && !window.confirm('Discard unsaved edits to the current text block?')) {
        return;
    }
    tbPopulateEditor(blk);
    tbSetStatus(`Loaded "${blk.title}"`);
}

function tbNewBlock(prefill) {
    if (tbState.dirty && !prefill && !window.confirm('Discard unsaved edits and start a new text block?')) {
        return;
    }
    const base = Object.assign({
        id: null,
        title: '',
        anchor_type: 'country_intro',
        anchor_key: '',
        enabled: true,
        page_break_before: true,
        page_break_after: true,
        body_markdown: '',
        style: tbDefaultStyle(),
        source: 'manual',
    }, prefill || {});
    tbPopulateEditor(base);
    tbSetStatus('New text block draft — enter a title and click Save Block.');
    const titleEl = document.getElementById('tbTitleInput');
    if (titleEl) titleEl.focus();
}

async function tbSaveCurrentBlock() {
    if (!tbState.tableReady) {
        tbSetStatus('Please run Optional Database Update #6 first.', 'warn');
        return;
    }
    const draft = tbReadDraftFromForm();
    if (!draft.title) {
        tbSetStatus('Please enter a Title for this text block.', 'warn');
        document.getElementById('tbTitleInput')?.focus();
        return;
    }
    if ((draft.anchor_type === 'series_above' || draft.anchor_type === 'series_below') && !draft.anchor_key) {
        tbSetStatus('Please choose a Target Series for this series note.', 'warn');
        document.getElementById('tbAnchorSeriesSelect')?.focus();
        return;
    }

    tbSetStatus('Saving text block\u2026');
    try {
        const res = await fetch('/api/text-blocks/save', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(draft),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            tbSetStatus((data && data.error) || 'Failed saving text block.', 'err');
            return;
        }
        tbState.blocks = Array.isArray(data.blocks) ? data.blocks : tbState.blocks;
        tbUpdateBadgeCount(data.enabled_count || 0);
        tbPopulateEditor(data.block);
        tbSetStatus(`Saved "${data.block.title}" cleanly.`, 'ok');
    } catch (err) {
        tbSetStatus(`Save request failed: ${String(err)}`, 'err');
    }
}

async function tbDeleteCurrentBlock() {
    if (tbState.selectedId === null) return;
    const blk = tbState.blocks.find(b => b.id === tbState.selectedId);
    const label = blk ? blk.title : `#${tbState.selectedId}`;
    if (!window.confirm(`Delete text block "${label}"? This cannot be undone.`)) {
        return;
    }
    tbSetStatus('Deleting text block\u2026');
    try {
        const res = await fetch('/api/text-blocks/delete', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ id: tbState.selectedId }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            tbSetStatus((data && data.error) || 'Delete failed.', 'err');
            return;
        }
        tbState.blocks = Array.isArray(data.blocks) ? data.blocks : [];
        tbUpdateBadgeCount(data.enabled_count || 0);
        if (tbState.blocks.length > 0) {
            tbPopulateEditor(tbState.blocks[0]);
        } else {
            tbPopulateEditor(null);
        }
        tbSetStatus(`Deleted "${label}".`, 'ok');
    } catch (err) {
        tbSetStatus(`Delete request failed: ${String(err)}`, 'err');
    }
}

async function tbMoveBlock(idx, delta) {
    const target = idx + delta;
    if (target < 0 || target >= tbState.blocks.length) return;
    const copy = tbState.blocks.slice();
    const [moved] = copy.splice(idx, 1);
    copy.splice(target, 0, moved);
    const orderedIds = copy.map(b => b.id).filter(id => id != null);

    try {
        const res = await fetch('/api/text-blocks/reorder', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ ordered_ids: orderedIds }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            tbSetStatus((data && data.error) || 'Reorder failed.', 'err');
            return;
        }
        tbState.blocks = Array.isArray(data.blocks) ? data.blocks : copy;
        tbRenderBlockList();
        tbSetStatus('Updated block order.', 'ok');
    } catch (err) {
        tbSetStatus(`Reorder request failed: ${String(err)}`, 'err');
    }
}

function tbToggleImportBar(forceState) {
    const bar = document.getElementById('tbImportBar');
    if (!bar) return;
    const show = typeof forceState === 'boolean' ? forceState : (bar.style.display === 'none');
    bar.style.display = show ? 'flex' : 'none';
    if (show) {
        const topicEl = document.getElementById('tbImportTopic');
        if (topicEl && !topicEl.value.trim()) {
            topicEl.value = tbState.country || '';
        }
        topicEl?.focus();
    }
}

async function tbImportWikipedia() {
    const topic = String(document.getElementById('tbImportTopic')?.value || tbState.country || '').trim();
    const sourcePref = String(document.getElementById('tbImportSource')?.value || 'auto');
    const forceRefresh = !!document.getElementById('tbImportForceRefresh')?.checked;
    const statusEl = document.getElementById('tbImportStatus');
    const runBtn = document.getElementById('tbImportRunBtn');

    if (!topic) {
        if (statusEl) statusEl.textContent = 'Enter a country or topic name first.';
        return;
    }
    const existingBody = String(document.getElementById('tbBodyTextarea')?.value || '').trim();
    if (existingBody && !window.confirm('Replace the current editor text with the imported Wikipedia / Grokipedia article? (Nothing is saved to SQLite until you click Save Block.)')) {
        return;
    }

    if (runBtn) runBtn.disabled = true;
    if (statusEl) statusEl.textContent = `Fetching postal history for "${topic}"\u2026`;
    tbSetStatus(`Importing postal history for "${topic}"\u2026`);

    try {
        const res = await fetch('/api/text-blocks/import-wikipedia', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                topic,
                source_preference: sourcePref,
                force_refresh: forceRefresh,
            }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            const msg = (data && data.error) || 'Import failed.';
            if (statusEl) statusEl.textContent = `Import failed: ${msg}`;
            tbSetStatus(`Import failed: ${msg}`, 'err');
            return;
        }
        const titleEl = document.getElementById('tbTitleInput');
        if (titleEl && (!titleEl.value.trim() || tbState.selectedId === null)) {
            titleEl.value = data.title || `Postal History of ${topic}`;
        }
        const ta = document.getElementById('tbBodyTextarea');
        if (ta) ta.value = data.body_markdown || '';
        tbState.draftSource = data.source || 'wikipedia';
        const srcBadge = document.getElementById('tbSourceBadge');
        if (srcBadge) srcBadge.textContent = `Source: ${tbState.draftSource}`;
        tbMarkDirty();
        tbRenderLivePreview();

        const cacheNote = data.cached ? 'from local wikipedia_cache.db' : 'freshly fetched online';
        if (statusEl) statusEl.textContent = `Loaded ${data.source} article (${cacheNote}). Review/edit below and click Save Block when ready.`;
        tbSetStatus(`Imported ${data.source} article (${cacheNote}) — click Save Block to store.`, 'ok');
    } catch (err) {
        if (statusEl) statusEl.textContent = `Import error: ${String(err)}`;
        tbSetStatus(`Import error: ${String(err)}`, 'err');
    } finally {
        if (runBtn) runBtn.disabled = false;
    }
}

async function tbTestRenderPage() {
    const draft = tbReadDraftFromForm();
    const btn = document.getElementById('tbTestRenderBtn');
    const pdfLink = document.getElementById('tbOpenPreviewPdfLink');
    if (btn) btn.disabled = true;
    if (pdfLink) pdfLink.style.display = 'none';
    tbSetStatus('Running Native PDF dry-run render\u2026');

    try {
        const res = await fetch('/api/text-blocks/preview', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                title: draft.title,
                anchor_type: draft.anchor_type,
                anchor_key: draft.anchor_key,
                body_markdown: draft.body_markdown,
                style: draft.style,
            }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            tbSetStatus((data && data.error) || 'Preview render failed.', 'err');
            return;
        }
        const pages = Number(data.page_count) || 1;
        const pageWord = pages === 1 ? 'page' : 'pages';
        const warnings = Array.isArray(data.warnings) ? data.warnings : [];
        if (pdfLink && data.preview_pdf_url) {
            pdfLink.href = data.preview_pdf_url;
            pdfLink.style.display = 'inline-block';
        }
        if (warnings.length > 0) {
            tbSetStatus(`Native PDF rendered ${pages} ${pageWord} — Note: ${warnings.join(' ')}`, 'warn');
        } else {
            tbSetStatus(`Native PDF dry-run succeeded: ${pages} ${pageWord} rendered cleanly.`, 'ok');
        }
    } catch (err) {
        tbSetStatus(`Preview request failed: ${String(err)}`, 'err');
    } finally {
        if (btn) btn.disabled = false;
    }
}

async function tbEnableTableUpgrade() {
    const btn = document.getElementById('tbEnableTableBtn');
    if (btn) btn.disabled = true;
    tbSetStatus('Creating verified backup and applying Optional Database Update #6\u2026');
    try {
        const res = await fetch('/api/db-upgrade', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: '{}',
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            tbSetStatus((data && data.message) || 'Database upgrade failed.', 'err');
            return;
        }
        await tbLoadFromServer();
        if (typeof checkDbUpgradeStatus === 'function') {
            checkDbUpgradeStatus(true);
        }
        if (typeof loadDbBackupsStatus === 'function') {
            loadDbBackupsStatus();
        }
        tbSetStatus(data.message || 'Text Blocks enabled safely (backup saved in db_backups/).', 'ok');
    } catch (err) {
        tbSetStatus(`Upgrade request failed: ${String(err)}`, 'err');
    } finally {
        if (btn) btn.disabled = false;
    }
}

async function openTextBlocksModal(prefill) {
    const backdrop = document.getElementById('textBlocksBackdrop');
    if (!backdrop) return;
    backdrop.style.display = 'flex';
    const ok = await tbLoadFromServer();
    if (!ok) return;

    if (prefill && prefill.anchor_key && (prefill.anchor_type === 'series_above' || prefill.anchor_type === 'series_below')) {
        // Look for an existing series note for this exact series first
        const existingIdx = tbState.blocks.findIndex(
            b => (b.anchor_type === 'series_above' || b.anchor_type === 'series_below') &&
                 String(b.anchor_key || '').trim().toLowerCase() === String(prefill.anchor_key).trim().toLowerCase()
        );
        if (existingIdx >= 0) {
            tbPopulateEditor(tbState.blocks[existingIdx]);
            tbSetStatus(`Editing existing series note for "${prefill.anchor_key}".`);
            return;
        }
        tbNewBlock(prefill);
        return;
    }

    if (tbState.blocks.length > 0) {
        tbPopulateEditor(tbState.blocks[0]);
    } else {
        tbPopulateEditor(null);
    }
}

function openSeriesNoteShortcut(seriesName) {
    const clean = String(seriesName || '').trim();
    if (!clean) {
        openTextBlocksModal();
        return;
    }
    const style = tbDefaultStyle();
    style.size_pt = 10.0;
    style.align = 'JUSTIFIED';
    style.box_border_mm = 0.25;
    style.box_fill = '#F8FAFC';
    style.box_pad_mm = 3.5;
    style.keep_together = true;

    openTextBlocksModal({
        id: null,
        title: `${clean} — Series Notes`,
        anchor_type: 'series_above',
        anchor_key: clean,
        enabled: true,
        page_break_before: false,
        page_break_after: false,
        body_markdown: `### ${clean}\n\nAdd collector context about printing, watermarks, designers, or historical significance for this series.`,
        style,
        source: 'manual',
    });
}

function closeTextBlocksModal() {
    if (tbState.dirty && !window.confirm('Close Text Blocks manager and discard unsaved edits?')) {
        return;
    }
    tbState.dirty = false;
    const backdrop = document.getElementById('textBlocksBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
        const backdrop = document.getElementById('textBlocksBackdrop');
        if (backdrop && backdrop.style.display === 'flex') {
            closeTextBlocksModal();
        }
    }
});
