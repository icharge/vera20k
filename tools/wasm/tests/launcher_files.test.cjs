// YURINET: the page's `?game-files=launcher` mode (host.js useLauncherFiles).
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const test = require('node:test');

const file = (name, size) => ({kind: 'file', name, getFile: async () => ({size})});
const folder = entries => ({
    kind: 'directory',
    async *entries() { for (const [name, child] of Object.entries(entries)) yield [name, child]; },
});

function fixture(search, stored) {
    const elements = new Map();
    const element = key => {
        if (!elements.has(key)) elements.set(key, {
            textContent: '', hidden: false, disabled: false, dataset: {}, className: '',
            classList: {add() {}, remove() {}, toggle() {}},
            addEventListener() {}, setAttribute() {}, removeAttribute() {}, closest: () => ({}), focus() {},
        });
        return elements.get(key);
    };
    const replaced = [];
    const location = {
        search, href: `https://play.example/engines/vera20k/index.html${search}`,
        origin: 'https://play.example', replace(url) { replaced.push(url); },
    };
    const notFound = Object.assign(new Error('missing'), {name: 'NotFoundError'});
    const context = vm.createContext({
        document: {documentElement: {}, querySelector: element, querySelectorAll: () => [], addEventListener() {}},
        navigator: {
            language: 'en',
            storage: {
                getDirectory: async () => ({
                    getDirectoryHandle: async name => {
                        if (name !== 'vera20k-game-files' || !stored) throw notFound;
                        return stored;
                    },
                }),
            },
        },
        localStorage: {getItem: () => 'en'},
        window: {addEventListener() {}},
        location, URL, URLSearchParams, setTimeout, clearTimeout, Blob,
    });
    let source = readFileSync(path.join(__dirname, '../host.js'), 'utf8').replace(/\r\n/g, '\n').replace(/^import .*\n/gm, '');
    source = source.slice(0, source.indexOf('try {\n    await init();'));
    vm.runInContext(`${source}\nglobalThis.api = {launcherMode, launcherSetup, useLauncherFiles, files: () => launcherFiles};`, context);
    return {api: context.api, replaced, start: element('#start')};
}

test('launcher mode only with ?game-files=launcher', () => {
    assert.equal(fixture('?game-files=launcher').api.launcherMode(), true);
    assert.equal(fixture('?server-mod=https://x').api.launcherMode(), false);
});

test('setup address stays on the same site', () => {
    assert.equal(fixture('?setup=%2Fimport').api.launcherSetup(), 'https://play.example/import');
    assert.equal(fixture('?setup=https%3A%2F%2Fevil.example%2F').api.launcherSetup(), 'https://play.example/');
    assert.equal(fixture('').api.launcherSetup(), 'https://play.example/');
});

test('stored files are mounted as they are', async () => {
    const stored = folder({
        'ra2.mix': file('ra2.mix', 10), 'RA2MD.MIX': file('RA2MD.MIX', 20), 'multi.mix': file('multi.mix', 5),
        'readme.txt': file('readme.txt', 1), Maps: folder({'a.map': file('a.map', 3)}),
    });
    const {api, replaced, start} = fixture('?game-files=launcher&setup=/import', stored);
    await api.useLauncherFiles();
    assert.deepEqual(replaced, []);
    assert.equal(api.files().map(([p]) => p).sort().join(), 'Maps/a.map,RA2MD.MIX,ra2.mix');
    assert.equal(start.disabled, false);
});

test('missing files go back to the launcher setup', async () => {
    const {api, replaced} = fixture('?game-files=launcher&setup=/import', folder({'ra2.mix': file('ra2.mix', 1)}));
    await api.useLauncherFiles();
    assert.deepEqual(replaced, ['https://play.example/import']);
    assert.equal(api.files(), null);
    const empty = fixture('?game-files=launcher&setup=/import', null);
    await empty.api.useLauncherFiles();
    assert.deepEqual(empty.replaced, ['https://play.example/import']);
});
