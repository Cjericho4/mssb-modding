// Opens the window in a real browser without a screen and uses it: node tests/window.mjs PROGRAM
// Needs Node 22 or newer and Chrome, Chromium or Edge; nothing is installed. No disc is needed.
// CHROME names the browser if it is not at one of the usual places.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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
  const app = start(program, ['--no-open'], { env: { ...process.env, HOME: home, USERPROFILE: home } });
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
  const run = async f => {
    const { result } = await send('Runtime.evaluate', { expression: `(${f})()`, returnByValue: true, awaitPromise: true });
    assert(!result.exceptionDetails, result.exceptionDetails?.exception?.description);
    return result.result.value;
  };
  const until = async (what, f) => {
    for (let i = 0; i < 100; i++) {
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
  }));
  assert.equal(seen.characters, 77);
  assert.equal(seen.mod, 17);
  assert.match(seen.exports, /Sluggers Characters.Blender files$/);
  assert.match(seen.target, /Sluggers Characters.Custom characters$/);
  assert.match(seen.version, /^version \d+\.\d+\.\d+$/);
  assert.equal(seen.count, '17 chosen');
  assert.equal(seen.build, true, 'nothing can be built without discs');

  // the buttons for the list
  for (const [id, text] of [['pick-all', '77 chosen'], ['pick-none', 'Nobody chosen'], ['pick-mod', '17 chosen']]) {
    assert.equal(await run(`() => { document.getElementById('${id}').click(); return document.getElementById('count').textContent; }`), text);
  }
  // every button that chooses something opens the folder list
  const names = await run(() => [...document.querySelectorAll('[data-choose]')].map(b => b.dataset.choose));
  assert.deepEqual([...names].sort(), ['baseball', 'exports', 'mod', 'sluggers', 'tool']);
  for (const name of names) {
    await run(`() => document.querySelector('[data-choose=${name}]').click()`);
    await until(`The folder list for ${name} does not open`, () => document.getElementById('chooser').open && document.getElementById('files').children.length > 0);
    assert((await run(() => document.getElementById('chooser-title').textContent)).length > 5);
    await run(() => document.getElementById('chooser-cancel').click());
  }
  // a file that is no disc is refused with the reason
  await run(() => document.querySelector('[data-choose=baseball]').click());
  await until('The file is not listed', () => [...document.querySelectorAll('#files button')].some(b => b.textContent === 'wrong.iso'));
  await run(() => [...document.querySelectorAll('#files button')].find(b => b.textContent === 'wrong.iso').click());
  await until('No answer about the wrong file', () => document.getElementById('baseball-state').classList.contains('bad'));
  assert.match(await run(() => document.getElementById('baseball-state').textContent), /not a GameCube disc image/);

  await run(() => document.getElementById('quit').click());
  await until('The page does not say that the program is closed', () => document.body.textContent.includes('The program is closed'));
  assert.equal(await Promise.race([app.ended, wait(10000).then(() => 'still running')]), 0);
  assert.deepEqual(errors, []);
  await Promise.race([send('Browser.close'), browser.ended, wait(5000)]);
  console.log(`The window works in ${chrome}: ${seen.version}, 77 characters, both folders, all buttons, no script error.`);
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
