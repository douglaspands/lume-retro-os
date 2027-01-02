/* controller-profiles 1.3 · the pad and the button profile of a game (design.md D2, D5, D7).
   One panel for both places: the options of the launcher (src/engine.js) and the Fn menu (jogo.html). Two rows,
   the pad and the profile, changed with ◀▶, and a drawing of the console with what each of its buttons does.
   The tables are plain data, the ones of design.md D5; the strings are the pd_* block of src/i18n.js. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const ORDER = ['y', 'x', 'b', 'a', 'l1', 'r1', 'l2', 'r2'];
  /* a profile = [name key, the button of the original console on each of ORDER ('' = nothing), left stick, right stick] */
  const P = (name, list, ls, rs) => ({ name, map: Object.fromEntries(list.split(' ').map((v, i) => [ORDER[i], v === '-' ? '' : v])), ls: ls || '', rs: rs || '' });
  const MD6 = [P('pd_fight', 'X Y A B Z C - -'), P('pd_fightRun', 'A C X Z Y B - -'), P('pd_fightRight', 'X Y A B - Z - C'), P('pd_place', 'A Y B C X Z - -')];
  const MD3 = [P('pd_place', 'A - B C - - - -'), P('pd_action', 'B - C A - - - -')];
  const SAT = s => [P('pd_place', 'A Y B C X Z L R', s), P('pd_fight', 'X Y A B Z C L R', s), P('pd_fightRight', 'X Y A B L Z R C', s), P('pd_race', 'A Y B C L R X Z', s)];
  const N64 = [P('pd_plat', 'B - A - L R Z Z', 'stick', 'C'), P('pd_fight', 'B C◀ A C▼ C▲ C▶ Z R', 'stick', 'C'),
    P('pd_shoot2', 'B C▲ A C▼ L R R Z', 'C', 'stick'), P('pd_shoot', 'B C▲ A C▼ C◀ C▶ R Z', 'stick', 'C'), P('pd_cfront', 'C◀ C▲ C▼ C▶ B A Z R', 'stick', 'C')];
  const PCE6 = [P('pd_place', 'III V II I IV VI - -'), P('pd_fight', 'IV V III II VI I - -'), P('pd_fightRight', 'IV V III II - VI - I')];
  const PSX = s => [P('pd_same', '□ △ ✕ ○ L1 R1 L2 R2', s, s)];
  const pad = (name, profiles) => ({ name, profiles });
  const MD = [pad('pd_auto', [P('pd_place', 'A Y B C X Z - -')]), pad('pd_3', MD3), pad('pd_6', MD6)], MD32 = [pad('pd_3', MD3), pad('pd_6', MD6)];
  const SYSTEMS = {
    megadrive: MD, segacd: MD, sega32x: MD32,
    saturn: [pad('pd_dig', SAT('')), pad('pd_3d', SAT('stick'))],
    n64: [pad('', N64)],
    pcengine: [pad('pd_2', [P('pd_place', 'II* I* II I - - - -')]), pad('pd_6', PCE6)],
    psx: [pad('pd_dig', PSX('')), pad('pd_dual', PSX('stick'))]
  };

  /* state: { sys, pad, prof, row (0 = pad, 1 = profile), scope: 'game' | 'console', live: over an open game } */
  const pads = s => SYSTEMS[s.sys];
  const cur = s => pads(s)[s.pad].profiles[s.prof];
  const rows = s => [...(pads(s).length > 1 ? ['pad'] : []), ...(pads(s)[s.pad].profiles.length > 1 ? ['prof'] : [])];
  const padName = (s, t) => t(pads(s)[s.pad].name), profName = (s, t) => t(cur(s).name);
  function turn(s, key, d) {
    if (key === 'pad') { s.pad = (s.pad + d + pads(s).length) % pads(s).length; s.prof = 0; }   // another pad: its first profile
    else { const n = pads(s)[s.pad].profiles.length; s.prof = (s.prof + d + n) % n; }
  }
  /* one press; returns true to leave (B: as it was; A: kept) */
  function press(s, k) {
    const r = rows(s);
    s.row = Math.min(s.row || 0, r.length - 1);
    if (k === 'U' || k === 'D') s.row = (s.row + 1) % r.length;
    else if (k === 'L' || k === 'R') turn(s, r[s.row], k === 'R' ? 1 : -1);
    else if (k === 'A' || k === 'B') return true;
    s.row = Math.min(s.row, rows(s).length - 1);
    return false;
  }

  /* ---- the drawing: 544 x 222 at 640x480 ---- */
  function drawing(s, t) {
    const p = cur(s);
    const what = v => (!v ? '–' : v === 'stick' ? t('pd_stick') : v.endsWith('*') ? v.slice(0, -1) + ' ' + t('pd_turbo') : v);
    const label = (x, y, v, anchor) => `<text class="pd-to${v ? '' : ' no'}" x="${x}" y="${y}" text-anchor="${anchor}">${esc(what(v))}</text>`;
    const shoulder = (x, name, v) => `<rect class="pd-b" x="${x}" y="4" width="52" height="26" rx="8"/><text class="pd-k" x="${x + 26}" y="22" text-anchor="middle">${name}</text>` + label(x + 26, 51, v, 'middle');
    const face = (x, y, name, v, lx, ly, anchor) => `<circle class="pd-b" cx="${x}" cy="${y}" r="16"/><text class="pd-k" x="${x}" y="${y + 6}" text-anchor="middle">${name}</text>` + label(lx, ly, v, anchor);
    const stick = (x, v) => `<circle class="pd-b" cx="${x}" cy="186" r="19"/><circle class="pd-c" cx="${x}" cy="186" r="10"/>` + label(x, 160, v, 'middle');
    return `<svg class="pd-draw" viewBox="0 0 544 222" aria-hidden="true"><rect class="pd-body" x="2" y="62" width="540" height="156" rx="26"/><rect class="pd-scr" x="180" y="76" width="148" height="120" rx="6"/>` +
      shoulder(20, 'L2', p.map.l2) + shoulder(112, 'L1', p.map.l1) + shoulder(380, 'R1', p.map.r1) + shoulder(472, 'R2', p.map.r2) +
      '<path class="pd-b" d="M64 76h18v18h18v18h-18v18h-18v-18h-18v-18h18z"/>' + stick(126, p.ls) + stick(386, p.rs) +
      face(454, 144, 'B', p.map.b, 454, 182, 'middle') + face(454, 108, 'X', p.map.x, 454, 88, 'middle') +
      face(428, 126, 'Y', p.map.y, 406, 132, 'end') + face(480, 126, 'A', p.map.a, 502, 132, 'start') + '</svg>';
  }
  function html(s, t) {
    const r = rows(s), at = Math.min(s.row || 0, r.length - 1);
    const note = s.live && s.pad !== s.pad0 ? `<div class="pd-note">${esc(t('pd_next'))}</div>` : '';
    return `<h2 class="clk"><span class="gt">${esc(t('pd_title'))}</span><span class="tm">${esc(t(s.scope === 'console' ? 'pd_all' : 'ks_scope'))}</span></h2>` +
      r.map((k, i) => `<div class="opt${i === at ? ' sel' : ''}"><span class="l"><span class="lt">${esc(t(k === 'pad' ? 'pad' : 'pd_prof'))}</span></span><span class="v">◀ ${esc(k === 'pad' ? padName(s, t) : profName(s, t))} ▶</span></div>`).join('') +
      drawing(s, t) + note;
  }
  Lume.pads = { SYSTEMS, ORDER, rows, padName, profName, turn, press, html };
})();
