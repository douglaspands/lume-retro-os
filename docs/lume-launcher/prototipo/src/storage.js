/* second-card 1.3 (D7 to D10, D15) · "Storage": the app that copies, moves and removes games, saves and save states.
   The engine forwards the keys and gives the texts; this file has the lists, the sheets and the progress.
   Home (the space of each card, then Games, Saves and Save states) -> consoles -> items -> the sheet of one item.
   One item at a time. ◀▶ picks the card in the lists; X orders by size. Every question has the action on top and Cancel
   below, with the focus; a copy already asks, because it writes.
   Demo data only. Review screens: ?tela=arm-<name of DEMO>; &cartoes=1 = no card in slot 2. Strings: the st_* block of i18n.js. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const QS = new URLSearchParams(location.search);
  const TWO = QS.get('cartoes') !== '1';
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const ICON = '<svg class="gi" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3h8.2L19 6.8V19.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19.5V5a2 2 0 0 1 2-2z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M9 6.5v3M12 6.5v3M15 7.5v2" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>';

  /* MB; used and total of each card */
  const CARDS = [{ n: 1, used: 26100, size: 29500 }, { n: 2, used: 10300, size: 31700 }];
  const KINDS = ['games', 'saves', 'states'];
  const SYS = [['psx', 'PlayStation', 6], ['snes', 'Super Nintendo', 12], ['gba', 'Game Boy Advance', 9], ['megadrive', 'Mega Drive', 7],
    ['nes', 'NES', 15], ['gbc', 'Game Boy Color', 4], ['pcengine', 'TurboGrafx-16', 3], ['arcade', 'Arcade', 5], ['n64', 'Nintendo 64', 4]];
  const NAMES = ['Astro Runner', 'Cosmic Racer', 'Crystal Island', 'Dragon Canyon', 'Golden Heroes', 'Mega Blaster', 'Ninja Odyssey', 'Pixel Kingdom',
    'Rocket Fighters', 'Shadow Legends', 'Super Turbo Adventure: The Legend of the Crystal Kingdom', 'Turbo Warriors'];
  const LANG = { 'pt-BR': 'pt-BR', en: 'en', es: 'es' };
  let lang = 'pt-BR';
  function size(mb) {
    const [v, u] = mb >= 1000 ? [mb / 1000, 'GB'] : mb >= 1 ? [mb, 'MB'] : [mb * 1000, 'KB'], d = u === 'KB' || v >= 100 ? 0 : 1;
    return new Intl.NumberFormat(LANG[lang], { minimumFractionDigits: d, maximumFractionDigits: d }).format(v) + ' ' + u;
  }
  /* the rows of a list: a name on both cards gives two rows, SD1 first; card = where it is */
  function items(kind) {
    const out = [];
    NAMES.forEach((name, i) => {
      const both = i === 3 || i === 7, card = i % 3 === 2 ? 2 : 1;
      const one = c => {
        const base = { name, card: c, two: both };
        if (kind === 'games') out.push(Object.assign(base, { mb: 24 + (i * 137) % 640, save: i % 4 !== 1, states: i % 5 }));
        else if (kind === 'saves') out.push(Object.assign(base, { mb: 0.128, old: i === 3 && c === 2 }));
        else for (let s = 0; s < 1 + i % 2; s++) out.push(Object.assign({}, base, { mb: 1.4 + i / 10, slot: s + 1, date: `${10 + i}/12 2${s}:4${i % 10}` }));
      };
      if (both) { one(1); one(2); } else one(card);
    });
    return TWO ? out : out.filter(x => x.card === 1).map(x => Object.assign(x, { two: false }));
  }

  const st = { at: 'home', kind: 'games', i: 0, top: 0, sys: 0, card: 0, bySize: false, sheet: null, work: null, back: {} };
  const ROWS = 8;
  function list() {
    if (st.at === 'home') return KINDS;
    if (st.at === 'sys') return SYS;
    const l = items(st.kind).filter(x => !st.card || x.card === st.card);
    return st.bySize ? l.sort((a, b) => b.mb - a.mb) : l;
  }

  function cardBlock(c, t) {
    const free = c.size - c.used;
    return `<div class="sto-card"><div class="sto-cl"><b>${t('st_card').replace('{n}', c.n)}</b><span>${t('st_free').replace('{x}', size(free)).replace('{y}', size(c.size))}</span></div>` +
      `<div class="bar"><i style="width:${Math.round(c.used / c.size * 100)}%"></i></div></div>`;
  }
  const row = (sel, name, val, tag) => `<div class="frow${sel ? ' sel' : ''}"><span class="fn">${esc(name)}</span>${tag ? `<span class="sto-tag">${tag}</span>` : ''}<span class="fs">${val}</span></div>`;
  function title(t) {
    if (st.at === 'home') return t('st_title');
    if (st.at === 'sys') return t('st_' + st.kind);
    return SYS[st.sys][1];
  }
  /* { head, body, hints } of the screen under the sheets */
  function html(t, lg) {
    lang = lg;
    const l = list(), n = l.length;
    st.i = Math.max(0, Math.min(st.i, n - 1));
    if (st.at === 'home') {
      const cards = CARDS.filter(c => TWO || c.n === 1).map(c => cardBlock(c, t)).join('');
      return { head: title(t), count: '', body: cards + `<div class="sto-gap"></div>` + KINDS.map((k, i) => row(i === st.i, t('st_' + k), '')).join(''),
        hints: [['▲▼', t('move')], ['B', t('back')], ['A', t('openf')]] };
    }
    if (st.i < st.top) st.top = st.i;
    if (st.i > st.top + ROWS - 1) st.top = st.i - ROWS + 1;
    const win = l.slice(st.top, st.top + ROWS);
    const cardOf = `<span class="sto-pick">◀ ${st.card ? t('st_card').replace('{n}', st.card) : t('st_all')} ▶</span>`;
    const body = win.map((x, j) => {
      const sel = st.top + j === st.i;
      if (st.at === 'sys') return row(sel, x[1], x[2]);
      return row(sel, x.name + (x.slot ? ' · ' + t('slot') + ' ' + x.slot : ''), size(x.mb), TWO ? 'SD' + x.card : '');
    }).join('');
    return { head: title(t), count: (TWO ? cardOf : '<span></span>') + `<span>${st.i + 1} / ${n}</span>`, body,
      hints: st.at === 'sys' ? [['▲▼', t('move')], ['B', t('back')], ['A', t('openf')]]
        : [['▲▼', t('move')], ['X', t(st.bySize ? 'st_byName' : 'st_bySize')], ['B', t('back')], ['A', t('st_opts')]] };
  }

  /* ---------- sheets: { h, sub, text, warn, opts: [[id, label, value, disabled]], i } ---------- */
  const other = x => (x.card === 1 ? 2 : 1);
  const sd = x => (TWO ? ` <span class="sd">(SD${x.card})</span>` : '');
  const what = (x, t) => [size(x.mb)].concat(x.slot ? [t('slot') + ' ' + x.slot, x.date] : [], st.kind === 'games' ? [x.save ? t('st_wSave') : '', x.states ? t(x.states === 1 ? 'st_wState' : 'st_wStates').replace('{n}', x.states) : ''] : []).filter(Boolean).join(' · ');
  function actions(x, t) {
    const o = other(x), opts = [];
    if (TWO) opts.push(['copy', t('st_copyTo').replace('{n}', o)], ['move', t('st_moveTo').replace('{n}', o)]);
    if (st.kind === 'games') opts.push(['twin', t('st_copyHere').replace('{n}', x.card)]);
    if (x.old) opts.push(['old', t('st_oldBack')]);
    opts.push(['del', t('st_del')]);
    return { k: 'actions', x, h: esc(x.name) + sd(x), sub: SYS[st.sys][1] + ' · ' + what(x, t), opts, i: 0 };
  }
  const ask = (k, x, h, text, yes, t, more) => Object.assign({ k, x, h, text, opts: [['yes', yes], ['no', t('no')]], i: 1 }, more);
  const note = (x, h, text, t) => ({ k: 'note', x, h, text, opts: [['ok', t('st_ok')]], i: 0 });
  function confirm(k, x, t, why) {
    const o = k === 'twin' ? x.card : other(x), room = CARDS[o - 1].size - CARDS[o - 1].used;
    const goes = st.kind === 'games' ? t(why === 'common' ? 'st_goesNoSave' : 'st_goes') : st.kind === 'saves' ? '' : t('st_slot').replace('{s}', 3).replace('{n}', o);
    const free = t('st_room').replace('{x}', size(x.mb)).replace('{y}', size(room)).replace('{n}', o);
    if (k === 'del' && st.kind === 'games') return { k, x, h: t('st_delAsk'), text: esc(x.name) + sd(x) + '<br>' + t('st_delNote'), opts: [['all', t('st_delAll')], ['game', t('st_delGame')], ['no', t('no')]], i: 2 };
    if (k === 'all' || k === 'game') {   // what leaves the card, by name, and what stays
      const more = [x.save ? t('st_wSave') : '', x.states ? t(x.states === 1 ? 'st_wState' : 'st_wStates').replace('{n}', x.states) : ''].filter(Boolean);
      const gone = [t('st_wGame')].concat(k === 'all' ? more : []).join(', ');
      return ask('sure', x, t(k === 'all' ? 'st_delAllAsk' : 'st_delGameAsk'), esc(x.name) + sd(x) + '<br>' + t('st_delGone').replace('{n}', x.card).replace('{w}', gone) +
        (k === 'game' && more.length ? '<br>' + t('st_delStay').replace('{w}', more.join(', ')) : '') + '<br>' + t('st_delOne'), t('st_del'), t);
    }
    if (k === 'del') return ask(k, x, t(st.kind === 'saves' ? 'st_delSave' : 'st_delState'), esc(x.name) + sd(x) + (x.slot ? ' · ' + t('slot') + ' ' + x.slot : '') + '<br>' + t('st_delOne'), t('st_del'), t);
    if (k === 'old') return ask(k, x, t('st_oldAsk'), t('st_oldNote'), t('st_oldYes'), t);
    const move = k === 'move', yes = t(move ? 'st_move' : 'st_copy');
    const h = t(k === 'twin' ? 'st_askHere' : move ? 'st_askMove' : 'st_askCopy').replace('{n}', o);
    const warn = why === 'common' ? t(move ? 'st_commonMove' : 'st_common') : why === 'over' || (st.kind === 'saves' && x.two) ? t('st_over').replace('{n}', o)
      : k === 'twin' || (st.kind === 'games' && x.two) ? t('st_number').replace('{x}', esc(x.name.length > 24 ? x.name.slice(0, 22) + '…' : x.name) + ' 2') : '';
    return ask(k, x, h, [goes, free, move ? t('st_moveSafe') : ''].filter(Boolean).join('<br>'), why === 'over' || (st.kind === 'saves' && x.two) ? t('st_replace') : yes, t, { warn });
  }
  function fail(why, x, t) {
    const o = other(x), v = { room: ['st_fRoom', 'st_fRoomT'], fat: ['st_fFat', 'st_fFatT'], twin: ['st_fTwin', 'st_fTwinT'], verify: ['st_fVerify', 'st_fVerifyT'], out: ['st_fOut', 'st_fOutT'], write: ['st_fWrite', 'st_fWriteT'],
      kept: ['st_fKept', 'st_fKeptT'], taken: ['st_fTaken', 'st_fTakenT'], shared: ['st_fShared', 'st_fSharedT'] }[why];
    return note(x, t(v[0]).replace('{n}', o), t(v[1]).replace('{x}', size(412)).replace('{n}', o), t);
  }
  function sheetHtml(t) {
    const s = st.sheet;
    return `<div class="sbody sto"><h2>${s.h}</h2>${s.sub ? `<div class="sub">${s.sub}</div>` : ''}${s.text ? `<div class="sub">${s.text}</div>` : ''}${s.warn ? `<div class="sto-warn">${s.warn}</div>` : ''}` +
      s.opts.map((o, i) => `<div class="opt${i === s.i ? ' sel' : ''}"><span class="l"><span class="lt">${o[1]}</span></span></div>`).join('') + '</div>';
  }
  /* the progress, over the list: the bar counts what was copied and then what was read back */
  function workHtml(t) {
    const w = st.work, p = w.p, check = p > 50, done = w.mb * (check ? p - 50 : p) / 50;
    return `<div class="sbody sto sto-work"><h2>${t(w.move ? 'st_moving' : 'st_copying').replace('{n}', w.to)}</h2><div class="sub nm">${esc(w.name)}</div><div class="bar"><i style="width:${p}%"></i></div>` +
      `<div class="sto-cl"><span>${t(w.stop ? 'st_stopping' : check ? 'st_checking' : 'st_writing')}</span><span>${t('st_of').replace('{x}', size(done)).replace('{y}', size(w.mb))}</span></div><p class="note">${t('st_keepOn')}</p>` +
      `<div class="hints">${w.stop ? '' : `<span><b>B</b>${t('st_stop')}</span>`}</div></div>`;
  }
  const over = t => (st.sheet ? sheetHtml(t) : st.work ? workHtml(t) : '');

  function open() { Object.assign(st, { at: 'home', i: 0, top: 0, card: 0, sheet: null, work: null }); }
  /* returns 'exit' (back to the Dock), { toast } or null */
  function key(k, t) {
    const s = st.sheet;
    if (s) {
      if (k === 'U') s.i = (s.i + s.opts.length - 1) % s.opts.length;
      else if (k === 'D') s.i = (s.i + 1) % s.opts.length;
      else if (k === 'B') st.sheet = s.k === 'stop' || s.k === 'actions' || s.k === 'note' ? null : actions(s.x, t);
      else if (k === 'A') {
        const id = s.opts[s.i][0];
        if (s.k === 'actions') st.sheet = id === 'twin' && SYS[st.sys][0] === 'arcade' ? fail('twin', s.x, t) : confirm(id, s.x, t);
        else if (s.k === 'stop') { st.sheet = null; if (id === 'yes') { st.work.stop = 10; st.work.hold = false; } }
        else if (id === 'no') st.sheet = actions(s.x, t);
        else if (id === 'all' || id === 'game') st.sheet = confirm(id, s.x, t);
        else if (s.k === 'note') st.sheet = null;
        else {
          st.sheet = null;
          if (s.k === 'del' || s.k === 'sure') return { toast: t('st_removed') };
          if (s.k === 'old') return { toast: t('st_oldDone') };
          st.work = { move: s.k === 'move', to: s.k === 'twin' ? s.x.card : other(s.x), name: s.x.name, mb: s.x.mb, p: 0 };
        }
      }
      return null;
    }
    if (st.work) { if (k === 'B' && !st.work.stop) st.sheet = { k: 'stop', h: t('st_stopAsk'), text: t('st_stopNote'), opts: [['yes', t('st_stop')], ['no', t('st_goOn')]], i: 1 }; return null; }
    const n = list().length;
    if (k === 'U') st.i = (st.i + n - 1) % n;
    else if (k === 'D') st.i = (st.i + 1) % n;
    else if (k === 'PL') st.i = Math.max(0, st.i - ROWS);
    else if (k === 'PR') st.i = Math.min(n - 1, st.i + ROWS);
    else if ((k === 'L' || k === 'R') && TWO && st.at !== 'home') { st.card = (st.card + (k === 'R' ? 1 : 2)) % 3; st.i = 0; st.top = 0; }
    else if (k === 'X' && st.at === 'items') { st.bySize = !st.bySize; st.i = 0; st.top = 0; }
    else if (k === 'B') {
      if (st.at === 'home') return 'exit';
      if (st.at === 'items') { st.at = 'sys'; st.i = st.sys; } else { st.at = 'home'; st.i = KINDS.indexOf(st.kind); }
      st.top = 0;
    } else if (k === 'A') {
      if (st.at === 'home') { st.kind = KINDS[st.i]; st.at = 'sys'; st.i = 0; st.top = 0; }
      else if (st.at === 'sys') { st.sys = st.i; st.at = 'items'; st.i = 0; st.top = 0; }
      else st.sheet = actions(list()[st.i], t);
    }
    return null;
  }
  /* one step of the simulated work; true while it goes on */
  function tick(t) {
    if (!st.work || st.work.hold || st.sheet) return st.work ? true : null;
    // told to stop, it still waits for the card to write what it was given
    if (st.work.stop) { if (--st.work.stop) return true; st.work = null; return { toast: t('st_stopped') }; }
    st.work.p += 4;
    if (st.work.p < 100) return true;
    const w = st.work; st.work = null;
    return { toast: t(w.move ? 'st_moved' : 'st_copied').replace('{n}', w.to) };
  }

  const DEMO = ['inicio', 'consoles', 'jogos', 'tamanho', 'cartao2', 'saves', 'states', 'opcoes', 'opcoes-save', 'copiar', 'mover', 'numerada', 'comum', 'comum-mover', 'save-troca',
    'state-copiar', 'apagar', 'apagar-tudo', 'apagar-jogo', 'apagar-save', 'voltar-save', 'copiando', 'conferindo', 'parar', 'pronto', 'sem-espaco', 'fat32', 'recusa', 'conferencia', 'saiu', 'gravacao'];
  function demo(n, t) {
    open(); st.at = 'items'; st.kind = /save/.test(n) ? 'saves' : /state/.test(n) ? 'states' : 'games'; st.sys = 0;
    const l = list(), at = f => { st.i = Math.max(0, l.findIndex(f)); return l[st.i]; }, one = at(x => x.save && x.states > 1 && !x.two) || l[0];
    if (n === 'inicio') { st.at = 'home'; st.i = 0; }
    else if (n === 'consoles') { st.at = 'sys'; st.i = 1; }
    else if (n === 'jogos') st.i = 4;
    else if (n === 'tamanho') { st.bySize = true; st.i = 0; }
    else if (n === 'cartao2') { st.card = 2; st.i = 1; }
    else if (n === 'saves' || n === 'states') st.i = 3;
    else if (n === 'opcoes') st.sheet = actions(one, t);
    else if (n === 'opcoes-save') st.sheet = actions(at(x => x.old), t);
    else if (n === 'copiar' || n === 'mover') st.sheet = confirm(n === 'copiar' ? 'copy' : 'move', one, t);
    else if (n === 'numerada') st.sheet = confirm('copy', at(x => x.two), t);
    else if (n === 'comum') st.sheet = confirm('copy', one, t, 'common');
    else if (n === 'comum-mover') st.sheet = confirm('move', one, t, 'common');
    else if (n === 'save-troca') st.sheet = confirm('copy', at(x => x.two), t);
    else if (n === 'state-copiar') st.sheet = confirm('copy', l[0], t);
    else if (n === 'apagar' || n === 'apagar-save') st.sheet = confirm('del', one, t);
    else if (n === 'apagar-tudo' || n === 'apagar-jogo') st.sheet = confirm(n === 'apagar-tudo' ? 'all' : 'game', one, t);
    else if (n === 'voltar-save') st.sheet = confirm('old', at(x => x.old), t);
    else if (n === 'copiando' || n === 'conferindo' || n === 'parar') {
      st.work = { move: n === 'conferindo', to: 2, name: NAMES[10], mb: 412, p: n === 'conferindo' ? 78 : 30, hold: true };
      if (n === 'parar') key('B', t);
    } else if (n === 'pronto') return { toast: t('st_copied').replace('{n}', 2) };
    else st.sheet = fail({ 'sem-espaco': 'room', fat32: 'fat', recusa: 'twin', conferencia: 'verify', saiu: 'out', gravacao: 'write' }[n], one, t);
    return null;
  }

  const css = `
  #slist { flex: 1; display: flex; flex-direction: column; gap: .15em; padding: .1em 1em .3em; min-height: 0; overflow: hidden; }
  .sto-card { padding: .2em .8em .1em; }
  .sto-cl { display: flex; justify-content: space-between; gap: 1em; font-size: var(--fs-s); line-height: 1.25; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .sto-cl span { color: var(--muted); }
  .sto-gap { height: .5em; }
  .sto-tag { flex: none; font-size: .8em; font-weight: 700; color: var(--accent); }
  .frow.sel .sto-tag { color: inherit; }
  .sto-pick { color: var(--fg); white-space: nowrap; }
  #sfoot { display: flex; justify-content: space-between; gap: 1em; padding: 0 1.2em 0 1em; font-size: var(--fs-s); line-height: 1.2; color: var(--muted); font-variant-numeric: tabular-nums; white-space: nowrap; }
  .sto h2 .sd { color: var(--accent); white-space: nowrap; }
  .sto .sub { line-height: 1.3; }
  .sto .sub.nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sto-warn { font-size: var(--fs-s); line-height: 1.3; margin: -.2em 0 .6em; padding-left: .6em; border-left: .2em solid var(--accent); }
  .sto-work .note { margin-top: .8em; }
  .sto-work .hints { padding-bottom: 0; }`;
  const el = document.createElement('style'); el.textContent = css; document.head.appendChild(el);

  Lume.storage = { ICON, open, html, over, key, tick, demo, DEMO, state: st };
})();
