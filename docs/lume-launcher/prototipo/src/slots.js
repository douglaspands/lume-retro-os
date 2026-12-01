/* launcher-adjustments 12.1 · save state slots in the game menu (P-121, D10).
   The engine only forwards the keys and asks for the HTML; this file draws the slot screen in
   two variations for the user to choose from:
     grade (default) = a fixed maximum: Auto + 9 numbered slots, all on screen, empty ones too;
     lista (&slots=lista) = a scrollable list with "New slot" on top and the big picture of the
                            focused slot on the right (no fixed maximum).
   Shown numbers start at 1: "Slot 1" is RetroArch's slot 0 (the file "<game>.state"); &numero=ra
   shows RetroArch's own index instead, for comparison.
   Sample pictures are drawn blocks (no third-party art). Strings: the ss_* block of src/i18n.js. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const QS = new URLSearchParams(location.search);
  const GRID_MAX = 9;                                   // numbered slots of the fixed grid (plus Auto = 10 places)
  const state = { variant: QS.get('slots') === 'lista' ? 'lista' : 'grade', raNum: QS.get('numero') === 'ra' };
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const num = k => (state.raNum ? +k : +k + 1);
  const label = (t, k) => (k === 'a' ? t('auto') : t('slot') + ' ' + num(k));

  /* a drawn "game picture" (blocks only), different per seed: sky, clouds, ground, bricks, player */
  function pic(seed) {
    const h = Math.abs(seed * 2654435761 | 0), sky = [205, 215, 190, 260, 25][h % 5], px = 20 + h % 200, cx = 30 + (h >> 4) % 160;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 192"><rect width="256" height="192" fill="hsl(${sky},70%,62%)"/>` +
      `<rect x="${cx}" y="26" width="34" height="11" fill="#fff"/><rect x="${cx + 10}" y="18" width="16" height="9" fill="#fff"/>` +
      `<rect y="134" width="256" height="58" fill="hsl(${(sky + 160) % 360},45%,38%)"/><rect y="128" width="256" height="6" fill="#2f7d1f"/>` +
      `<rect x="${60 + (h >> 7) % 80}" y="86" width="19" height="19" fill="#e09030"/><rect x="${79 + (h >> 7) % 80}" y="86" width="19" height="19" fill="#e09030"/>` +
      `<rect x="200" y="98" width="26" height="30" fill="#1f9a2f"/><rect x="196" y="92" width="34" height="9" fill="#27b33a"/>` +
      `<rect x="${px}" y="110" width="10" height="18" fill="#d02818"/><rect x="${px + 2}" y="114" width="6" height="4" fill="#f8c890"/></svg>`;
    return 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
  }
  /* sample game for the URL states (?tela=slots-*): "Jogo de exemplo", no catalog data */
  function sampleSaves(kind) {
    const d = (i, dd, hh, mm) => ({ k: String(i), d: `${dd}/11 ${hh}:${mm}`, dfull: `${dd}/11/2026 ${hh}:${mm}`, th: pic(i + 3) });
    if (kind === 'many') {
      const out = Array.from({ length: 14 }, (_, i) => d(i, String(10 + i).padStart(2, '0'), String(8 + i).padStart(2, '0'), String((i * 7) % 60).padStart(2, '0')));
      out.push(Object.assign(d(0, '29', '22', '15'), { k: 'a', th: pic(99) }));
      return out;
    }
    if (kind === 'none') return [];
    return [Object.assign(d(0, '29', '22', '15'), { k: 'a', th: pic(99) }), d(0, '28', '21', '40'), d(1, '27', '19', '05'),
      d(2, '25', '08', '12'), d(4, '22', '23', '58'), d(7, '14', '17', '30')];
  }

  /* the slots on screen for a variation, from the saves of the effective core ({k, d, th}) */
  function model(list) {
    const by = new Map(list.map(s => [s.k, s]));
    if (state.variant === 'grade') return ['a', ...Array.from({ length: GRID_MAX }, (_, i) => String(i))].map(k => ({ k, s: by.get(k) || null }));
    const nums = list.filter(s => s.k !== 'a').map(s => +s.k).sort((a, b) => a - b);
    let free = 0; while (nums.includes(free)) free++;      // first free index: what "New slot" will use
    return [{ k: 'new', ra: String(free) }, ...(by.has('a') ? [{ k: 'a', s: by.get('a') }] : []), ...nums.map(n => ({ k: String(n), s: by.get(String(n)) }))];
  }
  const LIST_ROWS = 6;                                  // visible rows of the list variation at 640x480

  function picBox(c, cls) {
    return c.s && c.s.th ? `<span class="${cls}"><img alt="" src="${c.s.th}"></span>` : `<span class="${cls} e">${c.k === 'new' ? '<i>+</i>' : ''}</span>`;
  }
  function hintsHtml(t, c) {
    const act = !c ? '' : c.k === 'new' || (!c.s && c.k !== 'a') ? t('ss_fresh') : c.s ? t('ss_start') : '';
    const nav = state.variant === 'grade' ? '<b class="nav">▲▼</b><b class="nav">◀▶</b>' : '<b class="nav">▲▼</b>';
    return `<div class="hints ss-hints"><span>${nav}${t('ss_nav')}</span>${act ? `<span><b>A</b>${act}</span>` : ''}<span><b>B</b>${t('back')}</span></div>`;
  }
  /* m = the engine's game menu ({ i }), ctx = { t, title, core, list } */
  function html(m, ctx) {
    const t = ctx.t, cells = model(ctx.list);
    m.ss = cells; m.i = Math.max(0, Math.min(m.i, cells.length - 1));
    const cur = cells[m.i];
    let body;
    if (state.variant === 'grade') {
      body = '<div class="ss-grid">' + cells.map((c, i) => `<div class="ss-cell${i === m.i ? ' sel' : ''}${c.s ? '' : ' empty'}">${picBox(c, 'ss-pic')}` +
        `<span class="ss-tx"><span class="ss-n">${esc(label(t, c.k))}</span><span class="ss-d">${c.s ? esc(c.s.d) : t('ss_empty')}</span></span></div>`).join('') + '</div>';
    } else {
      const top = Math.max(0, Math.min(m.i - LIST_ROWS + 2, cells.length - LIST_ROWS));   // keeps one row of context below the focus
      m.top = top;
      const rows = cells.slice(top, top + LIST_ROWS).map((c, j) => {
        const i = top + j, name = c.k === 'new' ? t('ss_new') : label(t, c.k);
        const sub = c.k === 'new' ? label(t, c.ra) + ' · ' + t('ss_empty') : esc(c.s.d);
        return `<div class="ss-row${i === m.i ? ' sel' : ''}${c.k === 'new' ? ' new' : ''}">${picBox(c, 'ss-th')}<span class="ss-tx"><span class="ss-n">${esc(name)}</span><span class="ss-d">${sub}</span></span></div>`;
      }).join('');
      const more = cells.length > LIST_ROWS ? `<div class="ss-more">${top > 0 ? '▲' : ''}${top + LIST_ROWS < cells.length ? ' ▼' : ''}</div>` : '';
      const big = cur.k === 'new'
        ? `<div class="ss-big e"><span>${esc(t('ss_newNote').replace('{n}', label(t, cur.ra)))}</span></div><div class="ss-cap">${esc(label(t, cur.ra))} · ${t('ss_empty')}</div>`
        : `<div class="ss-big"><img alt="" src="${cur.s.th || ''}"></div><div class="ss-cap">${esc(label(t, cur.k))} · ${esc(cur.s.dfull || cur.s.d)}</div>`;
      body = `<div class="ss-body"><div class="ss-list">${rows}${more}</div><div class="ss-right">${big}</div></div>`;
    }
    const count = state.variant === 'lista' ? `<span class="ss-cnt">${m.i + 1} / ${cells.length}</span>` : '';
    return `<div class="ss-head"><span class="ss-t">${esc(ctx.title)}</span><span class="ss-c">${t('ss_title')} · ${esc(ctx.core)}</span>${count}</div>` + body + hintsHtml(t, cur);
  }
  /* returns null (moved or nothing), 'back', { slot: k } (start from a state) or { fresh: k } (start from the beginning, quick slot k) */
  function key(m, k) {
    const n = m.ss.length, c = m.ss[m.i];
    if (k === 'B') return 'back';
    if (k === 'A') {
      if (c.k === 'new') return { fresh: c.ra };
      if (c.s) return { slot: c.k };
      return c.k === 'a' ? null : { fresh: c.k };      // Auto is written on exit only: nothing to start there
    }
    if (state.variant === 'grade') {                    // 2 columns, row by row; no wrap
      if (k === 'L' && m.i % 2) m.i--;
      else if (k === 'R' && m.i % 2 === 0 && m.i + 1 < n) m.i++;
      else if (k === 'U' && m.i >= 2) m.i -= 2;
      else if (k === 'D' && m.i + 2 < n) m.i += 2;
    } else {
      if (k === 'U') m.i = (m.i + n - 1) % n;
      else if (k === 'D') m.i = (m.i + 1) % n;
      else if (k === 'PL') m.i = Math.max(0, m.i - LIST_ROWS);
      else if (k === 'PR') m.i = Math.min(n - 1, m.i + LIST_ROWS);
    }
    return null;
  }

  /* styles live here so the shared index.html only gains one script line */
  const css = `
  #o-menu.ss { place-items: start center; }
  #o-menu .sheet.ss { position: absolute; top: 3.325em; bottom: .4em; left: 1em; right: 1em; width: auto; max-width: none;
    flex-direction: column; gap: .4em; padding: .6em .75em .2em; }
  .ss-head { display: flex; align-items: baseline; gap: .5em; font-size: var(--fs-s); white-space: nowrap; min-width: 0; }
  .ss-head .ss-t { font-weight: 700; overflow: hidden; text-overflow: ellipsis; min-width: 0; flex: 0 1 auto; }
  .ss-head .ss-c { color: var(--muted); overflow: hidden; text-overflow: ellipsis; min-width: 0; flex: 0 1 auto; }
  .ss-head .ss-cnt { margin-left: auto; color: var(--muted); font-variant-numeric: tabular-nums; flex: none; }
  .ss-grid { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: repeat(5, 1fr); gap: .3em .5em; }
  .ss-cell, .ss-row { display: flex; align-items: center; gap: .6em; padding: .25em .4em; border-radius: var(--radius-item); min-width: 0; min-height: 0; }
  .ss-cell.sel, .ss-row.sel { background: var(--sel-bg); color: var(--sel-fg); }
  .ss-pic, .ss-th { flex: none; display: grid; place-items: center; border-radius: .25em; overflow: hidden; background: var(--tile-bg-opaque); }
  .ss-pic { width: 4.5em; height: 3.375em; }
  .ss-th { width: 3.6em; height: 2.7em; }
  .ss-pic img, .ss-th img { width: 100%; height: 100%; object-fit: cover; display: block; image-rendering: pixelated; }
  .ss-pic.e, .ss-th.e { background: transparent; border: .125em dashed color-mix(in srgb, var(--muted) 70%, transparent); color: var(--muted); }
  .ss-pic.e i, .ss-th.e i { font-style: normal; font-size: 1.6em; font-weight: 700; line-height: 1; }
  .sel .ss-pic.e, .sel .ss-th.e { border-color: currentColor; color: inherit; }
  .ss-tx { display: flex; flex-direction: column; min-width: 0; font-size: var(--fs-s); line-height: 1.2; }
  .ss-n { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ss-d { color: var(--muted); font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sel .ss-d { color: inherit; opacity: .85; }
  .ss-cell.empty .ss-n { color: var(--muted); }
  .ss-cell.empty.sel .ss-n { color: inherit; }
  .ss-body { flex: 1; min-height: 0; display: flex; gap: .8em; }
  .ss-list { width: 46%; flex: none; display: flex; flex-direction: column; gap: .2em; position: relative; }
  .ss-more { position: absolute; right: .2em; bottom: -.1em; font-size: .9em; color: var(--muted); }
  .ss-right { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: .35em; }
  .ss-big { width: 100%; aspect-ratio: 4 / 3; border-radius: var(--radius-tile); overflow: hidden; background: var(--tile-bg-opaque); display: grid; place-items: center; }
  .ss-big img { width: 100%; height: 100%; object-fit: contain; image-rendering: pixelated; }
  .ss-big.e { background: transparent; border: .125em dashed color-mix(in srgb, var(--muted) 70%, transparent); padding: 1em; text-align: center; color: var(--muted); font-size: var(--fs-s); line-height: 1.25; }
  .ss-cap { font-size: var(--fs-s); font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ss-hints { padding: .2em 0 .1em; }`;
  const st = document.createElement('style'); st.textContent = css; document.head.appendChild(st);

  Lume.slots = { state, html, key, label, sampleSaves, pic, GRID_MAX };
})();
