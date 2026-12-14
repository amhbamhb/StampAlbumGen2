const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const viewsDir = path.join(__dirname, '../src/review_ui/views');
const reviewCommonJs = fs.readFileSync(path.join(viewsDir, 'review_common.js'), 'utf8');
const compareJs = fs.readFileSync(path.join(viewsDir, 'compare.js'), 'utf8');

function makeDom() {
    const byId = new Map();
    const docListeners = new Map();
    let innerHtmlTouched = false;

    function createNode(tag) {
        const node = {
            tagName: String(tag).toUpperCase(),
            style: {},
            children: [],
            textContent: '',
            value: '',
            checked: false,
            open: false,
            className: '',
            listeners: new Map(),
            _id: '',
            get id() { return this._id; },
            set id(val) {
                this._id = String(val);
                if (this._id) byId.set(this._id, this);
            },
            set innerHTML(_) { innerHtmlTouched = true; },
            get innerHTML() { return ''; },
            append(...nodes) {
                for (const n of nodes) this.children.push(n);
            },
            appendChild(n) {
                this.children.push(n);
                return n;
            },
            addEventListener(ev, fn) {
                if (!this.listeners.has(ev)) this.listeners.set(ev, []);
                this.listeners.get(ev).push(fn);
            },
            focus() {},
            select() {},
            showModal() { this.open = true; },
            close() { this.open = false; }
        };
        return node;
    }

    const body = createNode('body');
    const document = {
        hidden: false,
        body,
        createElement: createNode,
        getElementById: (id) => byId.get(id) || null,
        addEventListener(ev, fn) {
            if (!docListeners.has(ev)) docListeners.set(ev, []);
            docListeners.get(ev).push(fn);
        },
        emit(ev) {
            for (const fn of (docListeners.get(ev) || [])) fn();
        }
    };

    return { document, byId, createNode, getInnerHtmlTouched: () => innerHtmlTouched };
}

test('review_common.js builds copyable alert dialog with DOM APIs (zero innerHTML) and escapes text', () => {
    const { document, byId, getInnerHtmlTouched } = makeDom();
    const ctx = vm.createContext({
        document,
        window: { addEventListener() {}, location: { reload() {} } },
        navigator: {},
        localStorage: { setItem() {}, getItem() { return null; } },
        setInterval,
        clearInterval,
        setTimeout,
        clearTimeout,
        fetch: async () => ({ ok: true, async json() { return { ok: true }; } })
    });
    vm.runInContext(reviewCommonJs, ctx);

    const cfg = {
        dialogId: 'copyAlertDialog',
        titleId: 'copyAlertTitle',
        textId: 'copyAlertText',
        copyBtnId: 'copyAlertCopyBtn',
        closeBtnId: 'copyAlertCloseBtn'
    };
    ctx.reviewShowCopyableAlert(cfg, '<script>alert(1)</script>', '<img src=x onerror=alert(1)>');

    assert.equal(getInnerHtmlTouched(), false, 'copyable alert dialog must not touch innerHTML');
    assert.equal(byId.get('copyAlertDialog').open, true);
    assert.equal(byId.get('copyAlertTitle').textContent, '<img src=x onerror=alert(1)>');
    assert.equal(byId.get('copyAlertText').value, '<script>alert(1)</script>');
});

test('createRuntimeLogController pauses interval when collapsed or tab hidden and refreshes on open', async () => {
    const { document, createNode } = makeDom();
    const cb = createNode('input');
    cb.id = 'showRuntimeLog';
    cb.checked = false;
    const bodyEl = createNode('div');
    bodyEl.id = 'runtimeLogBody';
    const box = createNode('textarea');
    box.id = 'runtimeLog';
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
        localStorage: { setItem() {}, getItem() { return null; } },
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
            return { ok: true, async json() { return { ok: true, lines: [`line-${fetchCount}`] }; } };
        }
    });
    vm.runInContext(reviewCommonJs, ctx);

    const ctrl = ctx.createRuntimeLogController({
        checkboxId: 'showRuntimeLog',
        bodyId: 'runtimeLogBody',
        textareaId: 'runtimeLog',
        storageKey: 'test.log',
        intervalMs: 1200
    });

    // Starts collapsed: must NOT schedule an interval or fetch /runtime-log
    ctrl.applyVisibility();
    ctrl.start();
    assert.equal(activeIntervals.size, 0, 'collapsed log panel must not start polling timer');
    assert.equal(fetchCount, 0, 'collapsed log panel must not fetch /runtime-log');
    assert.equal(bodyEl.style.display, 'none');

    // Open log drawer: must immediately fetch and start 1 timer
    cb.checked = true;
    ctrl.toggle();
    await new Promise(r => setImmediate(r));
    assert.equal(activeIntervals.size, 1, 'expanded log panel should start 1 polling timer');
    assert.equal(fetchCount, 1, 'expanding log panel should immediately fetch /runtime-log');
    assert.equal(box.value, 'line-1');

    // Background tab: must pause polling timer
    document.hidden = true;
    document.emit('visibilitychange');
    assert.equal(activeIntervals.size, 0, 'background tab must pause polling timer');

    // Return to tab while expanded: resumes timer and refreshes immediately
    document.hidden = false;
    document.emit('visibilitychange');
    await new Promise(r => setImmediate(r));
    assert.equal(activeIntervals.size, 1, 'visible tab with open log must resume polling timer');
    assert.equal(fetchCount, 2);

    // Collapse drawer again: stops polling timer
    cb.checked = false;
    ctrl.toggle();
    assert.equal(activeIntervals.size, 0, 'collapsing log panel must clear polling timer');
});

test('compare.js leftSearchText caches per object and invalidates cleanly on mutation', () => {
    const start = compareJs.indexOf('const leftSearchTextCache = new WeakMap();');
    const end = compareJs.indexOf('function setRightSearchStatus(', start);
    assert.ok(start >= 0 && end > start, 'locate search cache helpers in compare.js');

    const ctx = vm.createContext({});
    vm.runInContext(compareJs.slice(start, end), ctx);

    const item = { sg_number: '101', series: 'Birds', year: 1976, rowid: 7 };
    const first = ctx.leftSearchText(item);
    assert.ok(first.includes('101') && first.includes('birds'));

    // Mutate without invalidation -> hits cache
    item.series = 'Ships';
    assert.equal(ctx.leftSearchText(item), first, 'should return cached search string before invalidation');

    // Invalidate -> recomputes
    ctx.invalidateLeftSearchCache(item);
    const refreshed = ctx.leftSearchText(item);
    assert.ok(refreshed.includes('ships') && !refreshed.includes('birds'));
});
