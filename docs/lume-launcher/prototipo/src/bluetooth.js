/* lume-launcher · Bluetooth panel in Settings (launcher-adjustments 7.1, P-67). Prototype only.
   Talks to the device only through Lume.system.bt (simulated here). Controller only:
   ▲▼ move, A acts, B leaves (and stops a running search).
   Panel rows: the on/off switch; "Pair headphones" and "Pair controller" (pair mode: the search starts by itself and
   pairs, trusts and connects the FIRST device of that type in pairing mode, no list picking; the other type is
   ignored); "Paired" (A opens Connect or Disconnect, and Forget, which asks first); "Search for devices" (15 s,
   started by itself when the panel opens or Bluetooth turns on; A stops or restarts it); "Found", headphones first
   (A = pair, trust and connect in one go); "Forget all devices" at the end (asks first).
   Turning Bluetooth on reconnects the last headphones and the paired controllers ("Reconnecting…" on their rows);
   pairings are kept on the card (task 7.4).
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
  const PAIR = { audio: 'bt_pairAudio', gamepad: 'bt_pairPad' };

  Lume.btPanel = function (ctx) {
    const sys = Lume.system.bt, t = ctx.t, esc = ctx.esc;
    const ov = document.createElement('div');
    ov.className = 'overlay'; ov.id = 'o-bt'; ov.innerHTML = '<div class="sheet"></div>';
    ctx.stage.appendChild(ov);
    let v = null;                                       // view state of the open panel (null = closed)
    let rcStop = null;                                  // the running reconnect (a system job: it outlives the panel)

    /* st: per-device pairing state of the found list; rc: paired devices being reconnected; pm: pair mode (sheet) */
    const fresh = sub => ({ sub, focus: 'power', last: 0, scanning: false, left: 0, done: false, found: [], st: {}, rc: {}, stop: null, sheet: null, pm: null });
    /* redraw from a timer callback; me = the view that started it (a callback of a closed panel changes nothing on screen) */
    const rr = me => { if (me !== v) return; if (ctx.isOpen()) ctx.rerender(); else close(); };
    function stopScan() { if (v && v.stop) { v.stop(); v.stop = null; } if (v && v.scanning) { v.scanning = false; v.done = true; } }
    function stopPm() { if (v && v.pm) { const p = v.pm; if (p.stop) { p.stop(); p.stop = null; } p.phase = 'cancel'; v.pm = null; } }
    function close() { stopScan(); stopPm(); hideSheet(); v = null; }
    const typeName = d => t('bt_' + d.type);
    const connected = () => sys.state.on && sys.devices.some(d => d.conn);

    function rows() {
      const r = [{ k: 'power' }];
      if (!sys.state.on) return r;
      r.push({ k: 'pair:audio', type: 'audio' }, { k: 'pair:gamepad', type: 'gamepad' });
      if (sys.devices.length) { r.push({ lab: t('bt_paired') }); sys.devices.forEach(d => r.push({ k: 'p:' + d.id, d, paired: true })); }
      r.push({ k: 'scan' });
      if (v.scanning || v.done || v.found.length) {
        r.push({ lab: t('bt_found') });
        const f = v.found.slice().sort((a, b) => ORDER[a.type] - ORDER[b.type]);   // stable: discovery order inside each type
        if (f.length) f.forEach(d => r.push({ k: 'f:' + d.id, d })); else r.push({ empty: t(v.scanning ? 'bt_wait' : 'bt_none') });
      }
      if (sys.devices.length) r.push({ k: 'forgetAll' });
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
      if (row.paired && v.rc[d.id]) return t('bt_reconnecting');
      if (s === 'pairing') return t('bt_pairing');
      if (s === 'connecting') return t('bt_connecting');
      if (s === 'failed') return t('bt_failed');
      return row.paired && d.conn ? t('connected') : '';
    }
    function note(row) {
      if (row.k === 'power') return t(sys.state.on ? 'bt_onNote' : 'bt_offNote');
      if (row.type) return t(row.type === 'audio' ? 'bt_pairAudioNote' : 'bt_pairPadNote');
      if (row.k === 'forgetAll') return t('bt_forgetAllNote');
      if (row.k === 'scan') return v.scanning ? t('bt_stopNote') : t('bt_scanNote');
      const d = row.d;
      if (row.paired && v.rc[d.id]) return t('bt_reconnectNote');
      if (v.st[d.id] === 'failed') return t('bt_failNote');
      if (d.type === 'gamepad') return t('bt_padNote');
      if (d.type === 'audio') return t('bt_audioNote');
      return '';
    }

    /* the panel column; called by the engine on every redraw while the panel is open */
    function panel(sub) {
      if (!v || v.sub !== sub) {
        if (v) close();
        v = fresh(sub);
        if (sys.state.on) {                             // (b) opening the panel starts the 15 s search by itself
          const me = v;
          setTimeout(() => { if (me === v && !me.scanning && !me.done && !me.pm && sys.state.on) { startScan(); rr(me); } }, 0);
        }
      }
      const { row: fr } = cur();
      const h = rows().map(r => {
        if (r.lab) return `<div class="btlab">${r.lab}</div>`;
        if (r.empty) return `<div class="btempty">${r.empty}</div>`;
        const sel = r.k === fr.k ? ' sel' : '';
        if (r.k === 'power') return `<div class="row btr${sel}"><span>${t('bt')}</span><span class="st">${t(sys.state.on ? 'on' : 'off')}</span></div>`;
        if (r.type) return `<div class="row btr btd btpair${sel}" data-k="${r.k}"><span class="bti">${ICON[r.type]}</span><span class="btn">${t(PAIR[r.type])}</span></div>`;
        if (r.k === 'forgetAll') return `<div class="row btr btall${sel}" data-k="forgetAll"><span class="btn">${t('bt_forgetAll')}</span></div>`;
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
    /* (c) Bluetooth turned on: the last headphones and the paired controllers reconnect by themselves */
    function startReconnect() {
      const me = v;
      if (rcStop) rcStop();
      rcStop = sys.reconnect(ids => ids.forEach(id => { me.rc[id] = true; }), (id, ok) => {
        delete me.rc[id];
        const d = sys.devices.find(x => x.id === id);
        if (ok && d && me === v) toastLinked(d);
        rr(me);
      });
    }
    function power() {
      if (sys.state.on) {
        stopScan(); if (rcStop) { rcStop(); rcStop = null; }
        v.found = []; v.done = false; v.st = {}; v.rc = {}; sys.power(false);
      } else { sys.power(true); startReconnect(); startScan(); }   // on again: reconnect, and the search starts by itself
    }

    /* (a) pair mode: search by itself, the first device of that type found is paired, trusted and connected */
    function startPm(type) {
      stopScan(); stopPm();                             // the panel's search stops: one discovery at a time
      const me = v, p = { type, phase: 'search', left: sys.state.SCAN_S, i: 0, d: null, stop: null };
      v.pm = p; v.sheet = null;
      const live = () => me === v && me.pm === p;
      const draw = () => { if (!live()) return; if (ctx.isOpen()) renderSheet(); else close(); };
      const halt = () => { if (p.stop) { p.stop(); p.stop = null; } };
      p.stop = sys.scan(d => {
        if (p.phase !== 'search' || d.type !== type) return;             // a device of the other type is ignored
        p.phase = 'pair'; p.d = d; queueMicrotask(halt);
        sys.pair(d, step => { if (p.phase === 'cancel') return; p.phase = step === 'connect' ? 'connect' : 'pair'; draw(); }, ok => {
          if (p.phase === 'cancel') { if (ok) sys.forget(d.id); rr(me); return; }   // cancelled while pairing: undo
          if (!live()) return;
          if (ok) { me.pm = null; hideSheet(); me.found = me.found.filter(x => x.id !== d.id); me.focus = 'p:' + d.id; toastLinked(d); rr(me); }
          else { p.phase = 'failPair'; p.i = 0; draw(); }
        });
      }, left => { if (p.phase === 'search') { p.left = left; draw(); } }, () => {
        p.stop = null;
        if (p.phase === 'search') { p.phase = 'fail'; p.left = 0; p.i = 0; draw(); }
      });
      showSheet();
    }
    function pmKey(k) {
      const p = v.pm, fail = p.phase === 'fail' || p.phase === 'failPair';
      if (k === 'B') { stopPm(); hideSheet(); ctx.rerender(); return; }
      if ((k === 'U' || k === 'D') && fail) { p.i = 1 - p.i; renderSheet(); return; }
      if (k !== 'A') return;
      if (fail && p.i === 0) { startPm(p.type); return; }          // Try again
      stopPm(); hideSheet(); ctx.rerender();                      // Cancel
    }

    /* ---------- sheet over the panel: Connect/Disconnect and Forget; Forget asks first ---------- */
    function showSheet() { renderSheet(); ov.classList.add('on'); }
    function hideSheet() { if (v) v.sheet = null; ov.classList.remove('on'); }
    const opt = (l, i, f) => `<div class="opt${i === f ? ' sel' : ''}"><span class="l">${l}</span></div>`;
    function renderSheet() {
      const el = ov.querySelector('.sheet');
      if (v.pm) { el.innerHTML = pmSheet(v.pm); return; }
      const s = v.sheet, row = (l, i) => opt(l, i, s.i);
      if (s.all) {                                      // every confirmation: the action on top, Cancel below with the focus
        el.innerHTML = `<div class="sbody"><h2>${t('bt_forgetAll')}</h2><div class="sub">${t('bt_forgetAllAsk').replace('{n}', sys.devices.length)}</div>` +
          row(t('bt_forgetAllYes'), 0) + row(t('no'), 1) + '</div>';
        return;
      }
      const d = s.d;
      if (s.confirm) {
        el.innerHTML = `<div class="sbody"><h2>${t('bt_forget')}: ${esc(d.n)}</h2><div class="sub">${t('bt_forgetAsk')}</div>` + row(t('bt_forget'), 0) + row(t('no'), 1) + '</div>';
        return;
      }
      const sub = typeName(d) + (d.conn ? ' · ' + t('connected') : '');
      el.innerHTML = `<div class="cover btcover">${ICON[d.type]}</div><div class="sbody"><h2>${esc(d.n)}</h2><div class="sub">${sub}</div>` +
        row(t(d.conn ? 'bt_disconnect' : 'bt_connect'), 0) + row(t('bt_forget'), 1) + (d.type === 'gamepad' ? `<p class="note">${t('bt_padNote')}</p>` : '') + '</div>';
    }
    function pmSheet(p) {
      const aud = p.type === 'audio', fail = p.phase === 'fail' || p.phase === 'failPair';
      let status;
      if (p.phase === 'search') {
        const pct = Math.round((sys.state.SCAN_S - p.left) / sys.state.SCAN_S * 100);
        status = `<div class="btps"><span>${t('bt_scanning')}</span><span class="btcd">${p.left} s</span></div><div class="bar btbar"><i style="width:${pct}%"></i></div>`;
      } else if (!fail) status = `<div class="btps"><span class="btn">${esc(p.d.n)}</span><span>${t(p.phase === 'connect' ? 'bt_connecting' : 'bt_pairing')}</span></div>`;
      else status = `<div class="btps bad">${t(p.phase === 'fail' ? 'bt_pmNone' : 'bt_failNote')}</div>`;
      const opts = fail ? opt(t('bt_retry'), 0, p.i) + opt(t('no'), 1, p.i) : opt(t('no'), 0, 0);
      return `<div class="cover btcover">${ICON[p.type]}</div><div class="sbody btpm"><h2>${t(PAIR[p.type])}</h2>` +
        `<div class="btstep">${t(aud ? 'bt_pmStepAudio' : 'bt_pmStepPad')}</div><p class="note">${t(aud ? 'bt_pmHowAudio' : 'bt_pmHowPad')}</p>${status}${opts}</div>`;
    }
    function sheetKey(k) {
      if (v.pm) { pmKey(k); return; }
      const s = v.sheet, d = s.d;
      if (s.all) {                                      // Forget all: two options, Cancel starts focused
        if (k === 'U' || k === 'D') s.i = 1 - s.i;
        else if (k === 'B' || (k === 'A' && s.i === 1)) { hideSheet(); ctx.rerender(); return; }
        else if (k === 'A') { sys.forgetAll(); if (rcStop) { rcStop(); rcStop = null; } v.rc = {}; hideSheet(); v.focus = 'pair:audio'; ctx.toast(t('bt_forgotAll')); ctx.rerender(); return; }
        else return;
        renderSheet(); return;
      }
      if (k === 'U' || k === 'D') s.i = 1 - s.i;         // two options: up and down swap
      else if (k === 'B') { if (s.confirm) { s.confirm = false; s.i = 1; } else { hideSheet(); return; } }
      else if (k === 'A') {
        if (s.confirm) {
          if (s.i === 1) { s.confirm = false; s.i = 1; }
          else { sys.forget(d.id); delete v.rc[d.id]; hideSheet(); ctx.toast(t('bt_forgotten')); return; }
        } else if (s.i === 1) { s.confirm = true; s.i = 1; }   // Forget: confirmation opens with Cancel focused
        else { hideSheet(); if (d.conn) { sys.disconnect(d.id); ctx.toast(t('disc') + ' ' + d.n); } else connectPaired(d); return; }
      } else return;
      renderSheet();
    }

    /* input while the panel is open; returns 'exit' when B leaves the panel */
    function key(k) {
      if (!v) return 'exit';
      if (v.sheet || v.pm) { sheetKey(k); return; }
      if (k === 'B') { close(); return 'exit'; }
      const { f, i, row } = cur();
      if (k === 'U') v.focus = f[(i + f.length - 1) % f.length].k;
      else if (k === 'D') v.focus = f[(i + 1) % f.length].k;
      else if (k === 'A') {
        if (row.k === 'power') power();
        else if (row.type) startPm(row.type);
        else if (row.k === 'forgetAll') { v.sheet = { all: true, i: 1 }; showSheet(); }
        else if (row.k === 'scan') { if (v.scanning) stopScan(); else startScan(); }
        else if (row.paired) { if (v.st[row.d.id] !== 'connecting' && !v.rc[row.d.id]) { v.sheet = { d: row.d, i: 0, confirm: false }; showSheet(); } }
        else pairFound(row.d);
      }
    }

    /* review states, frozen (no timers), for the ruler: &tela=bt-<state> */
    function demo(name, sub) {
      v = fresh(sub);
      const near = id => Object.assign({}, sys.nearby.find(d => d.id === id));
      const paired = (id, conn) => { const d = near(id); delete d.at; delete d.fail; d.conn = false; sys.devices.push(d); if (conn) sys.link(d); return d; };
      const pm = (type, phase, extra) => { v.pm = Object.assign({ type, phase, left: sys.state.SCAN_S, i: 0, d: null, stop: null }, extra); v.focus = 'pair:' + type; showSheet(); };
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
      /* revision of 2026-12-01: (b) search on opening, (c) reconnect, (a) pair mode, (d) forget all */
      else if (name === 'bt-autoscan') { v.scanning = true; v.left = 12; v.found = ['bb01', 'bb02'].map(near); }   // just opened, 3 s in
      else if (name === 'bt-reconnect') {               // Bluetooth just turned on: both paired devices reconnecting, search started
        sys.devices.forEach(d => { d.conn = false; }); sys.devices.forEach(d => { v.rc[d.id] = true; });
        v.scanning = true; v.left = 14; v.focus = 'p:aa01';
      }
      else if (name === 'bt-pair-phones') pm('audio', 'search', { left: 11 });
      else if (name === 'bt-pair-pad') pm('gamepad', 'search', { left: 13 });
      else if (name === 'bt-pair-pairing') pm('audio', 'pair', { d: near('bb03') });
      else if (name === 'bt-pair-fail') pm('audio', 'fail', { left: 0 });
      else if (name === 'bt-pair-fail-pad') pm('gamepad', 'fail', { left: 0 });
      else if (name === 'bt-full' || name === 'bt-forget-all') {   // worst case: 3 paired, search near its end with 4 found
        paired('bb02', true); v.scanning = true; v.left = 4; v.found = ['bb01', 'bb03', 'bb04', 'bb05'].map(near); v.focus = 'forgetAll';
        if (name === 'bt-forget-all') { v.sheet = { all: true, i: 1 }; showSheet(); }
      }
    }

    return { panel, preview, key, connected, demo };
  };
})();
