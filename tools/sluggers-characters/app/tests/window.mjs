// Opens the window in a real browser without a screen and uses it: node tests/window.mjs PROGRAM
// Needs Node 22 or newer and Chrome, Chromium or Edge; nothing is installed. No disc is needed.
// CHROME names the browser if it is not at one of the usual places.
// With SLUGGERS = your own disc (unpacked folder, or image if DolphinTool is in the PATH) it also exports one character, his sounds alone, and leaves the sounds out.
// With MSSB = the image of the other game as well, it builds the mod for him with a changed sound.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const program = resolve(process.argv[2]);
const places = {
  win32: ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe'],
  darwin: ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Chromium.app/Contents/MacOS/Chromium', '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge'],
}[process.platform] ?? ['/usr/bin/google-chrome', '/usr/bin/chromium-browser', '/usr/bin/chromium', '/usr/bin/microsoft-edge'];
const chrome = process.env.CHROME || places.find(p => existsSync(p));
assert(chrome, 'no browser found; set CHROME');

const folder = mkdtempSync(join(tmpdir(), 'sluggers window '));
const home = join(folder, 'home');
mkdirSync(join(home, 'some folder'), { recursive: true });
writeFileSync(join(home, 'wrong.iso'), 'this is not a disc');
// a mod in the folder that the program used up to version 1.0
const old = join(home, 'Sluggers Characters', 'Custom characters');
mkdirSync(old, { recursive: true });
writeFileSync(join(old, 'sluggers-characters.json'), '{"state":"finished","files":{}}');
const started = [];
const start = (file, args, options = {}) => {
  const p = spawn(file, args, options);
  p.ended = new Promise(r => p.on('exit', r));
  started.push(p);
  return p;
};
const wait = ms => new Promise(r => setTimeout(r, ms));
/** The first match in what a program prints. */
const printed = (stream, pattern) => new Promise((yes, no) => {
  let text = '';
  stream.on('data', d => { text += d; const m = pattern.exec(text); if (m) yes(m[0]); });
  setTimeout(() => no(new Error(`waited in vain for ${pattern}: ${text}`)), 30000).unref();
});

const errors = [];
try {
  const app = start(program, ['--no-open', '--no-updates'], { env: { ...process.env, HOME: home, USERPROFILE: home } });
  const url = await printed(app.stdout, /http:\/\/\S+/);
  const browser = start(chrome, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${join(folder, 'profile')}`, '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--no-sandbox', 'about:blank']);
  const debug = new URL(await printed(browser.stderr, /ws:\/\/\S+/));
  const page = (await (await fetch(`http://${debug.host}/json/list`)).json()).find(t => t.type === 'page');
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((yes, no) => { socket.onopen = yes; socket.onerror = no; });
  let number = 0;
  const waiting = new Map();
  socket.onmessage = m => {
    const v = JSON.parse(m.data);
    if (v.id) waiting.get(v.id)(v);
    if (v.method === 'Runtime.exceptionThrown') errors.push(v.params.exceptionDetails.exception?.description ?? v.params.exceptionDetails.text);
    if (v.method === 'Log.entryAdded' && v.params.entry.level === 'error' && !v.params.entry.url?.includes('/api/')) errors.push(v.params.entry.text);
    if (v.method === 'Page.javascriptDialogOpening') send('Page.handleJavaScriptDialog', { accept: true });
  };
  const send = (method, params = {}) => new Promise(r => { waiting.set(++number, r); socket.send(JSON.stringify({ id: number, method, params })); });
  /** Runs something in the page. */
  const run = async (f, input) => {
    const { result } = await send('Runtime.evaluate', { expression: `(${f})(${JSON.stringify(input) ?? ''})`, returnByValue: true, awaitPromise: true });
    assert(!result.exceptionDetails, result.exceptionDetails?.exception?.description);
    return result.result.value;
  };
  const until = async (what, f, tries = 100) => {
    for (let i = 0; i < tries; i++) {
      if (await run(f)) return;
      await wait(100);
    }
    throw new Error(`${what}. Errors in the page: ${errors.join(' | ') || 'none'}`);
  };
  for (const d of ['Runtime', 'Log', 'Page']) await send(`${d}.enable`);
  await send('Page.navigate', { url });

  await until('The list of characters stays empty', () => document.querySelectorAll('.list label').length > 0);
  const seen = await run(() => ({
    characters: document.querySelectorAll('.list label').length,
    mod: document.querySelectorAll('#list-mod label').length,
    exports: document.getElementById('exports-path').textContent,
    target: document.getElementById('mod-path').textContent,
    version: document.getElementById('version').textContent,
    count: document.getElementById('count').textContent,
    build: document.getElementById('build').disabled,
    sounds: document.getElementById('sounds').disabled,
    ticked: ['clips', 'with-sounds', 'hitboxes', 'voices'].every(id => document.getElementById(id).checked),
    edited: document.getElementById('edited').checked || !document.getElementById('edited-more').hidden,
  }));
  assert.equal(seen.characters, 77);
  assert.equal(seen.mod, 17);
  assert.match(seen.exports, /MSSB \+ Sluggers DLC.Blender files$/);
  assert.match(seen.target, /MSSB \+ Sluggers DLC.Custom characters$/);
  assert.deepEqual(await run(() => ['old-mod', 'old-exports'].map(id => document.getElementById(id).hidden)), [false, true], 'the old mod is named, exports only if there are some');
  assert.equal(await run(() => document.getElementById('old-mod-path').textContent), old);
  assert.match(seen.version, /^version \d+\.\d+\.\d+$/);
  assert.equal(seen.count, '17 chosen');
  assert.equal(seen.build, true, 'nothing can be built without discs');
  assert.equal(seen.sounds, true, 'no sounds without a disc');
  assert.equal(seen.ticked, true, 'clips, sounds, hitboxes and voices are not left out unless somebody says so');
  assert.equal(seen.edited, false, 'edited sounds are used only if somebody says so');

  // started like this, it does not look for a newer version
  assert.deepEqual(await run(() => [document.getElementById('update').hidden, document.getElementById('versions').disabled]), [true, false]);
  // the buttons for the list
  for (const [id, text] of [['pick-all', '77 chosen'], ['pick-none', 'Nobody chosen'], ['pick-mod', '17 chosen']]) {
    assert.equal(await run(`() => { document.getElementById('${id}').click(); return document.getElementById('count').textContent; }`), text);
  }
  // the stadiums: any number of them, and one is enough for a mod. Their music can only be chosen together with one
  const park = () => ({ all: document.querySelectorAll('#stadiums label').length, on: document.querySelectorAll('#stadiums :checked').length, music: document.getElementById('music').checked && !document.getElementById('music').disabled, build: document.getElementById('build').textContent });
  assert.deepEqual(await run(park), { all: 10, on: 0, music: false, build: 'Build the mod with 17' });
  await run(() => [...document.querySelectorAll('#stadiums label')].find(l => l.textContent === 'Daisy Cruiser').click());
  assert.deepEqual(await run(park), { all: 10, on: 1, music: true, build: 'Build the mod with 17 and Daisy Cruiser' });
  await run(() => document.getElementById('pick-none').click());
  assert.equal((await run(park)).build, 'Build the mod with Daisy Cruiser');
  await run(() => { document.getElementById('pick-mod').click(); document.querySelector('#stadiums label').click(); });
  assert.deepEqual(await run(park), { all: 10, on: 2, music: true, build: 'Build the mod with 17 and 2 stadiums' });
  await run(() => document.getElementById('parks-all').click());
  assert.deepEqual([(await run(park)).on, await run(() => document.getElementById('parks').textContent)], [10, '10 chosen']);
  await run(() => document.getElementById('parks-none').click());
  assert.equal((await run(park)).build, 'Build the mod with 17');
  // the colours that can be picked: one rule at a time, and as before unless somebody says so
  const rule = () => [...document.querySelectorAll('#picks [name=picks]')].map(i => i.value + (i.checked ? ' on' : ''));
  assert.deepEqual(await run(rule), ['mixed on', 'superstar', 'sluggers']);
  await run(() => document.querySelector('#picks [value=sluggers]').click());
  assert.deepEqual(await run(rule), ['mixed', 'superstar', 'sluggers on']);
  // the box for the Yoshis belongs to one of them, and is off unless somebody says so
  const yoshi = () => { const y = document.getElementById('one-yoshi'); return [y.checked, y.disabled]; };
  assert.deepEqual(await run(yoshi), [false, true]);
  await run(() => document.querySelector('#picks [value=superstar]').click());
  assert.deepEqual(await run(yoshi), [false, false]);
  await run(() => document.querySelector('#picks [value=mixed]').click());
  // every button that chooses something opens the folder list
  const names = await run(() => [...document.querySelectorAll('[data-choose]')].map(b => b.dataset.choose));
  assert.deepEqual([...names].sort(), ['baseball', 'edited', 'exports', 'mod', 'sluggers', 'tool']);
  for (const name of names) {
    await run(`() => document.querySelector('[data-choose=${name}]').click()`);
    await until(`The folder list for ${name} does not open`, () => document.getElementById('chooser').open && document.getElementById('files').children.length > 0);
    assert((await run(() => document.getElementById('chooser-title').textContent)).length > 5);
    await run(() => document.getElementById('chooser-cancel').click());
  }
  // edited sounds: the tick asks for the folder, and is off again without one. They do not go together with the old voices
  await run(() => document.getElementById('edited').click());
  await until('The tick does not ask for the folder', () => document.getElementById('chooser').open);
  await run(() => document.getElementById('chooser-cancel').click());
  await until('The tick stays without a folder', () => !document.getElementById('edited').checked && document.getElementById('edited-more').hidden);
  await run(() => document.getElementById('voices').click());
  assert.equal(await run(() => document.getElementById('edited').disabled), true);
  await run(() => document.getElementById('voices').click());
  assert.equal(await run(() => document.getElementById('edited').disabled), false);
  // a file that is no disc is refused with the reason
  await run(() => document.querySelector('[data-choose=baseball]').click());
  await until('The file is not listed', () => [...document.querySelectorAll('#files button')].some(b => b.textContent === 'wrong.iso'));
  await run(() => [...document.querySelectorAll('#files button')].find(b => b.textContent === 'wrong.iso').click());
  await until('No answer about the wrong file', () => document.getElementById('baseball-state').classList.contains('bad'));
  assert.match(await run(() => document.getElementById('baseball-state').textContent), /not a GameCube disc image/);

  // with a real disc: the sounds alone, the whole character, and the character without sounds
  let more = '';
  if (process.env.SLUGGERS) {
    await run(() => document.querySelector('[data-choose=sluggers]').click());
    await until('The folder list does not open', () => document.getElementById('chooser').open);
    await run(path => { document.getElementById('where').value = path; document.getElementById('go').requestSubmit(); }, resolve(process.env.SLUGGERS));
    if (!/\.(iso|rvz|wbfs|ciso)$/i.test(process.env.SLUGGERS)) {
      await until('The folder of the disc does not open', () => document.getElementById('files').children.length > 1 || document.getElementById('files').textContent.includes('DATA'));
      await wait(300);
      await run(() => document.getElementById('chooser-ok').click());
    }
    await until('The disc is not accepted', () => document.getElementById('sluggers-state').classList.contains('good'), 600);
    assert.match(await run(() => document.getElementById('sluggers-state').textContent), /Models complete, sounds complete|Looks right/);
    await run(() => { document.getElementById('pick-none').click(); [...document.querySelectorAll('.list label')].find(l => l.textContent === 'Kritter').click(); });
    assert.equal(await run(() => document.getElementById('sounds').textContent), 'Only the sounds');
    const target = join(home, 'MSSB + Sluggers DLC', 'Blender files', '76_kritter');
    const there = () => existsSync(target) ? readdirSync(target).sort() : [];
    const go = async (button, title) => {
      await run(id => document.getElementById(id).click(), button);
      await until(`No result after ${button}`, () => document.getElementById('result').open || !document.getElementById('message').hidden, 1200);
      assert(await run(() => document.getElementById('message').hidden), await run(() => document.getElementById('message').textContent));
      const text = await run(() => { const d = document.getElementById('result'), t = d.textContent; d.close(); return t; });
      assert(text.startsWith(title), text);
      return text;
    };
    assert.match(await go('sounds', 'Sounds exported'), /15 sounds/);
    assert.deepEqual(there(), ['sounds']);
    const sounds = readdirSync(join(target, 'sounds'));
    assert.equal(sounds.length, 15);
    writeFileSync(join(target, 'sounds', 'win.wav'), 'edited');
    assert.match(await go('export', 'Exported'), /15 sounds.*You changed these sounds.*Kritter: win\.wav.*In Blender/);
    assert(there().includes('76_kritter.glb'));
    assert.equal(readFileSync(join(target, 'sounds', 'win.wav'), 'utf8'), 'edited');
    rmSync(target, { recursive: true });
    await run(() => document.getElementById('with-sounds').click());
    assert.doesNotMatch(await go('export', 'Exported'), /\d sounds/);
    assert(there().includes('76_kritter.glb') && !there().includes('sounds'));
    more = ' With a disc: the sounds alone, the export with and without them.';
    if (process.env.MSSB) {
      const choose = async (which, path) => {
        await run(which => document.querySelector(`[data-choose=${which}]`).click(), which);
        await until('The folder list does not open', () => document.getElementById('chooser').open);
        await run(path => { document.getElementById('where').value = path; document.getElementById('go').requestSubmit(); }, path);
      };
      await choose('baseball', resolve(process.env.MSSB));
      await until('The other disc is not accepted', () => document.getElementById('baseball-state').classList.contains('good'), 600);
      await go('sounds', 'Sounds exported');
      const folder = join(home, 'MSSB + Sluggers DLC', 'Blender files');
      const wins = join(target, 'sounds', 'win.wav');
      await run(() => document.getElementById('edited').click());
      await until('The folder list does not open', () => document.getElementById('chooser').open);
      await run(path => { document.getElementById('where').value = path; document.getElementById('go').requestSubmit(); }, folder);
      await until('The exported characters are not in the list', () => document.getElementById('files').textContent.includes('76_kritter'));
      await run(() => document.getElementById('chooser-ok').click());
      await until('The folder is not taken', () => document.getElementById('edited').checked && document.getElementById('edited-path').textContent.endsWith('Blender files'));
      const code = text => /ready([0-9A-F]{8})/.exec(text)[1];
      const plain = await go('build', 'The mod is ready');
      assert.match(plain, /No sound for these characters was changed/);
      assert(plain.includes(`remove the folder of your old mod, ${old}`), plain);
      // one voice in the place of another is a change too
      writeFileSync(wins, readFileSync(join(target, 'sounds', 'happy.wav')));
      const changed = await go('build', 'The mod is ready');
      assert.match(changed, /Changed by you.?Kritter: win.*same edited files/);
      assert.notEqual(code(plain), code(changed));
      writeFileSync(join(target, 'sounds', 'wim.wav'), 'x');
      await run(() => document.getElementById('build').click());
      await until('No answer about the wrong name', () => !document.getElementById('message').hidden, 1200);
      assert.match(await run(() => document.getElementById('message').textContent), /Did you mean 76_kritter\/sounds\/win.wav/);
      more += ' With both: the mod with a changed sound.';
    }
  }

  // the browser reports a closed folder list a moment later, perhaps only when the page is already gone
  await run(() => { const c = document.getElementById('chooser'); c.showModal(); c.close(); document.getElementById('quit').click(); });
  await until('The page does not say that the program is closed', () => document.body.textContent.includes('The program is closed'));
  assert.equal(await Promise.race([app.ended, wait(10000).then(() => 'still running')]), 0);
  assert.deepEqual(errors, []);
  await Promise.race([send('Browser.close'), browser.ended, wait(5000)]);
  console.log(`The window works in ${chrome}: ${seen.version}, 77 characters, both folders, all buttons, no script error.${more}`);
} finally {
  started.forEach(p => p.kill());
  await Promise.race([Promise.all(started.map(p => p.ended)), wait(5000)]);
  // the browser's helpers may write for another moment: the folder is gone when it stays away
  for (let i = 0, quiet = 0; i < 40 && quiet < 3; i++) {
    try {
      rmSync(folder, { recursive: true, force: true });
    } catch { /* a file is still in use: once more */ }
    await wait(250);
    quiet = existsSync(folder) ? 0 : quiet + 1;
  }
  if (existsSync(folder)) console.log(`The temporary folder ${folder} could not be deleted.`);
}
