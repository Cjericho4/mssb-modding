'use strict';
const $ = id => document.getElementById(id);
const key = location.hash.slice(1);
const paths = { sluggers: '', baseball: '', exports: '', mod: '', tool: '', edited: '' };
const needs = {};
const good = { sluggers: false, baseball: false };
// what is still in the folder that the program used up to version 1.0
const old = { mod: '', exports: '' };
let usual = '';
let all = [], busy = false, gone = false, byHand = false;

async function call(what, input = {}) {
  let r;
  try {
    r = await fetch('/api/' + what, { method: 'POST', headers: { 'x-key': key }, body: JSON.stringify(input) });
  } catch {
    throw new Error('The program is not running any more. Start it again.');
  }
  const v = await r.json().catch(() => ({ error: 'Open the address that the program shows.' }));
  if (!r.ok) throw new Error(v.error);
  return v;
}
function say(text, fine = false) {
  const m = $('message');
  m.textContent = text;
  m.className = fine ? 'good' : '';
  m.hidden = false;
  clearTimeout(say.timer);
  say.timer = setTimeout(() => { m.hidden = true; }, fine ? 5000 : 12000);
}
const run = f => async (...a) => { try { await f(...a); } catch (e) { say(e.message); } };
function make(tag, text, more = {}) {
  const e = document.createElement(tag);
  if (text) e.textContent = text;
  Object.assign(e, more);
  return e;
}

// ---- characters ----
const chosen = () => all.filter(c => c.box.checked);
function show() {
  const c = chosen(), wait = busy ? 'Something is running.' : '';
  $('count').textContent = c.length ? `${c.length} chosen` : 'Nobody chosen';
  const no = (id, why) => { $(id).disabled = !!why; $(id + '-why').textContent = why; };
  no('export', wait || (!good.sluggers && 'Choose Mario Super Sluggers first.') || (!c.length && 'Choose at least one character.') || '');
  $('sounds').disabled = $('export').disabled;
  $('edited-more').hidden = !$('edited').checked;
  no('build', wait || (!(good.sluggers && good.baseball) && 'Needs both discs.') || ($('edited').checked && !paths.edited && 'Choose the folder with your edited sounds.') || '');
  $('export').textContent = c.length > 1 ? `Export ${c.length} characters` : 'Export for Blender';
  $('sounds').textContent = c.length > 1 ? `Only the sounds of ${c.length}` : 'Only the sounds';
  $('remove').disabled = $('versions').disabled = $('update-go').disabled = busy;
  for (const k in old) {
    $(`old-${k}`).hidden = !old[k];
    $(`old-${k}-path`).textContent = old[k];
  }
}
function choose(f) { all.forEach(c => { c.box.checked = f(c); }); show(); }

// ---- discs ----
function setPath(which, path) {
  paths[which] = path || '';
  $(which + '-path').textContent = path || 'Not chosen yet';
}
async function check(which) {
  const s = $(which + '-state');
  good[which] = false;
  s.className = 'state';
  s.textContent = paths[which] ? 'Checking the disc. This takes a few seconds.' : '';
  show();
  delete needs[which];
  if (!paths[which]) return;
  const v = (await call('check', { [which]: paths[which], tool: paths.tool }))[which];
  needs[which] = v.tool;
  const used = needs.sluggers ?? needs.baseball;
  $('tool').hidden = used === undefined;
  $('tool-path').textContent = used || 'not found';
  good[which] = v.ok;
  s.className = 'state ' + (v.ok && v.sounds !== false ? 'good' : 'bad');
  s.textContent = v.text;
  show();
}

// ---- choosing folders and files: in the system's own window. If there is none, in the list below ----
const titles = {
  sluggers: ['Disc image of Mario Super Sluggers', ''],
  tool: ["DolphinTool (Windows: beside Dolphin.exe or Rio's program. Mac: the Dolphin app, 2612 or newer)", ''],
  baseball: ['Disc image of Mario Superstar Baseball', ''],
  exports: ['Folder for the Blender files', 'Use this folder'],
  mod: ['Folder for the mod', 'Use this folder'],
  edited: ['Your edited sounds: the folder with the exported characters, such as 74_funky_kong', 'Use this folder'],
};
let choosing = '', here = null;
async function browse(path) {
  try {
    here = await call('browse', { path });
  } catch (e) {
    $('chooser-note').textContent = e.message;
    return;
  }
  $('chooser-note').textContent = '';
  $('where').value = here.path;
  const list = $('files'), sep = here.path.endsWith(here.separator) ? '' : here.separator;
  list.replaceChildren();
  const add = (text, f, cls = '') => list.append(make('button', text, { type: 'button', onclick: f, className: cls }));
  if (here.parent) add('Up one folder', () => browse(here.parent));
  for (const d of here.drives) if (!here.path.startsWith(d)) add(d, () => browse(d));
  if (choosing === 'tool') for (const n of here.tools) add(n, () => finish(here.path + sep + n), 'image');
  if (choosing in good) for (const n of here.images) add(n, () => finish(here.path + sep + n), 'image');
  for (const n of here.folders) add(n + here.separator, () => browse(here.path + sep + n));
  list.scrollTop = 0;
}
let open = false;
/** Only one window at a time, also if somebody clicks twice. */
async function asking(what) {
  if (open) return { path: null };
  open = true;
  try { return await call('choose', what); } finally { open = false; }
}
async function finish(path) {
  $('chooser').close();
  setPath(choosing, path);
  show();
  if (choosing in good) await run(check)(choosing);
  if (choosing === 'tool') await Promise.all(['sluggers', 'baseball'].map(run(check)));
}
document.querySelectorAll('[data-choose]').forEach(b => {
  b.onclick = run(async () => {
    choosing = b.dataset.choose;
    const [title, ok] = titles[choosing], out = choosing === 'exports' || choosing === 'mod';
    $('chooser-title').textContent = title;
    $('chooser-ok').textContent = ok;
    $('chooser-ok').hidden = !ok;
    $('chooser-new').hidden = !out;
    let from = paths[choosing] || (choosing === 'edited' ? paths.exports : '');
    const was = choosing, v = await asking({ what: choosing, from });
    if (!v.list) {
      choosing = was;
      if (v.path) await finish(v.path); else if (was === 'edited' && !paths.edited) $('edited').checked = false;
      show();
      return;
    }
    if (out) from = from.replace(/[\\/][^\\/]*$/, '');
    await browse(from);
    if (choosing === 'edited' && old.exports && $('chooser-note').textContent) await browse(old.exports);
    if (!here || $('chooser-note').textContent) await browse('');
    $('chooser').showModal();
  });
});
$('go').onsubmit = e => { e.preventDefault(); const p = $('where').value.trim(); /\.(iso|gcm|rvz|wbfs|ciso|gcz|wia)$/i.test(p) && choosing in good ? finish(p) : browse(p); };
$('chooser-ok').onclick = () => finish(here.path);
$('chooser-new').onclick = () => {
  const name = prompt('Name of the new folder', choosing === 'mod' ? 'Custom characters' : 'Blender files');
  if (name && !/[\\/:*?"<>|]/.test(name)) finish(here.path + (here.path.endsWith(here.separator) ? '' : here.separator) + name.trim());
  else if (name) $('chooser-note').textContent = 'A folder name cannot have these characters: \\ / : * ? " < > |';
};
$('chooser-cancel').onclick = () => $('chooser').close();
// ticked, but no folder chosen: off again
$('chooser').onclose = () => { if (gone) return; if (!paths.edited) $('edited').checked = false; show(); };
$('edited').onchange = () => { show(); if ($('edited').checked && !paths.edited) document.querySelector('[data-choose=edited]').click(); };

// ---- work ----
async function follow(title) {
  busy = true;
  $('message').hidden = true;
  $('work-title').textContent = title;
  $('work').hidden = false;
  $('stop').disabled = false;
  show();
  try {
    for (;;) {
      const j = await call('job');
      $('work-bar').max = Math.max(1, j.of);
      $('work-bar').value = j.done;
      $('work-note').textContent = j.note;
      if (!j.running) {
        if (j.error) throw new Error(j.error);
        return j.result;
      }
      await new Promise(r => setTimeout(r, 200));
    }
  } finally {
    busy = false;
    $('work').hidden = true;
    show();
  }
}
$('stop').onclick = run(async () => { $('stop').disabled = true; $('work-note').textContent = 'Stopping'; await call('stop'); });

function result(title, parts, folder) {
  const d = $('result');
  const end = make('div', '', { className: 'end' });
  if (folder) end.append(make('button', 'Show the folder', { onclick: run(() => call('show', { folder })) }));
  end.append(make('button', 'Done', { className: 'main', onclick: () => d.close() }));
  d.replaceChildren(make('h2', title, { id: 'result-title' }), ...parts, end);
  d.showModal();
}
const KEEP = "It contains Nintendo's work and is for you alone. Do not share or upload it.";
function bullets(items, tag = 'ol') { const l = make(tag); l.append(...items.map(t => make('li', t))); return l; }

const exporting = only => run(async () => {
  await call('export', { sluggers: paths.sluggers, tool: paths.tool, characters: chosen().map(c => c.number), out: paths.exports, clips: $('clips').checked, sounds: $('with-sounds').checked, only_sounds: only });
  const r = await follow(only ? 'Exporting the sounds' : 'Exporting for Blender');
  const parts = [make('p', `${r.count === 1 ? 'One character' : r.count + ' characters'} in:`), make('p', r.folder, { className: 'path' })];
  if (r.faults.length) parts.push(make('p', 'Not in order: ' + r.faults.map(f => `${f.name}: ${f.faults.join(', ')}`).join('; '), { className: 'bad' }));
  if (r.sounds) parts.push(make('p', `${r.sounds} sounds: .wav files in the folder "sounds" of each character. If you edit one, keep its name.`));
  if (r.kept_sounds.length) parts.push(make('p', 'You changed these sounds. Your files stay as they are: ' + r.kept_sounds.join(', ') + '. For the original sounds, move them away and export again.', { id: 'kept' }));
  if (!only) parts.push(make('p', 'In Blender: set the frame rate to 30 first, then File, Import, glTF 2.0, and choose the .glb file.'));
  parts.push(make('p', KEEP));
  result(only ? 'Sounds exported' : 'Exported', parts, r.folder);
});
$('export').onclick = exporting(false);
$('sounds').onclick = exporting(true);
$('build').onclick = run(async () => {
  await call('build', { sluggers: paths.sluggers, tool: paths.tool, baseball: paths.baseball, out: paths.mod, edited_sounds: $('edited').checked ? paths.edited : '' });
  const r = await follow('Building the mod');
  const code = make('div', '', { className: 'code' });
  code.append(make('b', r.match_code), make('span', 'Match code. Everybody in an online game needs the same one.'),
    make('button', 'Copy', { onclick: run(async () => { await navigator.clipboard.writeText(r.match_code); say('Copied.', true); }) }));
  const parts = [code, make('p', r.folder, { className: 'path' })];
  if (r.edited_sounds.length) parts.push(make('strong', 'Changed by you'), bullets(r.edited_sounds, 'ul'), make('p', 'Everybody who plays with you online needs the same edited files.'));
  if ($('edited').checked && !r.edited_sounds.length) parts.push(make('p', 'No sound for these characters was changed in that folder: the mod has the original sounds.'));
  for (const n of r.notes) parts.push(make('p', n, { className: 'bad' }));
  if (r.differs_from_reference.length) parts.push(make('p', 'These differ from the reference of this version: ' + r.differs_from_reference.join(', ') + '. Playing alone is fine.', { className: 'bad' }));
  for (const w of r.warnings) parts.push(make('p', w, { className: 'bad' }));
  parts.push(make('strong', 'Next, in Project Rio'), bullets([...old.mod && old.mod !== r.folder ? [`Options, Configuration, Paths: remove the folder of your old mod, ${old.mod}`] : [], 'Options, Configuration, Paths, Add: this folder.', 'Start the second "Mario Superstar Baseball". Its maker begins with "with".', 'Mods in the main menu has the settings.', 'On the team screen, X shows the second page. L changes the colour of Kritter and Yoshi.', 'On Select Ball Park, Down shows the new stadiums, Y changes between day and night, and X switches the hazards off.', '"No Game Mode" only. Never ranked or league games.']), make('p', KEEP));
  result('The mod is ready', parts, r.folder);
});
$('remove').onclick = run(async () => {
  if (!confirm(`Delete the mod in\n${paths.mod}\n\nRio and your discs were never changed. The normal game stays as it is.`)) return;
  const r = await call('remove', { folder: paths.mod });
  if (paths.mod === old.mod) {
    old.mod = '';
    setPath('mod', usual); // the next mod must not go to the old place
    show();
  }
  say('Removed.' + (r.left.length ? ' Files that are not ours stay: ' + r.left.join(', ') : ''), true);
});
$('quit').onclick = run(async () => {
  await call('quit');
  gone = true;
  document.body.replaceChildren(make('main', 'The program is closed. You can close this page.'));
});

// ---- other versions of this program ----
const kind = v => v.test ? 'test build' : 'finished release';
const outside = (text, href) => make('a', text, { href, target: '_blank', rel: 'noopener noreferrer' });
async function change(v) {
  if (busy) throw new Error('Something is running.');
  const warn = [`${byHand ? `Get version ${v.version}` : `Put version ${v.version}`} (${kind(v)}, ${v.date})${byHand ? ' with your browser' : ' in the place of this one'}? ${(v.size / 1e6).toFixed(1)} MB from GitHub.`,
    'Another version can have another match code. Everybody in an online game needs the same version, and builds the mod again.'];
  if (!v.updater) warn.push(`Version ${v.version} cannot look for other versions. From there, you get a newer one only by hand, from GitHub. The version that you have now stays${byHand ? ' where it is' : ' beside it, as a file with ~old in its name'}.`);
  warn.push(byHand ? 'This program closes, and your browser downloads the new version. You unpack it and start it. This version stays as it is until you delete it. Your discs, mods and exported files stay too.' : 'The program closes, changes itself and starts again. This page shows how it goes. If something is in the way, you get your version back. Your discs, mods and exported files stay as they are.');
  if (!confirm(warn.join('\n\n'))) return;
  $('others').close();
  try {
    const r = await call('update', { version: v.version });
    if (byHand) return fetched(v, r);
  } catch (e) {
    result('Nothing was changed', [make('p', e.message), outside('Download it yourself from GitHub', v.page)]);
    return;
  }
  await changing(v.version);
}
/** On Windows: the program is closed, the browser has the new version. */
function fetched(v, r) {
  gone = true;
  const card = make('section', '', { className: 'card changing' }), page = make('main'), list = make('ol'), links = make('p');
  for (const s of ['Wait until the download is finished.', 'Right-click the .zip file, choose "Extract All", and pick a folder of your own.', 'Start "MSSB + Sluggers DLC" in the new folder.', 'Build the mod again if the new version has another match code. The release page says so.', 'When all of it works, you can delete the folder of the old version.']) list.append(make('li', s));
  links.append(outside('Download again', r.url), ' \u00b7 ', outside('Release page', r.page));
  card.append(make('h2', `Your browser downloads version ${v.version}`), make('p', 'This program is closed. It stays where it is, so nothing is lost.', { className: 'state good' }), list, links,
    make('strong', 'If Windows warns you'), make('p', 'The program has no signature yet, so Windows may say "Windows protected your PC" or call the file unknown. Look at the release page first. If you trust it, "More info" and "Run anyway" start it. If Windows calls it a virus, or if you are not sure, keep the version that you have and ask on the release page.'));
  page.append(card);
  document.body.replaceChildren(page);
}
/** Shows the change to another version. Meanwhile a helper answers at this address, see change.rs. */
async function changing(version) {
  gone = true;
  const steps = { close: 'The program closes', get: 'Download', place: 'Put it in place', watch: 'Start it, and see if your system lets it run' };
  const card = make('section', '', { className: 'card changing' }), page = make('main');
  page.append(card);
  document.body.replaceChildren(page);
  const end = (...what) => card.replaceChildren(...what);
  let shown = '', silent = 0;
  for (;; await new Promise(r => setTimeout(r, 400))) {
    let j;
    try {
      j = await call('step');
      silent = 0;
    } catch (e) {
      // while one program ends and the other begins, nobody answers
      if (++silent < 60) continue;
      return end(make('h2', 'The program does not answer'), make('p', 'Please start it yourself, from the folder where it was. If it is not there, a virus scanner may have taken it.'), make('p', e.message, { className: 'bad' }));
    }
    if (j.finished) {
      return end(make('h2', j.kept ? 'Your version is running again' : `Version ${version} is running`), make('p', 'It opened in a new tab. You can close this one.'));
    }
    if (j.snag) {
      if (shown === 'snag') continue;
      shown = 'snag';
      const row = make('div', '', { className: 'end' }), press = what => run(async e => {
        if (what !== 'settings') row.querySelectorAll('button').forEach(b => { b.disabled = true; });
        await call(what);
        if (what === 'again') shown = '';
      });
      if (j.snag.settings) row.append(make('button', j.snag.settings, { onclick: press('settings') }));
      row.append(make('button', 'Try again', { onclick: press('again') }), make('button', 'Keep my version', { className: 'main', onclick: press('keep') }));
      const list = make('ol');
      j.snag.steps.forEach(s => list.append(make('li', s)));
      end(make('h2', j.snag.title), make('p', j.snag.text), make('p', 'Your version is in its place again. Nothing is lost.', { className: 'state good' }), ...j.snag.steps.length ? [make('strong', 'What you can do'), list] : [], outside(`Release page of version ${version}`, j.page), row);
      continue;
    }
    if (shown !== 'steps') {
      shown = 'steps';
      const list = make('ol', '', { className: 'steps' });
      for (const k in steps) list.append(make('li', steps[k], { id: 'step-' + k }));
      end(make('h2', `Changing to version ${version}`), list, make('progress', '', { id: 'step-bar' }), make('p', '', { id: 'step-note' }), make('button', 'Stop', { id: 'step-stop', className: 'small', onclick: run(() => call('stop')) }));
    }
    const names = Object.keys(steps), at = names.indexOf(j.step);
    names.forEach((k, i) => { $('step-' + k).className = i < at ? 'done' : i === at ? 'now' : ''; });
    if (j.of) { $('step-bar').max = j.of; $('step-bar').value = j.done; } else $('step-bar').removeAttribute('value');
    $('step-note').textContent = j.step === 'get' && j.of ? `${(j.done / 1e6).toFixed(1)} of ${(j.of / 1e6).toFixed(1)} MB` : j.step === 'watch' ? `It opens in a new tab, and you can use it there. This page checks ${j.of} seconds long that nothing takes it away: ${j.done} of ${j.of}.` : 'Please leave this page open.';
    $('step-stop').hidden = j.step === 'watch';
  }
}
$('versions').onclick = run(async () => {
  $('versions').disabled = true;
  try {
    const all = await call('versions'), d = $('others'), rows = make('div', '', { className: 'versions' });
    for (const v of all.versions) {
      const row = make('div'), about = make('div');
      about.append(make('strong', 'Version ' + v.version), make('span', kind(v), { className: v.test ? 'mark' : 'mark done' }), make('small', v.date), outside('What is new', v.page));
      row.append(about, v.mine ? make('small', 'You have this one') : make('button', v.newer ? 'Update' : 'Go back to it', { className: 'small', onclick: run(() => change(v)) }));
      rows.append(row);
    }
    const end = make('div', '', { className: 'end' });
    end.append(make('button', 'Done', { className: 'main', onclick: () => d.close() }));
    d.replaceChildren(make('h2', 'Versions', { id: 'others-title' }), make('p', 'A test build is an early version that few people have tried. Versions before 1.0 are not in this list.'), rows, end);
    d.showModal();
  } finally {
    show();
  }
});
$('update-later').onclick = () => { $('update').hidden = true; };
async function look() {
  const newest = (await call('versions')).versions.find(v => v.newer);
  if (!newest) return;
  $('update-text').textContent = `Version ${newest.version} is out (${kind(newest)}).`;
  $('update-page').href = newest.page;
  $('update-go').onclick = run(() => change(newest));
  $('update').hidden = false;
}

// ---- start ----
$('pick-mod').onclick = () => choose(c => !!c.mod);
$('pick-all').onclick = () => choose(() => true);
$('pick-none').onclick = () => choose(() => false);
window.addEventListener('beforeunload', e => { if (busy && !gone) e.preventDefault(); });
run(async () => {
  const v = await call('begin');
  // loaded again during a change
  if (v.changing) return changing(v.changing);
  byHand = v.by_hand;
  $('version').textContent = 'version ' + v.version;
  const lists = ['list-mod', 'list-rest', 'list-unused'].map($);
  all = v.characters;
  for (const c of all) {
    c.box = make('input', '', { type: 'checkbox', checked: !!c.mod, onchange: show });
    const l = make('label');
    l.append(c.box, make('span', c.name));
    lists[c.mod ? 0 : c.unused ? 2 : 1].append(l);
  }
  setPath('exports', v.exports);
  setPath('mod', usual = v.mod);
  old.mod = v.old_mod || '';
  old.exports = v.old_exports || '';
  setPath('baseball', v.baseball);
  show();
  // without a connection there is simply no notice
  if (v.updates) look().catch(() => {});
  await Promise.all(['sluggers', 'baseball'].map(run(check)));
})();
