/* lume-launcher · Wi-Fi panel in Settings and the password keyboard (launcher-adjustments 6.1, P-66).
   Controller only: d-pad, A, B, X, Y, L1/R1, Start, Select. Talks to the system only through Lume.system.wifi.
   The engine creates it with Lume.wifiUi(ctx) and hands it the Settings keys while the Wi-Fi panel is open.
   States: no adapter, off, scanning, list, connecting, wrong password, connected.
   Revision of 2026-12-01 (easier setup, start over): add a network from a file on the card, WPS push button,
   "Forget all networks", password visible while typing (Select hides it), a USB/Bluetooth keyboard types too.
   Review screens: ?tela=wifi|wifi-off|wifi-scan|wifi-list|wifi-kb|wifi-kb-upper|wifi-kb-sym|wifi-kb-show|
   wifi-kb-hide|wifi-connecting|wifi-wrong|wifi-connected|wifi-saved|wifi-forget|wifi-noadapter|
   wifi-add|wifi-card|wifi-card-err|wifi-card-added|wifi-wps|wifi-wps-fail|wifi-wps-refused|
   wifi-forget-all-row|wifi-forget-all (see design-das-telas.md). */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});

  /* signal: four bars, the unlit ones at low opacity; lock: a padlock. Both in currentColor. */
  const sigSvg = q => '<svg class="wsig" viewBox="0 0 20 16" aria-hidden="true">' +
    [4, 7, 10, 13].map((h, i) => `<rect x="${1 + i * 5}" y="${15 - h}" width="3" height="${h}" rx=".8" fill="currentColor"${i < q ? '' : ' class="off"'}/>`).join('') + '</svg>';
  const LOCK = '<svg class="wlock" viewBox="0 0 12 14" aria-hidden="true"><path d="M3.3 6.2V4.6a2.7 2.7 0 0 1 5.4 0v1.6" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="1" y="6" width="10" height="7.4" rx="1.6" fill="currentColor"/></svg>';

  /* keyboard layers: lower case (upper case with shift), symbols; the last row is the same in both.
     All 95 printable ASCII characters are reachable (WPA passphrases are 8 to 63 of them). */
  const ROWS_ABC = ['1234567890', 'qwertyuiop', 'asdfghjkl', 'zxcvbnm'].map(r => r.split(''));
  const ROWS_SYM = ['1234567890', '!@#$%^&*()~', '-_=+[]{}\\|`', ';:\'",.<>/?'].map(r => r.split(''));
  const LAST = ['shift', 'sym', 'space', 'back', 'ok'];
  const PASS_MIN = 8, PASS_MAX = 63, SHOW_TAIL = 22;
  const CARD_DIR = 'ROMS/system/network/';

  Lume.wifiUi = function (c) {
    /* c: { t, esc, hints, toast, S, env, $, stage, redraw } */
    const t = c.t, esc = c.esc, sys = Lume.system.wifi;
    const W = { i: 0, fid: 'toggle', list: [], scanned: false, scanning: false, connecting: null, sheet: null, kb: null, scroll: 0, held: null, wps: null, cardErr: null };

    /* overlays of their own (the shared #o-kb and #o-menu stay untouched) */
    const kbEl = document.createElement('div'); kbEl.id = 'o-wkb';
    const shEl = document.createElement('div'); shEl.id = 'o-wsheet'; shEl.className = 'overlay'; shEl.innerHTML = '<div class="sheet"></div>';
    c.stage.insertBefore(kbEl, c.$('#o-menu')); c.stage.insertBefore(shEl, c.$('#o-menu'));

    const adapter = () => !!c.env.wifi;
    const sync = () => { const st = sys.status(); c.S.wifiConn = adapter() && st.on && st.conn ? 0 : -1; };   // the Dock status icon
    sync();

    /* ---------------------------------------------------------------- focusable items of the panel */
    function items() {
      const st = sys.status(), out = [{ id: 'toggle', k: 'toggle' }];
      if (!st.on) return out;
      const cur = W.connecting || st.conn;
      if (cur) out.push({ id: 'cur', k: 'cur', ssid: cur });
      sys.saved().filter(n => n.ssid !== cur).forEach(n => out.push({ id: 's:' + n.ssid, k: 'saved', n }));
      W.list.filter(n => !n.saved && n.ssid !== cur).forEach(n => out.push({ id: 'n:' + n.ssid, k: 'near', n }));
      out.push({ id: 'scan', k: 'scan' });
      out.push({ id: 'wps', k: 'wps' }, { id: 'card', k: 'card' });                // "Adicionar rede": WPS and the card file
      if (sys.saved().length) out.push({ id: 'forgetAll', k: 'forgetAll' });          // start over; only with something to forget
      return out;
    }
    function focusFix(list) {                        // keep the focus on the same item when the list changes under it
      const j = list.findIndex(x => x.id === W.fid);
      W.i = j >= 0 ? j : Math.max(0, Math.min(W.i, list.length - 1)); W.fid = list[W.i].id;
    }
    const sigOf = ssid => { const n = W.list.find(x => x.ssid === ssid) || sys.saved().find(x => x.ssid === ssid); return n ? n.sig : 0; };

    /* ---------------------------------------------------------------- panel (i < 0: preview, nothing focused) */
    function panel(preview) {
      const head = `<h3>${t('wifi')}</h3>`;
      if (!adapter()) return `<div class="wpanel">${head}<div class="row"><span>${t('wNoAd')}</span></div><p class="note">${t('wNoAdNote')}</p></div>`;
      const st = sys.status(), list = items(); focusFix(list);
      const sel = it => !preview && list[W.i] === it ? ' sel' : '';
      const row = (it, l, r, cls) => `<div class="row wrow${cls ? ' ' + cls : ''}${sel(it)}"><span class="wn">${l}</span><span class="wr">${r}</span></div>`;
      let h = '', sec = '';
      const section = (key, label) => { if (sec !== key) { sec = key; h += `<div class="wsec">${label}</div>`; } };
      list.forEach(it => {
        if (it.k === 'toggle') h += row(it, t('wifi'), `<span class="wsw${st.on ? ' on' : ''}"><i></i></span>${t(st.on ? 'on' : 'off')}`);
        else if (it.k === 'cur') {
          section('cur', W.connecting ? t('wConnecting') : t('connected'));
          const line2 = 'IP ' + (W.connecting ? '—' : st.ip);   // the section label already says "Conectando…"
          h += `<div class="wcur${sel(it)}"><div class="row wrow"><span class="wn"><b>${esc(it.ssid)}</b></span><span class="wr">${sigSvg(sigOf(it.ssid))}</span></div><div class="wl2">${line2}</div></div>`;
        } else if (it.k === 'saved') {
          section('saved', t('wSaved'));
          h += row(it, esc(it.n.ssid), it.n.sig ? (it.n.lock ? LOCK : '') + sigSvg(it.n.sig) : `<span class="wout">${t('wOut')}</span>`);
        } else if (it.k === 'near') {
          section('near', t('netq'));
          h += row(it, esc(it.n.ssid), (it.n.lock ? LOCK : '') + sigSvg(it.n.sig));
        } else if (it.k === 'scan') {
          if (sec !== 'near' && (W.scanning || W.scanned)) {   // no nearby network to list: say why
            section('near', t('netq'));
            h += `<div class="row wrow wmsg"><span class="wn">${W.scanning ? t('wScanning') : t('wNone')}</span></div>`;
          }
          if (!preview) h += row(it, t('wScan'), W.scanning ? `<span class="st">${t('wScanning')}</span>` : '', 'act');
        } else if (preview) return;                  // the add and forget-all rows only inside the panel
        else if (it.k === 'wps' || it.k === 'card') { section('add', t('wifi_add')); h += row(it, t(it.k === 'wps' ? 'wifi_wps' : 'wifi_card'), '', 'act'); }
        else if (it.k === 'forgetAll') { sec = 'end'; h += row(it, t('wifi_forgetAll'), '', 'act wgap'); }
      });
      if (!st.on) h += `<p class="note">${t('wOffNote')}</p>`;
      if (preview) h += `<p class="note">${t('open')}</p>`;
      if (!preview) queueMicrotask(keepInView);
      return `<div class="wpanel">${head}<div class="wbody">${h}</div></div>`;
    }
    function keepInView() {                          // the panel body scrolls (overflow hidden) so the focused row stays visible
      const b = c.$('#s-set .wbody'), s = b && b.querySelector('.sel'); if (!b) return;
      b.scrollTop = W.scroll;
      if (!s || W.i === 0) { b.scrollTop = W.scroll = 0; return; }
      const k = b.getBoundingClientRect().height / b.offsetHeight || 1, pad = 4;
      const top = (s.getBoundingClientRect().top - b.getBoundingClientRect().top) / k + b.scrollTop, bot = top + s.getBoundingClientRect().height / k;
      if (bot > b.scrollTop + b.clientHeight - pad) b.scrollTop = bot - b.clientHeight + pad;
      else if (top < b.scrollTop + pad) b.scrollTop = Math.max(0, top - pad);
      W.scroll = b.scrollTop;
    }

    /* ---------------------------------------------------------------- actions (asynchronous, as on the device) */
    const later = fn => { if (W.held) W.held = fn; else fn(); };   // review screens hold the pending call until the first key
    function scan() {
      if (W.scanning) return;
      W.scanning = true;
      later(() => sys.scan(list => { W.scanning = false; W.scanned = true; W.list = list; autoConnect(); c.redraw(); }));
    }
    function autoConnect() {                         // Wi-Fi turned on, nothing connected: a saved network in range connects by itself
      const st = sys.status(); if (!st.on || st.conn || W.connecting) return;
      const n = sys.saved().filter(x => x.sig > 0).sort((a, b) => b.sig - a.sig)[0];
      if (n) connect(n.ssid, null);
    }
    function connect(ssid, pass) {
      W.connecting = ssid; W.fid = 'cur'; sync();
      later(() => sys.connect(ssid, pass, res => {
        W.connecting = null; sync();
        if (res !== 'ok') W.fid = (sys.saved().some(x => x.ssid === ssid) ? 's:' : 'n:') + ssid;   // focus back on that network
        if (res === 'ok') c.toast(t('conn') + ' ' + ssid);
        else if (res === 'auth') { W.sheet = { kind: 'wrong', ssid, pass, i: 1 }; renderSheet(); }
        else c.toast(ssid + ': ' + t('wOut'));
        c.redraw();
      }));
    }
    function setOn(on) {
      sys.setOn(on); W.connecting = null; sync();
      if (on) { scan(); importCard(false); } else { stopWps(); W.list = []; W.scanned = false; W.scanning = false; }
    }

    /* Add from the card: lume-netd reads every *.txt of ROMS/system/network/ (when the panel opens, when Wi-Fi
       turns on, or on "Ler o cartão agora"); each good file becomes a saved network and leaves the card. The
       newest network in range connects (even over the current one: the user asked for it by writing the file). */
    function importCard(manual) {
      sys.importCard(r => {
        W.cardErr = r.errors[0] || null;
        const onCard = W.sheet && W.sheet.kind === 'card';
        if (r.added.length) {
          const last = r.added[r.added.length - 1];
          W.list.forEach(n => { if (r.added.includes(n.ssid)) n.saved = true; });
          if (onCard && !W.cardErr) { W.sheet = null; renderSheet(); }
          c.toast(t('wifi_cardAdded').replace('{s}', last));
          const st = sys.status(), n = sys.saved().find(x => x.ssid === last);
          if (st.on && n && n.sig > 0 && st.conn !== last && !W.connecting) connect(last, null);
          else W.fid = 's:' + last;
        } else if (r.errors.length) c.toast(t('wifi_cardBad'));
        else if (manual) c.toast(t('wifi_cardNone'));
        if (W.sheet && W.sheet.kind === 'card') renderSheet();
        c.redraw();
      });
    }

    /* WPS push button: a countdown sheet (the router's window is 2 min); success = connected toast;
       timeout or refusal = a sheet that says why, with "Tentar de novo" on top and Cancelar focused */
    function startWps(left) {
      stopWps();
      const total = sys.wpsSeconds();
      W.wps = { left: left == null ? total : left, total };
      W.sheet = { kind: 'wps', i: 0 }; renderSheet();
      W.wps.tick = setInterval(() => { if (!W.wps) return; W.wps.left = Math.max(0, W.wps.left - 1); if (W.sheet && W.sheet.kind === 'wps') renderSheet(); }, 1000);
      W.wps.cancel = sys.wps((res, ssid) => {
        stopWps();
        if (res === 'ok') { W.sheet = null; renderSheet(); sync(); W.fid = 'cur'; W.list.forEach(n => { if (n.ssid === ssid) n.saved = true; }); c.toast(t('conn') + ' ' + ssid); }
        else { W.sheet = { kind: 'wpsFail', why: res, i: 1 }; renderSheet(); }
        c.redraw();
      });
    }
    function stopWps() { if (!W.wps) return; clearInterval(W.wps.tick); if (W.wps.cancel) W.wps.cancel(); W.wps = null; }

    /* ---------------------------------------------------------------- sheets: actions, confirmations, WPS, card */
    function renderSheet() {
      const sh = W.sheet, box = shEl.querySelector('.sheet');
      if (!sh) { shEl.classList.remove('on'); return; }
      const st = sys.status(), n = sys.saved().find(x => x.ssid === sh.ssid);
      let title = esc(sh.ssid || ''), sub, extra = '';
      if (sh.kind === 'cur') { sub = t('connected') + ' · IP ' + st.ip; sh.opts = [['disc', t('wDisconnect')], ['forget', t('wForget')]]; }
      else if (sh.kind === 'saved') { sub = t('wSavedTag') + ' · ' + (n && n.sig ? t(n.lock ? 'wSecured' : 'wOpenNet') : t('wOut')); sh.opts = [['conn', t('wConnect')], ['forget', t('wForget')]]; }
      else if (sh.kind === 'forget') { title = t('wForgetQ') + ' ' + esc(sh.ssid); sub = t('wForgetAsk'); sh.opts = [['yes', t('wForget')], ['no', t('no')]]; }   // affirmative on top, Cancelar focused
      else if (sh.kind === 'forgetAll') { title = t('wifi_forgetAllQ'); sub = t('wifi_forgetAllAsk').replace('{n}', sys.saved().length); sh.opts = [['yesAll', t('wifi_forgetAllYes')], ['no', t('no')]]; }
      else if (sh.kind === 'wps') {
        const w = W.wps || { left: 0, total: 1 };
        title = t('wifi_wpsTitle'); sub = t('wifi_wpsHow');
        extra = `<div class="wwps"><span>${t('wifi_wpsWait')}</span><span class="wcnt">${w.left} s</span></div><div class="wbar"><i style="width:${((w.total - w.left) / w.total * 100).toFixed(1)}%"></i></div>`;
        sh.opts = [['wpsStop', t('no')]];
      } else if (sh.kind === 'wpsFail') { title = t('wifi_wpsFail'); sub = t(sh.why === 'refused' ? 'wifi_wpsRefused' : 'wifi_wpsTimeout'); sh.opts = [['wpsRetry', t('wRetry')], ['no', t('no')]]; }
      else if (sh.kind === 'card') {
        title = t('wifi_cardTitle'); sub = t('wifi_cardHow');
        extra = `<div class="wcode">${CARD_DIR}</div><div class="sub">${t('wifi_cardLines')}</div>` +
          `<div class="wcode">${t('wifi_cardKName')} = ${t('wifi_cardVName')}<br>${t('wifi_cardKPass')} = ${t('wifi_cardVPass')}</div>` +
          `<p class="wnote">${t('wifi_cardNote')}</p>` +
          (W.cardErr ? `<p class="werr">${esc(W.cardErr.file)}: ${t(W.cardErr.reason === 'name' ? 'wifi_errName' : 'wifi_errPass')}</p>` : '');
        sh.opts = [['read', t('wifi_cardRead')], ['close', t('wifi_close')]];
      }
      else { title = t('wWrong'); sub = t('wWrongAsk') + ' ' + esc(sh.ssid) + '.'; sh.opts = [['retry', t('wRetry')], ['no', t('no')]]; }
      box.classList.toggle('nar', sh.kind === 'cur' || sh.kind === 'saved');
      box.innerHTML = `<div class="sbody${sh.kind === 'card' ? ' wcard' : ''}"><h2>${title}</h2><div class="sub">${sub}</div>${extra}` +
        sh.opts.map((o, i) => `<div class="opt${i === sh.i ? ' sel' : ''}"><span class="l">${o[1]}</span></div>`).join('') + '</div>';
      shEl.classList.add('on');
    }
    function sheetKey(k) {                           // only up/down move the focus (D8); B closes
      const sh = W.sheet;
      if (k === 'U' || k === 'D') { sh.i = (sh.i + (k === 'D' ? 1 : sh.opts.length - 1)) % sh.opts.length; renderSheet(); return; }
      if (k === 'B') { if (sh.kind === 'wps') stopWps(); W.sheet = null; renderSheet(); return; }
      if (k !== 'A') return;
      const o = sh.opts[sh.i][0];
      if (o === 'read') { importCard(true); return; }   // the card sheet stays open until a network is added
      W.sheet = null; renderSheet();
      if (o === 'disc') { sys.disconnect(); sync(); c.toast(t('disc') + ' ' + sh.ssid); }
      else if (o === 'conn') connect(sh.ssid, null);
      else if (o === 'forget') { W.sheet = { kind: 'forget', ssid: sh.ssid, i: 1 }; renderSheet(); }
      else if (o === 'yes') { sys.forget(sh.ssid); sync(); c.toast(t('wForgot')); }
      else if (o === 'yesAll') { sys.forgetAll(); W.connecting = null; W.list.forEach(x => { x.saved = false; }); sync(); W.fid = 'toggle'; c.toast(t('wifi_forgotAll')); }
      else if (o === 'retry') openKb(sh.ssid, sh.pass);
      else if (o === 'wpsStop') stopWps();
      else if (o === 'wpsRetry') startWps();
    }

    /* ---------------------------------------------------------------- password keyboard (full screen; visible while typing, Select hides it) */
    function openKb(ssid, text) { W.kb = { ssid, text: text || '', r: 1, c: 0, up: false, sym: false, show: true }; renderKb(); kbEl.classList.add('on'); }
    function closeKb() { W.kb = null; kbEl.classList.remove('on'); }
    const kbRows = () => [...(W.kb.sym ? ROWS_SYM : ROWS_ABC), LAST];
    const keyLabel = k => {
      const kb = W.kb;
      if (k === 'shift') return '⇧'; if (k === 'sym') return kb.sym ? 'ABC' : '#+=';
      if (k === 'space') return t('keySpace'); if (k === 'back') return '⌫'; if (k === 'ok') return 'OK';
      return kb.up && !kb.sym ? k.toUpperCase() : k;
    };
    function renderKb() {
      const kb = W.kb, n = kb.text.length, rows = kbRows();
      const shown = kb.show ? kb.text : '•'.repeat(n), tail = shown.length > SHOW_TAIL ? '…' + shown.slice(-SHOW_TAIL) : shown;
      kbEl.innerHTML = `<div class="wkh"><span>${t('wPass')}</span><b>${esc(kb.ssid)}</b>${LOCK}</div>` +
        `<div class="kq${kb.show ? ' shown' : ''}"><span class="kt">${esc(tail)}<i class="cur"></i></span><span class="kc">${n} / ${PASS_MAX}${n < PASS_MIN ? ' · ' + t('wMin') : ''}</span></div>` +
        `<div class="wkn"><b>Select</b> ${t(kb.show ? 'wifi_hide' : 'wifi_show')} · ${t('wifi_kbNote')}</div><div class="kk">` +
        rows.map((row, r) => `<div class="kr">${row.map((k, ci) => {
          const w = k.length > 1, on = (k === 'shift' && kb.up) || (k === 'sym' && kb.sym), dis = (k === 'ok' && n < PASS_MIN) || (k === 'shift' && kb.sym);
          return `<span class="key${w ? ' w' : ''}${k === 'space' ? ' sp' : ''}${on ? ' on' : ''}${dis ? ' dis' : ''}${r === kb.r && ci === kb.c ? ' sel' : ''}">${esc(keyLabel(k))}</span>`;
        }).join('')}</div>`).join('') + '</div><div class="hints"></div>';
      c.hints(kbEl.querySelector('.hints'), [['A', t('wType')], ['B', n ? t('wDel') : t('back')], ['Y', 'Aa'], ['X', '#+='], ['Start', 'OK']]);   // Select (hide/show) sits in the note above the keys: six chips do not fit in pt and es
    }
    const kbType = ch => { if (W.kb.text.length < PASS_MAX) W.kb.text += ch; };
    function kbOk() { const kb = W.kb; if (kb.text.length < PASS_MIN) return; closeKb(); connect(kb.ssid, kb.text); }
    function kbKey(k) {
      const kb = W.kb, rows = kbRows();
      const move = dr => {                           // rows have different lengths: keep the relative position
        const from = rows[kb.r].length - 1; kb.r = Math.max(0, Math.min(rows.length - 1, kb.r + dr));
        kb.c = from ? Math.round(kb.c / from * (rows[kb.r].length - 1)) : 0;
      };
      if (k === 'L') kb.c = (kb.c + rows[kb.r].length - 1) % rows[kb.r].length;
      else if (k === 'R') kb.c = (kb.c + 1) % rows[kb.r].length;
      else if (k === 'U') move(-1);
      else if (k === 'D') move(1);
      else if (k === 'Y') { if (!kb.sym) kb.up = !kb.up; }
      else if (k === 'X') { kb.sym = !kb.sym; kb.c = Math.min(kb.c, kbRows()[kb.r].length - 1); }
      else if (k === 'SE') kb.show = !kb.show;      // visible by default; Select hides it (someone looking over the shoulder)
      else if (k === 'ST') return kbOk();
      else if (k === 'B') { if (kb.text) kb.text = kb.text.slice(0, -1); else return closeKb(); }
      else if (k === 'A') {
        const key = rows[kb.r][kb.c];
        if (key === 'ok') return kbOk();
        if (key === 'back') kb.text = kb.text.slice(0, -1);
        else if (key === 'space') kbType(' ');
        else if (key === 'shift') { if (!kb.sym) kb.up = !kb.up; }
        else if (key === 'sym') { kb.sym = !kb.sym; }
        else kbType(keyLabel(key));
      }
      renderKb();
    }
    /* physical keyboard: on the device a USB or Bluetooth keyboard types straight into the password (Enter = OK,
       Esc = back, Backspace = erase). In the prototype the PC keyboard plays it: printable keys type, F6 = Start,
       F7 = Select (Enter and Esc stay A and B of the prototype). Capture phase, so it runs before the engine's
       listener maps letters to buttons. */
    addEventListener('keydown', e => {
      if (!W.kb || c.S.fnm || c.S.screen !== 'set') return;
      let used = true;
      if (e.key.length === 1 && e.key >= ' ' && e.key <= '~') kbType(e.key);
      else if (e.key === 'Backspace') W.kb.text = W.kb.text.slice(0, -1);
      else if (e.key === 'F6') kbKey('ST');
      else if (e.key === 'F7') kbKey('SE');
      else used = false;
      if (!used) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (W.kb) renderKb(); c.redraw();
    }, true);

    /* ---------------------------------------------------------------- keys while the panel is open; 'exit' = back to the list */
    function key(k) {
      if (W.held) { const fn = W.held; W.held = null; fn(); }   // a review screen: the held call starts now
      if (W.kb) { kbKey(k); return; }
      if (W.sheet) { sheetKey(k); return; }
      if (k === 'B') return 'exit';
      if (!adapter()) return;
      const list = items(); focusFix(list);
      if (k === 'U' || k === 'D') { W.i = (W.i + (k === 'D' ? 1 : list.length - 1)) % list.length; W.fid = list[W.i].id; }
      else if ((k === 'L' || k === 'R') && list[W.i].k === 'toggle') setOn(k === 'R');
      else if (k === 'A') {
        const it = list[W.i];
        if (it.k === 'toggle') setOn(!sys.status().on);
        else if (it.k === 'cur') { if (!W.connecting) { W.sheet = { kind: 'cur', ssid: it.ssid, i: 0 }; renderSheet(); } }
        else if (it.k === 'saved') { W.sheet = { kind: 'saved', ssid: it.n.ssid, i: 0 }; renderSheet(); }
        else if (it.k === 'near') { if (it.n.lock) openKb(it.n.ssid, ''); else connect(it.n.ssid, null); }
        else if (it.k === 'scan') scan();
        else if (it.k === 'wps') startWps();
        else if (it.k === 'card') { W.sheet = { kind: 'card', i: 0 }; renderSheet(); }
        else if (it.k === 'forgetAll') { W.sheet = { kind: 'forgetAll', i: 1 }; renderSheet(); }   // "Esquecer todas" on top, Cancelar focused
      }
    }
    /* A on the Settings item: enter the panel (nothing to enter without an adapter); one scan on demand and
       one look at the card for network files */
    function open() {
      if (!adapter()) return false;
      W.i = 0; W.fid = 'toggle'; W.scroll = 0;
      if (sys.status().on) scan();
      importCard(false);
      return true;
    }
    function leave() { closeKb(); stopWps(); W.sheet = null; renderSheet(); }
    const hints = () => [['▲▼', t('move')], ['A', t('sel')], ['B', t('back')]];

    /* ---------------------------------------------------------------- review screens, frozen for the ruler */
    function demo(n) {
      const sim = sys.sim, scanned = () => { W.list = sim.nets.filter(x => x.sig > 0).sort((a, b) => b.sig - a.sig).map(x => ({ ssid: x.ssid, sig: x.sig, lock: x.lock, saved: !!x.saved })); W.scanned = true; };
      const focus = id => { W.fid = id; focusFix(items()); };
      const kbAt = (text, r, col) => { openKb('Cafe_5G', text); W.kb.r = r; W.kb.c = col; };
      const cardFile = () => { sim.cardFiles = [{ file: 'cafe.txt', text: 'rede = Cafe_5G\r\nsenha = cafe1234\r\n' }]; };
      W.held = null;
      if (n === 'wifi' || n === 'wifi-noadapter') { scanned(); return; }
      if (n === 'wifi-off') { sim.on = false; sim.conn = null; sync(); return; }
      if (n === 'wifi-scan') { W.list = []; W.scanned = false; W.scanning = true; W.held = () => sys.scan(list => { W.scanning = false; W.scanned = true; W.list = list; c.redraw(); }); focus('scan'); return; }
      scanned();
      if (n === 'wifi-list') focus('n:Cafe_5G');
      else if (n === 'wifi-kb') kbAt('cafe12', 1, 3);
      else if (n === 'wifi-kb-upper') { kbAt('cafe12', 1, 0); W.kb.up = true; }
      else if (n === 'wifi-kb-sym') { kbAt('cafe12', 1, 1); W.kb.sym = true; }
      else if (n === 'wifi-kb-show') kbAt('cafe12', 1, 3);                      // the default now; kept for old links
      else if (n === 'wifi-kb-hide') { kbAt('cafe12', 1, 3); W.kb.show = false; }   // after Select: dots
      else if (n === 'wifi-connecting') { sim.conn = null; W.connecting = 'Cafe_5G'; W.fid = 'cur'; sync(); W.held = () => connect('Cafe_5G', 'cafe1234'); }
      else if (n === 'wifi-wrong') { sim.conn = null; sync(); focus('n:Cafe_5G'); W.sheet = { kind: 'wrong', ssid: 'Cafe_5G', pass: 'cafe1235', i: 1 }; renderSheet(); }
      else if (n === 'wifi-connected') { const x = sim.nets[1]; x.saved = true; sim.conn = x.ssid; sync(); focus('cur'); c.toast(t('conn') + ' ' + x.ssid, 3600000); }
      else if (n === 'wifi-saved') { sim.nets[4].sig = 2; focus('s:Escritorio'); W.sheet = { kind: 'saved', ssid: 'Escritorio', i: 0 }; renderSheet(); }
      else if (n === 'wifi-forget') { focus('s:Escritorio'); W.sheet = { kind: 'forget', ssid: 'Escritorio', i: 1 }; renderSheet(); }
      /* 2026-12-01 revision */
      else if (n === 'wifi-add') focus('card');                                    // the panel scrolled to "Adicionar rede"
      else if (n === 'wifi-forget-all-row') focus('forgetAll');                    // the last row of the panel
      else if (n === 'wifi-forget-all') { focus('forgetAll'); W.sheet = { kind: 'forgetAll', i: 1 }; renderSheet(); }
      else if (n === 'wifi-card') { cardFile(); focus('card'); W.sheet = { kind: 'card', i: 0 }; renderSheet(); }
      else if (n === 'wifi-card-err') { sim.cardFiles = [{ file: 'vizinho.txt', text: 'name = Vizinho\npassword = viz9\n' }]; W.cardErr = { file: 'vizinho.txt', reason: 'pass' }; focus('card'); W.sheet = { kind: 'card', i: 0 }; renderSheet(); }
      else if (n === 'wifi-card-added') { const x = sim.nets[1]; x.saved = true; x.key = 'cafe1234'; sim.conn = x.ssid; W.list.forEach(y => { if (y.ssid === x.ssid) y.saved = true; }); sync(); focus('cur'); c.toast(t('wifi_cardAdded').replace('{s}', x.ssid), 3600000); }
      else if (n === 'wifi-wps') { focus('wps'); W.wps = { left: 87, total: sys.wpsSeconds() }; W.sheet = { kind: 'wps', i: 0 }; renderSheet(); W.held = () => startWps(W.wps ? W.wps.left : null); }
      else if (n === 'wifi-wps-fail' || n === 'wifi-wps-refused') { focus('wps'); W.sheet = { kind: 'wpsFail', why: n === 'wifi-wps-fail' ? 'timeout' : 'refused', i: 1 }; renderSheet(); }
      if (W.kb) renderKb();
    }

    return { panel, key, open, leave, hints, demo, rerenderSheet: () => { if (W.sheet) renderSheet(); if (W.kb) renderKb(); } };
  };
})();
