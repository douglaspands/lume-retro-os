// Renders the screens of the user manual (docs/wiki) from the launcher prototype
// (docs/lume-launcher/prototipo) at 640x480, one PNG per screen and language, into
// docs/wiki/images/<lang>/<name>.png. Headless Chrome through the DevTools protocol, file:// pages.
//
// Usage (from anywhere):  asdf exec node tools/wiki-shots/render.mjs [--only <name>[,<name>...]] [--lang pt|en|es]
//
// The prototype must run on its demo data: a local catalog.js or fs.js (generated from a personal
// game collection, ignored by git) stops the run, so no real game name or card path reaches an image.
// The demo game titles are renamed "Sample game N" (pt "Jogo de exemplo N", es "Juego de ejemplo N").
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '..', '..');
const PROTO = path.join(REPO, 'docs', 'lume-launcher', 'prototipo');
const OUT = path.join(REPO, 'docs', 'wiki', 'images');
const SCRATCH = path.join(REPO, 'cache', 'tmp', 'wiki-shots');
const LANGS = { pt: { index: 'pt-BR', other: 'pt' }, en: { index: 'en', other: 'en' }, es: { index: 'es', other: 'es' } };
const PORT = 9347;

/* Every screen of the manual. page: index (launcher), jogo (over a game), carregamento (boot and loading).
   q: query string after the common one (theme lume, 640x480, clean page, fixed clock); keys: keys pressed
   after the page loads (the prototype keyboard: arrows, Enter = A, Escape = B, y = Y, / = X). */
export const SHOTS = [
  // launcher: Dock, list, menus
  { name: 'dock', page: 'index', q: 'dock=snes' },
  { name: 'dock-favorites', page: 'index', q: 'dock=fav' },
  { name: 'games', page: 'index', q: 'tela=lista&dock=snes' },
  { name: 'games-search', page: 'index', q: 'tela=lista&dock=snes', keys: ['/'] },
  { name: 'game-menu', page: 'index', q: 'tela=lista&dock=snes', keys: ['Enter'] },
  { name: 'console-options', page: 'index', q: 'tela=lista&dock=snes', keys: ['y'] },
  { name: 'savestates', page: 'index', q: 'tela=slots-lista' },
  { name: 'savestates-new', page: 'index', q: 'tela=slots-lista-novo' },
  { name: 'savestates-delete', page: 'index', q: 'tela=slots-lista-apagar' },
  { name: 'system-menu', page: 'index', q: 'tela=sys' },
  { name: 'system-menu-power', page: 'index', q: 'tela=sys-power' },
  { name: 'fn-hint-launcher', page: 'index', q: 'tela=hold' },
  { name: 'brightness-edge', page: 'index', q: 'tela=edge' },
  // the pictures of Fn+Y (launcher-adjustments 21)
  { name: 'photos-dock', page: 'index', q: 'tela=dock-fotos' },
  { name: 'photos', page: 'index', q: 'tela=fotos' },
  { name: 'photos-view', page: 'index', q: 'tela=fotos-ver' },
  { name: 'photos-delete', page: 'index', q: 'tela=fotos-ver-apagar' },
  // Settings, item by item (the list order: Wi-Fi, Bluetooth, Language, Theme, Display, Time, Volume,
  // Brightness, Energy, System, About, Card, USB, Games)
  { name: 'settings-wifi', page: 'index', q: 'tela=wifi' },
  { name: 'settings-wifi-card', page: 'index', q: 'tela=wifi-card' },
  { name: 'settings-wifi-keyboard', page: 'index', q: 'tela=wifi-kb' },
  { name: 'settings-bluetooth', page: 'index', q: 'tela=bt' },
  { name: 'settings-bluetooth-found', page: 'index', q: 'tela=bt-found' },
  { name: 'settings-language', page: 'index', q: 'tela=set' },
  { name: 'settings-theme', page: 'index', q: 'tela=set', keys: ['ArrowDown'] },
  { name: 'settings-display', page: 'index', q: 'tela=tela' },
  { name: 'settings-time', page: 'index', q: 'tela=time' },
  { name: 'settings-time-set', page: 'index', q: 'tela=time-set' },
  { name: 'settings-volume', page: 'index', q: 'tela=set', keys: ['ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown'] },
  { name: 'settings-brightness', page: 'index', q: 'tela=bri' },
  { name: 'settings-energy', page: 'index', q: 'tela=energia' },
  { name: 'settings-energy-idle', page: 'index', q: 'tela=energia-susp' },
  { name: 'settings-system', page: 'index', q: 'tela=set', keys: Array(7).fill('ArrowDown') },
  { name: 'settings-about', page: 'index', q: 'tela=sobre' },
  { name: 'settings-about-packages', page: 'index', q: 'tela=sobre-lista' },
  { name: 'settings-card', page: 'index', q: 'tela=card' },
  { name: 'settings-card-optimize', page: 'index', q: 'tela=card-confirm' },
  { name: 'settings-card-expand', page: 'index', q: 'tela=card-exp' },
  { name: 'settings-card-expand-confirm', page: 'index', q: 'tela=card-exp-confirm' },
  { name: 'settings-card2', page: 'index', q: 'tela=card2' },
  { name: 'settings-card2-confirm', page: 'index', q: 'tela=card2-confirm' },
  { name: 'settings-card2-ok', page: 'index', q: 'tela=card2-ok' },
  { name: 'settings-usb', page: 'index', q: 'tela=usbssh' },
  { name: 'settings-games', page: 'index', q: 'tela=set-games' },
  { name: 'settings-games-full-menu', page: 'index', q: 'tela=adv-confirm' },
  // playing with another console, from the launcher
  { name: 'link-game-menu', page: 'index', q: 'tela=link-menu' },
  { name: 'link-waiting', page: 'index', q: 'tela=link-waiting' },
  { name: 'link-invite', page: 'index', q: 'tela=link-invite' },
  { name: 'link-pick', page: 'index', q: 'tela=link-pick' },
  { name: 'link-refused', page: 'index', q: 'tela=link-refused' },
  { name: 'link-no-game', page: 'index', q: 'tela=link-sem-jogo' },
  { name: 'link-no-bios', page: 'index', q: 'tela=link-sem-jogo-bios' },
  { name: 'link-copies', page: 'index', q: 'tela=link-copies' },
  { name: 'link-restore', page: 'index', q: 'tela=link-restore' },
  // over a game (the Lume menu of the Fn, the chords, the notices)
  { name: 'ingame-menu', page: 'jogo', q: 'tela=menu' },
  { name: 'ingame-menu-slot', page: 'jogo', q: 'tela=menu-slot' },
  { name: 'ingame-end-confirm', page: 'jogo', q: 'tela=confirm' },
  { name: 'ingame-fn-hint', page: 'jogo', q: 'tela=hint' },
  { name: 'ingame-status-bar', page: 'jogo', q: 'tela=hud' },
  { name: 'ingame-state-saved', page: 'jogo', q: 'tela=n-saved' },
  { name: 'ingame-state-loaded', page: 'jogo', q: 'tela=n-loaded' },
  { name: 'ingame-slot', page: 'jogo', q: 'tela=n-slot' },
  { name: 'ingame-nothing-to-load', page: 'jogo', q: 'tela=n-fail-empty' },
  { name: 'ingame-brightness', page: 'jogo', q: 'tela=edge' },
  { name: 'ingame-call', page: 'jogo', q: 'tela=menu-call' },
  { name: 'ingame-find', page: 'jogo', q: 'tela=menu-find' },
  { name: 'ingame-call-wait', page: 'jogo', q: 'tela=link-call-wait' },
  { name: 'ingame-find-wait', page: 'jogo', q: 'tela=link-find' },
  { name: 'ingame-link-on', page: 'jogo', q: 'tela=n-link-call-ok' },
  { name: 'ingame-link-menu', page: 'jogo', q: 'tela=link-menu' },
  { name: 'ingame-link-lost', page: 'jogo', q: 'tela=n-link-lost' },
  // an invitation over an open game (lume-link 5.10), and the Controls screens of MSX (msx-core 5.3)
  { name: 'ingame-link-invited', page: 'jogo', q: 'tela=link-invited' },
  { name: 'ingame-controls', page: 'jogo', q: 'tela=keys&sistema=msx&trocas' },
  { name: 'ingame-controls-key', page: 'jogo', q: 'tela=keys-pick&sistema=msx' },
  // the game that lacks its BIOS (msx-core 2.4)
  { name: 'bios-missing', page: 'index', q: 'tela=msx-bios' },
  // boot, loading, long tasks
  { name: 'boot-splash', page: 'carregamento', q: 'tela=boot&progresso=60' },
  { name: 'boot-console', page: 'carregamento', q: 'tela=boot&console&progresso=60' },
  { name: 'game-loading', page: 'carregamento', q: 'tela=load&progresso=50' },
  { name: 'game-exit', page: 'carregamento', q: 'tela=exit&progresso=50' },
  { name: 'power-off', page: 'carregamento', q: 'tela=power&progresso=50' },
  { name: 'task-card-check', page: 'carregamento', q: 'tela=task&tarefa=fsck&progresso=40' },
  { name: 'task-card-optimize', page: 'carregamento', q: 'tela=task&tarefa=trim&progresso=40' },
  { name: 'task-lists', page: 'carregamento', q: 'tela=task&tarefa=index&progresso=40' },
  { name: 'task-update', page: 'carregamento', q: 'tela=task&tarefa=push&progresso=40' },
  { name: 'task-card2', page: 'carregamento', q: 'tela=task&tarefa=card2&progresso=40' },
];

/* Runs before any script of the page: renames the demo games and refuses a real catalog. */
const PRELUDE = `(() => {
  const qs = new URLSearchParams(location.search), lang = (qs.get('idioma') || 'pt').slice(0, 2);
  const base = { pt: 'Jogo de exemplo', en: 'Sample game', es: 'Juego de ejemplo' }[lang] || 'Sample game';
  try { localStorage.clear(); } catch (e) { /* file:// without storage */ }
  const Lume = (window.Lume = window.Lume || {});
  let data;
  Object.defineProperty(Lume, 'data', { configurable: true, enumerable: true, get: () => data, set: v => {
    if (v && v.real) { window.__wikiShotsRealCatalog = true; }
    if (v && typeof v.gamesOf === 'function') {
      const orig = v.gamesOf;
      v.gamesOf = cid => { const list = orig(cid); list.forEach((g, i) => { g.title = base + ' ' + (i + 1); }); return list; };
    }
    if (v && Array.isArray(v.shots)) v.shots.forEach((s, i) => { if (s.title) s.title = base + ' ' + (i + 1); });
    data = v;
  } });
})();`;

/* Runs on the drawn page, before the capture: the cable address of a real console becomes the
   generic 10.55.0.1, and the fixed Portuguese title of the game page follows the language. */
const scrub = lang => `(() => {
  const title = { pt: 'Jogo de exemplo', en: 'Sample game', es: 'Juego de ejemplo' }[${JSON.stringify(lang)}];
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = w.nextNode(); n; n = w.nextNode()) {
    const v = n.nodeValue.replace(/\\b10\\.55\\.\\d{1,3}\\.\\d{1,3}\\b/g, '10.55.0.1').replace('Exemplo de Jogo (Rev 1)', title).replace('Outro Jogo (Rev 2)', title + ' 2');
    if (v !== n.nodeValue) n.nodeValue = v;
  }
  return true;
})()`;

const sleep = ms => new Promise(r => setTimeout(r, ms));

function chromePath() {
  const c = [process.env.LUME_CHROME, '/opt/google/chrome/chrome', '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser'];
  const p = c.find(x => x && fs.existsSync(x));
  if (!p) throw new Error('no Chrome or Chromium found; set LUME_CHROME to its path');
  return p;
}

function magickPath() {
  return ['/usr/bin/magick', '/usr/local/bin/magick'].find(x => fs.existsSync(x)) || null;
}

function urlFor(shot, lang) {
  const l = shot.page === 'index' ? LANGS[lang].index : LANGS[lang].other;
  const common = `idioma=${l}&tema=lume&res=640x480&limpo&hora=14:35`;
  return `file://${path.join(PROTO, shot.page + '.html')}?${common}&${shot.q}`;
}

const KEYCODES = { ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, Enter: 13, Escape: 27, y: 89, '/': 191 };

async function main() {
  const args = process.argv.slice(2);
  const opt = n => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : null; };
  const only = opt('--only') ? new Set(opt('--only').split(',')) : null;
  const langs = opt('--lang') ? [opt('--lang')] : Object.keys(LANGS);
  for (const l of langs) if (!LANGS[l]) throw new Error(`unknown language ${l} (pt, en, es)`);
  for (const f of ['catalog.js', 'fs.js']) {
    if (fs.existsSync(path.join(PROTO, f))) throw new Error(`${f} exists in the prototype: it comes from a personal game collection; move it away before rendering the manual`);
  }
  const shots = SHOTS.filter(s => !only || only.has(s.name));
  if (!shots.length) throw new Error('no screen matches --only');

  fs.mkdirSync(SCRATCH, { recursive: true });
  const profile = path.join(SCRATCH, 'profile');
  fs.rmSync(profile, { recursive: true, force: true });
  const chrome = spawn(chromePath(), ['--headless=new', `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`,
    '--allow-file-access-from-files', '--hide-scrollbars', '--force-color-profile=srgb', '--font-render-hinting=none', 'about:blank'], { stdio: 'ignore' });
  const cleanup = () => { try { chrome.kill(); } catch (e) { /* gone */ } };
  try {
    let target = null;
    for (let i = 0; i < 75 && !target; i++) {
      try { target = (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find(t => t.type === 'page'); } catch (e) { /* not up yet */ }
      if (!target) await sleep(200);
    }
    if (!target) throw new Error('Chrome did not start');
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((r, j) => { ws.addEventListener('open', r); ws.addEventListener('error', j); });
    let id = 0; const wait = new Map(); const errors = [];
    ws.addEventListener('message', ev => {
      const m = JSON.parse(ev.data);
      if (m.id && wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); }
      if (m.method === 'Runtime.exceptionThrown') errors.push((m.params.exceptionDetails.exception || {}).description || m.params.exceptionDetails.text);
    });
    const send = (method, params = {}) => new Promise((r, j) => {
      id++; wait.set(id, m => (m.error ? j(new Error(`${method}: ${m.error.message}`)) : r(m.result))); ws.send(JSON.stringify({ id, method, params }));
    });
    const evaluate = async expression => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result.value;
    await send('Runtime.enable'); await send('Page.enable');
    await send('Emulation.setDeviceMetricsOverride', { width: 900, height: 700, deviceScaleFactor: 1, mobile: false });
    await send('Page.addScriptToEvaluateOnNewDocument', { source: PRELUDE });

    const magick = magickPath();
    let count = 0, bytes = 0;
    for (const lang of langs) {
      const dir = path.join(OUT, lang);
      fs.mkdirSync(dir, { recursive: true });
      for (const shot of shots) {
        const before = errors.length;
        await send('Page.navigate', { url: urlFor(shot, lang) });
        await sleep(450);
        await evaluate('document.fonts ? document.fonts.ready.then(() => true) : true');
        for (const k of shot.keys || []) {
          const base = { key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: KEYCODES[k] || 0 };
          await send('Input.dispatchKeyEvent', { type: 'keyDown', ...base, text: k.length === 1 ? k : undefined });
          await send('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
          await sleep(120);
        }
        await sleep(250);
        if (await evaluate('!!window.__wikiShotsRealCatalog')) throw new Error('the prototype loaded a real catalog; refusing to render');
        await evaluate(scrub(lang));
        const r = await evaluate(`(() => { const s = document.getElementById('stage'); if (!s) return null; const b = s.getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; })()`);
        if (!r || r[2] < 100) throw new Error(`${shot.name} (${lang}): no #stage on the page`);
        const shotRes = await send('Page.captureScreenshot', { format: 'png', clip: { x: r[0], y: r[1], width: r[2], height: r[3], scale: 640 / r[2] } });
        const raw = path.join(SCRATCH, `${lang}-${shot.name}.png`), final = path.join(dir, `${shot.name}.png`);
        fs.writeFileSync(raw, Buffer.from(shotRes.data, 'base64'));
        if (magick) {
          // 256-colour palette without dithering: the UI is flat colour, and the files get 3 to 5 times smaller
          const p = spawnSync(magick, [raw, '-strip', '+dither', '-colors', '256', '-define', 'png:compression-level=9', '-define', 'png:compression-filter=5', `PNG8:${final}`], { stdio: 'inherit' });
          if (p.status !== 0) throw new Error(`magick failed on ${shot.name} (${lang})`);
          fs.rmSync(raw);
        } else fs.renameSync(raw, final);
        if (errors.length > before) throw new Error(`${shot.name} (${lang}): script error in the page: ${errors.slice(before).join(' | ')}`);
        bytes += fs.statSync(final).size; count++;
      }
    }
    ws.close();
    console.log(`${count} images in ${path.relative(REPO, OUT)} (${langs.join(', ')}), ${(bytes / 1024).toFixed(0)} KiB${magick ? '' : ', not optimized (no ImageMagick)'}`);
  } finally {
    cleanup();
    await sleep(300);
    fs.rmSync(profile, { recursive: true, force: true });
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(e => { console.error('error:', e.message); process.exit(1); });
}
