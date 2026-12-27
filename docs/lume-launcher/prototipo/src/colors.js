/* lume-launcher prototype · screen colours (launcher-adjustments 23.2, design D14).
   "Tela" > "Cores": a list of looks over a sample picture, and "Personalizado" with one row per adjustment.
   On the device the video output applies them, so they cover the launcher, the games and every menu; here an SVG
   colour matrix over the whole #stage plays that part, in index.html and in jogo.html. With the factory look there is
   no filter at all, as nothing is written to the hardware.
   To drop an adjustment one console cannot do, remove its line of ADJ (the row leaves, nothing else moves) and set
   its value to 0 in LOOKS; a look left with no difference leaves too.
   Review overrides (not saved), on any screen of both pages:
     &cores=<look id>      std | vivid | film | water | ice | noir | custom
     &ajuste=<s>,<c>,<t>   the values of "Personalizado", each from -10 to 10 */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const QS = new URLSearchParams(location.search);
  const MAX = 10;
  const clamp = v => Math.max(-MAX, Math.min(MAX, v));
  const load = (k, d) => { try { const v = localStorage.getItem('lume.' + k); return v === null ? d : JSON.parse(v); } catch (e) { return d; } };
  const save = (k, v) => { try { localStorage.setItem('lume.' + k, JSON.stringify(v)); } catch (e) { /* not persisted */ } };

  /* the adjustments in steps from the factory picture: s = saturation, c = contrast, t = temperature (+ warm, - cool) */
  const ADJ = [{ k: 's', l: 'col_sat' }, { k: 'c', l: 'col_con' }, { k: 't', l: 'col_temp' }];
  const LOOKS = [
    { id: 'std', s: 0, c: 0, t: 0 },
    { id: 'vivid', s: 5, c: 2, t: 0 },
    { id: 'film', s: -2, c: 2, t: 5 },
    { id: 'water', s: -5, c: -4, t: 0 },
    { id: 'ice', s: 0, c: 0, t: -6 },
    { id: 'noir', s: -10, c: 3, t: 0 },
    { id: 'custom' },
  ];
  const st = { id: load('cor', 'std'), own: Object.assign({ s: 0, c: 0, t: 0 }, load('corp', {})) };
  if (LOOKS.some(l => l.id === QS.get('cores'))) st.id = QS.get('cores');
  if (/^-?\d+,-?\d+,-?\d+$/.test(QS.get('ajuste') || '')) { const [s, c, t] = QS.get('ajuste').split(',').map(Number); st.own = { s: clamp(s), c: clamp(c), t: clamp(t) }; }
  if (!LOOKS.some(l => l.id === st.id)) st.id = 'std';
  const values = id => (id === 'custom' ? st.own : LOOKS.find(l => l.id === id));

  /* 3x3 matrix plus one constant per channel, on the values as the panel gets them (sRGB, no linear step):
     saturation around the BT.601 luma (10 % a step), then contrast around the middle grey (3 % a step), then the
     temperature, which only lowers channels (4 % a step) so that white never clips. */
  function matrix({ s, c, t }) {
    const S = 1 + s * .1, C = 1 + c * .03, L = [.299, .587, .114];
    const gain = t >= 0 ? [1, 1 - .012 * t, 1 - .04 * t] : [1 + .04 * t, 1 + .02 * t, 1];
    return gain.map((g, i) => [...L.map((w, j) => g * C * (w * (1 - S) + (i === j ? S : 0))), g * (1 - C) / 2]);
  }

  let stage = null;
  function apply(el) {
    stage = el || stage;
    const v = values(st.id);
    if (!v.s && !v.c && !v.t) { stage.style.filter = ''; return; }
    let f = document.getElementById('lume-colors');
    if (!f) {
      const box = document.createElement('div');
      box.innerHTML = '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><filter id="lume-colors" color-interpolation-filters="sRGB" x="0" y="0" width="100%" height="100%"><feColorMatrix type="matrix"/></filter></svg>';
      document.body.appendChild(box.firstChild); f = document.getElementById('lume-colors');
    }
    f.firstChild.setAttribute('values', matrix(v).map(r => [r[0], r[1], r[2], 0, r[3]].map(n => n.toFixed(4)).join(' ')).join('  ') + '  0 0 0 1 0');
    stage.style.filter = 'url(#lume-colors)';
  }
  function choose(id, review) { st.id = id; if (!review) save('cor', id); apply(); }   // review: a ?tela= state, not saved

  /* the sample, drawn here: three skin tones, a sunset gradient, saturated shirts and fruit, grass and water,
     then eight greys and the hue strip */
  const bust = (x, skin, hair, shirt) => `<path d="M${x - 21} 66a21 17 0 0 1 42 0z" fill="${shirt}"/><rect x="${x - 5}" y="40" width="10" height="13" fill="${skin}"/>` +
    `<circle cx="${x}" cy="28" r="15" fill="${hair}"/><ellipse cx="${x}" cy="32" rx="11.5" ry="13" fill="${skin}"/>` +
    `<circle cx="${x - 4.5}" cy="31" r="1.4" fill="#201510"/><circle cx="${x + 4.5}" cy="31" r="1.4" fill="#201510"/><path d="M${x - 4} 38q4 3.4 8 0" fill="none" stroke="#7a2e28" stroke-width="1.5" stroke-linecap="round"/>`;
  const GREYS = [0, 36, 73, 109, 146, 182, 219, 255];
  const SAMPLE = `<svg class="csample" viewBox="0 0 311 94" preserveAspectRatio="none" aria-hidden="true"><defs>
    <linearGradient id="cs-sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b62c9"/><stop offset=".55" stop-color="#8fb4ea"/><stop offset="1" stop-color="#ffc27a"/></linearGradient>
    <linearGradient id="cs-hue">${['f00', 'ff0', '0f0', '0ff', '00f', 'f0f', 'f00'].map((c, i) => `<stop offset="${(i / 6).toFixed(3)}" stop-color="#${c}"/>`).join('')}</linearGradient></defs>
    <rect width="311" height="66" fill="url(#cs-sky)"/><circle cx="32" cy="20" r="10" fill="#ffd83a"/>
    <path d="M0 50q50-20 110-4t120-4 81 2v22H0z" fill="#3f9b3c"/><path d="M0 60q30-7 62 0v6H0z" fill="#1f86c4"/>
    ${bust(99, '#f1c9ab', '#8a4b22', '#d8262c')}${bust(156, '#c68a5e', '#2a1c16', '#f2b705')}${bust(213, '#6f4630', '#15100e', '#7b2fb5')}
    <circle cx="262" cy="55" r="9" fill="#e3202a"/><circle cx="280" cy="56" r="8" fill="#ff8a00"/><circle cx="295" cy="57" r="7" fill="#7ac70c"/>
    ${GREYS.map((g, i) => `<rect x="${(i * 311 / 8).toFixed(2)}" y="66" width="39.4" height="14" fill="rgb(${g},${g},${g})"/>`).join('')}
    <rect y="80" width="311" height="14" fill="url(#cs-hue)"/></svg>`;

  /* sub = { i: focused look, adj: -1 in the list of looks, else the focused row of "Personalizado" } */
  const open = () => ({ i: LOOKS.findIndex(l => l.id === st.id), adj: -1 });
  const signed = v => (v > 0 ? '+' + v : v < 0 ? '−' + -v : '0');
  const shown = (t, k) => { const v = st.own[k]; return k === 't' && v ? t(v > 0 ? 'col_warm' : 'col_cool') + ' ' + Math.abs(v) : signed(v); };
  /* the bar grows from the middle, the factory value */
  const midBar = v => { const w = Math.abs(v) / MAX * 50; return `<div class="bar mid"><i style="margin-left:${v < 0 ? 50 - w : 50}%;width:${w}%"></i></div>`; };
  function panel(t, sub) {
    if (sub.adj < 0)
      return `<h3>${t('colors')}</h3>${SAMPLE}` + LOOKS.map((l, j) => `<div class="row act${j === sub.i ? ' sel' : ''}"><span>${t('col_' + l.id)}</span><span>${l.id === st.id ? '✓' : ''}</span></div>`).join('') +
        `<p class="note">${t('col_' + LOOKS[sub.i].id + '_n')}</p>`;
    return `<h3>${t('col_custom')}</h3>${SAMPLE}` + ADJ.map((a, j) => `<div class="row act${j === sub.adj ? ' sel' : ''}"><span>${t(a.l)}</span><span class="st">${shown(t, a.k)}</span></div>${midBar(st.own[a.k])}`).join('') +
      `<div class="row act${sub.adj === ADJ.length ? ' sel' : ''}"><span>${t('col_reset')}</span></div><p class="note">${t('col_all')}</p>`;
  }
  function hints(t, sub) {
    const lr = ['◀▶', t('adj').replace('◀ ▶ ', '')], b = ['B', t('back')], ud = ['▲▼', t('move')];
    if (sub.adj < 0) return LOOKS[sub.i].id === 'custom' ? [ud, b, ['A', t('openf')]] : [ud, b];
    return sub.adj < ADJ.length ? [ud, lr, b] : [ud, b, ['A', t('sel')]];
  }
  /* The look follows the focus and is saved at once, like every value of the Settings: B only goes back.
     Returns 'exit' when B leaves the list of looks. */
  function key(sub, k) {
    const dir = k === 'R' || k === 'D' ? 1 : -1;
    if (sub.adj < 0) {
      if (k === 'B') return 'exit';
      if (k === 'A') { if (LOOKS[sub.i].id === 'custom') sub.adj = 0; }
      else if ('UDLR'.includes(k)) { sub.i = (sub.i + dir + LOOKS.length) % LOOKS.length; choose(LOOKS[sub.i].id); }
      return '';
    }
    const n = ADJ.length + 1;
    if (k === 'B') sub.adj = -1;
    else if (k === 'U' || k === 'D') sub.adj = (sub.adj + dir + n) % n;
    else if ((k === 'L' || k === 'R') && sub.adj < ADJ.length) { const a = ADJ[sub.adj].k; st.own[a] = clamp(st.own[a] + dir); save('corp', st.own); apply(); }
    else if (k === 'A' && sub.adj === ADJ.length) {      // back to the factory look: the own values go to 0 too
      ADJ.forEach(a => { st.own[a.k] = 0; }); save('corp', st.own); choose('std'); sub.i = 0; sub.adj = -1;
    }
    return '';
  }

  Lume.colors = { apply, choose, open, panel, hints, key, matrix, LOOKS, current: () => st.id };
})();
