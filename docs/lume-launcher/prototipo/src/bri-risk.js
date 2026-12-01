/* lume-launcher prototype · brightness risk zone (launcher-adjustments 2.4, P-95).
   The GA36 has all 10 backlight levels unlocked; the levels from the profile threshold upward
   (proposal: `backlight_warn 8` in ga36.conf) can break the panel picture, so both brightness
   bars show them as a risk zone. Two variations for the user to choose from:
     cor   (A): the zone is tinted on the track and the fill above the threshold takes the risk colour;
     ponto (B): a dot on the track at the threshold, the fill stays in the accent colour.
   Review overrides (not saved):
     &brilho=cor|ponto|nenhum   variation (default nenhum: the bar as approved in device-fixes 4.1)
     &cor=ambar|vermelho        risk colour: the theme's `caution` (amber) or `warn` (red) token
     &nivel=1-10                current level (the launcher keeps a percent; level = round(pct / 10))
     &limite=1-10               threshold level (default 8)
   Used by index.html (Settings > Brightness and the Fn+Volume edge line) and jogo.html (the edge
   line over a game). Only markup and CSS: no text, so nothing to translate. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const QS = new URLSearchParams(location.search);
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const int = (k, d) => (QS.has(k) && /^\d+$/.test(QS.get(k)) ? clamp(parseInt(QS.get(k), 10), 1, 10) : d);

  const R = {
    mode: ['cor', 'ponto', 'nenhum'].includes(QS.get('brilho')) ? QS.get('brilho') : 'nenhum',
    color: QS.get('cor') === 'vermelho' ? 'vermelho' : 'ambar',
    level: int('nivel', null),                     // null: keep the prototype's own value
    warn: int('limite', 8)
  };

  /* the `lume` image theme (themes/base.toml = DEFAULTS) is only registered by jogo.html;
     register it here too when the URL asks for it, so index.html can show all three themes */
  if (QS.get('tema') === 'lume' && Lume.themes && !Lume.themes.list().some(x => x.id === 'lume'))
    Lume.themes.register({ id: 'lume', name: 'Lume (padrão da imagem)', description: 'Os tokens de themes/base.toml.', tokens: {} });

  /* the stage gets --risk (the chosen token) and a class per variation */
  function apply(stage) {
    stage.style.setProperty('--risk', R.color === 'vermelho' ? 'var(--warn)' : 'var(--caution)');
    stage.classList.remove('brisk-cor', 'brisk-ponto');
    if (R.mode !== 'nenhum') stage.classList.add('brisk-' + R.mode);
  }
  const on = () => R.mode !== 'nenhum';
  const inZone = level => on() && level >= R.warn;

  /* Edge line (Fn+Volume): level l of 10, each level is a tenth of the track; the zone starts at
     the boundary between level warn-1 and warn, (warn-1) * 10 % from the bottom. */
  function edgeHtml(l) {
    const z = (R.warn - 1) * 10, fill = l * 10;
    let track = '', fillStyle = `height:${fill}%`;
    if (R.mode === 'cor') {
      track = ` style="--zone:${z}%"`;
      if (l >= R.warn) fillStyle += `;--split:${(z / fill * 100).toFixed(2)}%`;
    }
    const dot = R.mode === 'ponto' ? `<b class="rdot" style="bottom:${z}%"></b>` : '';
    const cls = R.mode === 'cor' && l >= R.warn ? ' risk' : '';
    return `<span class="en${cls}">${l}</span><div class="etrack${R.mode === 'cor' ? ' rz' : ''}"${track}><i class="${cls.trim()}" style="${fillStyle}"></i>${dot}</div>`;
  }

  /* Settings bar: percent 5-100 in steps of 5; lume-input rounds pct * 10 / 100 to the raw level,
     so level `warn` starts at (warn - 0.5) * 10 % (level 8 from 75 %). */
  function barHtml(pct) {
    if (!on()) return `<div class="bar"><i style="width:${pct}%"></i></div>`;
    const z = (R.warn - 0.5) * 10, risky = pct >= z;
    if (R.mode === 'cor') {
      const split = risky ? `;--split:${(z / pct * 100).toFixed(2)}%` : '';
      return `<div class="bar rz" style="--zone:${z}%"><i class="${risky ? 'risk' : ''}" style="width:${pct}%${split}"></i></div>`;
    }
    return `<div class="rbar"><div class="bar"><i style="width:${pct}%"></i></div><b class="rdot" style="left:${z}%"></b></div>`;
  }
  const bigCls = pct => (R.mode === 'cor' && pct >= (R.warn - 0.5) * 10 ? ' risk' : '');

  /* review controls for a toolbar: variation, colour, current level, threshold */
  const toolsHtml = () => `<label title="Zona de risco do brilho (2.4): A = cor nos níveis do limite para cima, B = ponto no limite. Também &brilho=cor|ponto&cor=ambar|vermelho&nivel=N&limite=N">Zona do brilho
      <select id="brisk"><option value="nenhum">sem zona</option><option value="cor">A · cor</option><option value="ponto">B · ponto</option></select>
      <select id="briskc"><option value="ambar">âmbar</option><option value="vermelho">vermelho</option></select>
      nível <input type="number" id="briskl" min="1" max="10" style="width:3.2em">
      limite <input type="number" id="briskw" min="1" max="10" style="width:3.2em"></label>`;
  /* binds the controls; getLevel/setLevel read and write the page's own level; redraw repaints */
  function bindTools(stage, getLevel, setLevel, redraw) {
    const $ = s => document.getElementById(s);
    const m = $('brisk'), c = $('briskc'), l = $('briskl'), w = $('briskw');
    if (!m) return;
    m.value = R.mode; c.value = R.color; l.value = getLevel(); w.value = R.warn;
    m.onchange = () => { R.mode = m.value; apply(stage); redraw(); };
    c.onchange = () => { R.color = c.value; apply(stage); redraw(); };
    l.onchange = () => { const v = clamp(parseInt(l.value, 10) || 1, 1, 10); l.value = v; setLevel(v); redraw(); };
    w.onchange = () => { R.warn = clamp(parseInt(w.value, 10) || 8, 1, 10); w.value = R.warn; redraw(); };
  }
  const syncLevel = v => { const l = document.getElementById('briskl'); if (l) l.value = v; };

  Lume.briRisk = { R, apply, edgeHtml, barHtml, bigCls, inZone, toolsHtml, bindTools, syncLevel };
})();
