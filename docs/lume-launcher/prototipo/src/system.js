/* lume-launcher · adaptador de sistema (SIMULADO).
   É a fronteira com o aparelho. No app real, cada função aqui vira uma chamada ao dArkOS:
     wifi/bt      → detectar adaptador e chamar as ferramentas de rede do sistema, sob demanda
     metrics      → ler /proc e /sys, só enquanto o menu Sistema estiver aberto
   O motor de UI só conhece esta interface, então trocar o simulado pelo real não mexe nas telas. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});

  const NETS = [{ n: 'Casa_5G', q: 3 }, { n: 'Vizinho_2G', q: 1 }, { n: 'Cafe_Livre', q: 2 }, { n: 'Escritorio', q: 2 }];
  /* Bluetooth (launcher-adjustments 7.1, simulated). On the device: BlueZ (bluetoothctl or D-Bus), called on demand
     only, no resident process in the launcher. type: 'audio' (headphones, speakers: A2DP sink) | 'gamepad' | 'other'.
     Device names are made up. Only one audio device is connected at a time (one ALSA output, bluez-alsa, task 7.2). */
  /* lastAudio: the headphones connected last, reconnected by themselves when Bluetooth turns on (with every paired
     controller). Pairings are kept on the card (task 7.4), so they survive a reboot. */
  const BT = { on: true, SCAN_S: 15, lastAudio: 'aa01' };
  /* away: switched off or out of range, so a reconnect attempt gives up (prototype only) */
  const DEVS = [{ id: 'aa01', n: 'Fone sem fio', type: 'audio', conn: true }, { id: 'aa02', n: 'Controle', type: 'gamepad', conn: false, away: true }];
  const NEARBY = [{ id: 'bb01', n: 'Teclado mini', type: 'other', at: 2, fail: true }, { id: 'bb02', n: 'Controle sem fio', type: 'gamepad', at: 3 },
    { id: 'bb03', n: 'Fone esportivo', type: 'audio', at: 5 }, { id: 'bb04', n: 'Caixa de som', type: 'audio', at: 8 }, { id: 'bb05', n: 'Relógio', type: 'other', at: 11 }];
  const btLink = d => { if (d.type === 'audio') { DEVS.forEach(x => { if (x.type === 'audio') x.conn = false; }); BT.lastAudio = d.id; } d.conn = true; };
  /* discovery for SCAN_S seconds: onFound(device) as each one answers, onTick(secondsLeft), onDone(); returns stop() */
  function btScan(onFound, onTick, onDone) {
    let s = 0; const seen = new Set(DEVS.map(d => d.id));
    const step = () => { NEARBY.forEach(d => { if (d.at <= s && !seen.has(d.id)) { seen.add(d.id); onFound(Object.assign({}, d)); } }); onTick(BT.SCAN_S - s); };
    step();
    const timer = setInterval(() => { s++; if (s >= BT.SCAN_S) { clearInterval(timer); onDone(); } else step(); }, 1000);
    return () => clearInterval(timer);
  }
  /* pair + trust + connect in one go; onStep('pair'|'connect'), onDone(ok). A device marked fail never pairs. */
  function btPair(d, onStep, onDone) {
    onStep('pair');
    setTimeout(() => {
      if (d.fail) { onDone(false); return; }
      onStep('connect');
      setTimeout(() => { const p = { id: d.id, n: d.n, type: d.type, conn: false }; DEVS.push(p); btLink(p); onDone(true); }, 1000);
    }, 1500);
  }
  function btConnect(id, onDone) { setTimeout(() => { const d = DEVS.find(x => x.id === id); if (d) btLink(d); onDone(!!d); }, 1000); }
  const btDisconnect = id => { const d = DEVS.find(x => x.id === id); if (d) d.conn = false; };
  const btForget = id => { const i = DEVS.findIndex(x => x.id === id); if (i >= 0) DEVS.splice(i, 1); if (BT.lastAudio === id) BT.lastAudio = null; };
  /* forget all: erases every pairing, in BlueZ and on the card (task 7.4) */
  const btForgetAll = () => { DEVS.length = 0; BT.lastAudio = null; };
  const btPower = on => { BT.on = on; if (!on) DEVS.forEach(d => { d.conn = false; }); };
  /* after Bluetooth (or the console) turns on: reconnect the last headphones and every paired controller.
     onStart(ids) at once, onDone(id, ok) per device; a device that is away gives up after a few seconds. Returns stop(). */
  function btReconnect(onStart, onDone) {
    const ids = DEVS.filter(d => !d.conn && (d.type === 'gamepad' || d.id === BT.lastAudio)).map(d => d.id);
    onStart(ids);
    const timers = ids.map((id, i) => setTimeout(() => {
      const d = DEVS.find(x => x.id === id); const ok = !!d && BT.on && !d.away;
      if (ok) btLink(d); onDone(id, ok);
    }, DEVS.find(x => x.id === id).away ? 6000 : 1800 + i * 700));
    return () => timers.forEach(clearTimeout);
  }

  /* inicia a amostragem de CPU/memória; devolve o valor atual e uma função para parar */
  function startMetrics(onTick) {
    const s = { cpu: 12, freq: 1008, temp: 41, used: 310, rss: 14 };
    const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
    const timer = setInterval(() => {
      s.cpu = clamp(Math.round(s.cpu + (Math.random() - .5) * 8), 3, 60);
      s.freq = s.cpu > 30 ? 1296 : 1008;
      s.temp = clamp(Math.round(s.temp + (Math.random() - .5) * 2), 36, 58);
      s.used = clamp(Math.round(s.used + (Math.random() - .5) * 12), 250, 420);
      s.rss = clamp(Math.round(s.rss + (Math.random() - .5) * 1.5), 12, 18);
      onTick(s);
    }, 1000);
    return { value: s, stop: () => clearInterval(timer) };
  }

  Lume.system = { wifi: { networks: NETS }, bt: { devices: DEVS, state: BT, nearby: NEARBY, scan: btScan, pair: btPair, connect: btConnect, disconnect: btDisconnect, forget: btForget, forgetAll: btForgetAll, power: btPower, reconnect: btReconnect, link: btLink }, startMetrics };

  /* launcher-adjustments 6.1 · simulated Wi-Fi backend. On the device: nmcli as user `game` or the root helper
     lume-netd (task 6.2), called from a thread with a timeout, hence the callbacks. The password is only passed by
     value to connect(); it never goes into a process argument or a log. Made-up networks; sig 0 = out of range.
     Simulated passwords: Cafe_5G "cafe1234", Vizinho "vizinho9" (anything else = wrong password). */
  const WIFI_SIM = {
    on: true, conn: 'Casa',
    nets: [
      { ssid: 'Casa', sig: 4, lock: true, saved: true, ip: '192.168.0.42' },
      { ssid: 'Cafe_5G', sig: 3, lock: true, key: 'cafe1234', ip: '10.0.8.23' },
      { ssid: 'Biblioteca', sig: 2, lock: false, ip: '172.16.4.117' },
      { ssid: 'Vizinho', sig: 1, lock: true, key: 'vizinho9', ip: '192.168.1.15' },
      { ssid: 'Escritorio', sig: 0, lock: true, saved: true, ip: '10.1.0.9' }
    ]
  };
  const SCAN_MS = 1200, CONNECT_MS = 1500;
  const netOf = ssid => WIFI_SIM.nets.find(n => n.ssid === ssid);
  const netView = n => ({ ssid: n.ssid, sig: n.sig, lock: n.lock, saved: !!n.saved });
  Object.assign(Lume.system.wifi, {
    sim: WIFI_SIM,                                   // prototype only: the review screens (?tela=wifi-*) set it directly
    status: () => ({ on: WIFI_SIM.on, conn: WIFI_SIM.conn, ip: WIFI_SIM.conn ? netOf(WIFI_SIM.conn).ip : '' }),
    setOn(on) { WIFI_SIM.on = !!on; if (!on) WIFI_SIM.conn = null; },
    saved: () => WIFI_SIM.nets.filter(n => n.saved).map(netView),
    scan(cb) { setTimeout(() => cb(WIFI_SIM.nets.filter(n => n.sig > 0).sort((a, b) => b.sig - a.sig).map(netView)), SCAN_MS); },
    /* cb(result): 'ok' | 'auth' (wrong password) | 'range' (out of range). pass = null for a saved or open network */
    connect(ssid, pass, cb) {
      WIFI_SIM.conn = null;
      setTimeout(() => {
        const n = netOf(ssid);
        if (!n || n.sig === 0) return cb('range');
        if (n.lock && !n.saved && pass !== n.key) return cb('auth');
        n.saved = true; WIFI_SIM.conn = ssid; cb('ok');
      }, CONNECT_MS);
    },
    disconnect() { WIFI_SIM.conn = null; },
    forget(ssid) { const n = netOf(ssid); if (n) n.saved = false; if (WIFI_SIM.conn === ssid) WIFI_SIM.conn = null; },
    /* 6.1 revision (2026-12-01): forget every saved network at once (start over) */
    forgetAll() { WIFI_SIM.nets.forEach(n => { n.saved = false; }); WIFI_SIM.conn = null; },
    /* WPS push button: cb('ok', ssid) | cb('timeout') | cb('refused'); returns a cancel function.
       The sim answers after WPS_OK_MS with sim.wps ('ok' by default); a timeout waits the whole WPS_S. */
    wps(cb) {
      const r = WIFI_SIM.wps, ms = r === 'timeout' ? WPS_S * 1000 : WPS_OK_MS;
      const id = setTimeout(() => {
        if (r !== 'ok') return cb(r);
        const n = netOf(WIFI_SIM.wpsNet); n.saved = true; WIFI_SIM.conn = n.ssid; cb('ok', n.ssid);
      }, ms);
      return () => clearTimeout(id);
    },
    wpsSeconds: () => WPS_S,
    /* Add from the card: every *.txt in ROMS/system/network/ (sim.cardFiles = [{ file, text }]).
       cb({ added: [ssid], errors: [{ file, reason: 'name'|'pass' }] }). A file without a name line is
       not a network file (e.g. the README) and stays; an imported file is removed; a file with an error
       stays so it can be fixed on the PC. On the device lume-netd does it (root, task 6.4). */
    importCard(cb) {
      setTimeout(() => {
        const added = [], errors = [];
        WIFI_SIM.cardFiles = WIFI_SIM.cardFiles.filter(f => {
          const nets = parseNetFile(f.text);
          if (!nets.length) return true;
          const bad = nets.map(checkNet).find(Boolean);
          if (bad) { errors.push({ file: f.file, reason: bad }); return true; }
          nets.forEach(x => {
            let n = netOf(x.ssid);
            if (!n) { n = { ssid: x.ssid, sig: 0, lock: !!x.pass, ip: '10.0.0.2' }; WIFI_SIM.nets.push(n); }
            n.saved = true; if (x.pass) n.key = x.pass;
            added.push(x.ssid);
          });
          return false;
        });
        cb({ added, errors });
      }, CARD_MS);
    }
  });
  const WPS_S = 120, WPS_OK_MS = 6000, CARD_MS = 300;
  WIFI_SIM.wps = 'ok'; WIFI_SIM.wpsNet = 'Cafe_5G'; WIFI_SIM.cardFiles = [];
  /* The card file format, forgiving: "key = value" or "key: value" lines, any case, spaces trimmed,
     optional quotes, UTF-8 with or without BOM, CRLF or LF, "#" comments. A name line starts a network
     (several per file allowed); no password line = open network. Keys in en, pt and es. */
  const KEY_NAME = ['name', 'ssid', 'network', 'nome', 'rede', 'nombre', 'red'];
  const KEY_PASS = ['password', 'pass', 'psk', 'key', 'senha', 'contraseña', 'contrasena', 'clave'];
  function parseNetFile(text) {
    const nets = []; let cur = null;
    text.replace(/^﻿/, '').split(/\r\n|\r|\n/).forEach(line => {
      const s = line.trim(); if (!s || s[0] === '#') return;
      const m = s.match(/^([^=:]+?)\s*[=:]\s*(.*)$/); if (!m) return;
      const k = m[1].trim().toLowerCase(); let v = m[2].trim();
      if (v.length >= 2 && ((v[0] === '"' && v.endsWith('"')) || (v[0] === "'" && v.endsWith("'")))) v = v.slice(1, -1);
      if (KEY_NAME.includes(k)) { cur = { ssid: v, pass: null }; nets.push(cur); }
      else if (KEY_PASS.includes(k) && cur) cur.pass = v || null;
    });
    return nets;
  }
  function checkNet(x) {                             // the same rules as lume-core valid_psk and SSID_MAX
    const len = new TextEncoder().encode(x.ssid).length;
    if (!len || len > 32) return 'name';
    if (x.pass == null) return null;
    const p = x.pass, ascii = /^[\x20-\x7e]*$/.test(p);
    return ascii && ((p.length >= 8 && p.length <= 63) || /^[0-9a-fA-F]{64}$/.test(p)) ? null : 'pass';
  }
  Lume.system.wifi.parseNetFile = parseNetFile;
})();
