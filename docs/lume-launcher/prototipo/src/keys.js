/* msx-core 5.1 · "Controls" in the Fn menu: the key of each button, for the open game (design.md D11).
   Three screens in the panel of the Lume menu: the list of the buttons, the choice of the key (a keyboard drawn
   as a grid) and the confirmation of "Back to default". Only for the systems of SYSTEMS below.
   The layouts, the defaults and the moves are plain data and functions without the DOM: tools/check-keys.js
   walks them and proves that the d-pad reaches every key. Strings: the ks_* block of src/i18n.js. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');

  /* a row = [code, width] pairs; every row of a layout has the same total width, so the columns line up */
  const each = (codes, w) => codes.split(' ').map(c => [c, w]);
  /* MSX: the 88 keys of the matrix (one Shift: both are the same key to the MSX), named as the core's own on-screen
     keyboard, and on top the choices that are not keys. '=num' is a caption, never focused. */
  const MSX_ROWS = [
    [['both', 20], ['btn1', 12], ['btn2', 12], ['none', 12]],
    [['esc', 6], ...each('f1 f2 f3 f4 f5', 4), ['stop', 6], ['select', 8], ['home', 7], ['ins', 4], ['del', 5]],
    each('1 2 3 4 5 6 7 8 9 0 - = \\ bs', 4),
    [['tab', 8], ...each('q w e r t y u i o p [ ]', 4)],
    [['ctrl', 8], ...each("a s d f g h j k l ; ' `", 4)],
    [['shift', 8], ...each('z x c v b n m , . / up acc', 4)],
    [['caps', 6], ['graph', 8], ['code', 6], ['space', 14], ['enter', 10], ...each('left down right', 4)],
    [['=num', 8], ...each('num0 num1 num2 num3 num4 num5 num6 num7 num8 num9 num+ num- num* num/ num, num.', 3)]
  ];
  const COL_ROWS = [
    [...each('1 2 3', 8), ['btn1', 16]],
    [...each('4 5 6', 8), ['btn2', 16]],
    [...each('7 8 9', 8), ['btn3', 16]],
    [...each('* 0 #', 8), ['btn4', 16]],
    [['none', 40]]
  ];
  /* the buttons in the order of the list, with the key of the system (D3 for the MSX, D10 for the ColecoVision) */
  const MSX = { rows: MSX_ROWS, buttons: [['a', 'both'], ['b', 'btn2'], ['x', 'm'], ['y', 'n'], ['start', 'f1'],
    ['l1', 'f2'], ['r1', 'f3'], ['l2', 'f4'], ['r2', 'f5'], ['l3', '1'], ['r3', 'enter']] };
  const COL = { rows: COL_ROWS, buttons: [['a', 'btn1'], ['b', 'btn2'], ['x', '2'], ['y', '3'], ['start', '1'], ['select', '*'],
    ['l1', '4'], ['r1', '#'], ['l2', '5'], ['r2', '6'], ['l3', 'btn3'], ['r3', 'btn4'],
    ['rup', '7'], ['rdown', '8'], ['rleft', '9'], ['rright', '0']] };
  const SYSTEMS = { msx: MSX, msx2: MSX, colecovision: COL };

  const ARROW = { up: '▲', down: '▼', left: '◀', right: '▶' };
  const CAP = { esc: 'Esc', stop: 'Stop', select: 'Select', home: 'Home', ins: 'Ins', del: 'Del', bs: 'BS', tab: 'Tab', ctrl: 'Ctrl',
    shift: 'Shift', acc: 'Acc', caps: 'Caps', graph: 'Graph', code: 'Code', enter: 'Enter' };
  /* the text drawn on a key of the grid */
  function cap(t, c) {
    if (c === 'both') return t('ks_both');
    if (c === 'none') return t('ks_none');
    if (c === 'space') return t('ks_space');
    if (/^btn\d$/.test(c)) return t('ks_btn').replace('{n}', c[3]);
    if (/^num./.test(c)) return c.slice(3);
    return ARROW[c] || CAP[c] || c.toUpperCase();
  }
  /* the full name: the list and the header of the grid (a digit of the number pad is not the digit of the top row) */
  function name(t, c) {
    if (/^num./.test(c)) return 'Num ' + c.slice(3);
    if (c in ARROW) return t('ks_arrow').replace('{a}', ARROW[c]);
    return cap(t, c);
  }
  function button(t, b) {
    if (/^r(up|down|left|right)$/.test(b)) return t('ks_stick').replace('{a}', ARROW[b.slice(1)]);
    return b.length > 2 ? b[0].toUpperCase() + b.slice(1) : b.toUpperCase();
  }

  /* ---- the grid: moves ---- */
  const isKey = it => it[0] !== '=num';
  const centre = (row, i) => row.slice(0, i).reduce((s, it) => s + it[1], 0) + row[i][1] / 2;
  function find(rows, code) {
    for (let r = 0; r < rows.length; r++) { const i = rows[r].findIndex(it => it[0] === code); if (i >= 0) return { r, i, x: centre(rows[r], i) }; }
    return null;
  }
  /* ◀▶ go round the row; ▲▼ go round the rows to the key nearest to the column where the vertical move began (x) */
  function step(rows, p, d) {
    const n = rows.length;
    if (d === 'L' || d === 'R') {
      const row = rows[p.r]; let i = p.i;
      do i = (i + (d === 'R' ? 1 : row.length - 1)) % row.length; while (!isKey(row[i]));
      return { r: p.r, i, x: centre(row, i) };
    }
    const r = (p.r + (d === 'D' ? 1 : n - 1)) % n, row = rows[r];
    let best = -1;
    row.forEach((it, i) => { if (isKey(it) && (best < 0 || Math.abs(centre(row, i) - p.x) < Math.abs(centre(row, best) - p.x))) best = i; });
    return { r, i: best, x: p.x };
  }

  /* ---- the state of the screens: { sys, changes: { button: code }, i, pos } ---- */
  const LIST_ROWS = 7;                                  // visible rows at 640x480
  const defOf = (s, b) => SYSTEMS[s.sys].buttons.find(x => x[0] === b)[1];
  const codeOf = (s, b) => (b in s.changes ? s.changes[b] : defOf(s, b));
  const count = s => SYSTEMS[s.sys].buttons.length + 1; // the last row is "Back to default"
  const focused = s => (SYSTEMS[s.sys].buttons[s.i] || [null])[0];
  const changed = s => Object.keys(s.changes).length > 0;
  function set(s, b, code) { if (code === defOf(s, b)) delete s.changes[b]; else s.changes[b] = code; }   // the default key is no change
  function openPick(s) { s.pos = find(SYSTEMS[s.sys].rows, codeOf(s, focused(s))); }

  /* one press on a screen ('keys', 'keys-pick', 'keys-confirm'); k = U D L R A B X. Returns the next screen, 'menu' to leave */
  function press(s, view, k) {
    if (view === 'keys-confirm') {
      if (k === 'U') s.yes = true;
      else if (k === 'D') s.yes = false;
      else if (k === 'A' && s.yes) { s.changes = {}; s.i = 0; return 'keys'; }
      else if (k === 'A' || k === 'B') return 'keys';
      return view;
    }
    if (view === 'keys-pick') {
      const rows = SYSTEMS[s.sys].rows;
      if (k === 'B') return 'keys';
      if (k === 'A') { set(s, focused(s), rows[s.pos.r][s.pos.i][0]); return 'keys'; }
      if (k !== 'X') s.pos = step(rows, s.pos, k);
      return view;
    }
    const n = count(s), b = focused(s);
    if (k === 'U') s.i = (s.i + n - 1) % n;
    else if (k === 'D') s.i = (s.i + 1) % n;
    else if (k === 'B') return 'menu';
    else if (k === 'X' && b) delete s.changes[b];
    else if (k === 'A' && b) { openPick(s); return 'keys-pick'; }
    else if (k === 'A' && changed(s)) { s.yes = false; return 'keys-confirm'; }
    return view;
  }

  /* ---- drawing ---- */
  function listHtml(s, t) {
    const n = count(s), top = Math.max(0, Math.min(s.i - LIST_ROWS + 2, n - LIST_ROWS));   // one row of context below the focus
    const rows = SYSTEMS[s.sys].buttons.map(([b]) => {
      const ov = b in s.changes;
      return { cls: '', l: button(t, b), v: `<span class="v${ov ? ' ov' : ''}">${ov ? '<i class="ks-dot"></i>' : ''}${esc(name(t, codeOf(s, b)))}</span>` };
    });
    rows.push({ cls: ' ks-reset' + (changed(s) ? '' : ' off'), l: t('ks_reset'), v: '' });
    return `<h2 class="clk"><span class="gt">${esc(t('ks_title'))}</span><span class="tm">${esc(t('ks_scope'))}</span></h2><div class="ks-list">` +
      rows.slice(top, top + LIST_ROWS).map((x, j) => `<div class="opt${x.cls}${top + j === s.i ? ' sel' : ''}"><span class="l"><span class="lt">${esc(x.l)}</span></span>${x.v}</div>`).join('') +
      `<div class="ks-bar"><i style="top:${top / n * 100}%;height:${LIST_ROWS / n * 100}%"></i></div></div>`;
  }
  function pickHtml(s, t) {
    const { rows } = SYSTEMS[s.sys], b = focused(s), cur = codeOf(s, b), total = rows[0].reduce((x, it) => x + it[1], 0);
    const at = rows[s.pos.r][s.pos.i][0];
    return `<h2 class="clk"><span class="gt">${esc(t('ks_for').replace('{b}', button(t, b)))}</span><span class="tm ks-at">${esc(name(t, at))}</span></h2><div class="ks-grid">` +
      rows.map((row, r) => `<div class="ks-row" style="grid-template-columns:repeat(${total},minmax(0,1fr))">` + row.map((it, i) => {
        const st = `style="grid-column:span ${it[1]}"`;
        if (!isKey(it)) return `<span class="ks-cap" ${st}>Num</span>`;
        return `<span class="key${r === s.pos.r && i === s.pos.i ? ' sel' : ''}${it[0] === cur ? ' cur' : ''}" data-c="${esc(it[0]).replace(/"/g, '&quot;')}" ${st}>${esc(cap(t, it[0]))}</span>`;
      }).join('') + '</div>').join('') + '</div>';
  }
  function confirmHtml(s, t) {
    /* rule of every confirmation: the affirmative on top, No below with the focus */
    return `<h2>${esc(t('ks_ask'))}</h2><div class="lksub">${esc(t('ks_askNote'))}</div>` +
      [t('ss_yes'), t('ss_no')].map((x, i) => `<div class="opt${(i === 0) === !!s.yes ? ' sel' : ''}"><span class="l"><span class="lt">${esc(x)}</span></span></div>`).join('');
  }
  const html = (s, view, t) => (view === 'keys-pick' ? pickHtml : view === 'keys-confirm' ? confirmHtml : listHtml)(s, t);
  /* the classes of the menu panel for each screen */
  const panelClass = (s, view) => (view === 'keys-confirm' ? 'lksheet' : view === 'keys-pick' ? (SYSTEMS[s.sys] === COL ? 'ks ks-pad' : 'ks ks-board') : 'ks many');
  /* hints: arrows first, then X, B, A (Nintendo order) */
  function hints(s, view, t, choose) {
    const h = (b, l, nav) => `<span><b${nav ? ' class="nav ks-nav"' : ''}>${b}</b>${esc(l)}</span>`, back = h('B', t('back'));
    if (view === 'keys-confirm') return back + h('A', choose);
    if (view === 'keys-pick') return h('◀▶▲▼', t('move'), true) + back + h('A', choose);
    const b = focused(s), act = b ? h('A', t('chg')) : changed(s) ? h('A', choose) : '';
    return (b && b in s.changes ? h('X', t('ks_def')) : '') + back + act;
  }

  Lume.keys = { SYSTEMS, LIST_ROWS, isKey, find, step, press, codeOf, defOf, name, button, openPick, html, panelClass, hints };
})();
