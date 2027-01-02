/* lume-launcher · módulo de dados (consoles, jogos, capas, save states).
   Fonte preferida: Lume.catalog, gerado por tools/build-catalog.js a partir da pasta de ROMs real
   (gamelist.xml + img/ + savestates/). Sem catálogo, gera dados de demonstração.
   No app real isto é o índice em cache produzido pelo scanner de ROMs. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const hash = s => { let h = 5381; for (let i = 0; i < s.length; i++) h = ((h << 5) + h + s.charCodeAt(i)) | 0; return Math.abs(h); };
  const cat = Lume.catalog;
  const pad = n => String(n).padStart(2, '0');
  const fmtDate = sec => { const d = new Date(sec * 1000); return pad(d.getDate()) + '/' + pad(d.getMonth() + 1) + ' ' + pad(d.getHours()) + ':' + pad(d.getMinutes()); };

  /* Emuladores/cores por console. O 1º de cada lista é o padrão.
     CONFIRMADOS pelos seus savestates/<sistema>/<core>/: snes (Snes9x, Snes9x 2010, Snes9x 2005 Plus), nes (FCEUmm, Nestopia),
     gb/gbc (Gambatte), gba (gpSP), megadrive (Genesis Plus GX), n64 (Mupen64Plus GLES2), neogeo/cps2 (FB Alpha 2012),
     cps1 (FinalBurn Neo), pcengine (Beetle PCE Fast), psx (PCSX-ReARMed), sega32x (PicoDrive), psp (PPSSPP).
     As ALTERNATIVAS marcadas com * são prováveis, mas não foram confirmadas no dArkOS: no app real a lista vem da configuração
     de emuladores do sistema (es_systems), não daqui. */
  const CORES = {
    snes: ['Snes9x', 'Snes9x 2010', 'Snes9x 2005 Plus'], nes: ['FCEUmm', 'Nestopia'],
    gb: ['Gambatte', 'mGBA*'], gbc: ['Gambatte', 'mGBA*'], gba: ['gpSP', 'mGBA*'],
    megadrive: ['Genesis Plus GX', 'PicoDrive*'], pcengine: ['Beetle PCE Fast'], psx: ['PCSX-ReARMed'],
    n64: ['Mupen64Plus GLES2', 'ParaLLEl N64*'], neogeo: ['FB Alpha 2012', 'FinalBurn Neo*'],
    cps1: ['FinalBurn Neo', 'FB Alpha 2012*'], cps2: ['FB Alpha 2012', 'FinalBurn Neo*'], fbneo: ['FinalBurn Neo', 'FB Alpha 2012*'],
    sega32x: ['PicoDrive'], psp: ['PPSSPP'], msx: ['blueMSX'], msx2: ['blueMSX'], colecovision: ['blueMSX'], wonderswan: ['Beetle WonderSwan'], ngp: ['Beetle NeoPop'], ngpc: ['Beetle NeoPop'], tamagotchi: ['TamaLIBretro'], nds: ['melonDS*', 'DeSmuME*'], love: ['LÖVE']
  };
  let CONSOLES, gamesOf;

  if (cat) {
    /* ---------- catálogo real ---------- */
    const enc = p => p.split('/').map(encodeURIComponent).join('/');
    const stemOf = f => f.replace(/\.[^.]+$/, '');
    CONSOLES = cat.systems.map(s => ({ id: s.id, abbr: s.abbr, sub: s.name, hue: hash(s.id) % 360, logo: !!s.logo, cores: CORES[s.id] || ['Padrão'] }));
    const cache = {};
    gamesOf = cid => {
      if (cache[cid]) return cache[cid];
      const sys = cat.systems.find(s => s.id === cid), abbr = sys.abbr, stateDir = cid === 'psp' ? 'PPSSPPSDL' : cid;
      return (cache[cid] = sys.games.map(g => ({
        id: cid + ':' + g.f, cid, abbr, title: g.t, file: g.f,
        img: g.i ? cat.base + enc(cid + '/' + g.i) : null,
        // core: pasta do core onde o save está ('' = arquivo solto na raiz, tratado como do core padrão do console)
        saves: (g.s || []).map(([k, mt, th, core]) => {
          const name = stemOf(g.f) + '.state' + (k === 'a' ? '.auto' : (k === '0' ? '' : k));
          return { k, core: core || '', d: fmtDate(mt), th: th ? cat.base + enc('savestates/' + stateDir + '/' + (core ? core + '/' : '') + name + '.png') : null };
        })
      })));
    };
  } else {
    /* ---------- demonstração (sem catálogo) ---------- */
    CONSOLES = [
      { id: 'snes', abbr: 'SNES', sub: 'Super Nintendo', hue: 265 }, { id: 'gba', abbr: 'GBA', sub: 'Game Boy Advance', hue: 235 },
      { id: 'psx', abbr: 'PS1', sub: 'PlayStation', hue: 205 }, { id: 'megadrive', abbr: 'MD', sub: 'Mega Drive', hue: 15 }
    ].map(c => Object.assign(c, { cores: CORES[c.id] || ['Padrão'] }));
    /* launcher-adjustments 1.3 review: &consoles=catalogo lists every system of the image catalog
       (lume-games systems.json: id, name and abbr), to see the Dock colours per console of the Lume theme */
    if (new URLSearchParams(location.search).get('consoles') === 'catalogo') CONSOLES = [
      ['nes', 'NES', 'NES'], ['snes', 'SNES', 'Super Nintendo'], ['mastersystem', 'SMS', 'Master System'], ['gamegear', 'GG', 'Game Gear'],
      ['sg1000', 'SG', 'SG-1000'], ['megadrive', 'MD', 'Mega Drive'], ['segacd', 'SCD', 'Sega CD'], ['sega32x', '32X', 'Sega 32X'],
      ['gb', 'GB', 'Game Boy'], ['gbc', 'GBC', 'Game Boy Color'], ['gba', 'GBA', 'Game Boy Advance'],
      ['wonderswan', 'WS', 'WonderSwan'], ['ngp', 'NGP', 'Neo Geo Pocket'],   // wonderswan-core 2.1, neogeo-pocket-core 2.1
      ['ngpc', 'NGPC', 'Neo Geo Pocket Color'], ['tamagotchi', 'TAMA', 'Tamagotchi'],
      ['pcengine', 'TG16', 'TurboGrafx-16'],
      ['pcenginecd', 'TGCD', 'TurboGrafx-CD'], ['atari2600', '2600', 'Atari 2600'], ['arcade', 'ARC', 'Arcade'], ['cps1', 'CPS1', 'CPS-1'],
      ['cps2', 'CPS2', 'CPS-2'], ['cps3', 'CPS3', 'CPS-3'], ['neogeo', 'NEO', 'Neo Geo'], ['psx', 'PS1', 'PlayStation'],
      ['n64', 'N64', 'Nintendo 64'], ['psp', 'PSP', 'PlayStation Portable'],   // psp-n64-portmaster 2.8
      ['msx', 'MSX', 'MSX'], ['msx2', 'MSX2', 'MSX2'], ['colecovision', 'COL', 'ColecoVision'],   // msx-core 2.2
      ['love', 'LÖVE', 'LÖVE'], ['ports', 'PM', 'PortMaster']
    ].map(([id, abbr, sub]) => ({ id, abbr, sub, hue: hash(id) % 360, cores: CORES[id] || ['Padrão'] }));
    const WA = ['Super', 'Turbo', 'Mega', 'Astro', 'Pixel', 'Ninja', 'Cosmic', 'Dragon', 'Shadow', 'Rocket', 'Golden', 'Crystal'];
    const WB = ['Runner', 'Quest', 'Fighters', 'Racer', 'Kingdom', 'Blaster', 'Legends', 'Adventure', 'Island', 'Warriors', 'Odyssey', 'Heroes'];
    const cache = {};
    gamesOf = cid => cache[cid] || (cache[cid] = Array.from({ length: 24 }, (_, i) => {
      const h = hash(cid + i), c = consoleOf(cid);
      return { id: cid + ':' + i, cid, abbr: c.abbr, title: WA[h % 12] + ' ' + WB[(h >> 3) % 12], img: null,
        saves: h % 4 === 0 ? [] : [{ k: '1', core: '', d: '12/11 21:40', th: null }, { k: 'a', core: '', d: '13/11 09:05', th: null }] };
    }));
  }

  /* capa: usa a imagem real; sem ela, gera uma caixa (cache com teto fixo para a RAM não crescer) */
  const artCache = new Map(), ART_MAX = 40;
  function art(g) {
    if (g.img) return g.img;
    if (artCache.has(g.id)) return artCache.get(g.id);
    const h = hash(g.id), c1 = `hsl(${h % 360},70%,45%)`, c2 = `hsl(${(h + 40) % 360},70%,22%)`;
    const w = g.title.split(' '), half = Math.ceil(w.length / 2), l1 = w.slice(0, half).join(' '), l2 = w.slice(half).join(' ');
    const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 168"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${c1}"/><stop offset="1" stop-color="${c2}"/></linearGradient></defs><rect width="120" height="168" rx="4" fill="url(#g)"/><circle cx="${30 + h % 60}" cy="68" r="${18 + h % 22}" fill="#fff" fill-opacity=".2"/><path d="M0 122 L38 82 L68 112 L94 86 L120 116 L120 168 L0 168Z" fill="#000" fill-opacity=".28"/><rect width="120" height="16" fill="#000" fill-opacity=".5"/><text x="60" y="11.5" text-anchor="middle" font-family="sans-serif" font-weight="700" font-size="9" fill="#fff">${esc(g.abbr)}</text><text x="60" y="142" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="13" fill="#fff">${esc(l1.slice(0, 14))}</text><text x="60" y="158" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="13" fill="#fff">${esc(l2.slice(0, 14))}</text></svg>`;
    const uri = 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
    artCache.set(g.id, uri);
    if (artCache.size > ART_MAX) artCache.delete(artCache.keys().next().value);
    return uri;
  }

  /* launcher-adjustments 21.1 · the pictures of Fn+Y (ROMS/screenshots/), newest first. The date comes from the file name
     (the console's local time). New names (21.2): "<game>-YYMMDD-HHMMSS.<system>.png", so the game and the system are
     known; the old ones ("<game>-YYMMDD-HHMMSS.png", lume-run before 21.2 and RetroArch's own) give the game only; any other
     name only the date of the file. Each picture: title (game or ''), sys (console name or ''), d "dd/mm/yyyy hh:mm",
     url, bad (a file that does not decode: the tile and the full view say so). Review: &fotos=0|1|muitas|corrompida. */
  const fmtUTC = sec => { const d = new Date(sec * 1000); return pad(d.getUTCDate()) + '/' + pad(d.getUTCMonth() + 1) + '/' + d.getUTCFullYear() + ' ' + pad(d.getUTCHours()) + ':' + pad(d.getUTCMinutes()); };
  function demoShot(h, abbr, i) {                      // a game screen drawn with blocks (no third-party art), 4:3
    const hue = (i * 67 + 120) % 360, hue2 = (hue + 140) % 360;
    const blocks = [0, 1, 2, 3, 4].map(i => `<rect x="${40 + ((h >> (i + 2)) % 520)}" y="${250 + ((h >> (i + 5)) % 90)}" width="48" height="48" fill="hsl(${hue2},70%,48%)" stroke="#000" stroke-opacity=".35" stroke-width="4"/>`).join('');
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="hsl(${hue},65%,62%)"/><stop offset="1" stop-color="hsl(${hue},55%,32%)"/></linearGradient></defs><rect width="640" height="480" fill="url(#s)"/><circle cx="${80 + (h % 460)}" cy="90" r="40" fill="#fff" fill-opacity=".55"/><path d="M0 360 L120 290 L260 340 L400 270 L640 330 L640 480 L0 480Z" fill="#000" fill-opacity=".25"/>${blocks}<rect y="400" width="640" height="80" fill="hsl(${hue2},45%,20%)"/><rect x="${120 + (h % 360)}" y="330" width="40" height="70" rx="8" fill="#fff"/><text x="20" y="44" font-family="sans-serif" font-size="30" font-weight="700" fill="#fff" fill-opacity=".85">${abbr}  ${String(h % 99999).padStart(5, '0')}</text></svg>`;
    return 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
  }
  function demoShots() {
    const q = new URLSearchParams(location.search).get('fotos');
    if (q === '0') return [];
    const WA = ['Super', 'Turbo', 'Mega', 'Astro', 'Pixel', 'Ninja', 'Cosmic', 'Dragon'], WB = ['Runner', 'Quest', 'Racer', 'Kingdom', 'Blaster', 'Legends'];
    const n = q === '1' ? 1 : q === 'muitas' ? 23 : 9;
    return Array.from({ length: n }, (_, i) => {
      const c = CONSOLES[i % CONSOLES.length], h = hash('shot' + i);
      const min = 35 - i * 7, day = 21 - Math.floor(i / 3), dd = new Date(Date.UTC(2026, 11, day, 14, 0) + min * 60000);
      const kind = n === 1 ? 'new' : i % 4 === 3 ? 'old' : i === 7 ? 'none' : 'new';   // 'old': the name has no system; 'none': not a known name
      return { id: 'shot:demo' + i, title: kind === 'none' ? '' : WA[h % 8] + ' ' + WB[(h >> 4) % 6], sys: kind === 'new' ? c.sub : '',
        d: fmtUTC(dd.getTime() / 1000), url: demoShot(h, c.abbr, i), bad: q === 'corrompida' && i === 1 };
    });
  }
  const shots = cat && cat.shots ? cat.shots.map(s => ({ id: 'shot:' + s.f, title: s.g, sys: '', d: fmtUTC(s.t), url: cat.base + 'screenshots/' + encodeURIComponent(s.f) })) : demoShots();

  /* SAVE STATES INVENTADOS, só para avaliar a tela (não existem no disco): cerca de 1 em cada 3 jogos ganha de 1 a 4
     slots, sempre com o automático, com data e miniatura gerada. Os jogos restantes ficam sem save, para ver os dois casos. */
  const demoCache = new Map();
  function demoThumb(g, h) {
    const hue = h % 360, hue2 = (hue + 50) % 360;
    const blocks = [0, 1, 2].map(i => `<rect x="${8 + ((h >> (i + 3)) % 50)}" y="${26 + ((h >> (i + 6)) % 10)}" width="10" height="10" fill="hsl(${hue2},70%,45%)"/>`).join('');
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 60"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="hsl(${hue},65%,62%)"/><stop offset="1" stop-color="hsl(${hue},55%,35%)"/></linearGradient></defs><rect width="80" height="60" fill="url(#s)"/><circle cx="${15 + (h % 50)}" cy="14" r="6" fill="#fff" fill-opacity=".55"/>${blocks}<rect y="46" width="80" height="14" fill="hsl(${hue2},45%,22%)"/><rect x="${20 + (h % 30)}" y="34" width="8" height="12" rx="1.5" fill="#fff"/><text x="3" y="9" font-family="sans-serif" font-size="6" font-weight="700" fill="#fff" fill-opacity=".85">${g.abbr}</text></svg>`;
    return 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
  }
  function demoSaves(g, core) {                          // inventados POR CORE: cada core tem os seus (save de um core não serve em outro)
    const key = g.id + '|' + (core || '');
    if (demoCache.has(key)) return demoCache.get(key);
    const h = hash('demo:' + key); let out = [];
    if (h % 3 === 0) {
      out = ['0', '1', '2', 'a'].filter((k, i) => k === 'a' || (h >> (i + 2)) % 2 === 0).map((k, i) => ({
        k, core: core || '', demo: true, th: demoThumb(g, h + i * 97),
        d: pad(1 + (h >> (i + 1)) % 28) + '/' + pad(1 + (h >> (i + 4)) % 12) + ' ' + pad((h >> (i + 5)) % 24) + ':' + pad((h >> (i + 7)) % 60)
      }));
    }
    demoCache.set(key, out); return out;
  }

  /* saves REAIS válidos para um core: os da pasta desse core e, se for o core padrão do console, também os soltos na raiz.
     Se o mesmo slot existir nos dois lugares, vale o da pasta do core. Os de outro core não servem e ficam de fora. */
  function savesFor(g, core) {
    const dflt = consoleOf(g.cid).cores.map(coreName)[0], byKey = new Map();
    g.saves.filter(s => s.core === core || (s.core === '' && core === dflt))
      .sort((a, b) => (a.core === '') - (b.core === ''))
      .forEach(s => { if (!byKey.has(s.k)) byKey.set(s.k, s); });
    return [...byKey.values()].sort((a, b) => (a.k === 'a') - (b.k === 'a') || a.k.localeCompare(b.k));
  }

  /* cores fora do RetroArch (standalone): não têm shader do RetroArch. PPSSPP: a pasta "PPSSPPSDL" nos seus savestates indica o standalone. */
  const STANDALONE = new Set(['PPSSPP', 'LÖVE']);
  const coreName = c => c.replace(/\*$/, '');                 // tira a marca de "alternativa não confirmada"
  const isRetroarch = c => !STANDALONE.has(coreName(c));
  /* review only (overclock-and-factory-settings 6.1, ?tela=jogo-oc-psp): a standalone console that is not on the Dock, so the game sheet
     of a PPSSPP sample game opens even when the demo data has no PSP */
  const REVIEW_CONSOLES = [{ id: 'psp', abbr: 'PSP', sub: 'PlayStation Portable', hue: 215, cores: CORES.psp },
    /* controller-profiles 1.3: the systems with pads and profiles, when the page runs without the user's catalog */
    ...[['megadrive', 'MD', 'Mega Drive'], ['segacd', 'SCD', 'Sega CD'], ['sega32x', '32X', 'Sega 32X'], ['saturn', 'SAT', 'Saturn'], ['n64', 'N64', 'Nintendo 64'],
      ['pcengine', 'PCE', 'PC Engine'], ['psx', 'PS1', 'PlayStation']].map(([id, abbr, sub]) => ({ id, abbr, sub, hue: 215, cores: CORES.snes }))];
  const consoleOf = id => CONSOLES.find(c => c.id === id) || REVIEW_CONSOLES.find(c => c.id === id);

  Lume.data = { CONSOLES, gamesOf, art, shots, demoSaves, savesFor, coreName, isRetroarch, consoleOf, real: !!cat };
})();
