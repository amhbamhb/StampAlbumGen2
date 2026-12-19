// Per-Stamp Native PDF Style modal controller (UI-07, extracted from compare.js).

// === Per-Stamp Native PDF Style Modal (UI-07) ===
let copiedStampStyle = null;
let stampStyleCurrentRowid = null;
let stampStyleActiveTab = 'frame';
let stampStyleCurrentImageSrc = '';
let stampStyleCurrentMeta = { heading: '', denom: '', rightCol: '', desc: '' };

function defaultStampLabelStyle() {
    return { text: '', font: '', size_pt: null, color: '' };
}

function defaultStampNativeStyle() {
    return {
        stamp_shape: '',
        background_color: '',
        border_color: '',
        border_style: '',
        no_frame: false,
        inner_border_enabled: false,
        inner_border_offset_mm: null,
        inner_border_width_mm: null,
        inner_border_style: '',
        inner_border_color: '',
        box_size_adjust_mm: null,
        feature_box_auto_expand: false,
        label_above: defaultStampLabelStyle(),
        label_below: defaultStampLabelStyle(),
        label_left: defaultStampLabelStyle(),
        label_right: defaultStampLabelStyle(),
        side_label_wrap_width_mm: null,
        side_label_max_lines: null,
        grayscale: null,
        hide_image: false,
        padding_unit: '',
        padding_h: null,
        padding_v: null,
        stretch_small: null,
        aspect_ratio: '',
        heading_padding_mm: null,
        footer_text_align: '',
        footer_text_pad_mm: null,
        image_rotation_deg: null,
        rotation_adjust_dimensions: true,
        field_visibility: {},
    };
}

function normalizeStampRotationDeg(deg) {
    if (deg === null || deg === undefined || deg === '') return null;
    const n = Number(deg);
    if (!Number.isFinite(n)) return null;
    let d = ((n % 360) + 360) % 360;
    if (d < 0.01 || Math.abs(360 - d) < 0.01) return null;
    if (Math.abs(d - 90) < 0.01) return 90;
    if (Math.abs(d - 180) < 0.01) return 180;
    if (Math.abs(d - 270) < 0.01) return 270;
    return Math.round(d * 100) / 100;
}

function formatStampRotationDeg(deg) {
    const d = normalizeStampRotationDeg(deg);
    if (d === null) return '0°';
    const text = Math.abs(d - Math.round(d)) < 1e-6 ? String(Math.round(d)) : String(d);
    return `${text}°`;
}

function rotatedStampDimsMm(w, h, deg, adjustDims) {
    const d = normalizeStampRotationDeg(deg);
    if (d === null || !adjustDims) return { w, h, changed: false };
    if (Math.abs(d - 180) < 1e-6) return { w, h, changed: false };
    if (Math.abs(d - 90) < 1e-6 || Math.abs(d - 270) < 1e-6) {
        return { w: h, h: w, changed: Math.abs(w - h) > 0.05 };
    }
    const rad = d * Math.PI / 180;
    const c = Math.abs(Math.cos(rad));
    const s = Math.abs(Math.sin(rad));
    return { w: w * c + h * s, h: w * s + h * c, changed: true };
}

function setStampStyleRotation(deg) {
    const input = document.getElementById('ssImageRotationDeg');
    const norm = normalizeStampRotationDeg(deg);
    if (input) input.value = norm === null ? '' : String(norm);
    onStampStyleFieldInput();
}

function rotateStampStyleBy(deltaDeg) {
    const cur = normalizeStampRotationDeg(parseOptNumInput('ssImageRotationDeg')) || 0;
    setStampStyleRotation(cur + deltaDeg);
}

function parseStampNativeStyle(raw) {
    const base = defaultStampNativeStyle();
    const txt = String(raw || '').trim();
    if (!txt) return base;
    try {
        const obj = JSON.parse(txt);
        if (!obj || typeof obj !== 'object') return base;
        return {
            ...base,
            ...obj,
            label_above: { ...defaultStampLabelStyle(), ...(obj.label_above || {}) },
            label_below: { ...defaultStampLabelStyle(), ...(obj.label_below || {}) },
            label_left: { ...defaultStampLabelStyle(), ...(obj.label_left || {}) },
            label_right: { ...defaultStampLabelStyle(), ...(obj.label_right || {}) },
            field_visibility: normalizeLeftEditorFieldVisibility(obj.field_visibility),
        };
    } catch (_) {
        return base;
    }
}

function setStampStyleShape(shapeToken) {
    const sel = document.getElementById('ssStampShape');
    if (sel) sel.value = String(shapeToken || '');
    onStampStyleFieldInput();
}

function stampShapeDisplayLabel(token) {
    const labels = {
        ROUNDED_RECT: 'Rounded Rectangle',
        HEXAGON: 'Hexagon (Flat Top)',
        HEXAGON_POINTY: 'Hexagon (Pointed Top)',
        TRIANGLE: 'Triangle (Upright)',
        TRIANGLE_INV: 'Triangle (Inverted)',
        DIAMOND: 'Diamond',
        TRAPEZOID: 'Trapezoid (Narrow Top)',
        TRAPEZOID_INV: 'Trapezoid (Narrow Bottom)',
        PARALLELOGRAM_R: 'Parallelogram (Right)',
        PARALLELOGRAM_L: 'Parallelogram (Left)',
        OVAL: 'Oval / Circle',
        PENTAGON: 'Pentagon (Pointed)',
        PENTAGON_FLAT: 'Pentagon (Flat)',
        OCTAGON: 'Octagon (Flat)',
        OCTAGON_POINTY: 'Octagon (Pointed)',
        ARCH: 'Arch / Dome Top',
        SHIELD: 'Shield / Crest',
        HEART: 'Heart',
        RT_TRIANGLE_CU_L: 'Right Triangle (Up-Left)',
        RT_TRIANGLE_CU_R: 'Right Triangle (Up-Right)',
        RT_TRIANGLE_CD_L: 'Right Triangle (Down-Left)',
        RT_TRIANGLE_CD_R: 'Right Triangle (Down-Right)',
    };
    const u = String(token || '').trim().toUpperCase();
    return labels[u] || '';
}

function stampShapePolygonPx(token, x0, y0, w, h) {
    const u = String(token || '').trim().toUpperCase();
    if (!u || u === 'RECTANGLE' || w <= 0 || h <= 0) return null;
    const x1 = x0 + w;
    const y1 = y0 + h;
    const cx = x0 + w / 2;
    const cy = y0 + h / 2;
    const normalizeRaw = (raw) => {
        const minX = Math.min(...raw.map(p => p[0]));
        const maxX = Math.max(...raw.map(p => p[0]));
        const minY = Math.min(...raw.map(p => p[1]));
        const maxY = Math.max(...raw.map(p => p[1]));
        const spanX = Math.max(1e-9, maxX - minX);
        const spanY = Math.max(1e-9, maxY - minY);
        return raw.map(([x, y]) => [
            x0 + ((x - minX) / spanX) * w,
            y0 + ((y - minY) / spanY) * h,
        ]);
    };
    const regularPoly = (sides, startAngle) => {
        const raw = [];
        for (let i = 0; i < sides; i++) {
            const a = startAngle + (2 * Math.PI * i) / sides;
            raw.push([Math.cos(a), Math.sin(a)]);
        }
        return normalizeRaw(raw);
    };
    const cutX = w / (2 + Math.SQRT2);
    const cutY = h / (2 + Math.SQRT2);
    switch (u) {
        case 'ROUNDED_RECT': {
            const minDim = Math.min(w, h);
            const maxRad = Math.max(0, minDim * 0.45);
            const rad = Math.max(Math.min(2, maxRad), Math.min(minDim * 0.14, maxRad));
            const steps = 6;
            const pts = [];
            const corners = [
                [x1 - rad, y0 + rad, -Math.PI / 2, 0],
                [x1 - rad, y1 - rad, 0, Math.PI / 2],
                [x0 + rad, y1 - rad, Math.PI / 2, Math.PI],
                [x0 + rad, y0 + rad, Math.PI, 1.5 * Math.PI],
            ];
            for (const [ccx, ccy, a0, a1] of corners) {
                for (let s = 0; s <= steps; s++) {
                    const a = a0 + ((a1 - a0) * s) / steps;
                    pts.push([ccx + rad * Math.cos(a), ccy + rad * Math.sin(a)]);
                }
            }
            return { kind: 'polygon', points: pts, insetKind: 'ROUNDED_RECT' };
        }
        case 'HEXAGON': {
            const dx = w * 0.25;
            return { kind: 'polygon', points: [[x0, cy], [x0 + dx, y0], [x1 - dx, y0], [x1, cy], [x1 - dx, y1], [x0 + dx, y1]] };
        }
        case 'HEXAGON_POINTY': {
            const dy = h * 0.25;
            return { kind: 'polygon', points: [[cx, y0], [x1, y0 + dy], [x1, y1 - dy], [cx, y1], [x0, y1 - dy], [x0, y0 + dy]] };
        }
        case 'TRIANGLE':
            return { kind: 'polygon', points: [[cx, y0], [x1, y1], [x0, y1]] };
        case 'TRIANGLE_INV':
            return { kind: 'polygon', points: [[x0, y0], [x1, y0], [cx, y1]] };
        case 'DIAMOND':
            return { kind: 'polygon', points: [[cx, y0], [x1, cy], [cx, y1], [x0, cy]] };
        case 'TRAPEZOID': {
            const dx = w * 0.18;
            return { kind: 'polygon', points: [[x0 + dx, y0], [x1 - dx, y0], [x1, y1], [x0, y1]] };
        }
        case 'TRAPEZOID_INV': {
            const dx = w * 0.18;
            return { kind: 'polygon', points: [[x0, y0], [x1, y0], [x1 - dx, y1], [x0 + dx, y1]] };
        }
        case 'PARALLELOGRAM_R': {
            const dx = w * 0.18;
            return { kind: 'polygon', points: [[x0 + dx, y0], [x1, y0], [x1 - dx, y1], [x0, y1]] };
        }
        case 'PARALLELOGRAM_L': {
            const dx = w * 0.18;
            return { kind: 'polygon', points: [[x0, y0], [x1 - dx, y0], [x1, y1], [x0 + dx, y1]] };
        }
        case 'OVAL':
            return { kind: 'ellipse', cx, cy, rx: w / 2, ry: h / 2, insetKind: 'OVAL' };
        case 'PENTAGON':
            return { kind: 'polygon', points: regularPoly(5, -Math.PI / 2) };
        case 'PENTAGON_FLAT':
            return { kind: 'polygon', points: regularPoly(5, Math.PI / 2) };
        case 'OCTAGON':
            return {
                kind: 'polygon',
                points: [
                    [x0 + cutX, y0], [x1 - cutX, y0], [x1, y0 + cutY], [x1, y1 - cutY],
                    [x1 - cutX, y1], [x0 + cutX, y1], [x0, y1 - cutY], [x0, y0 + cutY],
                ],
            };
        case 'OCTAGON_POINTY':
            return { kind: 'polygon', points: regularPoly(8, -Math.PI / 2) };
        case 'ARCH': {
            const rx = w / 2;
            const ry = Math.min(h * 0.42, rx);
            const springY = y0 + ry;
            const pts = [[x0, y1]];
            const steps = 24;
            for (let s = 0; s <= steps; s++) {
                const a = Math.PI + (Math.PI * s) / steps;
                pts.push([cx + rx * Math.cos(a), springY + ry * Math.sin(a)]);
            }
            pts.push([x1, y1]);
            return { kind: 'polygon', points: pts, insetKind: 'ARCH' };
        }
        case 'SHIELD': {
            const pts = [[x0, y0], [x1, y0]];
            const steps = 10;
            const curveH = h * 0.52;
            for (let s = 0; s <= steps; s++) {
                const t = 1 - s / steps;
                const x = cx + (w / 2) * (1 - (1 - t) * (1 - t));
                const y = y1 - curveH * (t * t * 0.35 + t * 0.65);
                pts.push([x, y]);
            }
            for (let s = 1; s <= steps; s++) {
                const t = s / steps;
                const x = cx - (w / 2) * (1 - (1 - t) * (1 - t));
                const y = y1 - curveH * (t * t * 0.35 + t * 0.65);
                pts.push([x, y]);
            }
            return { kind: 'polygon', points: pts, insetKind: 'SMOOTH' };
        }
        case 'HEART': {
            const raw = [];
            const steps = 48;
            for (let i = 0; i < steps; i++) {
                const a = (2 * Math.PI * i) / steps;
                const x = 16 * Math.pow(Math.sin(a), 3);
                const y = -(13 * Math.cos(a) - 5 * Math.cos(2 * a) - 2 * Math.cos(3 * a) - Math.cos(4 * a));
                raw.push([x, y]);
            }
            return { kind: 'polygon', points: normalizeRaw(raw), insetKind: 'SMOOTH' };
        }
        case 'RT_TRIANGLE_CU_L':
            return { kind: 'polygon', points: [[x0, y0], [x1, y1], [x0, y1]] };
        case 'RT_TRIANGLE_CU_R':
            return { kind: 'polygon', points: [[x1, y0], [x1, y1], [x0, y1]] };
        case 'RT_TRIANGLE_CD_L':
            return { kind: 'polygon', points: [[x0, y0], [x1, y0], [x0, y1]] };
        case 'RT_TRIANGLE_CD_R':
            return { kind: 'polygon', points: [[x0, y0], [x1, y0], [x1, y1]] };
        default:
            return null;
    }
}

function stampShapeGeometry100(token) {
    return stampShapePolygonPx(token, 0, 0, 100, 100);
}

// Shifts every edge of a convex polygon inward by `insetPx` (mirrors Rust `inset_convex_ccw_polygon`).
function insetConvexPolygonPx(pts, insetPx) {
    const n = Array.isArray(pts) ? pts.length : 0;
    if (n < 3 || !Number.isFinite(insetPx) || insetPx < 0) return null;
    if (insetPx === 0) return pts.map(p => [p[0], p[1]]);
    let area2 = 0;
    for (let i = 0; i < n; i++) {
        const [x1, y1] = pts[i];
        const [x2, y2] = pts[(i + 1) % n];
        area2 += x1 * y2 - x2 * y1;
    }
    const sign = area2 >= 0 ? 1 : -1;
    const lines = [];
    for (let i = 0; i < n; i++) {
        const [x1, y1] = pts[i];
        const [x2, y2] = pts[(i + 1) % n];
        const dx = x2 - x1;
        const dy = y2 - y1;
        const len = Math.hypot(dx, dy);
        if (len < 1e-6) return null;
        const nx = sign * (-dy / len);
        const ny = sign * (dx / len);
        lines.push([[x1 + nx * insetPx, y1 + ny * insetPx], [dx, dy]]);
    }
    const out = [];
    for (let i = 0; i < n; i++) {
        const [p1, d1] = lines[(i + n - 1) % n];
        const [p2, d2] = lines[i];
        const cross = d1[0] * d2[1] - d1[1] * d2[0];
        if (Math.abs(cross) < 1e-6) return null;
        const t = ((p2[0] - p1[0]) * d2[1] - (p2[1] - p1[1]) * d2[0]) / cross;
        const ix = p1[0] + t * d1[0];
        const iy = p1[1] + t * d1[1];
        if (!Number.isFinite(ix) || !Number.isFinite(iy)) return null;
        out.push([ix, iy]);
    }
    let newArea2 = 0;
    for (let i = 0; i < n; i++) {
        const [x1, y1] = out[i];
        const [x2, y2] = out[(i + 1) % n];
        newArea2 += x1 * y2 - x2 * y1;
    }
    if (newArea2 * area2 <= 0 || Math.abs(newArea2) < 1e-4) return null;
    for (let i = 0; i < n; i++) {
        const odx = pts[(i + 1) % n][0] - pts[i][0];
        const ody = pts[(i + 1) % n][1] - pts[i][1];
        const ndx = out[(i + 1) % n][0] - out[i][0];
        const ndy = out[(i + 1) % n][1] - out[i][1];
        if (odx * ndx + ody * ndy <= 0) return null;
    }
    return out;
}

// Offsets a smooth/possibly concave closed polygon inward along clamped vertex-normal
// bisectors (mirrors Rust `inset_smooth_closed_polygon`).
function insetSmoothPolygonPx(pts, insetPx) {
    if (!Array.isArray(pts) || pts.length < 3 || !Number.isFinite(insetPx) || insetPx < 0) return null;
    if (insetPx === 0) return pts.map(p => [p[0], p[1]]);
    const clean = [];
    for (const p of pts) {
        const prev = clean[clean.length - 1];
        if (!prev || Math.hypot(p[0] - prev[0], p[1] - prev[1]) > 1e-4) {
            clean.push([p[0], p[1]]);
        }
    }
    if (clean.length >= 2 && Math.hypot(clean[0][0] - clean[clean.length - 1][0], clean[0][1] - clean[clean.length - 1][1]) <= 1e-4) {
        clean.pop();
    }
    const n = clean.length;
    if (n < 3) return null;
    let area2 = 0;
    for (let i = 0; i < n; i++) {
        const [x1, y1] = clean[i];
        const [x2, y2] = clean[(i + 1) % n];
        area2 += x1 * y2 - x2 * y1;
    }
    if (Math.abs(area2) < 1e-4) return null;
    const sign = area2 >= 0 ? 1 : -1;
    const out = [];
    for (let i = 0; i < n; i++) {
        const prev = clean[(i + n - 1) % n];
        const curr = clean[i];
        const next = clean[(i + 1) % n];
        const d1x = curr[0] - prev[0];
        const d1y = curr[1] - prev[1];
        const d2x = next[0] - curr[0];
        const d2y = next[1] - curr[1];
        const l1 = Math.hypot(d1x, d1y);
        const l2 = Math.hypot(d2x, d2y);
        if (l1 < 1e-6 || l2 < 1e-6) return null;
        const n1x = sign * (-d1y / l1);
        const n1y = sign * (d1x / l1);
        const n2x = sign * (-d2y / l2);
        const n2y = sign * (d2x / l2);
        let bx = n1x + n2x;
        let by = n1y + n2y;
        const blen = Math.hypot(bx, by);
        if (blen < 1e-6) {
            bx = n1x;
            by = n1y;
        } else {
            bx /= blen;
            by /= blen;
        }
        const denom = Math.max(0.5, bx * n1x + by * n1y);
        const miter = Math.min(2.0, 1.0 / denom);
        const ix = curr[0] + bx * insetPx * miter;
        const iy = curr[1] + by * insetPx * miter;
        if (!Number.isFinite(ix) || !Number.isFinite(iy)) return null;
        out.push([ix, iy]);
    }
    let newArea2 = 0;
    for (let i = 0; i < n; i++) {
        const [x1, y1] = out[i];
        const [x2, y2] = out[(i + 1) % n];
        newArea2 += x1 * y2 - x2 * y1;
    }
    if (newArea2 * area2 <= 0 || Math.abs(newArea2) < 1e-4) return null;
    return out;
}

function stampShapeInsetGeomPx(token, boxW, boxH, insetPx) {
    if (insetPx <= 0) return stampShapePolygonPx(token, 0, 0, boxW, boxH);
    const outer = stampShapePolygonPx(token, 0, 0, boxW, boxH);
    if (!outer) return null;
    if (outer.insetKind === 'OVAL') {
        const iw = boxW - 2 * insetPx;
        const ih = boxH - 2 * insetPx;
        if (iw <= 4 || ih <= 4) return null;
        return { kind: 'ellipse', cx: boxW / 2, cy: boxH / 2, rx: iw / 2, ry: ih / 2 };
    }
    if (outer.insetKind === 'ROUNDED_RECT') {
        const iw = boxW - 2 * insetPx;
        const ih = boxH - 2 * insetPx;
        if (iw <= 4 || ih <= 4) return null;
        const outerMin = Math.min(boxW, boxH);
        const outerMaxRad = Math.max(0, outerMin * 0.45);
        const outerRad = Math.max(Math.min(2, outerMaxRad), Math.min(outerMin * 0.14, outerMaxRad));
        const innerMaxRad = Math.max(0, Math.min(iw, ih) * 0.45);
        const rad = Math.max(0, Math.min(outerRad - insetPx, innerMaxRad));
        const x0 = insetPx;
        const y0 = insetPx;
        const x1 = insetPx + iw;
        const y1 = insetPx + ih;
        if (rad <= 0.5) {
            return { kind: 'polygon', points: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] };
        }
        const steps = 6;
        const pts = [];
        const corners = [
            [x1 - rad, y0 + rad, -Math.PI / 2, 0],
            [x1 - rad, y1 - rad, 0, Math.PI / 2],
            [x0 + rad, y1 - rad, Math.PI / 2, Math.PI],
            [x0 + rad, y0 + rad, Math.PI, 1.5 * Math.PI],
        ];
        for (const [ccx, ccy, a0, a1] of corners) {
            for (let s = 0; s <= steps; s++) {
                const a = a0 + ((a1 - a0) * s) / steps;
                pts.push([ccx + rad * Math.cos(a), ccy + rad * Math.sin(a)]);
            }
        }
        return { kind: 'polygon', points: pts };
    }
    if (outer.insetKind === 'ARCH') {
        const cx = boxW / 2;
        const outerRx = boxW / 2;
        const outerRy = Math.min(boxH * 0.42, outerRx);
        const springY = outerRy;
        const irx = outerRx - insetPx;
        const iry = outerRy - insetPx;
        const x0 = insetPx;
        const x1 = boxW - insetPx;
        const y1 = boxH - insetPx;
        if (irx <= 2 || iry <= 2 || y1 <= springY + 1) return null;
        const pts = [[x0, y1]];
        const steps = 24;
        for (let s = 0; s <= steps; s++) {
            const a = Math.PI + (Math.PI * s) / steps;
            pts.push([cx + irx * Math.cos(a), springY + iry * Math.sin(a)]);
        }
        pts.push([x1, y1]);
        return { kind: 'polygon', points: pts };
    }
    if (outer.insetKind === 'SMOOTH') {
        const pts = insetSmoothPolygonPx(outer.points, insetPx);
        return pts ? { kind: 'polygon', points: pts } : null;
    }
    const pts = insetConvexPolygonPx(outer.points, insetPx);
    return pts ? { kind: 'polygon', points: pts } : null;
}

function stampShapeSvgDashArray(styleToken) {
    const u = String(styleToken || '').toUpperCase();
    if (u === 'DASHED') return '6 4';
    if (u === 'DOTTED') return '2 3';
    if (u === 'DOT_DASH') return '6 3 2 3';
    return '';
}

function summarizeStampStylePills(style) {
    const s = style || defaultStampNativeStyle();
    const pills = [];
    const shapeLbl = stampShapeDisplayLabel(s.stamp_shape);
    if (shapeLbl) {
        pills.push({ text: `Shape: ${shapeLbl}` });
    }
    if (String(s.background_color || '').trim()) {
        pills.push({ text: `BG: ${s.background_color}`, swatch: s.background_color });
    }
    if (s.no_frame) {
        pills.push({ text: 'No Frame' });
    } else {
        const bParts = [String(s.border_style || '').trim(), String(s.border_color || '').trim()].filter(Boolean);
        if (bParts.length) {
            pills.push({ text: `Border: ${bParts.join(' ')}`, swatch: String(s.border_color || '').trim() || '' });
        }
    }
    if (s.inner_border_enabled) {
        const ibColor = String(s.inner_border_color || '').trim();
        pills.push({ text: `Inner Border${ibColor ? ` (${ibColor})` : ''}`, swatch: ibColor });
    }
    if (s.box_size_adjust_mm !== null && s.box_size_adjust_mm !== undefined && s.box_size_adjust_mm !== '') {
        pills.push({ text: `Box: ${s.box_size_adjust_mm > 0 ? '+' : ''}${s.box_size_adjust_mm}mm` });
    }
    if (s.feature_box_auto_expand) {
        pills.push({ text: 'Dedicated Feature (Auto-Expand)' });
    }
    const clipLbl = (t) => {
        const clean = String(t || '').trim();
        return clean.length > 26 ? `${clean.slice(0, 23)}…` : clean;
    };
    if (String(s.label_above?.text || '').trim()) pills.push({ text: `Above: "${clipLbl(s.label_above.text)}"` });
    if (String(s.label_below?.text || '').trim()) pills.push({ text: `Below: "${clipLbl(s.label_below.text)}"` });
    if (String(s.label_left?.text || '').trim()) pills.push({ text: `Left: "${clipLbl(s.label_left.text)}"` });
    if (String(s.label_right?.text || '').trim()) pills.push({ text: `Right: "${clipLbl(s.label_right.text)}"` });
    if (s.grayscale === true) pills.push({ text: 'Grayscale' });
    else if (s.grayscale === false) pills.push({ text: 'Full Color' });
    if (s.hide_image) pills.push({ text: 'Blank Mount' });
    if (s.padding_h !== null || s.padding_v !== null) {
        const u = s.padding_unit === 'PERCENT' ? '%' : 'mm';
        pills.push({ text: `Img Pad: ${s.padding_h ?? 0}/${s.padding_v ?? s.padding_h ?? 0}${u}` });
    }
    if (s.stretch_small === true) pills.push({ text: 'Stretch Small' });
    else if (s.stretch_small === false) pills.push({ text: 'No Stretch' });
    if (String(s.aspect_ratio || '').trim()) pills.push({ text: `Aspect: ${s.aspect_ratio}` });
    if (s.heading_padding_mm !== null && s.heading_padding_mm !== undefined && s.heading_padding_mm !== '') {
        pills.push({ text: `Head Pad: ${s.heading_padding_mm}mm` });
    }
    if (String(s.footer_text_align || '').trim()) pills.push({ text: `Caption: ${s.footer_text_align}` });
    if (s.footer_text_pad_mm !== null && s.footer_text_pad_mm !== undefined && s.footer_text_pad_mm !== '') {
        pills.push({ text: `Caption Pad: ${s.footer_text_pad_mm}mm` });
    }
    const rotDeg = normalizeStampRotationDeg(s.image_rotation_deg);
    if (rotDeg !== null) {
        let dimNote = '';
        if (s.rotation_adjust_dimensions === false) {
            dimNote = ' (keep size)';
        } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
            dimNote = ' (W↔H)';
        } else if (Math.abs(rotDeg - 180) >= 1e-6) {
            dimNote = ' (auto W×H)';
        }
        pills.push({ text: `Rotate: ${formatStampRotationDeg(rotDeg)}${dimNote}` });
    }
    return pills;
}

function renderStampStylePillsHtml(pills) {
    if (!pills || !pills.length) return '';
    const chips = pills.map(p => {
        const swatchColor = safeCssColor(p.swatch);
        const sw = swatchColor
            ? `<span class='stampStylePillSwatch' style='background:${html(swatchColor)};'></span>`
            : '';
        return `<span class='stampStylePill'>${sw}${html(p.text)}</span>`;
    }).join('');
    return `<div class='stampStylePillsRow'>
        <span class='stampStylePillsLabel'>Native PDF Style:</span>
        ${chips}
        <button type='button' class='stampStylePillEditBtn' onclick='openStampStyleModal()'>Edit&#8230;</button>
    </div>`;
}

function parseOptNumInput(id) {
    const el = document.getElementById(id);
    if (!el) return null;
    const raw = String(el.value || '').trim();
    if (!raw) return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
}

function parseOptIntInput(id) {
    const n = parseOptNumInput(id);
    if (n === null) return null;
    const i = Math.round(n);
    return i >= 1 ? i : null;
}

function parseOptBoolSelect(id) {
    const val = String(document.getElementById(id)?.value || '').trim().toLowerCase();
    if (val === 'true') return true;
    if (val === 'false') return false;
    return null;
}

function setStampStyleStatus(msg, kind) {
    const el = document.getElementById('stampStyleModalStatus');
    if (!el) return;
    el.textContent = msg || '';
    el.classList.remove('is-error', 'is-ok');
    if (kind === 'error') el.classList.add('is-error');
    else if (kind === 'ok') el.classList.add('is-ok');
}

function syncColorPickerFromText(textId, pickerId) {
    const txt = String(document.getElementById(textId)?.value || '').trim();
    const picker = document.getElementById(pickerId);
    if (!picker) return;
    if (/^#[0-9a-fA-F]{6}$/.test(txt)) {
        picker.value = txt.toLowerCase();
    }
}

function setStampStyleColor(inputId, value) {
    const el = document.getElementById(inputId);
    if (el) el.value = value || '';
    onStampStyleFieldInput();
}

function applyStampStyleColorPicker(inputId, hexValue) {
    const el = document.getElementById(inputId);
    if (el) el.value = hexValue || '';
    onStampStyleFieldInput();
}

function switchStampStyleTab(tabName) {
    stampStyleActiveTab = tabName || 'frame';
    ['frame', 'labels', 'image'].forEach(name => {
        const btn = document.getElementById(`ssTabBtn_${name}`);
        const pane = document.getElementById(`stampStyleTab_${name}`);
        const active = name === stampStyleActiveTab;
        if (btn) {
            btn.classList.toggle('is-active', active);
            btn.setAttribute('aria-selected', active ? 'true' : 'false');
        }
        if (pane) pane.classList.toggle('is-active', active);
    });
}

function readStampStyleForm() {
    const val = id => String(document.getElementById(id)?.value || '').trim();
    const checked = id => !!document.getElementById(id)?.checked;

    const tbFont = val('ssLabelTBFont');
    const tbSize = parseOptNumInput('ssLabelTBSize');
    const tbColor = val('ssLabelTBColor');
    const lrFont = val('ssLabelLRFont');
    const lrSize = parseOptNumInput('ssLabelLRSize');
    const lrColor = val('ssLabelLRColor');

    const aboveText = val('ssLabelAboveText');
    const belowText = val('ssLabelBelowText');
    const leftText = val('ssLabelLeftText');
    const rightText = val('ssLabelRightText');

    const innerEnabled = checked('ssInnerBorderEnabled');
    return {
        stamp_shape: val('ssStampShape'),
        background_color: val('ssBackgroundColor'),
        border_color: val('ssBorderColor'),
        border_style: val('ssBorderStyle'),
        no_frame: checked('ssNoFrame'),
        inner_border_enabled: innerEnabled,
        inner_border_offset_mm: innerEnabled ? parseOptNumInput('ssInnerBorderOffset') : null,
        inner_border_width_mm: innerEnabled ? parseOptNumInput('ssInnerBorderWidth') : null,
        inner_border_style: innerEnabled ? val('ssInnerBorderStyle') : '',
        inner_border_color: innerEnabled ? val('ssInnerBorderColor') : '',
        box_size_adjust_mm: parseOptNumInput('ssBoxSizeAdjust'),
        feature_box_auto_expand: checked('ssFeatureBoxAutoExpand'),
        label_above: aboveText ? { text: aboveText, font: tbFont, size_pt: tbSize, color: tbColor } : defaultStampLabelStyle(),
        label_below: belowText ? { text: belowText, font: tbFont, size_pt: tbSize, color: tbColor } : defaultStampLabelStyle(),
        label_left: leftText ? { text: leftText, font: lrFont, size_pt: lrSize, color: lrColor } : defaultStampLabelStyle(),
        label_right: rightText ? { text: rightText, font: lrFont, size_pt: lrSize, color: lrColor } : defaultStampLabelStyle(),
        side_label_wrap_width_mm: parseOptNumInput('ssSideLabelWrapWidth'),
        side_label_max_lines: parseOptIntInput('ssSideLabelMaxLines'),
        grayscale: parseOptBoolSelect('ssGrayscale'),
        hide_image: checked('ssHideImage'),
        padding_unit: val('ssPaddingUnit'),
        padding_h: parseOptNumInput('ssPaddingH'),
        padding_v: parseOptNumInput('ssPaddingV'),
        stretch_small: parseOptBoolSelect('ssStretchSmall'),
        aspect_ratio: val('ssAspectRatio'),
        heading_padding_mm: parseOptNumInput('ssHeadingPadding'),
        footer_text_align: val('ssFooterTextAlign'),
        footer_text_pad_mm: parseOptNumInput('ssFooterTextPad'),
        image_rotation_deg: normalizeStampRotationDeg(parseOptNumInput('ssImageRotationDeg')),
        rotation_adjust_dimensions: checked('ssRotationAdjustDims'),
    };
}

function populateStampStyleForm(style) {
    const s = style || defaultStampNativeStyle();
    const setVal = (id, v) => {
        const el = document.getElementById(id);
        if (el) el.value = (v === null || v === undefined) ? '' : String(v);
    };
    const setChk = (id, v) => {
        const el = document.getElementById(id);
        if (el) el.checked = !!v;
    };

    setVal('ssStampShape', s.stamp_shape || '');
    setVal('ssBackgroundColor', s.background_color || '');
    setVal('ssBorderColor', s.border_color || '');
    const normBorderStyle = (v) => {
        const u = String(v || '').toUpperCase();
        if (u === 'DOUBLE') return 'SOLID';
        return ['SOLID', 'DOTTED', 'DASHED', 'DOT_DASH', 'BLANK', 'CORNER'].includes(u) ? u : '';
    };
    const normFooterAlign = (v) => {
        const u = String(v || '').toUpperCase();
        if (u === 'CENTRE') return 'CENTER';
        if (u === 'CNR_CENTRE') return 'CNR_CENTER';
        if (u === 'LEFT' || u === 'RIGHT') return 'ALIGN';
        return ['ALIGN', 'CENTER', 'CNR_CENTER'].includes(u) ? u : '';
    };
    setVal('ssBorderStyle', normBorderStyle(s.border_style));
    setChk('ssNoFrame', s.no_frame);
    setChk('ssInnerBorderEnabled', s.inner_border_enabled);
    setVal('ssInnerBorderOffset', s.inner_border_offset_mm);
    setVal('ssInnerBorderWidth', s.inner_border_width_mm);
    setVal('ssInnerBorderStyle', normBorderStyle(s.inner_border_style));
    setVal('ssInnerBorderColor', s.inner_border_color || '');
    setVal('ssBoxSizeAdjust', s.box_size_adjust_mm);
    setChk('ssFeatureBoxAutoExpand', s.feature_box_auto_expand);

    const primaryTB = (s.label_above && s.label_above.text) ? s.label_above : (s.label_below || defaultStampLabelStyle());
    const primaryLR = (s.label_left && s.label_left.text) ? s.label_left : (s.label_right || defaultStampLabelStyle());
    setVal('ssLabelAboveText', s.label_above?.text || '');
    setVal('ssLabelBelowText', s.label_below?.text || '');
    setVal('ssLabelTBFont', primaryTB.font || '');
    setVal('ssLabelTBSize', primaryTB.size_pt);
    setVal('ssLabelTBColor', primaryTB.color || '');
    setVal('ssLabelLeftText', s.label_left?.text || '');
    setVal('ssLabelRightText', s.label_right?.text || '');
    setVal('ssLabelLRFont', primaryLR.font || '');
    setVal('ssLabelLRSize', primaryLR.size_pt);
    setVal('ssLabelLRColor', primaryLR.color || '');
    setVal('ssSideLabelWrapWidth', s.side_label_wrap_width_mm);
    setVal('ssSideLabelMaxLines', s.side_label_max_lines);

    setVal('ssGrayscale', s.grayscale === true ? 'true' : (s.grayscale === false ? 'false' : ''));
    setChk('ssHideImage', s.hide_image);
    setVal('ssPaddingUnit', s.padding_unit || '');
    setVal('ssPaddingH', s.padding_h);
    setVal('ssPaddingV', s.padding_v);
    setVal('ssStretchSmall', s.stretch_small === true ? 'true' : (s.stretch_small === false ? 'false' : ''));
    setVal('ssAspectRatio', s.aspect_ratio || '');
    setVal('ssHeadingPadding', s.heading_padding_mm);
    setVal('ssFooterTextAlign', normFooterAlign(s.footer_text_align));
    setVal('ssFooterTextPad', s.footer_text_pad_mm);
    const normRot = normalizeStampRotationDeg(s.image_rotation_deg);
    setVal('ssImageRotationDeg', normRot === null ? '' : normRot);
    setChk('ssRotationAdjustDims', s.rotation_adjust_dimensions !== false);

    syncColorPickerFromText('ssBackgroundColor', 'ssBackgroundColorPicker');
    syncColorPickerFromText('ssBorderColor', 'ssBorderColorPicker');
    syncColorPickerFromText('ssInnerBorderColor', 'ssInnerBorderColorPicker');
    syncColorPickerFromText('ssLabelTBColor', 'ssLabelTBColorPicker');
    syncColorPickerFromText('ssLabelLRColor', 'ssLabelLRColorPicker');
}

function mapPdfBorderStyleToCss(styleToken) {
    const t = String(styleToken || '').toUpperCase();
    if (t === 'DASHED' || t === 'DOT_DASH') return 'dashed';
    if (t === 'DOTTED') return 'dotted';
    if (t === 'CORNER') return 'corner';
    if (t === 'BLANK') return 'none';
    return 'solid';
}

function buildCornerMarksBackground(color) {
    const c = color || '#111827';
    return [
        `linear-gradient(to right, ${c} 2px, transparent 2px) 0 0 / 12px 12px no-repeat`,
        `linear-gradient(to bottom, ${c} 2px, transparent 2px) 0 0 / 12px 12px no-repeat`,
        `linear-gradient(to left, ${c} 2px, transparent 2px) 100% 0 / 12px 12px no-repeat`,
        `linear-gradient(to bottom, ${c} 2px, transparent 2px) 100% 0 / 12px 12px no-repeat`,
        `linear-gradient(to right, ${c} 2px, transparent 2px) 0 100% / 12px 12px no-repeat`,
        `linear-gradient(to top, ${c} 2px, transparent 2px) 0 100% / 12px 12px no-repeat`,
        `linear-gradient(to left, ${c} 2px, transparent 2px) 100% 100% / 12px 12px no-repeat`,
        `linear-gradient(to top, ${c} 2px, transparent 2px) 100% 100% / 12px 12px no-repeat`,
    ].join(', ');
}

function applyLabelFontToPreviewEl(el, fontCode, sizePt, color) {
    if (!el) return;
    const fc = String(fontCode || 'HN').toUpperCase();
    if (fc.startsWith('T')) el.style.fontFamily = 'Georgia, "Times New Roman", serif';
    else if (fc.startsWith('C')) el.style.fontFamily = '"Courier New", monospace';
    else el.style.fontFamily = 'system-ui, -apple-system, sans-serif';
    el.style.fontWeight = (fc.endsWith('B') || fc.endsWith('S')) ? '700' : '400';
    el.style.fontStyle = (fc.endsWith('I') || fc.endsWith('S')) ? 'italic' : 'normal';
    const px = sizePt && Number.isFinite(sizePt) ? Math.max(9, Math.min(20, sizePt * 1.6)) : 11;
    el.style.fontSize = `${px.toFixed(1)}px`;
    el.style.color = color || '#0f172a';
}

function updateStampStylePreview() {
    const s = readStampStyleForm();
    const innerWrap = document.getElementById('ssInnerBorderFields');
    if (innerWrap) innerWrap.classList.toggle('is-disabled', !s.inner_border_enabled);

    const box = document.getElementById('stampStylePrevBox');
    const shapeSvg = document.getElementById('stampStylePrevShapeSvg');
    const inner = document.getElementById('stampStylePrevInner');
    const img = document.getElementById('stampStylePrevImg');
    const noImg = document.getElementById('stampStylePrevNoImg');

    const adj = Number(s.box_size_adjust_mm || 0);
    const hasInsidePrevLabels = !!(String(s.label_above?.text || '').trim() || String(s.label_below?.text || '').trim());
    const pv = stampStylePreviewData;
    const curLeft = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
    const fallbackW = (curLeft && Number(curLeft.colnect_width) > 0) ? Number(curLeft.colnect_width) : 36;
    const fallbackH = (curLeft && Number(curLeft.colnect_height) > 0) ? Number(curLeft.colnect_height) : 40;
    const rawEstW = pv ? Number(pv.est_width_mm || fallbackW) : fallbackW;
    const rawEstH = pv ? Number(pv.est_height_mm || fallbackH) : fallbackH;
    const rotEst = rotatedStampDimsMm(rawEstW, rawEstH, s.image_rotation_deg, s.rotation_adjust_dimensions !== false);
    const aspect = (rotEst.w > 0 && rotEst.h > 0) ? (rotEst.w / rotEst.h) : (132 / 148);
    const maxSide = Math.max(110, Math.min(196, 152 + adj * 2));
    let boxW;
    let boxH;
    if (aspect >= 1) {
        boxW = Math.round(Math.max(96, Math.min(204, maxSide * 1.15)));
        boxH = Math.round(Math.max(66, Math.min(188, boxW / aspect)));
    } else {
        boxH = Math.round(Math.max(104, Math.min(204, maxSide * 1.12)));
        boxW = Math.round(Math.max(66, Math.min(188, boxH * aspect)));
    }
    const padH = s.padding_h != null ? Number(s.padding_h) : 2.0;
    const padV = s.padding_v != null ? Number(s.padding_v) : 2.0;
    const padPxH = padH <= 0 ? 0 : Math.max(2, Math.min(18, 3 + padH * 1.6));
    const padPxV = padV <= 0 ? 0 : Math.max(2, Math.min(18, 3 + padV * 1.6));
    const shapeGeom = stampShapePolygonPx(s.stamp_shape, 0, 0, boxW, boxH);
    const bgCol = safeCssColor(s.background_color) || '#ffffff';

    if (box) {
        box.style.width = `${boxW}px`;
        box.style.height = `${boxH}px`;
        box.classList.toggle('is-auto-expanded', !!s.feature_box_auto_expand && hasInsidePrevLabels);
        if (shapeGeom) {
            // Keep outer box unpadded so #stampStylePrevInner (background + clip-path)
            // aligns 1:1 with #stampStylePrevShapeSvg across all vertices & sloped edges.
            box.style.background = 'transparent';
            box.style.border = '0 solid transparent';
            box.style.padding = '0';
        } else {
            box.style.background = bgCol;
            box.style.padding = `${padPxV.toFixed(1)}px ${padPxH.toFixed(1)}px`;
            if (s.no_frame || s.border_style === 'BLANK') {
                box.style.border = '1px dashed rgba(148,163,184,0.45)';
            } else {
                const bCss = mapPdfBorderStyleToCss(s.border_style);
                const bCol = s.border_color || '#111827';
                if (bCss === 'corner') {
                    box.style.border = '1px dashed rgba(148,163,184,0.28)';
                    box.style.background = `${buildCornerMarksBackground(bCol)}, ${bgCol}`;
                } else {
                    box.style.border = `2px ${bCss} ${bCol}`;
                }
            }
        }
    }

    const ibOffPx = s.inner_border_enabled
        ? Math.max(4, Math.min(18, Number(s.inner_border_offset_mm ?? 1.0) * 4.5))
        : 0;
    const innerGeom = (shapeGeom && s.inner_border_enabled)
        ? stampShapeInsetGeomPx(s.stamp_shape, boxW, boxH, ibOffPx)
        : null;
    const inPadV = shapeGeom ? Math.max(padPxV, ibOffPx > 0 ? ibOffPx + 2 : 0) : 0;
    const inPadH = shapeGeom ? Math.max(padPxH, ibOffPx > 0 ? ibOffPx + 2 : 0) : 0;

    if (inner) {
        inner.style.background = shapeGeom ? bgCol : 'transparent';
        if (shapeGeom) {
            inner.style.border = '0 solid transparent';
            inner.style.padding = `${inPadV.toFixed(1)}px ${inPadH.toFixed(1)}px`;
            if (shapeGeom.kind === 'ellipse') {
                inner.style.clipPath = 'ellipse(50% 50% at 50% 50%)';
            } else {
                const cssPts = shapeGeom.points
                    .map(([x, y]) => `${x.toFixed(2)}px ${y.toFixed(2)}px`)
                    .join(', ');
                inner.style.clipPath = `polygon(${cssPts})`;
            }
        } else {
            inner.style.clipPath = '';
            if (s.inner_border_enabled) {
                const ibCss = mapPdfBorderStyleToCss(s.inner_border_style);
                const ibColor = s.inner_border_color || s.border_color || '#334155';
                if (ibCss === 'none') {
                    inner.style.border = '0 solid transparent';
                } else if (ibCss === 'corner') {
                    inner.style.border = '0 solid transparent';
                    inner.style.background = buildCornerMarksBackground(ibColor);
                } else {
                    inner.style.border = `1.5px ${ibCss} ${ibColor}`;
                }
                const offPx = Math.max(2, Math.min(14, Number(s.inner_border_offset_mm ?? 1.0) * 3));
                inner.style.padding = `${offPx.toFixed(1)}px`;
            } else {
                inner.style.border = '0 solid transparent';
                inner.style.padding = '2px';
            }
        }
    }

    if (shapeSvg && typeof document.createElementNS === 'function') {
        if (!shapeGeom) {
            shapeSvg.style.display = 'none';
            shapeSvg.replaceChildren();
        } else {
            const SVG_NS = 'http://www.w3.org/2000/svg';
            shapeSvg.setAttribute('viewBox', `0 0 ${boxW} ${boxH}`);
            shapeSvg.setAttribute('preserveAspectRatio', 'none');
            const frag = document.createDocumentFragment();
            const appendPolyline = (pts, strokeCol, strokeW) => {
                const pl = document.createElementNS(SVG_NS, 'polyline');
                pl.setAttribute('points', pts.map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(' '));
                pl.setAttribute('fill', 'none');
                pl.setAttribute('stroke', strokeCol);
                pl.setAttribute('stroke-width', String(strokeW));
                pl.setAttribute('stroke-linejoin', 'miter');
                pl.setAttribute('stroke-linecap', 'butt');
                frag.appendChild(pl);
            };
            const addShapeNode = (geom, strokeCol, strokeW, styleToken, explicitDashArr) => {
                if (!geom) return;
                const upperStyle = String(styleToken || '').toUpperCase();
                if (upperStyle === 'CORNER') {
                    if (geom.kind === 'ellipse') {
                        const diagAngles = [-3 * Math.PI / 4, -Math.PI / 4, 3 * Math.PI / 4, Math.PI / 4];
                        const halfSpan = Math.PI / 12;
                        for (const centerA of diagAngles) {
                            const arcPts = [];
                            for (let k = 0; k <= 6; k++) {
                                const a = centerA - halfSpan + (2 * halfSpan * k) / 6;
                                arcPts.push([geom.cx + geom.rx * Math.cos(a), geom.cy + geom.ry * Math.sin(a)]);
                            }
                            appendPolyline(arcPts, strokeCol, strokeW);
                        }
                        return;
                    }
                    const pts = geom.points || [];
                    const n = pts.length;
                    let added = 0;
                    const legCap = 12;
                    for (let i = 0; i < n; i++) {
                        const prev = pts[(i + n - 1) % n];
                        const curr = pts[i];
                        const next = pts[(i + 1) % n];
                        const v1x = prev[0] - curr[0];
                        const v1y = prev[1] - curr[1];
                        const v2x = next[0] - curr[0];
                        const v2y = next[1] - curr[1];
                        const l1 = Math.hypot(v1x, v1y);
                        const l2 = Math.hypot(v2x, v2y);
                        if (l1 < 1e-4 || l2 < 1e-4) continue;
                        const cosA = Math.max(-1, Math.min(1, (v1x * v2x + v1y * v2y) / (l1 * l2)));
                        if (n > 12 && cosA < -0.95) continue;
                        const d1 = Math.min(l1 * 0.28, legCap);
                        const d2 = Math.min(l2 * 0.28, legCap);
                        appendPolyline([
                            [curr[0] + (v1x / l1) * d1, curr[1] + (v1y / l1) * d1],
                            curr,
                            [curr[0] + (v2x / l2) * d2, curr[1] + (v2y / l2) * d2],
                        ], strokeCol, strokeW);
                        added++;
                    }
                    if (added === 0 && n >= 8) {
                        const step = Math.max(1, Math.floor(n / 4));
                        const span = Math.max(1, Math.floor(step / 4));
                        for (const start of [Math.floor(n / 8), Math.floor((3 * n) / 8), Math.floor((5 * n) / 8), Math.floor((7 * n) / 8)]) {
                            const arcPts = [];
                            for (let off = 0; off <= span * 2; off++) {
                                arcPts.push(pts[(start + n - span + off) % n]);
                            }
                            appendPolyline(arcPts, strokeCol, strokeW);
                        }
                    }
                    return;
                }
                let el;
                if (geom.kind === 'ellipse') {
                    el = document.createElementNS(SVG_NS, 'ellipse');
                    el.setAttribute('cx', String(geom.cx.toFixed(2)));
                    el.setAttribute('cy', String(geom.cy.toFixed(2)));
                    el.setAttribute('rx', String(geom.rx.toFixed(2)));
                    el.setAttribute('ry', String(geom.ry.toFixed(2)));
                } else {
                    el = document.createElementNS(SVG_NS, 'polygon');
                    const pts = geom.points
                        .map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`)
                        .join(' ');
                    el.setAttribute('points', pts);
                }
                el.setAttribute('fill', 'none');
                el.setAttribute('stroke', strokeCol);
                el.setAttribute('stroke-width', String(strokeW));
                el.setAttribute('stroke-linejoin', 'miter');
                el.setAttribute('stroke-miterlimit', '6');
                const dashArr = explicitDashArr !== undefined ? explicitDashArr : stampShapeSvgDashArray(styleToken);
                if (dashArr) el.setAttribute('stroke-dasharray', dashArr);
                frag.appendChild(el);
            };

            if (!s.no_frame && s.border_style !== 'BLANK') {
                const bCol = safeCssColor(s.border_color) || '#111827';
                addShapeNode(shapeGeom, bCol, 2, s.border_style);
            } else {
                addShapeNode(shapeGeom, 'rgba(148,163,184,0.55)', 1, '', '4 3');
            }
            if (s.inner_border_enabled && s.inner_border_style !== 'BLANK') {
                const ibCol = safeCssColor(s.inner_border_color) || safeCssColor(s.border_color) || '#334155';
                addShapeNode(innerGeom, ibCol, 1.4, s.inner_border_style);
            }
            shapeSvg.replaceChildren(frag);
            shapeSvg.style.display = 'block';
        }
    }

    const rotDeg = normalizeStampRotationDeg(s.image_rotation_deg) || 0;
    const quickBadge = document.getElementById('ssQuickRotateReadout');
    if (quickBadge) quickBadge.textContent = formatStampRotationDeg(rotDeg);
    const pvDims = stampStylePreviewData;
    const curLeftDims = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
    const fbW = (curLeftDims && Number(curLeftDims.colnect_width) > 0) ? Number(curLeftDims.colnect_width) : 36;
    const fbH = (curLeftDims && Number(curLeftDims.colnect_height) > 0) ? Number(curLeftDims.colnect_height) : 25;
    const baseEstW = pvDims ? Number(pvDims.est_width_mm || fbW) : fbW;
    const baseEstH = pvDims ? Number(pvDims.est_height_mm || fbH) : fbH;
    const rawBaseBoxW = pvDims ? Number(pvDims.base_box_width_mm || (baseEstW + 3)) : (baseEstW + 3);
    const rawBaseBoxH = pvDims ? Number(pvDims.base_box_height_mm || (baseEstH + 3)) : (baseEstH + 3);
    const extraBoxW = rawBaseBoxW - baseEstW;
    const extraBoxH = rawBaseBoxH - baseEstH;
    const adjMm = Number(s.box_size_adjust_mm || 0);
    const rdDims = rotatedStampDimsMm(baseEstW, baseEstH, rotDeg, s.rotation_adjust_dimensions !== false);
    const effBoxW = Math.max(10, rdDims.w + extraBoxW + adjMm);
    const effBoxH = Math.max(10, rdDims.h + extraBoxH + adjMm);
    const adjLabel = adjMm !== 0 ? ` (${adjMm > 0 ? '+' : ''}${adjMm.toFixed(1)} mm adjust)` : '';

    const dimsBar = document.getElementById('stampStyleDimsBar');
    if (dimsBar) {
        dimsBar.classList.toggle('is-rotated', rotDeg !== 0);
        if (rotDeg === 0) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (s.rotation_adjust_dimensions === false) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm (kept @ ${html(formatStampRotationDeg(rotDeg))}) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} &rarr; <strong>${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm</strong> (W&harr;H) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (Math.abs(rotDeg - 180) < 1e-6) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm (180&deg;) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} &rarr; <strong>${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm</strong> (${html(formatStampRotationDeg(rotDeg))}) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        }
    }

    const tab1Dims = document.getElementById('ssBoxSizingDimsReadout');
    if (tab1Dims) {
        tab1Dims.classList.toggle('is-rotated', rotDeg !== 0);
        if (rotDeg !== 0 && s.rotation_adjust_dimensions !== false && Math.abs(rotDeg - 180) >= 1e-6) {
            tab1Dims.innerHTML = `<strong>Effective Stamp Size:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm (rotated ${html(formatStampRotationDeg(rotDeg))} from ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm) &nbsp;&bull;&nbsp; <strong>Final Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else {
            tab1Dims.innerHTML = `<strong>Effective Stamp Size:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm &nbsp;&bull;&nbsp; <strong>Final Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        }
    }

    const rotReadout = document.getElementById('ssRotationDimsReadout');
    if (rotReadout) {
        if (rotDeg === 0) {
            rotReadout.textContent = `Current unrotated stamp size: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
        } else {
            if (s.rotation_adjust_dimensions === false) {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — keeping original ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm stamp size (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — dimensions swapped: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm → ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else if (Math.abs(rotDeg - 180) < 1e-6) {
                rotReadout.textContent = `Rotated 180° — dimensions remain ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — bounding box updated: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm → ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            }
        }
    }

    const imgWrap = document.getElementById('stampStylePrevImgWrap');
    if (imgWrap) {
        if (shapeGeom && s.inner_border_enabled && innerGeom && !hasInsidePrevLabels) {
            if (innerGeom.kind === 'ellipse') {
                imgWrap.style.clipPath = `ellipse(${innerGeom.rx.toFixed(2)}px ${innerGeom.ry.toFixed(2)}px at ${(innerGeom.cx - inPadH).toFixed(2)}px ${(innerGeom.cy - inPadV).toFixed(2)}px)`;
            } else {
                const clipPts = innerGeom.points
                    .map(([x, y]) => `${(x - inPadH).toFixed(2)}px ${(y - inPadV).toFixed(2)}px`)
                    .join(', ');
                imgWrap.style.clipPath = `polygon(${clipPts})`;
            }
        } else {
            imgWrap.style.clipPath = '';
        }
    }
    const showImage = !s.hide_image && b(stampStyleCurrentImageSrc);
    if (img && noImg) {
        if (showImage) {
            let previewImgSrc = stampStyleCurrentImageSrc;
            let serverGrayscaleApplied = false;
            if (shapeGeom && previewImgSrc.startsWith('/image?')) {
                const sep = previewImgSrc.includes('?') ? '&' : '?';
                const gsParam = s.grayscale === true ? '&grayscale=1' : '';
                previewImgSrc = `${previewImgSrc}${sep}matte_bg=${encodeURIComponent(bgCol)}${gsParam}`;
                serverGrayscaleApplied = s.grayscale === true;
            }
            if (img.getAttribute('data-src') !== previewImgSrc) {
                img.setAttribute('data-src', previewImgSrc);
                img.src = previewImgSrc;
            }
            if (imgWrap) imgWrap.style.display = 'flex';
            img.style.display = 'block';
            img.style.filter = (s.grayscale === true && !serverGrayscaleApplied) ? 'grayscale(100%)' : 'none';
            img.style.objectFit = s.aspect_ratio === 'FIT' ? 'fill' : 'contain';
            if (rotDeg === 0) {
                img.style.transform = '';
                img.style.width = '';
                img.style.height = '';
                img.style.maxWidth = '';
                img.style.maxHeight = '';
                if (imgWrap) imgWrap.style.minHeight = '';
            } else {
                const nw = (img.naturalWidth > 0) ? img.naturalWidth : (stampStylePreviewData?.est_width_mm || 100);
                const nh = (img.naturalHeight > 0) ? img.naturalHeight : (stampStylePreviewData?.est_height_mm || 100);
                const isAutoExp = !!s.feature_box_auto_expand && !!(String(s.label_above?.text || '').trim() || String(s.label_below?.text || '').trim());
                const availW = isAutoExp
                    ? 112
                    : Math.max(36, (imgWrap && imgWrap.clientWidth > 16) ? imgWrap.clientWidth - 4 : (box ? box.clientWidth - 16 : 110));
                const availH = isAutoExp
                    ? 84
                    : Math.max(36, (imgWrap && imgWrap.clientHeight > 16) ? imgWrap.clientHeight - 4 : (box ? box.clientHeight - 16 : 110));
                const rad = rotDeg * Math.PI / 180;
                const c = Math.abs(Math.cos(rad));
                const sn = Math.abs(Math.sin(rad));
                const rw = nw * c + nh * sn;
                const rh = nw * sn + nh * c;
                const scale = (rw > 0 && rh > 0) ? Math.min(availW / rw, availH / rh) : 1;
                img.style.maxWidth = 'none';
                img.style.maxHeight = 'none';
                img.style.width = `${Math.max(12, nw * scale).toFixed(1)}px`;
                img.style.height = `${Math.max(12, nh * scale).toFixed(1)}px`;
                img.style.transform = `rotate(${rotDeg}deg)`;
                if (imgWrap) {
                    imgWrap.style.minHeight = isAutoExp ? `${Math.max(24, Math.ceil(rh * scale) + 6)}px` : '';
                }
            }
            noImg.style.display = 'none';
        } else {
            if (imgWrap) imgWrap.style.display = 'none';
            img.style.display = 'none';
            noImg.style.display = 'block';
            noImg.textContent = s.hide_image ? 'Hidden (Blank Mount Box)' : 'No Image Available';
        }
    }

    const aboveEl = document.getElementById('stampStylePrevAbove');
    const belowEl = document.getElementById('stampStylePrevBelow');
    const leftEl = document.getElementById('stampStylePrevLeft');
    const rightEl = document.getElementById('stampStylePrevRight');

    if (aboveEl) {
        const txt = String(s.label_above.text || '').trim();
        aboveEl.textContent = txt;
        aboveEl.style.display = txt ? 'block' : 'none';
        applyLabelFontToPreviewEl(aboveEl, s.label_above.font, s.label_above.size_pt, s.label_above.color);
    }
    if (belowEl) {
        const txt = String(s.label_below.text || '').trim();
        belowEl.textContent = txt;
        belowEl.style.display = txt ? 'block' : 'none';
        applyLabelFontToPreviewEl(belowEl, s.label_below.font, s.label_below.size_pt, s.label_below.color);
    }

    const headEl = document.getElementById('stampStylePrevHeading');
    if (headEl) {
        headEl.textContent = stampStyleCurrentMeta.heading || '';
        headEl.style.display = stampStyleCurrentMeta.heading ? 'block' : 'none';
        const headPadPx = Math.max(0, Math.min(16, 2 + Number(s.heading_padding_mm || 0) * 2.5));
        headEl.style.marginBottom = `${headPadPx.toFixed(1)}px`;
    }

    const capEl = document.getElementById('stampStylePrevCaption');
    if (capEl) {
        const capPadPx = Math.max(0, Math.min(16, 2 + Number(s.footer_text_pad_mm || 0) * 2.5));
        capEl.style.marginTop = `${capPadPx.toFixed(1)}px`;
        const alignMode = String(s.footer_text_align || 'ALIGN').toUpperCase();
        const denom = stampStyleCurrentMeta.denom || '';
        const rightCol = stampStyleCurrentMeta.rightCol || '';
        const desc = stampStyleCurrentMeta.desc || '';
        if (!denom && !rightCol && !desc) {
            capEl.style.display = 'none';
            capEl.innerHTML = '';
        } else {
            capEl.style.display = 'block';
            let rowHtml = '';
            if (denom || rightCol) {
                if (alignMode === 'CENTER') {
                    rowHtml = `<div style='text-align:center;font-weight:600;white-space:pre-line;'>${html([denom, rightCol].filter(Boolean).join(' · '))}</div>`;
                } else if (alignMode === 'CNR_CENTER') {
                    rowHtml = `<div class='stampStylePrevCapRow' style='padding:0 10px;'><span>${html(denom)}</span><span>${html(rightCol)}</span></div>`;
                } else {
                    rowHtml = `<div class='stampStylePrevCapRow'><span>${html(denom)}</span><span>${html(rightCol)}</span></div>`;
                }
            }
            const descHtml = desc ? `<div class='stampStylePrevCapDesc'>${html(desc)}</div>` : '';
            capEl.innerHTML = rowHtml + descHtml;
        }
    }
    if (leftEl) {
        leftEl.textContent = s.label_left.text || '';
        applyLabelFontToPreviewEl(leftEl, s.label_left.font, s.label_left.size_pt, s.label_left.color);
    }
    if (rightEl) {
        rightEl.textContent = s.label_right.text || '';
        applyLabelFontToPreviewEl(rightEl, s.label_right.font, s.label_right.size_pt, s.label_right.color);
    }
    updateStampStyleFitIndicator(s);

    const pills = summarizeStampStylePills(s);
    const badge = document.getElementById('stampStyleOverrideCountBadge');
    if (badge) {
        badge.textContent = pills.length
            ? `${pills.length} Override${pills.length === 1 ? '' : 's'} Active`
            : 'Using Album Defaults';
        badge.classList.toggle('has-overrides', pills.length > 0);
    }
    const pillsWrap = document.getElementById('stampStyleModalSummaryPills');
    if (pillsWrap) {
        if (pills.length) {
            const frag = document.createDocumentFragment();
            pills.forEach(p => {
                const pillEl = document.createElement('span');
                pillEl.className = 'stampStylePill';
                const swatchColor = safeCssColor(p.swatch);
                if (swatchColor) {
                    const swEl = document.createElement('span');
                    swEl.className = 'stampStylePillSwatch';
                    swEl.style.backgroundColor = swatchColor;
                    pillEl.appendChild(swEl);
                }
                pillEl.appendChild(document.createTextNode(String(p.text || '')));
                frag.appendChild(pillEl);
            });
            pillsWrap.replaceChildren(frag);
        } else {
            const emptyEl = document.createElement('span');
            emptyEl.style.fontSize = '11.5px';
            emptyEl.style.color = '#64748b';
            emptyEl.textContent = 'Inherits all defaults from your album config.';
            pillsWrap.replaceChildren(emptyEl);
        }
    }
}

function onStampStyleFieldInput() {
    updateStampStylePreview();
}

let stampStylePreviewData = null;

function estimateWrappedLabelHeightMm(text, sizePt, slotWidthMm) {
    const clean = String(text || '').trim();
    if (!clean) return { lines: 0, heightMm: 0 };
    const pt = (sizePt && Number.isFinite(sizePt) && sizePt > 0) ? Number(sizePt) : 6.0;
    const charW = Math.max(0.8, pt * 0.195);
    const maxChars = Math.max(1, Math.floor(Math.max(4, slotWidthMm) / charW));
    let totalLines = 0;
    for (const para of clean.split('\n')) {
        const words = para.trim().split(/\s+/).filter(Boolean);
        if (!words.length) {
            totalLines += 1;
            continue;
        }
        let lineLen = 0;
        let pLines = 1;
        for (const w of words) {
            if (lineLen === 0) {
                if (w.length > maxChars) {
                    pLines += Math.ceil(w.length / maxChars) - 1;
                    lineLen = w.length % maxChars || maxChars;
                } else {
                    lineLen = w.length;
                }
            } else if (lineLen + 1 + w.length <= maxChars) {
                lineLen += 1 + w.length;
            } else {
                pLines += 1;
                lineLen = w.length > maxChars ? (w.length % maxChars || maxChars) : w.length;
                if (w.length > maxChars) pLines += Math.ceil(w.length / maxChars) - 1;
            }
        }
        totalLines += pLines;
    }
    const lineAdvance = pt * 0.352778 * 1.18;
    return { lines: totalLines, heightMm: totalLines * lineAdvance };
}

function updateStampStyleFitIndicator(s) {
    const el = document.getElementById('stampStyleFitStatus');
    if (!el) return;
    const pv = stampStylePreviewData;
    const adj = Number(s.box_size_adjust_mm || 0);
    const rawBaseW = pv ? Number(pv.base_box_width_mm || 38) : 38;
    const rawBaseH = pv ? Number(pv.base_box_height_mm || 28) : 28;
    const rawEstW = pv ? Number(pv.est_width_mm || 36) : 36;
    const rawEstH = pv ? Number(pv.est_height_mm || 25) : 25;
    const extraW = rawBaseW - rawEstW;
    const extraH = rawBaseH - rawEstH;
    const rotEst = rotatedStampDimsMm(rawEstW, rawEstH, s.image_rotation_deg, s.rotation_adjust_dimensions !== false);
    const estW = rotEst.w;
    const estH = rotEst.h;
    const baseW = estW + extraW;
    const baseH = estH + extraH;
    const pageW = pv ? Number(pv.usable_page_width_mm || 185.9) : 185.9;
    const pageH = pv ? Number(pv.usable_page_height_mm || 249.4) : 249.4;
    const boxW = Math.max(10, baseW + adj);
    const boxH = Math.max(10, baseH + adj);
    const innerInset = s.inner_border_enabled ? (Number(s.inner_border_offset_mm ?? 1.0) + Number(s.inner_border_width_mm ?? 0.2) + 0.4) : 0.7;
    const slotW = Math.max(6, boxW - 2 * innerInset);
    const tbSize = s.label_above?.size_pt || s.label_below?.size_pt || 6.0;
    const aboveEst = estimateWrappedLabelHeightMm(s.label_above?.text, tbSize, slotW);
    const belowEst = estimateWrappedLabelHeightMm(s.label_below?.text, tbSize, slotW);
    const insideTextH = (aboveEst.heightMm > 0 ? aboveEst.heightMm + 1.0 : 0) + (belowEst.heightMm > 0 ? belowEst.heightMm + 1.0 : 0);
    const minPhotoH = s.hide_image ? 0 : 8.0;
    const availInsideH = Math.max(0, boxH - 2 * innerInset);
    const hasSide = !!(String(s.label_left?.text || '').trim() || String(s.label_right?.text || '').trim());
    const reqSideW = Number(s.side_label_wrap_width_mm || 14.0);

    el.classList.remove('is-ok', 'is-warn', 'is-error');
    const sideReserve = hasSide ? Math.min(reqSideW, pageW * 0.28) + 2.0 : 0;
    const expandedSlotW = Math.max(12, pageW - 2 * sideReserve - 2 * innerInset);
    const expandedAbove = estimateWrappedLabelHeightMm(s.label_above?.text, tbSize, expandedSlotW);
    const expandedBelow = estimateWrappedLabelHeightMm(s.label_below?.text, tbSize, expandedSlotW);
    const expandedInsideH = (expandedAbove.heightMm > 0 ? expandedAbove.heightMm + 1.0 : 0)
        + (expandedBelow.heightMm > 0 ? expandedBelow.heightMm + 1.0 : 0);
    const fullPageTextBudgetH = Math.max(10, pageH - estH - 40);

    if (expandedInsideH > fullPageTextBudgetH) {
        el.classList.add('is-warn');
        el.textContent = `Full-page limit reached: Above/Below text (~${expandedInsideH.toFixed(0)} mm even at full page width) exceeds a single page. Native PDF will expand to page margins and trim overflow lines with "..." — shorten text or reduce font size to keep every line.`;
        return;
    }

    const headingLines = stampStyleCurrentMeta.heading ? String(stampStyleCurrentMeta.heading).split('\n').length : 0;
    const captionLines = stampStyleCurrentMeta.desc ? String(stampStyleCurrentMeta.desc).split('\n').length : 0;
    const estMetaH = headingLines * 2.8 + captionLines * 2.5;
    const exceedsHeight = boxH + estMetaH > pageH - 2.0;
    const exceedsWidth = boxW > pageW - 2.0;
    const widthScale = boxW > pageW ? (pageW / boxW) : 1.0;
    const heightAfterWidthFit = Math.max(1.0, boxH * widthScale);
    const exceedsHeightAfterWidthFit = heightAfterWidthFit + estMetaH > pageH - 2.0;
    const isRotated = normalizeStampRotationDeg(s.image_rotation_deg) !== null;
    const canAutoFitHeight = !!s.feature_box_auto_expand || isRotated || (insideTextH > 0 && (insideTextH + minPhotoH) > availInsideH);
    if (exceedsHeight || exceedsWidth) {
        const adjHint = adj > 0 ? ` Reducing Box Size Adjust (+${adj.toFixed(1)} mm) will give it more breathing room.` : '';
        if (exceedsHeightAfterWidthFit && !canAutoFitHeight) {
            el.classList.add('is-error');
            el.textContent = `Exceeds usable page height (${boxW.toFixed(1)}×${boxH.toFixed(1)} mm + ~${estMetaH.toFixed(0)} mm heading/caption > ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page area): Native PDF will not auto-fit height without Dedicated Showcase Row — enable Dedicated Showcase Row or reduce dimensions / Box Size Adjust.${adjHint}`;
            return;
        }
        el.classList.add('is-warn');
        el.textContent = `Tall/wide frame (${boxW.toFixed(1)}×${boxH.toFixed(1)} mm + ~${estMetaH.toFixed(0)} mm heading/caption exceeds ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page area): Native PDF will automatically scale the frame to fit on the page.${adjHint}`;
        return;
    }

    if (s.feature_box_auto_expand) {
        const sideNote = hasSide
            ? ` Side notes auto-wrap cleanly inside the usable page frame.`
            : '';
        el.classList.add('is-ok');
        el.textContent = `Dedicated Showcase Row active: placed alone on its own centered row (box ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm; photo ~${estW.toFixed(1)}×${estH.toFixed(1)} mm inside ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page).${sideNote}`;
        return;
    }

    if (insideTextH > 0 && (insideTextH + minPhotoH) > availInsideH) {
        const sideNote = hasSide ? ' Left/Right side notes stay inside the page border.' : '';
        el.classList.add('is-ok');
        el.textContent = `Auto-assembled unit on PDF: Above/Below text exceeds the standard ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box, so Native PDF will automatically expand this stamp on its own centered row (up to ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm) while keeping the stamp photo at ~${estW.toFixed(0)}×${estH.toFixed(0)} mm.${sideNote}`;
        return;
    }

    const sideMarginAvail = Math.max(0, (pageW - boxW) / 2 - 1.0);
    if (hasSide && reqSideW > sideMarginAvail) {
        el.classList.add('is-warn');
        el.textContent = `Fits inside ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box. Side labels will automatically clamp to ${sideMarginAvail.toFixed(1)} mm so they stay inside the page border.`;
        return;
    }

    el.classList.add('is-ok');
    el.textContent = `Fits cleanly inside ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box (usable page frame: ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm).`;
}

async function fetchStampPreviewText(rowid) {
    try {
        const res = await fetch(`/api/stamp-preview-text?rowid=${encodeURIComponent(rowid)}`);
        const data = await res.json();
        if (!data || !data.ok || !data.preview) return;
        if (String(stampStyleCurrentRowid) !== String(rowid)) return;
        stampStylePreviewData = data.preview;
        stampStyleCurrentMeta = {
            heading: data.preview.heading || '',
            denom: data.preview.left || '',
            rightCol: data.preview.right || '',
            desc: data.preview.centre || '',
        };
        updateStampStylePreview();
    } catch (_) {
        // Keep fast local fallback preview if endpoint is unavailable
    }
}

function openStampStyleModal() {
    const l = left[leftIdx];
    if (!l) {
        alert('No base stamp is currently selected on the left.');
        return;
    }
    stampStyleCurrentRowid = l.rowid;
    stampStyleCurrentImageSrc = b(l.image_abs)
        ? `/image?path=${encodeURIComponent(l.image_abs)}`
        : (l.stampworld_image_url || '');
    const rawDesc = String(l.colnect_name || l.description || '').trim();
    const shortDesc = rawDesc.length > 54 ? `${rawDesc.slice(0, 51)}…` : rawDesc;
    const catNum = String(l.sg_number || '').trim();
    const denomVal = String(l.denomination || l.colnect_face_value || '').trim();
    const rightVal = String(l.year || '').trim();
    stampStyleCurrentMeta = {
        heading: catNum ? `#${catNum}` : '',
        denom: denomVal,
        rightCol: rightVal,
        desc: shortDesc,
    };

    const infoEl = document.getElementById('stampStyleStampInfo');
    if (infoEl) {
        const cat = fmt(l.sg_number);
        const yr = fmt(l.year);
        const ser = fmt(l.series);
        infoEl.textContent = `Row #${l.rowid} | Catalog #${cat} | Year: ${yr} | Series: ${ser}`;
    }

    const applySeriesBtn = document.getElementById('stampStyleApplySeriesBtn');
    const hasSeries = !!String(l.series || '').trim();
    if (applySeriesBtn) {
        applySeriesBtn.disabled = !hasSeries;
        applySeriesBtn.title = hasSeries
            ? `Apply this style to every stamp in series "${l.series}"`
            : 'This stamp does not have a series name';
    }

    const pasteBtn = document.getElementById('stampStylePasteBtn');
    if (pasteBtn) pasteBtn.disabled = !copiedStampStyle;

    stampStylePreviewData = null;
    populateStampStyleForm(parseStampNativeStyle(l.native_style_json));
    switchStampStyleTab('frame');
    updateStampStylePreview();
    fetchStampPreviewText(l.rowid);
    setStampStyleStatus('Ready — changes are previewed live and saved to SQLite.', '');

    updateStampStyleDbUpgradeNotice();
    const backdrop = document.getElementById('stampStyleBackdrop');
    if (backdrop) backdrop.style.display = 'flex';
}

function closeStampStyleModal() {
    const backdrop = document.getElementById('stampStyleBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

function resetStampStyleForm() {
    populateStampStyleForm(defaultStampNativeStyle());
    updateStampStylePreview();
    setStampStyleStatus('Reset to album defaults — click Save Stamp Style to apply.', '');
}

function copyStampStyle() {
    copiedStampStyle = JSON.parse(JSON.stringify(readStampStyleForm()));
    const pasteBtn = document.getElementById('stampStylePasteBtn');
    if (pasteBtn) pasteBtn.disabled = false;
    setStampStyleStatus('Copied current style — navigate to another stamp and click Paste Style.', 'ok');
}

function pasteStampStyle() {
    if (!copiedStampStyle) return;
    populateStampStyleForm(copiedStampStyle);
    updateStampStylePreview();
    setStampStyleStatus('Pasted copied style — click Save Stamp Style to store.', 'ok');
}

async function saveStampStyle(applyToSeries) {
    const l = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
    if (!l) {
        setStampStyleStatus('No stamp selected.', 'error');
        return;
    }
    const stylePayload = readStampStyleForm();
    if (applyToSeries) {
        const seriesName = String(l.series || '').trim();
        if (!seriesName) {
            setStampStyleStatus('Cannot apply to series: this stamp has no series name.', 'error');
            return;
        }
        const seriesCount = left.filter(item => String(item.series || '').trim() === seriesName && Number(item.year || 0) === Number(l.year || 0)).length;
        const ok = confirm(
            `Apply these Native PDF style settings to ALL stamps in series "${seriesName}"` +
            (seriesCount > 0 ? ` (${seriesCount} loaded stamps)` : '') +
            '?\n\nThis overwrites per-stamp Native PDF style overrides for every stamp in that series in SQLite.'
        );
        if (!ok) return;
    }

    const saveBtn = document.getElementById('stampStyleSaveBtn');
    const seriesBtn = document.getElementById('stampStyleApplySeriesBtn');
    if (saveBtn) saveBtn.disabled = true;
    if (seriesBtn) seriesBtn.disabled = true;
    setStampStyleStatus('Saving style to SQLite...', '');

    try {
        const res = await fetch('/save-stamp-style', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                rowid: Number(l.rowid),
                style: stylePayload,
                apply_to_series: !!applyToSeries,
            }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            if (data.upgrade_required) {
                setStampStyleStatus('Optional database update required before saving — opening backup & update dialog...', 'error');
                await checkDbUpgradeStatus(false);
                openDbUpgradeDialog();
                return;
            }
            setStampStyleStatus(data.message || 'Failed to save stamp style.', 'error');
            return;
        }
        const styleMap = new Map(
            Array.isArray(data.updated_styles)
                ? data.updated_styles.map(pair => [String(pair[0]), String(pair[1] || '')])
                : []
        );
        const affected = new Set((data.affected_rowids || [l.rowid]).map(id => String(id)));
        const fallbackJson = String(data.native_style_json || '');
        for (const item of left) {
            const key = String(item.rowid);
            if (styleMap.has(key)) {
                item.native_style_json = styleMap.get(key);
            } else if (affected.has(key)) {
                item.native_style_json = fallbackJson;
            }
        }
        const statusEl = document.getElementById('status');
        if (statusEl) statusEl.innerText = data.message || 'Saved stamp style.';
        render();
        closeStampStyleModal();
    } catch (err) {
        setStampStyleStatus(`Save failed: ${err}`, 'error');
    } finally {
        if (saveBtn) saveBtn.disabled = false;
        if (seriesBtn) seriesBtn.disabled = !String(l.series || '').trim();
    }
}

document.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') {
        const backdrop = document.getElementById('stampStyleBackdrop');
        if (backdrop && backdrop.style.display === 'flex') {
            closeStampStyleModal();
        }
    }
});
