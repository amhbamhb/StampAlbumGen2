const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function loadStampStyleVm() {
    const styleSrc = fs.readFileSync(
        path.join(__dirname, '..', 'src', 'review_ui', 'views', 'compare_stamp_style.js'),
        'utf8'
    );

    const elements = new Map();
    function makeEl(id, tag = 'div') {
        const attrs = new Map();
        const classes = new Set();
        const el = {
            id,
            tagName: tag.toUpperCase(),
            value: '',
            checked: false,
            style: {},
            children: [],
            textContent: '',
            innerHTML: '',
            naturalWidth: 120,
            naturalHeight: 120,
            clientWidth: 140,
            clientHeight: 140,
            classList: {
                toggle(name, force) {
                    if (force === undefined) {
                        if (classes.has(name)) classes.delete(name);
                        else classes.add(name);
                    } else if (force) {
                        classes.add(name);
                    } else {
                        classes.delete(name);
                    }
                },
                add(name) { classes.add(name); },
                remove(name) { classes.delete(name); },
                contains(name) { return classes.has(name); },
            },
            setAttribute(k, v) { attrs.set(k, String(v)); },
            getAttribute(k) { return attrs.has(k) ? attrs.get(k) : null; },
            appendChild(child) {
                if (child && child.isFragment) {
                    el.children.push(...child.children);
                } else {
                    el.children.push(child);
                }
                return child;
            },
            replaceChildren(node) {
                el.children = [];
                if (node) el.appendChild(node);
            },
        };
        elements.set(id, el);
        return el;
    }

    const domIds = [
        'ssStampShape', 'ssBackgroundColor', 'ssBorderColor', 'ssBorderStyle', 'ssNoFrame',
        'ssInnerBorderEnabled', 'ssInnerBorderOffset', 'ssInnerBorderWidth', 'ssInnerBorderStyle',
        'ssInnerBorderColor', 'ssBoxSizeAdjust', 'ssFeatureBoxAutoExpand',
        'ssLabelAboveText', 'ssLabelBelowText', 'ssLabelTBFont', 'ssLabelTBSize', 'ssLabelTBColor',
        'ssLabelLeftText', 'ssLabelRightText', 'ssLabelLRFont', 'ssLabelLRSize', 'ssLabelLRColor',
        'ssSideLabelWrapWidth', 'ssSideLabelMaxLines', 'ssGrayscale', 'ssHideImage',
        'ssPaddingUnit', 'ssPaddingH', 'ssPaddingV', 'ssStretchSmall', 'ssAspectRatio',
        'ssHeadingPadding', 'ssFooterTextAlign', 'ssFooterTextPad',
        'ssImageRotationDeg', 'ssRotationAdjustDims', 'ssInnerBorderFields',
        'stampStylePrevBox', 'stampStylePrevShapeSvg', 'stampStylePrevInner',
        'stampStylePrevImgWrap', 'stampStylePrevImg', 'stampStylePrevNoImg',
        'stampStylePrevAbove', 'stampStylePrevBelow', 'stampStylePrevLeft', 'stampStylePrevRight',
        'stampStylePrevHeading', 'stampStylePrevCaption', 'stampStyleDimsBar',
        'ssBoxSizingDimsReadout', 'ssRotationDimsReadout', 'ssQuickRotateReadout',
        'stampStyleOverrideCountBadge', 'stampStyleModalSummaryPills', 'stampStyleFitStatus',
    ];
    domIds.forEach(id => makeEl(id));

    const sandbox = {
        console,
        Math,
        Number,
        String,
        Array,
        Object,
        JSON,
        left: [{ rowid: 1, colnect_width: 34, colnect_height: 30 }],
        leftIdx: 0,
        b: v => Boolean(v && String(v).trim()),
        html: s => String(s || ''),
        safeCssColor: raw => {
            const val = String(raw || '').trim();
            return /^(#[0-9a-f]{3}|#[0-9a-f]{6}|#[0-9a-f]{8}|[a-z]{1,32})$/i.test(val) ? val : '';
        },
        normalizeLeftEditorFieldVisibility: v => v || {},
        document: {
            addEventListener() {},
            getElementById(id) { return elements.get(id) || null; },
            createDocumentFragment() {
                return {
                    isFragment: true,
                    children: [],
                    appendChild(c) { this.children.push(c); return c; },
                };
            },
            createElement(tag) { return makeEl('', tag); },
            createElementNS(_ns, tag) { return makeEl('', tag); },
            createTextNode(t) { return { textContent: String(t) }; },
        },
        window: {},
    };
    vm.createContext(sandbox);
    vm.runInContext(styleSrc, sandbox);
    return { sandbox, elements };
}

function pointToSegmentDist(px, py, x1, y1, x2, y2) {
    const dx = x2 - x1;
    const dy = y2 - y1;
    const len = Math.hypot(dx, dy);
    return Math.abs((py - y1) * dx - (px - x1) * dy) / len;
}

test('all 22 non-rectangular stamp shapes produce valid outer and inset preview geometry', () => {
    const { sandbox } = loadStampStyleVm();
    const shapes = [
        'ROUNDED_RECT', 'HEXAGON', 'HEXAGON_POINTY', 'TRIANGLE', 'TRIANGLE_INV',
        'DIAMOND', 'TRAPEZOID', 'TRAPEZOID_INV', 'PARALLELOGRAM_R', 'PARALLELOGRAM_L',
        'OVAL', 'PENTAGON', 'PENTAGON_FLAT', 'OCTAGON', 'OCTAGON_POINTY',
        'ARCH', 'SHIELD', 'HEART',
        'RT_TRIANGLE_CU_L', 'RT_TRIANGLE_CU_R', 'RT_TRIANGLE_CD_L', 'RT_TRIANGLE_CD_R',
    ];
    assert.equal(sandbox.stampShapePolygonPx('', 0, 0, 140, 120), null);
    assert.equal(sandbox.stampShapePolygonPx('RECTANGLE', 0, 0, 140, 120), null);

    for (const token of shapes) {
        const outer = sandbox.stampShapePolygonPx(token, 0, 0, 160, 140);
        assert.ok(outer, `Expected outer geometry for ${token}`);
        const inner = sandbox.stampShapeInsetGeomPx(token, 160, 140, 6);
        assert.ok(inner, `Expected inset geometry for ${token}`);
        if (outer.kind === 'ellipse') {
            assert.equal(inner.rx, outer.rx - 6);
            assert.equal(inner.ry, outer.ry - 6);
        } else {
            assert.ok(outer.points.length >= 3, `${token} outer should have >=3 points`);
            assert.ok(inner.points.length >= 3, `${token} inner should have >=3 points`);
        }
    }
});

test('triangle and right triangle inner borders maintain uniform perpendicular edge inset', () => {
    const { sandbox } = loadStampStyleVm();
    for (const token of ['TRIANGLE', 'TRIANGLE_INV', 'RT_TRIANGLE_CU_L', 'RT_TRIANGLE_CD_R', 'DIAMOND', 'TRAPEZOID']) {
        const outer = sandbox.stampShapePolygonPx(token, 0, 0, 160, 140);
        const inset = 7;
        const inner = sandbox.stampShapeInsetGeomPx(token, 160, 140, inset);
        assert.ok(inner && inner.points.length === outer.points.length, `${token} inset point count`);
        for (let i = 0; i < outer.points.length; i++) {
            const [ox1, oy1] = outer.points[i];
            const [ox2, oy2] = outer.points[(i + 1) % outer.points.length];
            const [ix1, iy1] = inner.points[i];
            const [ix2, iy2] = inner.points[(i + 1) % inner.points.length];
            const d1 = pointToSegmentDist(ix1, iy1, ox1, oy1, ox2, oy2);
            const d2 = pointToSegmentDist(ix2, iy2, ox1, oy1, ox2, oy2);
            assert.ok(Math.abs(d1 - inset) < 0.05, `${token} edge ${i} start dist ${d1} != ${inset}`);
            assert.ok(Math.abs(d2 - inset) < 0.05, `${token} edge ${i} end dist ${d2} != ${inset}`);
        }
    }
});

test('updateStampStylePreview aligns triangle background fill and clip-path 1:1 with SVG border', () => {
    const { sandbox, elements } = loadStampStyleVm();
    elements.get('ssStampShape').value = 'TRIANGLE';
    elements.get('ssBackgroundColor').value = 'linen';
    elements.get('ssBorderColor').value = '#111827';
    elements.get('ssInnerBorderEnabled').checked = true;
    elements.get('ssInnerBorderOffset').value = '1.5';

    sandbox.updateStampStylePreview();

    const box = elements.get('stampStylePrevBox');
    const inner = elements.get('stampStylePrevInner');
    const svg = elements.get('stampStylePrevShapeSvg');

    // Outer box MUST have zero padding so inner background/clip aligns 1:1 with SVG overlay.
    assert.equal(box.style.padding, '0');
    assert.equal(inner.style.background, 'linen');
    assert.equal(svg.style.display, 'block');
    assert.equal(svg.children.length, 2, 'Expected outer and inner triangle SVG polygons');

    const boxW = parseFloat(box.style.width);
    const boxH = parseFloat(box.style.height);
    assert.equal(svg.getAttribute('viewBox'), `0 0 ${boxW} ${boxH}`);

    // Outer SVG polygon vertices must match CSS clip-path vertices identically.
    const svgOuterPts = svg.children[0].getAttribute('points').split(' ').map(p => p.split(',').map(Number));
    assert.equal(svgOuterPts.length, 3);
    assert.equal(svgOuterPts[0][0], boxW / 2);
    assert.equal(svgOuterPts[0][1], 0);
    assert.equal(svgOuterPts[1][0], boxW);
    assert.equal(svgOuterPts[1][1], boxH);
    assert.equal(svgOuterPts[2][0], 0);
    assert.equal(svgOuterPts[2][1], boxH);

    const expectedClip = `polygon(${(boxW / 2).toFixed(2)}px 0.00px, ${boxW.toFixed(2)}px ${boxH.toFixed(2)}px, 0.00px ${boxH.toFixed(2)}px)`;
    assert.equal(inner.style.clipPath, expectedClip);

    // Image wrapper must receive an inset polygon clip matching the inner border clearance!
    const imgWrap = elements.get('stampStylePrevImgWrap');
    assert.ok(
        imgWrap.style.clipPath.startsWith('polygon('),
        `expected inset clipPath on imgWrap when inner_border_enabled, got: ${imgWrap.style.clipPath}`
    );
});

test('shaped preview honors CORNER border style with polylines and applies server-side grayscale for colored matte', () => {
    const { sandbox, elements } = loadStampStyleVm();
    vm.runInContext("stampStyleCurrentImageSrc = '/image?path=south_korea_3376.jpg';", sandbox);
    elements.get('ssStampShape').value = 'DIAMOND';
    elements.get('ssBackgroundColor').value = 'linen';
    elements.get('ssBorderStyle').value = 'CORNER';
    elements.get('ssBorderColor').value = '#111827';
    elements.get('ssGrayscale').value = 'true';

    sandbox.updateStampStylePreview();

    const svg = elements.get('stampStylePrevShapeSvg');
    const img = elements.get('stampStylePrevImg');

    // CORNER mode on a 4-vertex diamond should render 4 corner chevron <polyline> elements.
    assert.equal(svg.children.length, 4, 'expected 4 corner chevrons for diamond CORNER border');
    assert.ok(
        svg.children.every(child => child.tagName === 'POLYLINE'),
        'expected all CORNER elements to be <polyline>'
    );

    // Shaped /image? preview with grayscale=true passes grayscale=1 to server and keeps CSS filter=none
    // so the colored linen exterior matte is NOT desaturated to gray.
    assert.ok(
        img.src.includes('matte_bg=linen') && img.src.includes('grayscale=1'),
        `expected server matte_bg and grayscale=1 query params, got: ${img.src}`
    );
    assert.equal(img.style.filter, 'none');
});
