/* lume-launcher · Bluetooth panel in Settings (launcher-adjustments 7.1, P-67). Prototype only.
   Talks to the device only through Lume.system.bt (simulated here). Controller only:
   ▲▼ move, A acts, B leaves (and stops a running search).
   Panel rows: the on/off switch; "Paired" (A opens Connect or Disconnect, and Forget, which asks first);
   "Search for devices" (15 s on request, countdown and bar; A again stops it); "Found", headphones first;
   A on a found device = pair, trust and connect in one go (Pairing…, Connecting…, then it moves to Paired; or Failed).
   Created by engine.js: Lume.btPanel({ t, toast, esc, rerender, isOpen, stage }). */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});

  const ICON = {
    audio: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 15v-3a8 8 0 0 1 16 0v3" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="3" y="13.5" width="4.6" height="7.5" rx="1.6" fill="currentColor"/><rect x="16.4" y="13.5" width="4.6" height="7.5" rx="1.6" fill="currentColor"/></svg>',
    gamepad: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7.5h10a5 5 0 0 1 4.8 6.4l-.9 3.1a2.4 2.4 0 0 1-4 1L14.6 15.5H9.4l-2.3 2.5a2.4 2.4 0 0 1-4-1l-.9-3.1A5 5 0 0 1 7 7.5z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M7.5 10.2v3.4M5.8 11.9h3.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="16" cy="11" r="1.1" fill="currentColor"/><circle cx="18" cy="13.2" r="1.1" fill="currentColor"/></svg>',
    other: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/></svg>'
  };
  const ORDER = { audio: 0, gamepad: 1, other: 2 };          // headphones first, then controllers, then the rest

  Lume.btPanel = function (ctx) {
    const sys = Lume.system.bt, t = ctx.t, esc = ctx.esc;
    const ov = document.createElement('div');
    ov.className = 'overlay'; ov.id = 'o-bt'; ov.innerHTML = '<div class="sheet"></div>';
    ctx.stage.appendChild(ov);
    let v = null;                                       // view state of the open panel (null = closed)

    const fresh = sub => ({ sub, focus: 'power', last: 0, scanning: false, left: 0, done: false, found: [], st: {}, stop: null, sheet: null });
    /* redraw from a timer callback; me = the view that started it (a callback of a closed panel changes nothing on screen) */
    const rr = me => { if (me !== v) return; if (ctx.isOpen()) ctx.rerender(); else close(); };
    function stopScan() { if (v && v.stop) { v.stop(); v.stop = null; } if (v && v.scanning) { v.scanning = false; v.done = true; } }
    function close() { stopScan(); hideSheet(); v = null; }
    const typeName = d => t('bt_' + d.type);
    const connected = () => sys.state.on && sys.devices.some(d => d.conn);

    function rows() {
      const r = [{ k: 'power' }];
      if (!sys.state.on) return r;
      if (sys.devices.length) { r.push({ lab: t('bt_paired') }); sys.devices.forEach(d => r.push({ k: 'p:' + d.id, d, paired: true })); }
      r.push({ k: 'scan' });
      if (v.scanning || v.done || v.found.length) {
        r.push({ lab: t('bt_found') });
        const f = v.found.slice().sort((a, b) => ORDER[a.type] - ORDER[b.type]);   // stable: discovery order inside each type
        if (f.length) f.forEach(d => r.push({ k: 'f:' + d.id, d })); else r.push({ empty: t(v.scanning ? 'bt_wait' : 'bt_none') });
      }
      return r;
    }
    const focusables = () => rows().filter(x => x.k);
    function cur() {                                    // focus follows the device, not the index (the found list reorders)
      const f = focusables(); let i = f.findIndex(x => x.k === v.focus);
      if (i < 0) { i = Math.min(v.last, f.length - 1); v.focus = f[i].k; }
      v.last = i; return { f, i, row: f[i] };
    }
    function stateText(row) {
      const d = row.d, s = v.st[d.id];
      if (s === 'pairing') return t('bt_pairing');
      if (s === 'connecting') return t('bt_connecting');
      if (s === 'failed') return t('bt_failed');
      return row.paired && d.conn ? t('connected') : '';
    }
    function note(row) {
      if (row.k === 'power') return sys.state.on ? '' : t('bt_offNote');
      if (row.k === 'scan') return v.scanning ? t('bt_stopNote') : t('bt_scanNote');
      const d = row.d;
      if (v.st[d.id] === 'failed') return t('bt_failNote');
      if (d.type === 'gamepad') return t('bt_padNote');
      if (d.type === 'audio') return t('bt_audioNote');
      return '';
    }

    /* the panel column; called by the engine on every redraw while the panel is open */
    function panel(sub) {
      if (!v || v.sub !== sub) { if (v) close(); v = fresh(sub); }
      const { row: fr } = cur();
      const h = rows().map(r => {
        if (r.lab) return `<div class="btlab">${r.lab}</div>`;
        if (r.empty) return `<div class="btempty">${r.empty}</div>`;
        const sel = r.k === fr.k ? ' sel' : '';
        if (r.k === 'power') return `<div class="row btr${sel}"><span>${t('bt')}</span><span class="st">${t(sys.state.on ? 'on' : 'off')}</span></div>`;
        if (r.k === 'scan') {
          const pct = v.scanning ? Math.round((sys.state.SCAN_S - v.left) / sys.state.SCAN_S * 100) : 0;
          return `<div class="row btr${sel}"><span>${t(v.scanning ? 'bt_scanning' : 'bt_scan')}</span><span class="st btcd">${v.scanning ? v.left + ' s' : ''}</span></div>` +
            (v.scanning ? `<div class="bar btbar"><i style="width:${pct}%"></i></div>` : '');
        }
        const st = stateText(r), bad = v.st[r.d.id] === 'failed' ? ' bad' : '';
        return `<div class="row btr btd${sel}" data-k="${r.k}"><span class="bti">${ICON[r.d.type]}</span><span class="btn">${esc(r.d.n)}</span><span class="st${bad}">${st}</span></div>`;
      }).join('');
      const n = note(fr);
      queueMicrotask(keepVisible);
      return `<div class="btp"><h3>${t('bt')}</h3><div class="btl">${h}</div>${n ? `<p class="note">${n}</p>` : ''}</div>`;
    }
    function keepVisible() {                            // the list scrolls only as far as needed to show the focused row
      const l = ctx.stage.querySelector('.btl'), s = l && l.querySelector('.sel'); if (!s) return;
      const lt = l.getBoundingClientRect(), st = s.getBoundingClientRect(), k = lt.height / (l.clientHeight || 1);
      if (st.top < lt.top) l.scrollTop -= (lt.top - st.top) / k;
      else if (st.bottom > lt.bottom) l.scrollTop += (st.bottom - lt.bottom) / k;
    }
    /* list preview (Bluetooth focused in the Settings list, panel not entered) */
    function preview() {
      if (v) close();
      const on = sys.state.on, names = sys.devices.filter(d => d.conn).map(d => esc(d.n)).join(', ');
      return `<h3>${t('bt')}</h3><div class="row"><span class="muted">${t('bt')}</span><span>${t(on ? 'on' : 'off')}</span></div>` +
        (on ? `<div class="row"><span class="muted">${t('connected')}</span><span>${names || t('bt_noneConn')}</span></div>` : '') + `<p class="note">${t('open')}</p>`;
    }

    /* ---------- actions ---------- */
    function startScan() {
      v.found = []; v.st = {}; v.done = false; v.scanning = true; v.left = sys.state.SCAN_S;
      const me = v;
      v.stop = sys.scan(d => { me.found.push(d); rr(me); }, left => { me.left = left; rr(me); }, () => { me.stop = null; me.scanning = false; me.done = true; me.left = 0; rr(me); });
    }
    function pairFound(d) {
      if (v.st[d.id] === 'pairing' || v.st[d.id] === 'connecting') return;
      stopScan();                                       // discovery stops while pairing (BlueZ pairs more reliably without it)
      const me = v;
      sys.pair(d, step => { me.st[d.id] = step === 'connect' ? 'connecting' : 'pairing'; rr(me); }, ok => {
        if (ok) { delete me.st[d.id]; me.found = me.found.filter(x => x.id !== d.id); if (me.focus === 'f:' + d.id) me.focus = 'p:' + d.id; toastLinked(d); }
        else { me.st[d.id] = 'failed'; ctx.toast(t('bt_failToast')); }
        rr(me);
      });
    }
    /* a controller says it becomes the next player; anything else says where it connected */
    const toastLinked = d => ctx.toast(d.type === 'gamepad' ? t('bt_padToast') : t('conn') + ' ' + d.n, d.type === 'gamepad' ? 3000 : 1600);
    function connectPaired(d) {
      const me = v; me.st[d.id] = 'connecting';
      sys.connect(d.id, ok => { delete me.st[d.id]; if (ok) toastLinked(d); rr(me); });
    }

    /* ---------- sheet over the panel: Connect/Disconnect and Forget; Forget asks first ---------- */
    function showSheet() { renderSheet(); ov.classList.add('on'); }
    function hideSheet() { if (v) v.sheet = null; ov.classList.remove('on'); }
    function renderSheet() {
      const s = v.sheet, d = s.d, row = (l, i) => `<div class="opt${i === s.i ? ' sel' : ''}"><span class="l">${l}</span></div>`;
      if (s.confirm) {                                  // every confirmation: the action on top, Cancel below with the focus
        ov.querySelector('.sheet').innerHTML = `<div class="sbody"><h2>${t('bt_forget')}: ${esc(d.n)}</h2><div class="sub">${t('bt_forgetAsk')}</div>` + row(t('bt_forget'), 0) + row(t('no'), 1) + '</div>';
        return;
      }
      const sub = typeName(d) + (d.conn ? ' · ' + t('connected') : '');
      ov.querySelector('.sheet').innerHTML = `<div class="cover btcover">${ICON[d.type]}</div><div class="sbody"><h2>${esc(d.n)}</h2><div class="sub">${sub}</div>` +
        row(t(d.conn ? 'bt_disconnect' : 'bt_connect'), 0) + row(t('bt_forget'), 1) + (d.type === 'gamepad' ? `<p class="note">${t('bt_padNote')}</p>` : '') + '</div>';
    }
    function sheetKey(k) {
      const s = v.sheet, d = s.d;
      if (k === 'U' || k === 'D') s.i = 1 - s.i;         // two options: up and down swap
      else if (k === 'B') { if (s.confirm) { s.confirm = false; s.i = 1; } else { hideSheet(); return; } }
      else if (k === 'A') {
        if (s.confirm) {
          if (s.i === 1) { s.confirm = false; s.i = 1; }
          else { sys.forget(d.id); hideSheet(); ctx.toast(t('bt_forgotten')); return; }
        } else if (s.i === 1) { s.confirm = true; s.i = 1; }   // Forget: confirmation opens with Cancel focused
        else { hideSheet(); if (d.conn) { sys.disconnect(d.id); ctx.toast(t('disc') + ' ' + d.n); } else connectPaired(d); return; }
      } else return;
      renderSheet();
    }

    /* input while the panel is open; returns 'exit' when B leaves the panel */
    function key(k) {
      if (!v) return 'exit';
      if (v.sheet) { sheetKey(k); return; }
      if (k === 'B') { close(); return 'exit'; }
      const { f, i, row } = cur();
      if (k === 'U') v.focus = f[(i + f.length - 1) % f.length].k;
      else if (k === 'D') v.focus = f[(i + 1) % f.length].k;
      else if (k === 'A') {
        if (row.k === 'power') { if (sys.state.on) { stopScan(); v.found = []; v.done = false; v.st = {}; } sys.power(!sys.state.on); }
        else if (row.k === 'scan') { if (v.scanning) stopScan(); else startScan(); }
        else if (row.paired) { if (v.st[row.d.id] !== 'connecting') { v.sheet = { d: row.d, i: 0, confirm: false }; showSheet(); } }
        else pairFound(row.d);
      }
    }

    /* review states, frozen (no timers), for the ruler: &tela=bt-<state> */
    function demo(name, sub) {
      v = fresh(sub);
      const near = id => Object.assign({}, sys.nearby.find(d => d.id === id));
      const paired = (id, conn) => { const d = near(id); delete d.at; delete d.fail; d.conn = false; sys.devices.push(d); if (conn) sys.link(d); return d; };
      if (name === 'bt-off') sys.power(false);
      else if (name === 'bt-actions' || name === 'bt-forget') { v.focus = 'p:aa01'; v.sheet = { d: sys.devices[0], i: name === 'bt-forget' ? 1 : 0, confirm: name === 'bt-forget' }; showSheet(); }
      else if (name === 'bt-scan') { v.scanning = true; v.left = 9; v.found = ['bb01', 'bb02', 'bb03'].map(near); v.focus = 'scan'; }
      else if (['bt-found', 'bt-pairing', 'bt-failed'].includes(name)) {
        v.done = true; v.found = sys.nearby.map(d => near(d.id));
        if (name === 'bt-found') v.focus = 'f:bb03';
        if (name === 'bt-pairing') { v.st.bb03 = 'pairing'; v.focus = 'f:bb03'; }
        if (name === 'bt-failed') { v.st.bb01 = 'failed'; v.focus = 'f:bb01'; }
      } else if (name === 'bt-connected') { v.done = true; v.found = ['bb01', 'bb02', 'bb04', 'bb05'].map(near); paired('bb03', true); v.focus = 'p:bb03'; }
      else if (name === 'bt-pad' || name === 'bt-pad-sheet') {
        v.done = true; v.found = ['bb01', 'bb03', 'bb04', 'bb05'].map(near); const d = paired('bb02', true); v.focus = 'p:bb02';
        if (name === 'bt-pad') ctx.toast(t('bt_padToast'), 3600000); else { v.sheet = { d, i: 0, confirm: false }; showSheet(); }
      }
    }

    return { panel, preview, key, connected, demo };
  };
})();
