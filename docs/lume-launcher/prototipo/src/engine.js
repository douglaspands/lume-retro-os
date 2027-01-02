/* lume-launcher · motor de UI do protótipo.
   Não conhece nenhum tema, nenhum dado e nenhuma ferramenta do sistema: só usa as interfaces de
   Lume.themes, Lume.data, Lume.i18n e Lume.system. Em um app real isto seria Rust + SDL2.
   Princípios mantidos de propósito:
   - renderização por evento (sem laço de animação; só redesenha quando há input),
   - só as linhas visíveis da grade existem no DOM,
   - o menu Sistema só amostra enquanto está aberto,
   - layout em "em": independente de resolução. */
(function () {
  'use strict';
  const { themes, data, i18n, system, files } = window.Lume;
  const CONSOLES = data.CONSOLES, gamesOf = data.gamesOf, art = data.art;
  const LANGS = i18n.langs;
  const NETS = system.wifi.networks, DEVS = system.bt.devices;

  /* ------------------------------------------------------------ estado e preferências */
  const load = (k, d) => { try { const v = localStorage.getItem('lume.' + k); return v === null ? d : JSON.parse(v); } catch (e) { return d; } };
  const save = (k, v) => { try { localStorage.setItem('lume.' + k, JSON.stringify(v)); } catch (e) { /* segue sem persistir */ } };

  const P = { lang: load('lang', 'pt-BR'), vol: load('vol', 60), bri: load('bri', 80) };
  const favs = new Set(load('favs', []));
  /* opções de emulador/core, aspecto e shader em 3 camadas, da mais específica para a mais geral:
       jogo (GOV)  →  console (CDEF)  →  padrão do sistema (1º core da lista).
     O jogo só guarda o que foi mudado nele; o resto herda do console. */
  const GOV = load('gov', {});                       // { idDoJogo: { core?, aspect?, shader? } }
  const CDEF = load('cdef', {});                     // { idDoConsole: { core?, aspect?, shader? } }
  const ASPECTS = ['core', '4:3'];
  /* picture-smoothing 1.3: off, soft (bilinear); Sharp left on 2026-12-27; factory value by system (D5) */
  const SMOOTH = ['off', 'soft'], SMOOTH_SYS = { wonderswan: 'soft', msx: 'soft', msx2: 'soft', ngp: 'soft', ngpc: 'soft', doom: 'soft' };
  const SHADERS = ['none', 'scanlines', 'crt', 'lcd'];   // lista de exemplo: no app real vem dos shaders instalados no RetroArch
  const urlTheme = new URLSearchParams(location.search).get('tema');
  const env = { theme: urlTheme || load('theme', 'material-escuro'), wifi: load('dwifi', true), bt: load('dbt', true), lite: load('lite', false), res: load('res', '640x480'), demo: load('demo', true), real: load('real', false), ppi: load('ppi', 96) };
  const S = { screen: 'dock', dock: 0, g: 0, top: 0, q: '', kb: null, jt: 0, jk: 0, s: 0, stop: 0, view: false, vlist: [], vi: 0, fp: [], fi: 0, ftop: 0, text: false, off: false, menu: null, si: 0, sub: null, wifiConn: 0, btConn: [], sys: null, stopSys: null, launching: false, th: null };
  const QS = new URLSearchParams(location.search);
  if (['pt-BR', 'en', 'es'].includes(QS.get('idioma'))) P.lang = QS.get('idioma');   // review override, not saved
  if (/^\d+x\d+$/.test(QS.get('res') || '')) env.res = QS.get('res');
  const t = k => i18n.t(P.lang, k);
  const nGames = n => n + ' ' + t(n === 1 ? 'game' : 'games');   // singular only for one, in the three languages
  /* launcher-adjustments 3.1 · clock (P-102). pos = review variant (a: next to the battery, b: top left, c: centred);
     on = the "Mostrar relógio" setting (saved); set = the time was ever set (false = never: no clock, even when on).
     Review overrides (not saved): &relogio=a|b|c|off, &hora=nunca (never set) or &hora=HH:MM (frozen, for the ruler). */
  const CLK = { pos: load('clkpos', 'a'), on: load('clkon', true), set: true, off: 0, fixed: null };
  if (['a', 'b', 'c'].includes(QS.get('relogio'))) { CLK.pos = QS.get('relogio'); CLK.on = true; }
  else if (QS.get('relogio') === 'off') CLK.on = false;
  if (QS.get('hora') === 'nunca') CLK.set = false;
  else if (/^\d{1,2}:\d{2}$/.test(QS.get('hora') || '')) CLK.fixed = QS.get('hora');
  const pad2 = n => String(n).padStart(2, '0');
  const clockNow = () => new Date(Date.now() + CLK.off);
  /* 24 h text; empty when off or never set (the :empty rule then hides the element and its gap) */
  const clockText = () => (!CLK.on || !CLK.set ? '' : CLK.fixed ? pad2(+CLK.fixed.split(':')[0]) + ':' + CLK.fixed.split(':')[1] : pad2(clockNow().getHours()) + ':' + pad2(clockNow().getMinutes()));
  /* the three header slots (only the one that matches the stage class clk-a|b|c is displayed) */
  const CLK_A = '<span class="clk a"></span>', CLK_B = '<span class="clk b"></span>', CLK_C = '<span class="clk c"></span>';
  /* device-fixes 4.1 · D12: the learned limit is NOT drawn (the red dot was dropped by the user, 2026-11-18); it only lives in the log.
     BL.stick keeps the edge line up for the ruler (?tela=edge). */
  const BL = { stick: false };
  /* launcher-adjustments 2.4: brightness risk zone (src/bri-risk.js); &nivel=N sets the level for review (not saved) */
  const BR = window.Lume.briRisk;
  if (BR.R.level) P.bri = BR.R.level * 10;
  /* device-fixes 4.1 · D5 card panel (simulated; on the device it reads statvfs, last-trim and last-check, keyed by boot number) */
  // run = result of the last optimization (idle: none shown); spare = unused space after ROMS (15.3 c; ?sobra=0 hides it)
  const CARD = { boot: 152, free: '58,4 GB', trim: 150, check: 150, run: 'ok', bytes: '1,2 GB', spare: QS.get('sobra') === '0' ? '' : '3,7 GB' };
  /* launcher-adjustments 15.10 (user, 2026-12-18; P-135): "Expandir até o fim do cartão". grow = how much the games
     partition can grow now (all the spare space; part of it, the exFAT limit of a card formatted before; '' = nothing,
     only the way through the PC); exp = result of the last expansion ('' none, 'ok', 'fail'), expBytes its gain.
     ?expande=tudo|parte|0 */
  CARD.grow = { parte: '1,2 GB', '0': '' }[QS.get('expande')] ?? CARD.spare;
  CARD.exp = ''; CARD.expBytes = '';
  if (['idle', 'ok', 'fail'].includes(QS.get('cartao'))) CARD.run = QS.get('cartao');
  /* launcher-adjustments 15.12 (user, 2026-12-21): the same optimization repairs the system partition (BOOT, fsck.fat
     before it is mounted). sys = its result ('' none: cards optimized before it keep "Última verificação"; 'fixed'
     with sysBytes recovered, 'clean', 'fail'), on the line of the last check (the same boot as the optimization's) */
  CARD.sys = ''; CARD.sysBytes = '298 MB';
  /* launcher-adjustments 20.1 (user, 2026-12-21): "Instalar no cartão 2". The card of slot 2 is formatted and built
     fresh with Lume (boot area of both consoles, BOOT with both slot sets, an empty exFAT ROMS up to its end); nothing of
     the system card's games, saves or settings is copied. size = the card in slot 2 ('' = none: no row); res = result
     of the run of this boot ('' none, 'ok' with roms, 'fail' with why: small|mounted|system|nocard|write|verify|other).
     Simulated: on the device the root service lume-card does it (card-event build-card2) with the long-task screen
     (carregamento.html?tela=task&tarefa=card2). The card2* screens and ?cartao2=1 put a card in slot 2 (the other card
     screens keep slot 2 empty, as approved); &motivo=<why> for card2-fail */
  const CARD2 = { size: QS.get('cartao2') === '1' || /^card2/.test(QS.get('tela') || '') ? '31,9 GB' : '', res: '', roms: '29,7 GB', why: 'small' };
  /* second-card 1.1a: card 2 in use. st = '' (no card 2: the panel of today), 'use', 'safe', 'format', 'damaged', 'twin'.
     Simulated: on the device it is the state of lume-card. A game with .sd ('SD1' | 'SD2') is on both cards. */
  const SD2 = { st: '', free: '21,4 GB' };
  /* second-card 1.3 (D16): "Formatar cartão 2". on = the row is there (any card in slot 2 that is not the system's twin);
     games/saves = what the card has, null when it cannot be read; res = '' | 'ok' | 'fail', why = as CARD2's.
     Simulated: lume-card does it (format-card2) with the long-task screen (carregamento.html?tela=task&tarefa=format2) */
  const FMT = { on: false, games: 128, saves: 43, free: '31,7 GB', res: '', why: 'write' };
  const sdOf = g => (g.sd ? ` <span class="sd">(${g.sd})</span>` : '');
  /* launcher-adjustments 8.1 · "Modo avançado" (P-101): off from the factory; on = the full RetroArch menu during a game
     (lume_menu_lock off), from the next game. EXTRA = what else the mode unlocks, still to be decided with the user:
     each id is a placeholder line of the warning (i18n key 'advX_<id>'); edit this list to add, drop or reorder them.
     Review overrides (not saved): &avancado=on|off, &avextra=ra,lang,notif,ssh,power|none, &avdesl=confirma (turning off asks too). */
  const ADV_EXTRA_ALL = ['ra', 'lang', 'notif', 'ssh', 'power'];
  // 8.1 approved (2026-12-11): the mode unlocks RetroArch (now "Abrir o RetroArch" inside Games, 8.3) and its notifications
  const ADV = { on: load('adv', false), extra: ['ra', 'notif'], offAsks: QS.get('avdesl') === 'confirma' };
  if (['on', 'off'].includes(QS.get('avancado'))) ADV.on = QS.get('avancado') === 'on';
  if (QS.has('avextra')) ADV.extra = QS.get('avextra') === 'none' ? [] : QS.get('avextra').split(',').filter(x => ADV_EXTRA_ALL.includes(x));
  /* save states válidos para o jogo COM um core: save state é específico do core, então trocar o emulador troca a lista.
     Saves reais só valem para o core a que pertencem; jogos sem nenhum save real ganham inventados (por core) se a opção estiver ligada. */
  const savesOf = (g, core) => { const real = data.savesFor(g, core); return real.length || g.saves.length ? real : (env.demo ? data.demoSaves(g, core) : []); };
  const savesElse = (g, core) => data.consoleOf(g.cid).cores.map(data.coreName).filter(c => c !== core).reduce((n, c) => n + savesOf(g, c).length, 0);
  /* Dock: Favoritos, consoles, Arquivos, Fotos (the pictures of Fn+Y; only with at least one, 21.1) e, por último, Configurações */
  const dockItems = () => [{ id: 'fav', kind: 'fav' }, ...CONSOLES.map(c => ({ id: c.id, kind: 'console', c })),
    ...(files.available ? [{ id: 'files', kind: 'files' }] : []), ...(data.shots.length ? [{ id: 'shots', kind: 'shots' }] : []), { id: 'store', kind: 'store' }, { id: 'set', kind: 'set' }];

  /* ------------------------------------------------------------ DOM base */
  /* simulated; on the device it comes from /sys/class/power_supply (capacity + status).
     Force it for review: ?bat=5&carga=charging|discharging|full&idioma=en|pt-BR|es&tema=<id>, or the toolbar controls. */
  const BAT = { p: 82, st: 'discharging', warned: false };
  const WARN_AT = 5;                                // low-battery limit (game-governor D7), same as the service
  if (QS.has('bat')) BAT.p = Math.max(0, Math.min(100, parseInt(QS.get('bat'), 10) || 0));
  if (['charging', 'discharging', 'full'].includes(QS.get('carga'))) BAT.st = QS.get('carga');
  const bar3 = '<div class="topbar"><span class="l"><span class="clk b"></span><span class="net"></span></span><span class="clk c"></span><span class="r"><span class="clk a"></span><span class="batt"></span></span></div>';
  const FOLDER_PATH = '<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h8.5A1.5 1.5 0 0 1 21 9v9.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"';
  const ICON_FOLDER = `<svg class="gi" viewBox="0 0 24 24" aria-hidden="true">${FOLDER_PATH} fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>`;
  const DOC_PATH = '<path d="M6 3h8l4 4v14H6z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/>';
  const ICON_WIFI = '<svg viewBox="0 0 20 14" aria-label="Wi-Fi"><path d="M1.5 5a12 12 0 0 1 17 0M4.5 8a8 8 0 0 1 11 0M7.5 11a4 4 0 0 1 5 0" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/><circle cx="10" cy="12.6" r="1.2" fill="currentColor"/></svg>';
  /* bateria na horizontal: contorno + ponta + preenchimento proporcional ao nível; tudo em currentColor */
  /* charge mark: a bolt inside the body, filled with the text colour and haloed with the theme background
     (paint-order stroke), so it reads over the filled part and over the empty part in light and dark themes.
     It lives inside the icon, so the icon and the percentage text keep their width. 'full' has no bolt. */
  const BOLT = '<path class="bolt" d="M15.6 2.6 10.4 7.6h3.1l-1 3.8 5.2-5.2h-3.2z" fill="currentColor" stroke="var(--bg)" stroke-width="1.1" stroke-linejoin="round" paint-order="stroke"/>';
  const battHtml = (p, st) => `<svg viewBox="0 0 30 14" aria-hidden="true"><rect x="1" y="1" width="25" height="12" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="27" y="4.5" width="2" height="5" rx="1" fill="currentColor"/><rect x="3.5" y="3.5" width="${(20 * p / 100).toFixed(1)}" height="7" rx="1" fill="currentColor"/>${st === 'charging' ? BOLT : ''}</svg><span>${p}%</span>`;
  const ICON_SHOTS = '<svg class="gi" viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="9" cy="10" r="1.8" fill="currentColor"/><path d="M4 18l5.5-5.5 3.5 3.5 3-3L20 17" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/></svg>';
  document.title = 'lume-launcher · protótipo';
  document.getElementById('app').innerHTML = `
    <div id="tools">
      <b style="color:#fff;letter-spacing:.04em">lume-launcher</b>
      <label>Tema <select id="theme"></select></label>
      <label title="Janela: a interface se ajusta sozinha ao tamanho da janela do navegador">Tela <select id="res"><option value="auto">Janela (responsivo)</option><option>640x480</option><option>480x320</option><option>720x720</option><option>854x480</option><option>1280x720</option></select></label>
      <label><input type="checkbox" id="dwifi"> Dongle Wi-Fi</label>
      <label><input type="checkbox" id="dbt"> Dongle Bluetooth</label>
      <label title="Battery review: level, state, and the low-battery warning (also ?bat=5&carga=charging&idioma=en)">Bateria <input type="number" id="batp" min="0" max="100"> <select id="bats"><option value="discharging">descarregando</option><option value="charging">carregando</option><option value="full">cheia</option></select> <button id="batw" type="button">Aviso 5%</button></label>
      <label title="Relógio (launcher-adjustments 3.1): posição A (ao lado da bateria), B (canto superior esquerdo), C (centralizado) ou desligado. Também &relogio=a|b|c|off">Relógio <select id="clkpos"><option value="a">A · ao lado da bateria</option><option value="b">B · canto esquerdo</option><option value="c">C · centralizado</option><option value="off">Desligado</option></select></label>
      <label title="Estado 'hora nunca acertada': o relógio não aparece. Também &hora=nunca (ou &hora=HH:MM para congelar a hora)"><input type="checkbox" id="tnever"> Hora nunca acertada</label>
      <label title="Cartão (4.1, 15.3): resultado da última otimização. Também ?cartao=idle|ok|fail e ?sobra=0 (sem espaço sem uso depois da ROMS)">Cartão <select id="cardst"><option value="idle">sem resultado</option><option value="ok">ok (bytes)</option><option value="fail">falha</option></select></label>
      <label title="Atalhos: F1 (toque = menu do sistema, segurar = dica), F2/F3 (Fn+Volume), F4 (Fn+Select)"><button id="fntap" type="button">Fn toque</button> <button id="fnhold" type="button" title="Segure o botão do mouse para ver a dica">Fn segurar</button> <button id="fnup" type="button">Fn+Vol ▲</button> <button id="fndn" type="button">Fn+Vol ▼</button> <button id="fnrep" type="button">Fn+Select</button></label>
      ${BR.toolsHtml()}
      <label title="Inventa save states (com miniatura) em alguns jogos que não têm, para avaliar a tela"><input type="checkbox" id="demo"> Save states de demonstração</label>
      <label title="Mostra a tela no tamanho físico aproximado de 3,5 polegadas, para avaliar legibilidade"><input type="checkbox" id="real"> Tamanho real 3,5″</label>
      <label title="Densidade de pixels do seu monitor (ex.: 24″ Full HD ≈ 92, 27″ QHD ≈ 109)">ppi do monitor <input type="number" id="ppi" min="50" max="400"></label>
    </div>
    <div id="themedesc"></div>
    <div id="fit"><div id="box" style="position:relative">
      <div id="stage">
        <div id="bgfx"></div>
        <div class="screen on" id="s-dock">${bar3}
          <div id="dock-area"><div id="dock"></div><div id="dock-label"><h1></h1><p></p></div></div>
          <div class="hints"></div></div>
        <div class="screen" id="s-games"><div class="ghead"></div><div id="grid"></div><div id="gtitle"></div><div id="gcount"></div><div class="hints"></div></div>
        <div class="screen" id="s-set"><div class="ghead"></div><div class="settings"><div class="slist"></div><div class="spanel"></div></div><div class="hints"></div></div>
        <div class="screen" id="s-shots"><div class="ghead"></div><div id="sgrid"></div><div id="stitle"></div><div id="scount"></div><div class="hints"></div></div>
        <div class="screen" id="s-store"><div class="ghead"></div><div id="slist"></div><div id="sfoot"></div><div class="hints"></div></div>
        <div class="screen" id="s-files"><div class="ghead"></div><div id="flist"></div><div class="hints"></div></div>
        <div id="o-view"></div>
        <div id="o-text"></div>
        <div id="o-kb"></div>
        <div class="overlay" id="o-menu"><div class="sheet"></div></div>
        <div id="o-edge"></div>
        <div id="o-hint"></div>
        <div class="overlay" id="o-sys"><div class="sheet"></div></div>
        <div id="toast"></div><div id="launch"></div><div id="dim"></div>
      </div>
    </div></div>
    <div id="help">Teclado: ←→↑↓ navegam · Enter/Z = A · Esc/Backspace/X = B · PgUp/PgDn (ou L1/R1) = página · Y = opções do console · / ou Delete = X (buscar, na lista de jogos; apagar o slot, nos save states) · T = próximo tema · F1 = Fn (toque: menu do sistema; segurar: dica) · F2/F3 = Fn+Volume ▲▼ · F4 = Fn+Select (relato da falha de tela) · ?tela=sys|sys-grid|sys-sheet|sys-reboot|sys-power|hold|set|set-games|card|card-act|card-ok|card-fail|card-confirm|card-sys|card-sys-ok|card-sys-fail|card-nospare|card-exp|card-exp-confirm|card-exp-ok|card-exp-fail (&expande=parte|0)|card2|card2-confirm|card2-ok|card2-fail (&motivo=small|mounted|system|nocard|write|verify|other)|card2-full|sobre|sobre-lista (&pacote=N)|bri|bri-act|reset|edge|report · energia: tela=energia|energia-prot|energia-crit|energia-oc|energia-off · overclock do jogo: tela=jogo-oc|jogo-oc-glob|jogo-oc-on|jogo-oc-off|jogo-oc-psp|jogo-oc-psp-glob|jogo-oc-psp-on|jogo-oc-psp-off · relógio: &relogio=a|b|c|off · &hora=nunca|HH:MM · tela=clk-grid|clk-search|clock|clock-never|time|time-set|time-confirm · save states: tela=slots-lista|slots-lista-novo|slots-lista-auto|slots-lista-muitos|slots-lista-nenhum|slots-lista-apagar|slots-lista-apagar-auto · dica do Fn: &fn=centro|fim · &fnescopo=dock|todas · &fnalvo=dica|botao · fotos (21.1): tela=dock-fotos|dock-sem-fotos|fotos|fotos-ver|fotos-apagar|fotos-ver-apagar|fotos-fim (&fotos=0|1|muitas|corrompida) · BIOS do MSX (msx-core 2.3): tela=msx-bios|msx-bios-fita|msx-bios-um · cores da tela (23.2): tela=cores|cores-lista|cores-ajuste[-con|-temp|-volta] · em qualquer tela: &cores=std|vivid|film|water|ice|noir|custom · &ajuste=saturação,contraste,temperatura (−10 a 10)</div>`;
  const $ = (s, r) => (r || document).querySelector(s);
  const stage = $('#stage'), box = $('#box');
  const cssv = n => getComputedStyle(stage).getPropertyValue(n).trim();

  /* ------------------------------------------------------------ tema, resolução, brilho */
  function applyTheme() {
    if (!themes.list().some(x => x.id === env.theme)) env.theme = themes.list()[0].id;
    S.th = themes.apply(stage, env.theme); syncGrid(); buildDock();       // o conjunto de logos (branco/colorido) vem do tema
    const lite = env.lite || !!(S.th.features && S.th.features.lite);
    stage.classList.toggle('lite', lite);
    // os valores do tema ficam em style inline e vencem a regra .lite do CSS: no modo lite, fixa sem animação e sem desfoque também aqui
    if (lite) { stage.style.setProperty('--t', '0s'); stage.style.setProperty('--blur', 'none'); }
    $('#theme').value = env.theme; $('#themedesc').textContent = S.th.description;
    save('theme', env.theme); renderAll();
  }
  function cycleTheme() {
    const l = themes.list(), i = l.findIndex(x => x.id === env.theme);
    env.theme = l[(i + 1) % l.length].id; applyTheme();
  }
  function applyRes() {
    // 'auto': a tela ocupa a janela e o layout se reorganiza sozinho (colunas, linhas, ícones visíveis) conforme o tamanho e a proporção
    let w, h, s;
    if (env.res === 'auto') { w = Math.max(280, Math.floor(innerWidth - 32)); h = Math.max(220, Math.floor(innerHeight - 150)); }
    else [w, h] = env.res.split('x').map(Number);
    stage.style.width = w + 'px'; stage.style.height = h + 'px';
    stage.style.fontSize = (Math.min(w / 640, h / 480) * 16) + 'px';     // a escala vem da menor dimensão, para nada estourar
    if (env.res === 'auto') s = 1;
    else if (env.real) { const inch = 3.5 * w / Math.hypot(w, h); s = (inch * env.ppi / (window.devicePixelRatio || 1)) / w; }   // largura física de uma tela de 3,5″
    else s = Math.min((innerWidth - 32) / w, (innerHeight - 150) / h, 1.6);
    stage.style.position = 'absolute'; stage.style.left = '0'; stage.style.top = '0';
    stage.style.transformOrigin = '0 0'; stage.style.transform = `scale(${s})`;
    box.style.width = (w * s) + 'px'; box.style.height = (h * s) + 'px';
    renderAll();
  }
  const applyBri = () => { $('#dim').style.opacity = String((1 - P.bri / 100) * 0.75); };

  /* ------------------------------------------------------------ helpers */
  /* indicadores de estado (sem relógio: estes aparelhos não guardam a hora). Bateria sempre; Wi-Fi/BT só quando conectados */
  function status() {
    stage.classList.remove('clk-a', 'clk-b', 'clk-c'); stage.classList.add('clk-' + CLK.pos);
    const ct = clockText(); document.querySelectorAll('.clk').forEach(e => { e.textContent = ct; });
    document.querySelectorAll('.batt').forEach(e => (e.innerHTML = battHtml(BAT.p, BAT.st)));
    const net = (env.wifi && S.wifiConn >= 0 ? ICON_WIFI : '') + (env.bt && BT.connected() ? '<span>BT</span>' : '');
    document.querySelectorAll('.net').forEach(e => (e.innerHTML = net));
  }
  /* low-battery warning: the theme's short toast, once per discharge at or below WARN_AT (re-armed by charging or a higher level) */
  function checkBattery(force) {
    if (BAT.st !== 'discharging' || BAT.p > WARN_AT) { BAT.warned = false; if (!force) return; }
    else if (BAT.warned && !force) return;
    BAT.warned = true; toast(t('lowbatt') + ' ' + BAT.p + '%', 4000);
  }
  /* launcher-adjustments 13.1 · D11 (P-106): the Fn hint sits in the middle of the bottom bar, under the physical Fn button.
     Review overrides (not saved): &fn=centro|fim (centro = new layout, fim = old: Fn last in the row);
     &fnescopo=dock|todas (dock = only the console list shows the Fn hint; todas = the game grid, Settings, screenshots and files too);
     &fnalvo=dica|botao (dica = the whole "Fn Menu" hint centred; botao = only the round Fn badge centred, its label to the right). */
  const FN = { pos: QS.get('fn') === 'fim' ? 'fim' : 'centro', scope: QS.get('fnescopo') === 'todas' ? 'todas' : 'dock', target: QS.get('fnalvo') === 'botao' ? 'botao' : 'dica' };
  const chip = ([k, v], cls) => `<span${cls ? ` class="${cls}"` : ''}><b${/[◀▶▲▼]/.test(k) ? ' class="nav"' : ''}>${k}</b>${v}</span>`;   // setas ganham a classe .nav
  /* 15.8 (user, 2026-12-02): the Nintendo layout's order, the face buttons last as Y, X, B, A
     (B left of A, Y left of X); arrows, Fn and the rest first, as given (stable sort) */
  const FACE = { Y: 1, X: 2, B: 3, A: 4 };
  const hints = (el, items) => {
    items = items.slice().sort((p, q) => (FACE[p[0]] || 0) - (FACE[q[0]] || 0));
    const fi = items.findIndex(([k]) => k === 'Fn');
    const centred = FN.pos === 'centro' && fi >= 0;
    el.classList.toggle('fnc', centred);
    el.classList.toggle('fnb', centred && FN.target === 'botao');
    if (!centred) { el.innerHTML = items.map(it => chip(it)).join(''); return; }
    /* three columns: the side groups take equal widths (minmax(0, 1fr)), so the middle column's centre is the bar's centre;
       the other hints split in two, the first half on the left (pressed against the centre), the rest on the right.
       botao: the middle column holds only the Fn badge; its label opens the right group */
    const rest = items.filter((_, i) => i !== fi), half = Math.ceil(rest.length / 2);
    const mid = FN.target === 'botao' ? `<span class="fnh"><b>Fn</b></span>` : chip(items[fi], 'fnh');
    const lab = FN.target === 'botao' ? `<span class="fnl">${items[fi][1]}</span>` : '';
    el.innerHTML = `<div class="hside l">${rest.slice(0, half).map(it => chip(it)).join('')}</div>${mid}<div class="hside r">${lab}${rest.slice(half).map(it => chip(it)).join('')}</div>`;
  };
  const withFn = items => FN.scope === 'todas' ? [...items, ['Fn', t('menuHint')]] : items;   // 13.1 scope variant
  let toastT;
  function toast(msg, ms) { const e = $('#toast'); e.textContent = msg; e.classList.add('on'); clearTimeout(toastT); toastT = setTimeout(() => e.classList.remove('on'), ms || 1600); }
  function show(name) {
    S.screen = name;
    ['dock', 'games', 'set', 'shots', 'files', 'store'].forEach(n => $('#s-' + n).classList.toggle('on', n === name));
    if (name !== 'set') stopSys();
    status();
  }
  function renderAll() {
    renderDock();
    if (S.screen === 'games') renderGames();
    if (S.screen === 'shots') renderShots();
    if (S.screen === 'files') renderFiles();
    if (S.screen === 'store') renderStore();
    if (S.screen === 'set') renderSettings();
    if (S.menu) renderMenu();
  }

  /* ------------------------------------------------------------ Dock (rotação infinita) */
  function buildDock() {
    const dock = $('#dock'); dock.innerHTML = '';
    dockItems().forEach(it => {
      const el = document.createElement('div'); el.className = 'ditem';
      const set = (S.th && S.th.tokens['logo-set']) || 'white';
      if (it.kind === 'fav') el.innerHTML = '<div><span class="glyph">★</span></div>';
      else if (it.kind === 'set') el.innerHTML = '<div><span class="glyph">⚙</span></div>';
      else if (it.kind === 'shots') el.innerHTML = `<div>${ICON_SHOTS}</div>`;
      else if (it.kind === 'files') el.innerHTML = `<div>${ICON_FOLDER}</div>`;
      else if (it.kind === 'store') el.innerHTML = `<div>${Lume.storage.ICON}</div>`;
      else {
        // logo oficial da marca (SVG copiado do tema de ES do usuário); sem logo, cai na sigla
        el.innerHTML = it.c.logo ? `<div class="lg"><img class="logo" alt="${it.c.abbr}" src="assets/logos/${set}/${it.c.id}.svg"></div>` : `<div>${it.c.abbr}</div>`;
        el.style.setProperty('--h', it.c.hue);
        // launcher-adjustments 1.3 / D6: the theme's [systems.<id>] keys override the general icon tokens on this item only
        const sy = themes.systemTokens(S.th, it.c.id);
        for (const k in sy) el.style.setProperty('--' + k, sy[k]);
        el.dataset.sys = it.c.id;
      }
      if (it.kind !== 'console') el.style.setProperty('--h', it.kind === 'fav' ? 45 : 210);
      dock.appendChild(el);
    });
  }
  function renderDock() {
    const els = $('#dock').children, N = els.length; if (!N) return;
    /* ampliação estilo macOS: o ícone em foco cresce, os vizinhos crescem menos (gaussiana) e empurram os demais;
       quantos ícones aparecem depende da largura da tela (em "em"), então se adapta a qualquer tamanho */
    const fs = parseFloat(getComputedStyle(stage).fontSize) || 16, num = n => parseFloat(cssv(n));
    const icon = num('--icon') || 6, gap = num('--dock-gap') || .6, peak = num('--mag-peak') || 1.5, base = num('--mag-base') || .8, sig = num('--mag-spread') || .8;
    const half = (stage.clientWidth || 640) / fs / 2 - .1;           // metade da largura útil (quase a tela toda: sem pontinhos, o Dock usa o espaço)
    const sc = d => base + (peak - base) * Math.exp(-(d * d) / (2 * sig * sig));
    const maxD = Math.min(Math.floor(N / 2), 8), pos = [0];
    for (let k = 1; k <= maxD; k++) pos[k] = pos[k - 1] + (icon * sc(k - 1) + icon * sc(k)) / 2 + gap;
    for (let i = 0; i < N; i++) {
      const el = els[i]; let d = i - S.dock;
      if (d > N / 2) d -= N; if (d < -N / 2) d += N;              // caminho mais curto no anel
      const ad = Math.abs(d), k = Math.min(ad, maxD), s = sc(ad);
      const hidden = ad > maxD || pos[k] + icon * sc(k) / 2 > half;
      // sem animar quando o item entra ou sai de vista (atravessa a borda do anel)
      el.classList.toggle('nt', hidden || !!el._h); el._h = hidden;
      const x = Math.sign(d) * pos[k] * fs, y = -(s - base) * icon * fs * .15;      // o foco também sobe um pouco
      el.style.transform = `translate(${x}px, ${y}px) scale(${s})`;
      el.style.opacity = hidden ? 0 : Math.max(.5, 1 - ad * .16);
      el.style.zIndex = String(20 - ad);
      el.classList.toggle('sel', d === 0);
    }
    const it = dockItems()[S.dock]; let name, sub;
    if (it.kind === 'fav') { name = t('fav'); sub = nGames(favList().length); }
    else if (it.kind === 'set') { name = t('set'); sub = t('setsub'); }
    else if (it.kind === 'shots') { name = t('shots'); sub = data.shots.length + ' ' + t(data.shots.length === 1 ? 'img1' : 'imgs'); }
    else if (it.kind === 'files') { name = t('files'); sub = '/' + files.rootName; }
    else if (it.kind === 'store') { name = t('st_title'); sub = t('st_sub'); }
    else { name = it.c.sub; sub = nGames(gamesOf(it.id).length); }
    $('#dock-label h1').textContent = name; $('#dock-label p').textContent = sub;
    hints($('#s-dock .hints'), [['◀▶', t('move')], ['A', t('sel')], ['Fn', t('menuHint')]]);   // D19: the Fn hint in the Dock footer
    status();
  }

  /* ------------------------------------------------------------ Grade de jogos */
  let COLS = 4, ROWS = 2;
  /* layout responsivo: colunas, linhas e itens visíveis saem do tamanho real da tela (em "em") e não de números fixos.
     Base: a grade do tema (cols x rows) vale para 40em x 30em (640x480); telas mais largas ganham colunas, mais altas ganham linhas. */
  const syncGrid = () => {
    const fs = parseFloat(getComputedStyle(stage).fontSize) || 16, W = (stage.clientWidth || 640) / fs, H = (stage.clientHeight || 480) / fs;
    const tk = S.th ? S.th.tokens : {}, bc = +tk.cols || 4, br = +tk.rows || 2;
    COLS = Math.max(3, Math.min(6, Math.round(bc * W / 40))); ROWS = H >= 38 ? br + 1 : br;
    SC = W >= 48 ? 4 : 3; SR = H >= 38 ? 3 : 2; FR = Math.max(4, Math.min(12, Math.floor((H - 8.5) / 2.55)));
    stage.style.setProperty('--cols', COLS); stage.style.setProperty('--rows', ROWS); stage.style.setProperty('--scols', SC); stage.style.setProperty('--srows', SR);
  };
  const favList = () => { const out = []; CONSOLES.forEach(c => gamesOf(c.id).forEach(g => { if (favs.has(g.id)) out.push(g); })); return out; };
  /* busca: filtra pelo nome sem diferenciar maiúsculas nem acentos; todas as palavras digitadas precisam aparecer */
  const normTxt = s => String(s).normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
  function filterGames(list, text) {
    const q = normTxt(text || '').trim(); if (!q) return list;
    const words = q.split(/\s+/);
    return list.filter(g => { const n = g._n || (g._n = normTxt(g.title)); return words.every(w => n.includes(w)); });
  }
  let curKey = '', curList = [];
  function curGames() {                                // lista exibida: o console (ou Favoritos) já filtrado pela busca; em cache, pois é chamada a cada tecla
    const it = dockItems()[S.dock], key = it.id + '|' + normTxt(S.q) + '|' + favs.size + '|' + (env.demo ? 1 : 0);
    if (key !== curKey) { curKey = key; curList = filterGames(it.kind === 'fav' ? favList() : gamesOf(it.id), S.q); }
    return curList;
  }
  function openGames() { S.g = 0; S.top = 0; S.q = ''; show('games'); renderGames(); }
  function renderGames() {
    syncGrid();
    const it = dockItems()[S.dock], list = curGames();
    $('#s-games .ghead').innerHTML = `${CLK_B}<span class="hl">${it.kind === 'fav' ? t('fav') : it.c.sub}${S.q ? ' · “' + esc(S.q) + '”' : ''}</span>${CLK_C}<span class="r">${CLK_A}<span class="batt"></span></span>`;
    $('#gcount').textContent = list.length ? (S.g + 1) + ' / ' + list.length : '0';   // pending approval: counter moved from the header to the bottom-right, above the hints
    const grid = $('#grid');
    if (!list.length) { grid.style.display = 'none'; $('#gtitle').textContent = ''; ensureEmpty(true); }
    else {
      ensureEmpty(false); grid.style.display = 'grid';
      const row = Math.floor(S.g / COLS);
      if (row < S.top) S.top = row; if (row > S.top + ROWS - 1) S.top = row - ROWS + 1;
      let html = '';
      for (let i = S.top * COLS; i < Math.min(list.length, (S.top + ROWS) * COLS); i++) {   // só a janela visível
        const g = list[i];
        html += `<div class="tile${i === S.g ? ' sel' : ''}"><img alt="" decoding="async" data-i="${i}" src="${art(g)}">${favs.has(g.id) ? '<span class="fav">★</span>' : ''}${hasOverride(g) ? '<span class="ovr">⚙</span>' : ''}${g.sd ? `<span class="sdt">${g.sd}</span>` : ''}</div>`;   // ⚙ = jogo com emulador/opção própria
      }
      grid.innerHTML = html;
      const gt = $('#gtitle'), cur = list[S.g];
      gt.classList.toggle('two', !!cur.sd);
      if (cur.sd) gt.innerHTML = `<span class="gn">${esc(cur.title)}</span><span class="sd">(${cur.sd})</span>`; else gt.textContent = cur.title;
    }
    hints($('#s-games .hints'), withFn([['A', t('sel')], ['X', t('search')], ...(it.kind === 'console' ? [['Y', t('console')]] : []), ['B', t('back')]]));
    status();
  }
  function ensureEmpty(on) {
    let e = $('#empty');
    if (on) { if (!e) { e = document.createElement('div'); e.id = 'empty'; $('#s-games').insertBefore(e, $('#gtitle')); } e.textContent = t(S.q ? 'noresults' : 'nofavs'); e.style.whiteSpace = 'pre-line'; }
    else if (e) e.remove();
  }

  /* ------------------------------------------------------------ Busca (teclado na tela) */
  const KB_ROWS = [['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'], 'QWERTYUIOP'.split(''), 'ASDFGHJKL'.split(''), 'ZXCVBNM'.split(''), ['space', 'back', 'clear', 'ok']];
  const kbLabel = k => (k === 'space' ? t('keySpace') : k === 'back' ? '⌫' : k === 'clear' ? t('keyClear') : k === 'ok' ? 'OK' : k);
  const kbBase = () => { const it = dockItems()[S.dock]; return it.kind === 'fav' ? favList() : gamesOf(it.id); };
  function openSearch() { S.kb = { text: S.q || '', r: 1, c: 0 }; renderKb(); $('#o-kb').classList.add('on'); }
  function renderKb() {
    const kb = S.kb, n = filterGames(kbBase(), kb.text).length;                  // contagem ao vivo, a cada letra
    $('#o-kb').innerHTML = `<div class="kq"><span class="kt">${esc(kb.text)}<i class="cur"></i></span><span class="kc">${nGames(n)}</span></div><div class="kk">` +
      KB_ROWS.map((row, r) => `<div class="kr">${row.map((k, c) => `<span class="key${k.length > 1 ? ' w' : ''}${r === kb.r && c === kb.c ? ' sel' : ''}">${kbLabel(k)}</span>`).join('')}</div>`).join('') + '</div><div class="hints"></div>';
    hints($('#o-kb .hints'), [['A', t('sel')], ['B', 'OK']]);
  }
  function closeSearch() { S.q = S.kb.text.trim(); S.kb = null; $('#o-kb').classList.remove('on'); S.g = 0; S.top = 0; renderGames(); }
  const kbType = ch => { S.kb.text = (S.kb.text + ch).slice(0, 24); };
  function kbKey(k) {                                  // D-pad move pelas teclas, A digita, B fecha e aplica a busca
    const kb = S.kb;
    if (k === 'B') return closeSearch();
    if (k === 'L') kb.c = Math.max(0, kb.c - 1);
    else if (k === 'R') kb.c = Math.min(KB_ROWS[kb.r].length - 1, kb.c + 1);
    else if (k === 'U') { kb.r = Math.max(0, kb.r - 1); kb.c = Math.min(kb.c, KB_ROWS[kb.r].length - 1); }
    else if (k === 'D') { kb.r = Math.min(KB_ROWS.length - 1, kb.r + 1); kb.c = Math.min(kb.c, KB_ROWS[kb.r].length - 1); }
    else if (k === 'A') {
      const key = KB_ROWS[kb.r][kb.c];
      if (key === 'ok') return closeSearch();
      if (key === 'back') kb.text = kb.text.slice(0, -1); else if (key === 'clear') kb.text = ''; else kbType(key === 'space' ? ' ' : key);
    }
    renderKb();
  }
  /* L1/R1: salto proporcional ao tamanho da lista (cruza ~1000 jogos em poucos toques) e que acelera se o botão for repetido */
  function jumpSize(n) {
    const base = Math.max(COLS * ROWS, Math.ceil(n / 16 / COLS) * COLS), now = Date.now();
    S.jk = now - S.jt < 380 ? Math.min(S.jk + 1, 3) : 0; S.jt = now;
    return base * (1 + S.jk);
  }

  /* ------------------------------------------------------------ Menu do jogo */
  const coresOfId = cid => data.consoleOf(cid).cores.map(data.coreName);
  const valuesFor = (cid, key) => key === 'core' ? coresOfId(cid) : key === 'aspect' ? ASPECTS : key === 'oc' || key === 'perf' ? ['on', 'off'] : key === 'smooth' ? SMOOTH : SHADERS;   // 'oc' (overclock-and-factory-settings 6.1, D7): per game only, cycles Default / On / Off
  const sysDefault = (cid, key) => key === 'core' ? coresOfId(cid)[0] : key === 'aspect' ? 'core' : key === 'smooth' ? SMOOTH_SYS[cid] || 'off' : 'none';
  const optLabel = (k, v) => k === 'core' ? v : k === 'aspect' ? (v === 'core' ? t('coreAspect') : '4:3') : k === 'smooth' ? t('sm_' + v) : t('sh_' + v);
  const hasOverride = g => !!GOV[g.id] && Object.keys(GOV[g.id]).length > 0;
  function eff(g) {                                    // valor efetivo de cada opção e de onde ele vem ('game' | 'console' | 'sys')
    const out = { src: {} };
    ['core', 'aspect', 'smooth', 'shader'].forEach(k => {
      const vals = valuesFor(g.cid, k), go = (GOV[g.id] || {})[k], cd = (CDEF[g.cid] || {})[k];
      if (go && vals.includes(go)) { out[k] = go; out.src[k] = 'game'; }
      else if (cd && vals.includes(cd)) { out[k] = cd; out.src[k] = 'console'; }
      else { out[k] = sysDefault(g.cid, k); out.src[k] = 'sys'; }
    });
    return out;
  }
  function cycleGame(g, key, dir) {                    // lista do jogo: [Padrão, ...valores]; "Padrão" apaga o override do jogo
    const vals = ['', ...valuesFor(g.cid, key)], cur = (GOV[g.id] || {})[key] || '';
    const nxt = vals[(vals.indexOf(cur) + dir + vals.length) % vals.length];
    const o = Object.assign({}, GOV[g.id]); if (nxt) o[key] = nxt; else delete o[key];
    if (Object.keys(o).length) GOV[g.id] = o; else delete GOV[g.id];
    save('gov', GOV);
  }
  /* overclock-and-factory-settings 8.1 (D9): performance mode by game, by system, then the line of the Energy panel. "Default" is
     the absence of the line in power.conf (performance_game, performance_system, performance). */
  const perfOf = (g, cid) => (g && (GOV[g.id] || {}).perf) || (CDEF[cid] || {}).perf || (ENERGY.perf ? 'on' : 'off');
  function cyclePerfConsole(cid, dir) {                // unlike the other console rows this one has Default (it follows the Energy line)
    const vals = ['', 'on', 'off'], cur = (CDEF[cid] || {}).perf || '', nxt = vals[(vals.indexOf(cur) + dir + 3) % 3];
    const o = Object.assign({}, CDEF[cid]); if (nxt) o.perf = nxt; else delete o.perf;
    if (Object.keys(o).length) CDEF[cid] = o; else delete CDEF[cid];
    save('cdef', CDEF);
  }
  function cycleConsole(cid, key, dir) {               // padrão do console: só valores; voltar ao padrão do sistema apaga a chave
    if (key === 'perf') { cyclePerfConsole(cid, dir); return; }
    const vals = valuesFor(cid, key), cur = eff({ id: '', cid })[key];
    const nxt = vals[(vals.indexOf(cur) + dir + vals.length) % vals.length];
    const o = Object.assign({}, CDEF[cid]); if (nxt === sysDefault(cid, key)) delete o[key]; else o[key] = nxt;
    if (Object.keys(o).length) CDEF[cid] = o; else delete CDEF[cid];
    save('cdef', CDEF);
  }
  const cycleOpt = (m, key, dir) => (m.kind === 'console' ? cycleConsole(m.cid, key, dir) : cycleGame(m.g, key, dir));
  /* controller-profiles 1.3: the rows "Controle" and "Botões" (src/pads.js). Simulated: the choice lives until the page reloads */
  const PADS = {};
  const padState = m => { const g = m.g || {}, sys = m.cid || g.cid; return Lume.pads.SYSTEMS[sys] ? PADS[g.id || sys] || (PADS[g.id || sys] = { sys, pad: 0, prof: 0, row: 0, own: false }) : null; };
  function padRows(m) {
    const s = padState(m); if (!s) return [];
    const val = v => (s.own || m.kind === 'console' ? v : t('inherit') + ' (' + v + ')');
    return Lume.pads.rows(s).map(k => (k === 'pad' ? { k: 'pad', l: t('pad'), v: val(Lume.pads.padName(s, t)), cyc: true, ovr: s.own } : { k: 'map', l: t('map'), v: val(Lume.pads.profName(s, t)), cyc: true, ovr: s.own }));
  }
  function openPads(m) {                               // A on one of the two rows: the drawing
    const s = padState(m); s.scope = m.kind === 'console' ? 'console' : 'game'; s.row = m.opts[m.i].k === 'map' ? 9 : 0;
    S.menu = { kind: 'pads', s, old: { pad: s.pad, prof: s.prof, own: s.own }, back: m }; renderMenu();
  }
  function openConsoleMenu() {                         // Y na grade de jogos: opções padrão do console inteiro
    const it = dockItems()[S.dock]; if (it.kind !== 'console') return;
    S.menu = { kind: 'console', cid: it.id, i: 0 }; renderMenu(); $('#o-menu').classList.add('on');
  }
  function openMenu() { const g = curGames()[S.g]; if (!g) return; S.menu = { g, i: 0, slots: false }; renderMenu(); $('#o-menu').classList.add('on'); }
  function closeMenu() { S.menu = null; $('#o-menu').classList.remove('on', 'top'); if (S.screen === 'games') renderGames(); else if (S.screen === 'set') renderSettings(); }   // redesenha: o selo de "opção própria" pode ter mudado
  const slotName = k => (k === 'a' ? t('auto') : t('slot') + ' ' + k);
  const rowsHtml = (opts, cur) => opts.map((o, i) =>
    `<div class="opt${i === cur ? ' sel' : ''}${o.dis ? ' dis' : ''}"><span class="l">${o.th ? `<img class="sth" alt="" src="${o.th}">` : ''}<span class="lt">${o.l}</span></span><span class="v${o.ovr ? ' ov' : ''}">${o.cyc && i === cur ? '‹ ' + o.v + ' ›' : (o.v || '')}</span></div>`).join('');
  function renderMenu() {
    const m = S.menu;
    /* 12.1: the save state slots take a sheet of their own (src/slots.js); the delete confirmation (m.del) uses the
       standard confirmation sheet, so the full-size slot sheet style is off while it is up */
    const ssOn = !!(m.slots && window.Lume.slots), ssBig = ssOn && !m.del;
    $('#o-menu').classList.toggle('ss', ssBig); $('#o-menu .sheet').classList.toggle('ss', ssBig);
    if (ssOn) {
      const o = eff(m.g), list = m.sample || savesOf(m.g, o.core);
      $('#o-menu .sheet').innerHTML = window.Lume.slots.html(m, { t, title: m.g.title, core: o.core, list });
      return;
    }
    $('#o-menu .sheet').classList.toggle('pads', m.kind === 'pads');
    if (m.kind === 'pads') { $('#o-menu .sheet').innerHTML = Lume.pads.html(m.s, t); return; }
    if (m.kind === 'adv') return renderAdvConfirm(m);   // 8.1: vertical confirmation with the warning
    if (m.kind === 'shotdel') {                          // 21.1: delete a picture (Apagar on top, Cancelar focused)
      const s = data.shots[m.at];
      m.opts = [{ k: 'yes', l: t('shotDel') }, { k: 'no', l: t('no') }];
      $('#o-menu .sheet').innerHTML = `<div class="sbody"><h2>${t('shotDelAsk')}</h2><div class="sub">${esc([shotCap(s), s.d].filter(Boolean).join(' · '))} · ${t('shotDelNote')}</div>` +
        m.opts.map((o, i) => `<div class="opt${i === m.i ? ' sel' : ''}"><span class="l">${o.l}</span></div>`).join('') + '</div>';
      return;
    }
    if (m.kind === 'link') { $('#o-menu .sheet').innerHTML = Lume.link.html(m, t, art); return; }   // lume-link 5.1 (src/link.js)
    if (m.kind === 'bios') { $('#o-menu .sheet').innerHTML = Lume.bios.html(m, t); return; }   // msx-core 2.3 (src/bios.js)
    if (m.kind === 'power' || m.kind === 'reset' || m.kind === 'settime' || m.kind === 'optimize' || m.kind === 'expand' || m.kind === 'card2' || m.kind === 'format2') {   // regra de toda confirmação (2026-11-17): a afirmativa em cima, Cancelar embaixo e com o foco; D8: só cima/baixo movem o foco
      const rs = m.kind === 'reset', st = m.kind === 'settime', op = m.kind === 'optimize', ex = m.kind === 'expand', c2 = m.kind === 'card2', f2 = m.kind === 'format2';   // 'format2' = Formatar cartão 2 (second-card 1.3); 'reset' = Recomeçar o aprendizado (4.1, D12); 'settime' = Acertar a hora (3.1); 'optimize' = Otimizar agora (15.3); 'expand' = Expandir até o fim do cartão (15.10); 'card2' = Instalar no cartão 2 (20.1)
      m.opts = [{ k: 'yes', l: t(f2 ? 'f2Yes' : c2 ? 'c2Yes' : ex ? 'expandYes' : op ? 'optimizeYes' : st ? 'apply' : rs ? 'yesNo' : 'yes') }, { k: 'no', l: t('no') }];
      $('#o-menu .sheet').innerHTML = `<div class="sbody"><h2>${t(f2 ? 'f2Title' : c2 ? 'c2Row' : ex ? 'expand' : op ? 'trimNow' : st ? 'settime' : rs ? 'resetLearn' : 'power')}</h2><div class="sub">${st ? fmtDT(m.dt) : f2 ? t(FMT.games === null ? 'f2AskBlind' : 'f2Ask').replace('{x}', CARD2.size).replace('{g}', FMT.games).replace('{s}', FMT.saves) : c2 ? t('c2Ask').replace('{x}', CARD2.size) : t(ex ? 'expandAsk' : op ? 'optimizeAsk' : rs ? 'resetAsk' : 'powerAsk')}</div>` +
        m.opts.map((o, i) => `<div class="opt${i === m.i ? ' sel' : ''}"><span class="l">${o.l}</span></div>`).join('') + '</div>';
      return;
    }
    if (m.kind === 'console') {                        // padrão do console: vale para todo jogo que não tem opção própria
      const c = data.consoleOf(m.cid), o = eff({ id: '', cid: m.cid });
      const n = gamesOf(m.cid).filter(hasOverride).length, lset = (S.th && S.th.tokens['logo-set']) || 'white';
      const row = k => ({ k, l: t(k === 'core' ? 'emu' : k), v: optLabel(k, o[k]), cyc: true, ovr: o.src[k] === 'console' });
      const cp = (CDEF[m.cid] || {}).perf;
      const perfRow = { k: 'perf', l: t('perfRow'), v: cp ? t(cp) : t('inherit') + ' (' + t(perfOf(null, '')) + ')', cyc: true, ovr: !!cp };   // 8.1
      m.opts = [row('core'), row('aspect'), ...(data.isRetroarch(o.core) ? [row('smooth')] : []), ...padRows(m), perfRow, { k: 'clear', l: t('clearGames'), v: String(n), dis: n === 0 }];
      m.i = Math.min(m.i, m.opts.length - 1);
      const mark = c.logo ? `<img class="big clogo" alt="${esc(c.abbr)}" src="assets/logos/${lset}/${c.id}.svg">` : `<b>${esc(c.abbr)}</b>`;
      $('#o-menu .sheet').innerHTML = `<div class="cover">${mark}</div><div class="sbody"><h2>${esc(c.sub)}</h2><div class="sub">${t('consoleOpts')}</div>` + rowsHtml(m.opts, m.i) + '</div>';
      return;
    }
    const g = m.g, o = eff(g); let opts;
    // cada opção mostra o valor do jogo (destacado) ou "Padrão (valor herdado do console/sistema)"
    const optRow = k => ({ k, l: t(k === 'core' ? 'emu' : k), v: o.src[k] === 'game' ? optLabel(k, o[k]) : t('inherit') + ' (' + optLabel(k, o[k]) + ')', cyc: true, ovr: o.src[k] === 'game' });
    /* overclock-and-factory-settings 6.1 (D7): any emulator, libretro or standalone. Default follows the Overclock line of the
       Energy panel and shows the value it resolves to; no confirmation. Simulated: on the device it is the `overclock_game <key> on|off` line of power.conf. */
    const ocRow = () => { const go = (GOV[g.id] || {}).oc; return { k: 'oc', l: t('oclock'), v: go ? t(go) : t('inherit') + ' (' + t(ENERGY.oc ? 'on' : 'off') + ')', cyc: true, ovr: !!go }; };
    const perfGame = () => { const go = (GOV[g.id] || {}).perf; return { k: 'perf', l: t('perfRow'), v: go ? t(go) : t('inherit') + ' (' + t(perfOf(null, g.cid)) + ')', cyc: true, ovr: !!go }; };   // 8.1
    if (!m.slots) {
      const has = savesOf(g, o.core).length > 0, other = has ? 0 : savesElse(g, o.core);   // save state é do core: avisa se existem em outro
      opts = [{ k: 'play', l: t('play') },
              ...(LINK.on && (m.linkable || ['gba', 'gb', 'gbc'].includes(g.cid)) ? [{ k: 'link', l: t('lkPlay'), v: Lume.link.PEER.name }] : []),   // lume-link 5.1: only with a console on the cable and a game that links
              { k: 'state', l: t('state'), v: has ? '' : (other ? other + ' ' + t('otherCore') : t('nosave')), dis: !has },
              optRow('core'), optRow('aspect'),
              ...(data.isRetroarch(o.core) ? [optRow('smooth')] : []),             // só em core do RetroArch; a linha Shader saiu até haver shaders (P-68)
              ...padRows(m), ocRow(), perfGame(),
              { k: 'fav', l: favs.has(g.id) ? t('favDel') : t('favAdd'), v: favs.has(g.id) ? '★' : '☆' }];
    } else opts = savesOf(g, o.core).map(s => ({ k: 'slot:' + s.k, l: slotName(s.k), v: s.d, th: s.th }));
    if (m.sub) opts = opts.filter(x => x.cyc);                             // the app keeps the game's options in a sheet of their own (Row::Settings)
    m.opts = opts; m.i = Math.min(m.i, opts.length - 1);
    // a capa do jogo fica em destaque à esquerda; as opções à direita
    $('#o-menu .sheet').innerHTML = `<div class="cover"><img class="big" alt="" src="${art(g)}"></div><div class="sbody"><h2>${esc(g.title)}${sdOf(g)}</h2><div class="sub">${g.abbr}${m.slots ? ' · ' + o.core + (savesOf(g, o.core).some(s => s.demo) ? ' · demo' : '') : ''}</div>` + rowsHtml(opts, m.i) + '</div>';
  }
  function menuKey(k) {
    const m = S.menu;
    if (m.kind === 'link') {                            // lume-link 5.1
      const r = Lume.link.key(m, k);
      if (r) { closeMenu(); if (r === 'restored') toast(t('lkRstDone')); } else renderMenu();
      return;
    }
    if (m.kind === 'bios') { if (k === 'A' || k === 'B') closeMenu(); return; }   // msx-core 2.3: one OK, back to the same game
    if (m.slots && window.Lume.slots) {                // 12.1: slot screen keys (src/slots.js)
      const r = window.Lume.slots.key(m, k);
      if (r === 'back') { if (m.sample) closeMenu(); else { m.slots = false; m.i = 1; renderMenu(); } }
      else if (r && r.slot) launch(m.g, r.slot);
      else if (r && r.fresh) launch(m.g, null, t('ss_freshNote').replace('{n}', window.Lume.slots.label(t, r.fresh)));
      else if (r && r.remove) {                        // delete confirmed: the state and its picture leave the card together
        const name = window.Lume.slots.label(t, r.remove);
        removeSave(m, r.remove); renderMenu(); toast(t('ss_deleted').replace('{n}', name));
      }
      else renderMenu();
      return;
    }
    if (m.kind === 'pads') {                            // controller-profiles 1.3: A keeps, B undoes; both go back to the options
      if (Lume.pads.press(m.s, k)) { if (k === 'A') m.s.own = true; else Object.assign(m.s, m.old); S.menu = m.back; }
      renderMenu(); return;
    }
    if (k === 'U') { m.i = (m.i + m.opts.length - 1) % m.opts.length; renderMenu(); }
    else if (k === 'D') { m.i = (m.i + 1) % m.opts.length; renderMenu(); }
    else if ((k === 'L' || k === 'R') && m.opts[m.i] && ['pad', 'map'].includes(m.opts[m.i].k)) { const s = padState(m); Lume.pads.turn(s, m.opts[m.i].k === 'pad' ? 'pad' : 'prof', k === 'R' ? 1 : -1); s.own = true; renderMenu(); }
    else if ((k === 'L' || k === 'R') && m.opts[m.i] && m.opts[m.i].cyc) { cycleOpt(m, m.opts[m.i].k, k === 'R' ? 1 : -1); renderMenu(); }
    else if (k === 'B') { if (m.slots) { m.slots = false; m.i = 0; renderMenu(); } else closeMenu(); }
    else if (k === 'A') {
      const o = m.opts[m.i]; if (o.dis) return;
      if (m.kind === 'power') { closeMenu(); if (o.k === 'yes') shutdown(); return; }
      if (m.kind === 'shotdel') { const at = m.at; closeMenu(); if (o.k === 'yes') shotDelete(at); return; }   // 21.1
      if (m.kind === 'reset') { closeMenu(); if (o.k === 'yes') resetLearning(); return; }
      if (m.kind === 'optimize') { closeMenu(); if (o.k === 'yes') shutdown('reboot'); return; }   // 15.3: the optimization runs at the next boot
      if (m.kind === 'expand') { closeMenu(); if (o.k === 'yes') { expandDone(); shutdown('reboot'); } return; }   // 15.10: the expansion runs at the next boot
      if (m.kind === 'card2') { closeMenu(); if (o.k === 'yes') { card2Done(QS.get('motivo') || ''); renderSettings(); toast(t('ld_tcard2') + '… (carregamento.html?tela=task&tarefa=card2)'); } return; }   // 20.1: runs now, with the long-task screen
      if (m.kind === 'format2') { closeMenu(); if (o.k === 'yes') { FMT.res = 'ok'; SD2.st = 'use'; SD2.free = FMT.free; renderSettings(); toast(t('ld_tformat2') + '… (carregamento.html?tela=task&tarefa=format2)'); } return; }   // second-card 1.3: runs now
      if (m.kind === 'settime') { const dt = m.dt; closeMenu(); if (o.k === 'yes') applyTime(dt); return; }   // Cancelar returns to the fields, as they were
      if (m.kind === 'adv') { const to = m.to; closeMenu(); if (o.k === 'yes') setAdv(to); return; }   // 8.1: Cancelar keeps the mode as it was
      if (o.k === 'pad' || o.k === 'map') { openPads(m); return; }
      if (o.cyc) { cycleOpt(m, o.k, 1); renderMenu(); return; }
      if (m.kind === 'console') {                    // única ação não cíclica do menu do console: limpar as opções próprias dos jogos
        if (o.k === 'clear') { gamesOf(m.cid).forEach(g => { delete GOV[g.id]; }); save('gov', GOV); toast(t('cleared')); renderMenu(); renderGames(); }
        return;
      }
      if (o.k === 'play') launch(m.g, null);
      else if (o.k === 'link') { S.menu = Lume.link.open(m.g, 'waiting'); renderMenu(); }
      else if (o.k === 'state') { m.slots = true; m.i = 0; renderMenu(); }
      else if (o.k === 'fav') {
        if (favs.has(m.g.id)) { favs.delete(m.g.id); toast(t('removed')); } else { favs.add(m.g.id); toast(t('added')); }
        save('favs', [...favs]); closeMenu();
        const list = curGames(); if (S.g >= list.length) S.g = Math.max(0, list.length - 1);
        renderGames(); renderDock();
      } else if (o.k.startsWith('slot:')) launch(m.g, o.k.slice(5));
    }
  }
  /* 12.1 (e): drops slot k of the effective core from the prototype's data (sample list, catalog saves or demo saves);
     on the device lume-core removes "<game>.state<N>" and its ".png" together, only inside the game's states folder */
  function removeSave(m, k) {
    if (m.sample) { const j = m.sample.findIndex(s => s.k === k); if (j >= 0) m.sample.splice(j, 1); }
    else {
      const o = eff(m.g), list = savesOf(m.g, o.core), s = list.find(x => x.k === k);
      if (s) { m.g.saves = m.g.saves.filter(x => x !== s && !(x.k === k && (x.core === s.core))); const j = list.indexOf(s); if (j >= 0 && s.demo) list.splice(j, 1); }
    }
    const o = eff(m.g);
    window.Lume.slots.afterRemove(m, 1 + (m.sample || savesOf(m.g, o.core)).length);   // rows = "New slot" + the saves left
  }
  function launch(g, slot, note) {                    // note (12.1): the caption of "start here" on an empty slot
    if (Lume.bios.missing(g).length) { S.menu = Lume.bios.open(g); renderMenu(); $('#o-menu').classList.add('on'); return; }   // msx-core 2.3: the game does not open
    closeMenu(); S.launching = true;
    const el = $('#launch');
    const o = eff(g);                                  // o que o runner receberia: core, aspecto e, se for RetroArch, shader
    const cfg = [o.core, o.aspect === 'core' ? t('coreAspect') : '4:3'].concat(data.isRetroarch(o.core) && o.shader !== 'none' ? [t('sh_' + o.shader)] : []).join(' · ');
    const cap = note || (slot ? (window.Lume.slots ? window.Lume.slots.label(t, slot) : slotName(slot)) : '');
    el.innerHTML = `${t('launching')} <b>${esc(g.title)}</b>${cap ? '<br><small>' + esc(cap) + '</small>' : ''}<small>${cfg}</small><small>${t('launchNote')}</small>`;
    el.classList.add('on');
    setTimeout(() => { el.classList.remove('on'); S.launching = false; }, 1800);
  }

  /* ------------------------------------------------------------ Arquivos (navegador de pastas: só abre imagem e .txt) */
  let FR = 8;                                          // linhas visíveis; syncGrid() recalcula conforme a altura da tela
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const FICON = {
    dir: `<svg viewBox="0 0 24 24" aria-hidden="true">${FOLDER_PATH} fill="currentColor"/></svg>`,
    image: ICON_SHOTS.replace(' class="gi"', ''),
    text: `<svg viewBox="0 0 24 24" aria-hidden="true">${DOC_PATH}<path d="M9 12h6M9 16h6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>`,
    file: `<svg viewBox="0 0 24 24" aria-hidden="true">${DOC_PATH}</svg>`
  };
  function openFiles() { S.fp = []; S.fi = 0; S.ftop = 0; show('files'); renderFiles(); }
  const fpath = () => { const s = [files.rootName, ...S.fp]; return (s.length > 2 ? '… / ' : '') + s.slice(-2).join(' / '); };
  function renderFiles() {
    const list = files.list(S.fp), box = $('#flist');
    $('#s-files .ghead').innerHTML = `${CLK_B}<span class="fpath">${esc(fpath())}</span>${CLK_C}<span class="r"><span>${list.length ? (S.fi + 1) + ' / ' + list.length : '0'}</span>${CLK_A}<span class="batt"></span></span>`;
    if (!list.length) box.innerHTML = `<div class="none">${t('emptyDir')}</div>`;
    else {
      if (S.fi < S.ftop) S.ftop = S.fi; if (S.fi > S.ftop + FR - 1) S.ftop = S.fi - FR + 1;
      let h = '';
      for (let i = S.ftop; i < Math.min(list.length, S.ftop + FR); i++) {       // só a janela visível
        const e = list[i];
        h += `<div class="frow${i === S.fi ? ' sel' : ''}${e.kind === 'file' ? ' dis' : ''}"><span class="fi">${FICON[e.kind]}</span><span class="fn">${esc(e.name)}</span><span class="fs">${e.kind === 'dir' ? e.size + ' ' + t('items') : files.fmtSize(e.size)}</span></div>`;
      }
      box.innerHTML = h;
    }
    hints($('#s-files .hints'), withFn([['A', t('openf')], ['B', S.fp.length ? t('up') : t('back')]]));
    status();
  }
  function filesKey(k) {
    const list = files.list(S.fp), n = list.length;
    if (k === 'B') {
      if (!S.fp.length) { show('dock'); renderDock(); return; }
      const from = S.fp.pop(); S.fi = Math.max(0, files.list(S.fp).findIndex(e => e.name === from)); S.ftop = 0;   // volta já na pasta de onde veio
      renderFiles(); return;
    }
    if (!n) return;
    if (k === 'U') S.fi = Math.max(0, S.fi - 1);
    else if (k === 'D') S.fi = Math.min(n - 1, S.fi + 1);
    else if (k === 'PL') S.fi = Math.max(0, S.fi - FR);
    else if (k === 'PR') S.fi = Math.min(n - 1, S.fi + FR);
    else if (k === 'A') {
      const e = list[S.fi];
      if (e.kind === 'dir') { S.fp.push(e.name); S.fi = 0; S.ftop = 0; }
      else if (e.kind === 'image') {
        const imgs = list.filter(x => x.kind === 'image'), where = '/' + [files.rootName, ...S.fp].join('/');
        S.vlist = imgs.map(x => ({ title: x.name, d: where, url: x.url })); S.vi = imgs.indexOf(e);
        S.view = true; renderView(); $('#o-view').classList.add('on'); return;
      } else if (e.kind === 'text') { openText(e); return; }
      else { toast(t('unsup')); return; }                                       // outros tipos aparecem, mas não abrem
    }
    renderFiles();
  }
  /* ------------------------------------------------------------ Storage (second-card 1.3, src/storage.js) */
  let storeT = null;
  function openStore() { Lume.storage.open(); show('store'); renderStore(); }
  function renderStore() {
    const v = Lume.storage.html(t, P.lang), up = Lume.storage.over(t);
    $('#s-store .ghead').innerHTML = `${CLK_B}<span class="hl">${v.head}</span>${CLK_C}<span class="r">${CLK_A}<span class="batt"></span></span>`;
    $('#sfoot').innerHTML = v.count; $('#slist').innerHTML = v.body; hints($('#s-store .hints'), v.hints);
    if (up) $('#o-menu .sheet').innerHTML = up;
    $('#o-menu').classList.toggle('on', !!up); status();
    if (Lume.storage.state.work && !storeT) storeT = setInterval(() => { const r = Lume.storage.tick(t); if (r !== true) { clearInterval(storeT); storeT = null; } renderStore(); if (r && r.toast) toast(r.toast); }, 120);
  }
  function storeKey(k) {
    const r = Lume.storage.key(k, t);
    if (r === 'exit') { show('dock'); renderDock(); return; }
    renderStore(); if (r && r.toast) toast(r.toast);
  }
  /* leitor de texto: ▲▼ rolam por linha, PgUp/PgDn (L1/R1) por página, A ou B fecham */
  function openText(e) {
    S.text = true; const ov = $('#o-text');
    ov.innerHTML = `<div class="th"><span>${esc(e.name)}</span><span class="tp"></span></div><pre>${esc(e.text === null ? t('toobig') : e.text)}</pre>`;
    ov.classList.add('on'); textPos();
  }
  function textPos() { const p = $('#o-text pre'), max = p.scrollHeight - p.clientHeight; $('#o-text .tp').textContent = max > 0 ? Math.round(p.scrollTop / max * 100) + '%' : ''; }
  function textKey(k) {
    const p = $('#o-text pre');
    if (k === 'A' || k === 'B') { S.text = false; $('#o-text').classList.remove('on'); return; }
    const line = parseFloat(getComputedStyle(p).fontSize) * 1.5, page = p.clientHeight * .9;
    if (k === 'U') p.scrollTop -= line; else if (k === 'D') p.scrollTop += line;
    else if (k === 'PL' || k === 'L') p.scrollTop -= page; else if (k === 'PR' || k === 'R') p.scrollTop += page;
    textPos();
  }

  /* ------------------------------------------------------------ Desligar o aparelho */
  function askReset() { S.menu = { kind: 'reset', i: 1 }; renderMenu(); $('#o-menu').classList.add('on'); }   // Sim on top, Cancelar focused
  function shutdown(kind) {                          // simulado; no aparelho: o launcher sai com 0 (desligar) ou 66 (reiniciar), D19
    S.off = true;
    const el = $('#launch');
    el.innerHTML = `${t(kind === 'reboot' ? 'reboot1' : 'off1')}<small>${t('off2')}</small>`; el.classList.add('on');
    setTimeout(() => { if (S.off) el.innerHTML = ''; }, 1500);   // some o texto e fica só a tela preta
  }

  function suspend() {                               // 4.1 (D11): no confirmation; any key "wakes" and the launcher is exactly where it was
    S.off = 'sleep';
    const el = $('#launch');
    el.innerHTML = `${t('sleep1')}<small>${t('sleep2')}</small>`; el.classList.add('on');
    setTimeout(() => { if (S.off) el.innerHTML = ''; }, 1500);
  }

  /* ------------------------------------------------------------ Brilho: linha da borda, limite e relato (4.1, D12; separado de propósito) */
  const lvl = () => Math.max(1, Math.min(10, Math.round(P.bri / 10)));          // 10 levels over the 0-100% scale
  let edgeT;
  function renderEdge() {
    const l = lvl();
    $('#o-edge').innerHTML = BR.edgeHtml(l);      // 2.4: risk zone (A colour, B dot) or the plain line
  }
  function showEdge() {                              // the line on the left edge (Fn+Volume); stays up with ?tela=edge for the ruler
    renderEdge(); $('#o-edge').classList.add('on'); clearTimeout(edgeT);
    if (!BL.stick) edgeT = setTimeout(() => $('#o-edge').classList.remove('on'), 1600);
  }
  function fnVolume(dir) {
    if (S.fnm) return;                               // brightness is ignored under the system menu
    hideHint();                                      // a brightness event hides the Fn hold hint
    P.bri = Math.max(10, Math.min(100, lvl() * 10 + dir * 10)); save('bri', P.bri); applyBri(); showEdge(); BR.syncLevel(lvl());
    if (S.screen === 'set') renderSettings();
  }
  function reportFailure(ms) {                       // Fn+Select: "the screen failed now"; the limit (log only) drops one level below the current
    hideHint(); toast(t('reported'), ms);
  }
  function resetLearning() { toast(t('resetDone')); renderSettings(); }

  /* ------------------------------------------------------------ Menu do sistema pelo Fn (4.1, D19) */
  /* own layer (S.fnm), drawn above any screen or sheet; closing it leaves everything below as it was. D8: only up/down move the focus. */
  const SYS_ITEMS = ['power', 'reboot', 'set'];   // 15.2 and 15.7 (user, 2026-12-01): Power off, Restart, Settings; no Suspend
  const sysLabel = k => (k === 'set' ? t('set') : k === 'sleep' ? t('sleep') : k === 'reboot' ? t('reboot') : t('yes'));
  const OVL = [['kb', '#o-kb'], ['text', '#o-text'], ['view', '#o-view'], ['menu', '#o-menu']];
  function renderSys() {
    const m = S.fnm, sh = $('#o-sys .sheet'), c = m.confirm;
    sh.classList.toggle('nar', !c);
    const row = (l, i, cur) => `<div class="opt${i === cur ? ' sel' : ''}"><span class="l">${l}</span></div>`;
    if (c) {                                         // vertical confirmation: the action on top, Cancelar below and focused
      const rb = c.kind === 'reboot';
      sh.innerHTML = `<div class="sbody"><h2>${t(rb ? 'rebootTitle' : 'power')}</h2><div class="sub">${t(rb ? 'rebootAsk' : 'powerAsk')}</div>` + row(t(rb ? 'reboot' : 'yes'), 0, c.i) + row(t('no'), 1, c.i) + '</div>';
    } else sh.innerHTML = `<div class="sbody"><h2>${t('sysMenu')}</h2>` + SYS_ITEMS.map((k, i) => row(sysLabel(k), i, m.i)).join('') + '</div>';
  }
  function openSys() { hideHint(); S.fnm = { i: 0, confirm: null }; renderSys(); $('#o-sys').classList.add('on'); }
  function closeSys() { S.fnm = null; $('#o-sys').classList.remove('on'); }
  function fnTap() { if (S.off || S.launching) return; if (S.fnm) closeSys(); else openSys(); }
  function sysKey(k) {
    const m = S.fnm;
    if (m.confirm) {
      const c = m.confirm;
      if (k === 'U' || k === 'D') c.i = 1 - c.i;     // two options: up and down swap; left/right do nothing
      else if (k === 'B') m.confirm = null;
      else if (k === 'A') { if (c.i === 1) m.confirm = null; else { closeSys(); shutdown(c.kind); return; } }
      renderSys(); return;
    }
    if (k === 'U') m.i = (m.i + SYS_ITEMS.length - 1) % SYS_ITEMS.length;
    else if (k === 'D') m.i = (m.i + 1) % SYS_ITEMS.length;
    else if (k === 'B') { closeSys(); return; }
    else if (k === 'A') {
      const it = SYS_ITEMS[m.i];
      if (it === 'set') {                            // Settings from anywhere; B there returns to the origin screen, sheets included
        closeSys();
        if (S.screen !== 'set') { S.setFrom = { screen: S.screen, ovl: stashOverlays() }; openSettings(); }
        return;
      }
      if (it === 'sleep') { closeSys(); suspend(); return; }
      m.confirm = { kind: it, i: 1 };
    }
    renderSys();
  }
  function stashOverlays() {
    const st = {};
    OVL.forEach(([k, id]) => { if (S[k]) { st[k] = S[k]; S[k] = (k === 'kb' || k === 'menu') ? null : false; $(id).classList.remove('on'); } });
    return st;
  }
  function restoreOverlays(st) {
    OVL.forEach(([k, id]) => { if (k in st) { S[k] = st[k]; $(id).classList.add('on'); } });
    if (S.menu) renderMenu(); if (S.kb) renderKb();
  }
  function backFromSettings() {
    const f = S.setFrom; S.setFrom = null; S.sub = null; stopSys();
    show(f.screen); restoreOverlays(f.ovl); renderAll();
  }
  /* hint shown while Fn is held: the system-menu tap and the brightness chord (the launcher's own table) */
  function showHint() {
    if (S.fnm || S.off || S.launching) return;       // ignored with the system menu open
    $('#o-hint').innerHTML = `<div><b>Fn</b> ${t('hintTap')}</div><div><b>Fn+Vol</b>${t('hintBri')}</div>`; $('#o-hint').classList.add('on');
  }
  function hideHint() { $('#o-hint').classList.remove('on'); }

  /* ------------------------------------------------------------ Cartão (4.1, D5; revisão 15.3 de 2026-12-02)
     "Otimizar agora" asks (Sim on top, Cancelar focused) and restarts: the full optimization (TRIM and the file system
     check) runs at the next boot, before the games mount; "Verificar no próximo boot" is gone (it is part of it).
     15.3 (c): the console never touches the partitions; with unused space after ROMS the panel only shows it and
     the way through the PC. */
  function trimNow() {
    S.menu = { kind: 'optimize', i: 1 }; renderMenu(); $('#o-menu').classList.add('on');
  }
  const bootTxt = n => (n === null ? t('never') : t('bootN') + ' ' + n);
  function cardPanel(i) {                            // i = focused action row inside the panel (-1: panel only previewed)
    const acts = cardActs(), sel = id => (i >= 0 && acts[i] === id ? ' sel' : ''), onC2 = i >= 0 && acts[i] === 'card2';
    // the result of the last optimization (made at a boot): freed bytes, or the card without TRIM
    const res = { idle: '', ok: '✓ ' + CARD.bytes + ' ' + t('freed'), fail: t('trimFail') }[CARD.run] || '';
    // 15.12: the system partition, checked by the same optimization
    const sys = { fixed: '✓ ' + t('bootFixed').replace('{x}', CARD.sysBytes), clean: '✓ ' + t('bootClean'), fail: t('bootFail') }[CARD.sys] || '';
    // 20.1: the note at the foot is the one of the focused action: card 2's replaces the expansion's
    const c2Note = CARD2.res === 'ok' ? t('c2OkNote') : CARD2.res === 'fail' ? t('c2FailNote') : t('c2Note');
    // second-card: its free space, or why it is not in use; the safe removal comes before the install, which erases the card
    const sd2Why = { safe: 's2_rSafe', format: 's2_rFormat', damaged: 's2_rDamaged', twin: 's2_rTwin' }[SD2.st];
    const sd2Row = !SD2.st ? '' : SD2.st === 'use' ? `<div class="row"><span class="muted">${t('s2_free')}</span><span>${SD2.free}</span></div>`
      : `<div class="row"><span class="muted">${t('s2_row')}</span><span class="st${SD2.st === 'safe' ? '' : ' bad'}">${t(sd2Why)}</span></div>`;
    const sd2Act = SD2.st === 'use' || SD2.st === 'safe' ? `<div class="row act${sel('eject')}"><span>${t(SD2.st === 'use' ? 's2_eject' : 's2_again')}</span></div>` : '';
    const sd2Note = i >= 0 && acts[i] === 'eject' && SD2.st === 'use' ? t('s2_ejectNote') : onC2 ? '' : { format: t('s2_rFormatNote'), damaged: t('s2_rDamagedNote'), twin: t('s2_rTwinNote') }[SD2.st] || '';
    const onF2 = i >= 0 && acts[i] === 'format2', f2Note = FMT.res === 'fail' ? t('f2FailNote') : t('f2Note');
    const f2Rows = FMT.on ? `<div class="row act${sel('format2')}"><span>${t('f2Row')}</span><span class="st">${CARD2.size}</span></div>` +
      (FMT.res ? `<div class="row"><span></span><span class="st${FMT.res === 'fail' ? ' bad' : ''}">${FMT.res === 'ok' ? '✓ ' + t('f2Ok').replace('{x}', FMT.free) : t(FMT.why === 'other' ? 'f2F_other' : 'c2F_' + FMT.why)}</span></div>` : '') : '';
    return `<h3>${t('card')}</h3>
      <div class="row"><span class="muted">${t('free')}</span><span>${CARD.free}</span></div>${sd2Row}
      <div class="row"><span class="muted">${t('lastTrim')}</span><span>${bootTxt(CARD.trim)}</span></div>` +
      (res ? `<div class="row"><span></span><span class="st${CARD.run === 'fail' ? ' bad' : ''}">${res}</span></div>` : '') + `
      ${sys ? `<div class="row"><span></span><span class="st${CARD.sys === 'fail' ? ' bad' : ''}">${sys}</span></div>`
        : `<div class="row"><span class="muted">${t('lastCheck')}</span><span>${bootTxt(CARD.check)}</span></div>`}
      <div class="row act${sel('trim')}"><span>${t('trimNow')}</span></div>` +
      // 15.10: the result of the last expansion (made at a boot), then the unused space and the action
      (CARD.exp ? `<div class="row"><span class="muted">${t('lastExpand')}</span><span>${bootTxt(CARD.boot)}</span></div>` +
        `<div class="row"><span></span><span class="st${CARD.exp === 'fail' ? ' bad' : ''}">${CARD.exp === 'ok' ? '✓ ' + t('expOk').replace('{x}', CARD.expBytes) : t('expFail')}</span></div>` : '') +
      (CARD.spare ? `<div class="row"><span class="muted">${t('spare')}</span><span>${CARD.spare}</span></div>` +
        (CARD.grow ? `<div class="row act${sel('expand')}"><span>${t('expand')}</span></div>` : '') : '') +
      // 20.1: the card of slot 2, with its size; the result of this boot's run on a line of its own
      sd2Act + f2Rows + (CARD2.size ? `<div class="row act${sel('card2')}"><span>${t('c2Row')}</span><span class="st">${CARD2.size}</span></div>` +
        (CARD2.res ? `<div class="row"><span></span><span class="st${CARD2.res === 'fail' ? ' bad' : ''}">${CARD2.res === 'ok' ? '✓ ' + t('c2Ok').replace('{x}', CARD2.roms) : t('c2F_' + CARD2.why)}</span></div>` : '') : '') +
      (onF2 ? `<p class="note">${f2Note}</p>` : sd2Note ? `<p class="note">${sd2Note}</p>` : onC2 ? `<p class="note">${c2Note}</p>`
        : CARD.spare ? `<p class="note">${CARD.grow ? (CARD.grow === CARD.spare ? t('expNote') : t('expPartNote').replace('{x}', CARD.grow)) : t('spareNote')}</p>` : '');
  }
  // the panel's actions, in order: Otimizar agora, Expandir (15.10), Instalar no cartão 2 (20.1)
  const cardActs = () => ['trim'].concat(CARD.spare && CARD.grow ? ['expand'] : [], SD2.st === 'use' || SD2.st === 'safe' ? ['eject'] : [], FMT.on ? ['format2'] : [], CARD2.size ? ['card2'] : []);
  function format2Now() { S.menu = { kind: 'format2', i: 1 }; renderMenu(); $('#o-menu').classList.add('on'); }   // the focus on Cancelar
  function card2Now() {
    S.menu = { kind: 'card2', i: 1 }; renderMenu(); $('#o-menu').classList.add('on');
  }
  /* simulated: on the device the launcher creates /run/lume/card/build-card2; the service formats and builds card 2 with
     the long-task screen of 4 steps (carregamento.html?tela=task&tarefa=card2) and leaves its result in card2-status */
  function card2Done(why) {
    if (why) { CARD2.res = 'fail'; CARD2.why = why; } else CARD2.res = 'ok';
  }
  function expandNow() {
    S.menu = { kind: 'expand', i: 1 }; renderMenu(); $('#o-menu').classList.add('on');
  }
  /* simulated: on the device the launcher writes ROMS/system/card/expand-next-boot and restarts; the initramfs grows
     the partition and the exFAT before the games mount and writes last-expand-result (P-135) */
  function expandDone() {
    CARD.exp = QS.get('expfalha') === '1' ? 'fail' : 'ok';
    if (CARD.exp === 'ok') {
      CARD.expBytes = CARD.grow;
      if (CARD.grow === CARD.spare) CARD.spare = '';
      CARD.grow = '';
    }
  }
  function briPanel(i) {
    return `<h3>${t('bri')}</h3><div class="big${BR.bigCls(P.bri)}">${P.bri}%</div>${BR.barHtml(P.bri)}` +
      `<div class="row act${i === 0 ? ' sel' : ''}"><span>${t('resetLearn')}</span></div><p class="note">${t('adj')}</p>`;
  }

  /* ------------------------------------------------------------ Jogos (8.3, user, 2026-12-18): "Atualizar listas", the
     full RetroArch menu (what "Modo avançado" was, without that name or item) and, with it on, "Abrir o RetroArch" (the
     RetroArch item the mode unlocked, 8.1). i = focused row (-1: preview). */
  const gamesRows = () => ['refresh', 'adv'].concat(ADV.on ? ['raOpen'] : []);
  function gamesPanel(i) {
    const rows = gamesRows(), cur = rows[Math.max(i, 0)];
    const val = k => k === 'adv' ? `<span class="st">${t(ADV.on ? 'on' : 'off')}</span>` : '';
    const note = i < 0 ? t('open') : cur === 'adv' ? t(ADV.on ? 'advOnNote' : 'advOffNote') + ' ' + t('advW3') : cur === 'raOpen' ? t('raOpenNote') : t('open');
    return `<h3>${t('gamesRow')}</h3>` + rows.map((k, j) => `<div class="row act${j === i ? ' sel' : ''}"><span>${t(k)}</span>${val(k)}</div>`).join('') +
      `<p class="note">${note}</p>`;
  }
  function gamesAct(j, k) {                          // A on any row; ◀▶ only switch the RetroArch menu
    const r = gamesRows()[j];
    if (r === 'adv') { advToggle(); return true; }
    if (k !== 'A') return false;
    if (r === 'refresh') toast(t('refreshed'));
    else if (r === 'raOpen') toast(t('raOpen') + '…');   // simulated: on the device the launcher leaves with 65 (RetroArch menu, no game)
    return false;
  }

  /* ------------------------------------------------------------ Modo avançado (launcher-adjustments 8.1, P-101) */
  /* Settings panel: Desligado / Ligado, like "Tela". Turning it on always asks (vertical confirmation, Ligar on top,
     Cancelar below and focused); turning it off goes straight back to the lock with a toast (recommended: it returns to
     the safe state), or asks too with &avdesl=confirma. On the device: the frontend script writes lume_menu_lock (8.2). */
  function advPanel() {
    return `<h3>${t('adv')}</h3>` + [false, true].map(v => `<div class="row${v === ADV.on ? ' sel' : ''}"><span>${t(v ? 'on' : 'off')}</span><span>${v === ADV.on ? '✓' : ''}</span></div>`).join('') +
      `<p class="note">${t(ADV.on ? 'advOnNote' : 'advOffNote')} ${t('advW3')}</p><p class="note">${t('adj')}</p>`;
  }
  function advToggle() {
    const to = !ADV.on;
    if (to || ADV.offAsks) { S.menu = { kind: 'adv', to, i: 1 }; renderMenu(); $('#o-menu').classList.add('on'); }
    else setAdv(false);
  }
  function setAdv(on) {                                // simulated; on the device the value lives on the card (8.2)
    ADV.on = on; save('adv', on);
    if (S.sub && S.sub.k === 'gamesRow') S.sub.i = Math.min(S.sub.i, gamesRows().length - 1);   // 8.3: Abrir o RetroArch leaves with the switch off
    toast(t(on ? 'advOnDone' : 'advOffDone'), 2000); renderSettings();   // short toast: "from the next game" is in the panel note
  }
  function renderAdvConfirm(m) {
    m.opts = [{ k: 'yes', l: t(m.to ? 'advOnBtn' : 'advOffBtn') }, { k: 'no', l: t('no') }];
    const w = m.to ? ['advW1', 'advW2', 'advW3'] : ['advOffW', 'advW3'];
    const extra = m.to && ADV.extra.length ? `<div class="advmore">${t('advMore')}</div><div class="advx">${ADV.extra.map(x => `<span>${t('advX_' + x)}</span>`).join('')}</div>` : '';
    $('#o-menu .sheet').innerHTML = `<div class="sbody adv"><h2>${t(m.to ? 'advAsk' : 'advOffAsk')}</h2><ul class="advw">${w.map(k => `<li>${t(k)}</li>`).join('')}</ul>${extra}` +
      m.opts.map((o, i) => `<div class="opt${i === m.i ? ' sel' : ''}"><span class="l">${o.l}</span></div>`).join('') + '</div>';
  }

  /* ------------------------------------------------------------ Fotos (launcher-adjustments 21.1: the pictures of Fn+Y) */
  /* The Dock item "Fotos" exists only with at least one picture in ROMS/screenshots/ (dockItems). The grid is the game
     grid's: header with the title, 3 tiles a row at 640x480 (the pictures are 4:3), the focused one's game and system in
     the name band, its date on the left of the counter line. A opens the full view (◀▶ pass, X deletes, B back); X
     deletes from the grid too, after the standard vertical confirmation (Apagar on top, Cancelar focused). Deleting the
     last picture goes back to the Dock, without the item. On the device the thumbnails are made when first shown and
     kept on the card; nothing is read while the launcher waits. */
  let SC = 3, SR = 2;                                // syncGrid() adjusts to the screen
  const shotCap = s => [s.title, s.sys].filter(Boolean).join(' · ');
  function openShots() { S.s = 0; S.stop = 0; show('shots'); renderShots(); }
  function shotTile(s, sel) {
    const body = s.bad ? `<div class="bad">${t('shotBad')}</div>` : `<img alt="" decoding="async" src="${s.url}">`;
    return `<div class="tile${sel ? ' sel' : ''}">${body}</div>`;
  }
  function renderShots() {
    syncGrid();
    const list = data.shots, grid = $('#sgrid');
    $('#s-shots .ghead').innerHTML = `${CLK_B}<span class="hl">${t('shots')}</span>${CLK_C}<span class="r">${CLK_A}<span class="batt"></span></span>`;
    if (!list.length) { grid.innerHTML = `<div class="none">${t('noshots')}</div>`; $('#stitle').textContent = ''; $('#scount').innerHTML = ''; }
    else {
      S.s = Math.min(S.s, list.length - 1);
      const row = Math.floor(S.s / SC);
      if (row < S.stop) S.stop = row; if (row > S.stop + SR - 1) S.stop = row - SR + 1;
      let h = '';
      for (let i = S.stop * SC; i < Math.min(list.length, (S.stop + SR) * SC); i++) h += shotTile(list[i], i === S.s);
      grid.innerHTML = h;
      const s = list[S.s];
      $('#stitle').textContent = shotCap(s) || s.d;
      $('#scount').innerHTML = `<span>${shotCap(s) ? s.d : ''}</span><span>${S.s + 1} / ${list.length}</span>`;
    }
    hints($('#s-shots .hints'), withFn(list.length ? [['A', t('view')], ['X', t('shotDel')], ['B', t('back')]] : [['B', t('back')]]));
    status();
  }
  function renderView() {
    const s = S.vlist[S.vi], own = S.screen === 'shots';   // the photos and the file browser share it
    const pic = s.bad ? `<div class="vmsg">${t('badimg')}</div>` : `<img alt="" src="${s.url}">`;
    const cap = own ? `<span>${esc(shotCap(s) || s.d)}</span><span>${shotCap(s) ? esc(s.d) + ' · ' : ''}${S.vi + 1} / ${S.vlist.length}</span>` : `<span>${esc(s.title)}</span><span>${esc(s.d)} · ${S.vi + 1}/${S.vlist.length}</span>`;
    $('#o-view').innerHTML = `${pic}<div class="cap${own ? ' withh' : ''}">${cap}</div>${own ? '<div class="hints vh"></div>' : ''}`;
    if (own) hints($('#o-view .vh'), [['◀▶', t('shotPass')], ['X', t('shotDel')], ['B', t('back')]]);
  }
  function viewKey(k) {                                // visualizador em tela cheia: ◀ ▶ trocam de imagem, A ou B fecham
    const n = S.vlist.length;
    if (k === 'X' && S.screen === 'shots') return askShotDel(S.vi);
    if (k === 'A' || k === 'B') {
      S.view = false; $('#o-view').classList.remove('on');
      if (S.screen === 'shots') { S.s = S.vi; renderShots(); }
      else { const j = files.list(S.fp).findIndex(e => e.name === S.vlist[S.vi].title); if (j >= 0) S.fi = j; renderFiles(); }   // seleção acompanha a última imagem vista
      return;
    }
    if (k === 'L') S.vi = (S.vi + n - 1) % n; else if (k === 'R') S.vi = (S.vi + 1) % n; else return;
    renderView();
  }
  function shotsKey(k) {
    const n = data.shots.length;
    if (k === 'B') { show('dock'); renderDock(); return; }
    if (!n) return;
    if (k === 'L') S.s = Math.max(0, S.s - 1);
    else if (k === 'R') S.s = Math.min(n - 1, S.s + 1);
    else if (k === 'U') S.s = Math.max(0, S.s - SC);
    else if (k === 'D') S.s = (S.s + SC < n) ? S.s + SC : (Math.floor(S.s / SC) < Math.floor((n - 1) / SC) ? n - 1 : S.s);
    else if (k === 'PL') S.s = Math.max(0, S.s - SC * SR);
    else if (k === 'PR') S.s = Math.min(n - 1, S.s + SC * SR);
    else if (k === 'A') { S.vlist = data.shots; S.vi = S.s; S.view = true; renderView(); $('#o-view').classList.add('on'); return; }
    else if (k === 'X') return askShotDel(S.s);
    renderShots();
  }
  /* the delete confirmation, over the grid or over the full view (#o-menu.top) */
  function askShotDel(i) { S.menu = { kind: 'shotdel', at: i, i: 1 }; renderMenu(); $('#o-menu').classList.add('on', 'top'); }
  /* simulated: on the device the file and its cached thumbnail leave the card */
  function shotDelete(i) {
    data.shots.splice(i, 1); toast(t('shotDeleted'));
    const n = data.shots.length;
    if (!n) {                                          // the last one: back to the Dock, the item is gone
      S.view = false; $('#o-view').classList.remove('on');
      const d = dockItems().findIndex(x => x.kind === 'set'); buildDock(); S.dock = Math.max(0, d - 1); show('dock'); renderDock(); return;
    }
    S.s = Math.min(i, n - 1);
    if (S.view) { S.vlist = data.shots; S.vi = S.s; renderView(); }
    renderShots();
  }

  /* ------------------------------------------------------------ Configurações */
  const setKeys = () => { const a = ['wifi']; /* 6.1: Wi-Fi always listed; without an adapter its panel says so */ if (env.bt) a.push('bt'); a.push('lang', 'theme', 'lite', 'settime', 'vol', 'bri', 'energy', 'system', 'about', 'card', 'usbssh', 'gamesRow'); /* lume-link 5.1: USB after Cartão; sdl3-runtime 7.1: Sobre right after Sistema */ return a; };   // 8.3 (user, 2026-12-18): no "Modo avançado" item; the full RetroArch menu lives inside Games   // D19: no Desligar, Suspender or RetroArch here (they live in the Fn system menu)
  const tn = id => { const k = 'th_' + id, v = t(k); return v === k ? ((themes.list().find(x => x.id === id) || {}).name || id) : v; };   // nome do tema no idioma atual
  const LINK = { on: false, ssh: load('usbssh', true) };   // lume-link 5.1: a console on the cable; PC access by cable (simulated: `usb_ssh` of settings.toml)
  const bar = v => `<div class="bar"><i style="width:${v}%"></i></div>`;
  function openSettings() { S.si = 0; S.sub = null; show('set'); renderSettings(); }
  /* launcher-adjustments 7.1: the Bluetooth panel lives in src/bluetooth.js; the engine only routes input and redraws */
  const BT = Lume.btPanel({ t, toast, esc: s => esc(s), stage, rerender: () => renderSettings(), isOpen: () => S.screen === 'set' && !!S.sub && S.sub.k === 'bt' });
  /* launcher-adjustments 6.1 · the Wi-Fi panel lives in src/wifi.js; created on first use (its helpers are defined above) */
  let WF = null;
  const wf = () => WF || (WF = Lume.wifiUi({ t, esc, hints, toast, S, env, $, stage, redraw: () => { if (S.screen === 'set') renderSettings(); } }));

  function renderSettings() {
    const keys = setKeys(); S.si = Math.min(S.si, keys.length - 1);
    if (S.sub && !keys.includes(S.sub.k)) { S.sub = null; stopSys(); }       // dongle removido com o menu aberto
    // amostra CPU/memória só enquanto o item Sistema está selecionado; ao sair dele, para de ler
    if (!S.sub && keys[S.si] === 'system') { if (!S.stopSys) startSys(); } else stopSys();
    $('#s-set .ghead').innerHTML = `${CLK_B}<span>${t('set')}</span>${CLK_C}<span class="r">${CLK_A}<span class="batt"></span></span>`;
    $('#s-set .slist').innerHTML = keys.map((k, i) => `<div class="sitem${i === S.si ? ' sel' : ''}">${t(k)}</div>`).join('');
    $('#s-set .spanel').innerHTML = S.sub ? subPanel() : panel(keys[S.si]);
    const cur = keys[S.si], adj = ['lang', 'theme', 'vol', 'bri'].includes(cur), act = ['wifi', 'bt', 'card', 'gamesRow', 'bri', 'settime', 'lite', 'energy', 'about', 'usbssh'].includes(cur);
    hints($('#s-set .hints'), withFn(S.sub && S.sub.k === 'wifi' ? wf().hints() : S.sub && S.sub.k === 'settime' ? [['▲▼', t('chg')], ['◀▶', t('fld')], ['A', t('apply')], ['B', t('no')]]
      : S.sub && S.sub.col ? Lume.colors.hints(t, S.sub.col)
      : S.sub && S.sub.k === 'lite' && S.sub.i === TELA_COLORS ? [['▲▼', t('move')], ['A', t('openf')], ['B', t('back')]]
      : S.sub && S.sub.k === 'about' ? [['▲▼', t('move')], ['L1 R1', t('pkgJump')], ['B', t('back')]]
      : S.sub && (S.sub.k === 'lite' || S.sub.k === 'energy' || S.sub.k === 'usbssh' || (S.sub.k === 'gamesRow' && gamesRows()[S.sub.i] === 'adv')) ? [['▲▼', t('move')], ['◀▶', t('adj').replace('◀ ▶ ', '')], ['B', t('back')]]
      : S.sub ? [['▲▼', t('move')], ['A', t('sel')], ['B', t('back')]]
      : [['▲▼', t('move')], ...(adj ? [['◀▶', t('adj').replace('◀ ▶ ', '')]] : []), ...(act ? [['A', t('openf')]] : []), ['B', t('back')]]));
    status();
  }
  const pick = (title, items, cur, label) => `<h3>${title}</h3>` + items.map(x => `<div class="row${x === cur ? ' sel' : ''}"><span>${label(x)}</span><span>${x === cur ? '✓' : ''}</span></div>`).join('') + `<p class="note">${t('adj')}</p>`;
  function panel(k) {
    if (k === 'wifi') return wf().panel(true);
    if (k === 'bt') return BT.preview();
    if (k === 'lang') return pick(t('lang'), LANGS.map(l => l[0]), P.lang, c => LANGS.find(l => l[0] === c)[1]);
    if (k === 'theme') return pick(t('theme'), themes.list().map(x => x.id), env.theme, tn);
    if (k === 'lite') return telaPanel(-1);
    if (k === 'energy') return energyPanel(-1);
    if (k === 'settime') return timePanel(-1);
    if (k === 'vol') return `<h3>${t('vol')}</h3><div class="big">${P.vol}%</div>${bar(P.vol)}<p class="note">${t('adj')}</p>`;
    if (k === 'bri') return briPanel(-1);
    if (k === 'card') return cardPanel(-1);
    if (k === 'gamesRow') return gamesPanel(-1);
    if (k === 'usbssh') return Lume.link.panel(t, LINK.ssh, -1);
    if (k === 'system') return sysPanel();
    if (k === 'about') return Lume.about.preview(t, false);
    if (k === 'adv') return advPanel();
    return '';
  }
  /* 15.6 (revision of 3.1, 2026-12-01): "Tela" is a panel with its two switches, the light mode and "Mostrar relógio"
     (no longer a row of its own in the list); ◀▶ or A switch the focused one */
  const TELA = [
    { l: 'liteMode', on: () => env.lite, note: () => t('liteNote') },
    { l: 'clock', on: () => CLK.on, note: () => (CLK.set ? '' : t('clockNever')) },
    { l: 'colors', val: () => t('col_' + Lume.colors.current()) },   // 23.2: opens the looks (src/colors.js); its note only with the focus
  ];
  const TELA_COLORS = 2;
  function telaPanel(i) {
    const notes = i === TELA_COLORS ? [t('col_all')] : TELA.filter(r => r.note).map(r => r.note()).filter(Boolean);
    return `<h3>${t('lite')}</h3>` + TELA.map((r, j) => `<div class="row act${j === i ? ' sel' : ''}"><span>${t(r.l)}</span><span class="st">${r.val ? r.val() : t(r.on() ? 'on' : 'off')}</span></div>`).join('') +
      notes.map(n => `<p class="note">${n}</p>`).join('');
  }
  const openColors = () => { S.sub = { k: 'lite', i: TELA_COLORS, col: Lume.colors.open() }; };
  function telaToggle(j) {
    if (j === 0) { env.lite = !env.lite; save('lite', env.lite); applyTheme(); }   // applyTheme sets the class and redraws
    else { CLK.on = !CLK.on; save('clkon', CLK.on); $('#clkpos').value = CLK.on ? CLK.pos : 'off'; }
  }
  /* battery-tracking 6.4 (D9, P-125, P-85): "Energia" panel with the charge protection (on/off + level 80/85/90) and the
     automatic power off at critical battery. Factory: protection on at 80, power off off. The level row exists only
     while the protection is on. Simulated: on the device these are the `charge` and `battery shutdown=` lines of power.conf. */
  /* overclock-and-factory-settings 2.5: "Overclock" row after the others (on/off, off by default, no confirmation).
     Simulated: on the device it is the `overclock on|off` line of power.conf. */
  /* launcher-adjustments 18.1: "Suspend when idle" (on/off) and, right below, "Suspend after" (5/10/15/30 min, counted from the
     idle state). The time row stays in place with the switch off, dimmed and without effect. Factory values (the user,
     2026-12-19): on, 5 min. Simulated: on the device both values live in the settings.toml of the card. */
  const ENERGY = { prot: load('eprot', true), lvl: load('elvl', 80), crit: load('ecrit', false), oc: load('eoc', false), perf: load('eperf', false), susp: load('esusp', true), after: load('eafter', 5) };
  const ENERGY_LEVELS = [80, 85, 90], SUSPEND_MIN = [5, 10, 15, 30];
  const energyRows = () => ['prot'].concat(ENERGY.prot ? ['level'] : [], ['crit', 'oc', 'perf', 'susp', 'after']);   // 'perf': overclock-and-factory-settings 8.1, the `performance on|off` line
  function energyPanel(i) {
    const rows = energyRows();
    const val = k => k === 'level' ? ENERGY.lvl + ' %' : k === 'after' ? ENERGY.after + ' min' : t(ENERGY[k] ? 'on' : 'off');
    const lbl = { prot: 'bprot', level: 'blevel', crit: 'bcrit', oc: 'oclock', perf: 'perf', susp: 'isusp', after: 'iafter' };
    const note = { crit: 'bcritNote', oc: 'ocNote', perf: 'perfNote', susp: 'isuspNote', after: ENERGY.susp ? 'isuspNote' : 'iafterOff' };
    const cur = rows[Math.max(i, 0)];
    return `<h3>${t('energy')}</h3>` + rows.map((k, j) => `<div class="row act${j === i ? ' sel' : ''}${k === 'after' && !ENERGY.susp ? ' dis' : ''}"><span>${t(lbl[k])}</span><span class="st">${val(k)}</span></div>`).join('') +
      `<p class="note">${t(note[cur] || 'bprotNote')}</p>`;
  }
  function energyAdjust(j, dir) {                      // A and ▶ go forward, ◀ goes back (only the level has more than two values)
    const k = energyRows()[j];
    if (k === 'prot') { ENERGY.prot = !ENERGY.prot; save('eprot', ENERGY.prot); }
    else if (k === 'crit') { ENERGY.crit = !ENERGY.crit; save('ecrit', ENERGY.crit); }
    else if (k === 'oc') { ENERGY.oc = !ENERGY.oc; save('eoc', ENERGY.oc); }
    else if (k === 'perf') { ENERGY.perf = !ENERGY.perf; save('eperf', ENERGY.perf); }
    else if (k === 'susp') { ENERGY.susp = !ENERGY.susp; save('esusp', ENERGY.susp); }
    else if (k === 'after') { if (ENERGY.susp) { const n = SUSPEND_MIN.length; ENERGY.after = SUSPEND_MIN[(SUSPEND_MIN.indexOf(ENERGY.after) + dir + n) % n]; save('eafter', ENERGY.after); } }
    else { const n = ENERGY_LEVELS.length; ENERGY.lvl = ENERGY_LEVELS[(ENERGY_LEVELS.indexOf(ENERGY.lvl) + dir + n) % n]; save('elvl', ENERGY.lvl); }
  }
  function subPanel() {
    const k = S.sub.k, i = S.sub.i;
    if (k === 'energy') return energyPanel(i);
    if (k === 'card') return cardPanel(i);
    if (k === 'lite') return S.sub.col ? Lume.colors.panel(t, S.sub.col) : telaPanel(i);
    if (k === 'bri') return briPanel(i);
    if (k === 'settime') return timePanel(S.sub.f);
    if (k === 'wifi') return wf().panel(false);
    if (k === 'bt') return BT.panel(S.sub);
    if (k === 'about') return Lume.about.list(t, S.sub);
    if (k === 'gamesRow') return gamesPanel(i);
    if (k === 'usbssh') return Lume.link.panel(t, LINK.ssh, 0);
    return sysPanel();
  }
  /* "Acertar a hora": fields in the order y, mo, d, h, mi (ISO-like, the same in every language); f = focused field, -1 = preview only.
     Up/down change the focused value, left/right move between fields, L1/R1 jump (step), A asks the vertical confirmation, B cancels. */
  const TF = [{ k: 'y', l: 'fY', lo: 2025, hi: 2099, step: 10, w: 4 }, { k: 'mo', l: 'fMo', lo: 1, hi: 12, step: 3 }, { k: 'd', l: 'fD', lo: 1, hi: 31, step: 7 },
              { k: 'h', l: 'fH', lo: 0, hi: 23, step: 6 }, { k: 'mi', l: 'fMi', lo: 0, hi: 59, step: 10 }];
  const dimOf = (y, mo) => new Date(y, mo, 0).getDate();
  const nowFields = () => { const d = clockNow(), f = CLK.fixed ? CLK.fixed.split(':').map(Number) : [d.getHours(), d.getMinutes()]; return { y: d.getFullYear(), mo: d.getMonth() + 1, d: d.getDate(), h: f[0], mi: f[1] }; };
  const fmtDT = v => `${v.y}-${pad2(v.mo)}-${pad2(v.d)}  ${pad2(v.h)}:${pad2(v.mi)}`;
  function timePanel(f) {
    const v = S.sub && S.sub.k === 'settime' ? S.sub.v : nowFields();
    const fl = i => `<span class="fld${i === f ? ' sel' : ''}">${i === 0 ? v.y : pad2(v[TF[i].k])}</span>`;
    return `<h3>${t('settime')}</h3>
      <div class="dtgrp"><span class="muted">${t('fDate')}</span><div class="dtv">${fl(0)}-${fl(1)}-${fl(2)}</div></div>
      <div class="dtgrp"><span class="muted">${t('fTime')}</span><div class="dtv">${fl(3)}:${fl(4)}</div></div>
      <p class="note">${S.sub && S.sub.k === 'settime' ? t('timeNote') : t('open')}</p>`;
  }
  function timeKey(k) {
    const s = S.sub, v = s.v, F = TF[s.f];
    if (k === 'B') { S.sub = null; return; }
    if (k === 'L') s.f = (s.f + TF.length - 1) % TF.length;
    else if (k === 'R') s.f = (s.f + 1) % TF.length;
    else if (k === 'A') { S.menu = { kind: 'settime', i: 1, dt: Object.assign({}, v) }; renderMenu(); $('#o-menu').classList.add('on'); return; }   // vertical confirmation: Acertar on top, Cancelar focused
    else {
      const dir = k === 'U' || k === 'PR' ? 1 : k === 'D' || k === 'PL' ? -1 : 0, n = k === 'PL' || k === 'PR' ? F.step : 1;
      if (!dir) return;
      const hi = F.k === 'd' ? dimOf(v.y, v.mo) : F.hi, span = hi - F.lo + 1;
      v[F.k] = F.k === 'y' ? Math.max(F.lo, Math.min(F.hi, v.y + dir * n)) : F.lo + ((v[F.k] - F.lo + dir * n) % span + span) % span;   // year clamps, the rest wrap
      v.d = Math.min(v.d, dimOf(v.y, v.mo));
    }
  }
  const openTime = () => { S.sub = { k: 'settime', f: 0, v: nowFields() }; };
  function applyTime(v) {                              // simulated: on the device this is lume-clock set <epoch> manual (system, RTC and the card's stored time)
    CLK.off = new Date(v.y, v.mo - 1, v.d, v.h, v.mi).getTime() - Date.now(); CLK.fixed = null; CLK.set = true;
    const tn = $('#tnever'); if (tn) tn.checked = false;
    S.sub = null; toast(t('timeDone')); renderSettings();
  }
  function sysPanel() {                                // estatísticas do sistema: aparecem ao apenas selecionar o item
    const s = S.sys;
    return `<h3>${t('system')}</h3>
      <div class="row"><span class="muted">${t('model')}</span><span>R36S (clone)</span></div>
      <div class="row"><span class="muted">${t('cpu')}</span><span>${s.freq} MHz · ${s.temp} °C</span></div>${bar(s.cpu)}
      <div class="row"><span class="muted">${t('mem')}</span><span>${s.used} / 1024 MB</span></div>${bar(Math.round(s.used / 10.24))}
      <div class="row"><span class="muted">${t('lmem')}</span><span>${s.rss} MB</span></div>
      <div class="row"><span class="muted">${t('storage')}</span><span>41 / 128 GB</span></div>
      <p class="note">${t('simNote')}</p>`;
  }
  function startSys() {
    const h = system.startMetrics(() => { if (S.screen === 'set' && !S.sub && setKeys()[S.si] === 'system') renderSettings(); });
    S.sys = h.value; S.stopSys = h.stop;                       // só amostra enquanto o menu Sistema está aberto
  }
  function stopSys() { if (S.stopSys) { S.stopSys(); S.stopSys = null; } }

  function adjust(k, dir) {
    if (k === 'vol') { P.vol = Math.max(0, Math.min(100, P.vol + dir * 5)); save('vol', P.vol); }
    else if (k === 'bri') { P.bri = Math.max(5, Math.min(100, P.bri + dir * 5)); save('bri', P.bri); applyBri(); }
    else if (k === 'lang') { P.lang = LANGS[(LANGS.findIndex(l => l[0] === P.lang) + dir + LANGS.length) % LANGS.length][0]; save('lang', P.lang); renderDock(); }
    else if (k === 'adv') { advToggle(); return; }    // 8.1: ◀, ▶ or A; turning on asks first
    else if (k === 'theme') { const l = themes.list(); env.theme = l[(l.findIndex(x => x.id === env.theme) + dir + l.length) % l.length].id; applyTheme(); return; }   // troca na hora; applyTheme redesenha tudo
    else return;
    renderSettings();
  }
  function settingsKey(k) {
    const keys = setKeys();
    if (S.sub) {
      if (S.sub.k === 'bt') { if (BT.key(k) === 'exit') S.sub = null; renderSettings(); return; }   // 7.1: the panel handles its own keys
      if (S.sub.col) { if (Lume.colors.key(S.sub.col, k) === 'exit') S.sub.col = null; renderSettings(); return; }   // 23.2: B goes back to the Cores row
      if (S.sub.k === 'lite' && S.sub.i === TELA_COLORS && (k === 'A' || k === 'L' || k === 'R')) { if (k !== 'L') openColors(); renderSettings(); return; }
      if (S.sub.k === 'settime') { timeKey(k); renderSettings(); return; }
      if (S.sub.k === 'about') { if (Lume.about.key(S.sub, k) === 'exit') S.sub = null; renderSettings(); return; }   // sdl3-runtime 7.1
      if (S.sub.k === 'wifi') { if (wf().key(k) === 'exit') { wf().leave(); S.sub = null; } renderSettings(); return; }
      const list = S.sub.k === 'wifi' ? NETS : S.sub.k === 'bt' ? DEVS : S.sub.k === 'card' ? cardActs() : S.sub.k === 'bri' ? [0] : S.sub.k === 'lite' ? TELA : S.sub.k === 'energy' ? energyRows() : S.sub.k === 'gamesRow' ? gamesRows() : null;
      if (k === 'B') { S.sub = null; stopSys(); }
      else if (S.sub.k === 'gamesRow' && (k === 'A' || k === 'L' || k === 'R')) { if (gamesAct(S.sub.i, k)) return; }   // 8.3: the switch asks first (its confirmation redraws)
      else if (S.sub.k === 'energy' && (k === 'A' || k === 'L' || k === 'R')) { energyAdjust(S.sub.i, k === 'L' ? -1 : 1); S.sub.i = Math.min(S.sub.i, energyRows().length - 1); }
      else if (S.sub.k === 'lite' && (k === 'A' || k === 'L' || k === 'R')) { telaToggle(S.sub.i); if (S.sub.i === 0) return; }   // 15.6
      else if (S.sub.k === 'usbssh' && (k === 'A' || k === 'L' || k === 'R')) { LINK.ssh = !LINK.ssh; save('usbssh', LINK.ssh); }   // lume-link 5.1: at once, no confirmation
      else if (k === 'A' && S.sub.k === 'card') { const a = cardActs()[S.sub.i]; if (a === 'expand') expandNow(); else if (a === 'card2') card2Now(); else if (a === 'format2') format2Now(); else if (a === 'eject') { const out = SD2.st === 'use'; SD2.st = out ? 'safe' : 'use'; renderSettings(); toast(out ? t('s2_safe') : t('s2_in').replace('{n}', 5), 4000); } else trimNow(); return; }   // 15.3, 15.10, 20.1: each action asks first
      else if (k === 'A' && S.sub.k === 'bri') { askReset(); return; }
      else if (list && k === 'U') S.sub.i = (S.sub.i + list.length - 1) % list.length;
      else if (list && k === 'D') S.sub.i = (S.sub.i + 1) % list.length;
      else if (k === 'A' && S.sub.k === 'wifi') { const i = S.sub.i; if (S.wifiConn === i) { S.wifiConn = -1; toast(t('disc') + ' ' + NETS[i].n); } else { S.wifiConn = i; toast(t('conn') + ' ' + NETS[i].n); } }
      else if (k === 'A' && S.sub.k === 'bt') { const i = S.sub.i, p = S.btConn.indexOf(i); if (p >= 0) { S.btConn.splice(p, 1); toast(t('disc') + ' ' + DEVS[i].n); } else { S.btConn.push(i); toast(t('conn') + ' ' + DEVS[i].n); } }
      renderSettings(); return;
    }
    if (k === 'B') { if (S.setFrom) { backFromSettings(); return; } show('dock'); renderDock(); return; }   // from the Fn system menu, B returns to the origin screen
    if (k === 'U') S.si = (S.si + keys.length - 1) % keys.length;
    else if (k === 'D') S.si = (S.si + 1) % keys.length;
    else if (k === 'L') { adjust(keys[S.si], -1); return; }
    else if (k === 'R' && (keys[S.si] === 'card' || keys[S.si] === 'lite' || keys[S.si] === 'energy' || keys[S.si] === 'usbssh' || keys[S.si] === 'gamesRow')) S.sub = { k: keys[S.si], i: 0 };   // ▶ passes to the panel column, as in the list today
    else if (k === 'R' && keys[S.si] === 'settime') openTime();
    else if (k === 'R' && keys[S.si] === 'about') S.sub = { k: 'about', i: 0, top: 0 };
    else if (k === 'R') { adjust(keys[S.si], 1); return; }
    else if (k === 'A') {
      const key = keys[S.si];
      if (key === 'wifi') { if (wf().open()) S.sub = { k: key, i: 0 }; }
      else if (key === 'bt' || key === 'card' || key === 'bri' || key === 'lite' || key === 'energy' || key === 'usbssh') S.sub = { k: key, i: 0 };
      else if (key === 'settime') openTime();
      else if (key === 'about') S.sub = { k: 'about', i: 0, top: 0 };   // sdl3-runtime 7.1: Todos os pacotes
      else if (key === 'gamesRow') S.sub = { k: key, i: 0 };   // 8.3: Atualizar listas, the RetroArch menu and Abrir o RetroArch
      else if (key === 'system') return;                  // sem submenu: as estatísticas já estão no painel
      else { adjust(key, 1); return; }
    }
    renderSettings();
  }

  /* ------------------------------------------------------------ entrada */
  function press(k) {
    if (S.off) { const sl = S.off === 'sleep'; S.off = false; $('#launch').classList.remove('on'); if (!sl) { show('dock'); renderDock(); } return; }   // wake from sleep keeps the screen   // qualquer tecla "liga" de novo
    if (S.launching) return;
    if (S.fnm) return sysKey(k);                       // the system menu takes the input before everything else
    if (S.kb) return kbKey(k);
    if (S.text) return textKey(k);
    if (S.menu && S.menu.kind === 'shotdel') return menuKey(k);   // 21.1: the confirmation is above the full view
    if (S.view) return viewKey(k);
    if (S.menu) return menuKey(k);
    if (S.screen === 'dock') {
      const N = dockItems().length;
      if (k === 'L') { S.dock = (S.dock + N - 1) % N; renderDock(); }
      else if (k === 'R') { S.dock = (S.dock + 1) % N; renderDock(); }
      else if (k === 'A') {
        const kind = dockItems()[S.dock].kind;
        if (kind === 'set') openSettings(); else if (kind === 'shots') openShots(); else if (kind === 'files') openFiles(); else if (kind === 'store') openStore(); else openGames();
      }
    } else if (S.screen === 'games') {
      const n = curGames().length;
      if (k === 'B') {
        if (S.q) { S.q = ''; S.g = 0; S.top = 0; renderGames(); return; }       // com busca ativa, B primeiro limpa o filtro
        show('dock'); renderDock(); return;
      }
      if (k === 'X') return openSearch();
      if (!n) return;
      if (k === 'L') S.g = Math.max(0, S.g - 1);
      else if (k === 'R') S.g = Math.min(n - 1, S.g + 1);
      else if (k === 'U') S.g = S.g < COLS ? n - 1 : S.g - COLS;               // no topo, vai ao fim da lista
      else if (k === 'PL') S.g = Math.max(0, S.g - jumpSize(n));               // salto de página: listas têm centenas de jogos
      else if (k === 'PR') S.g = Math.min(n - 1, S.g + jumpSize(n));
      else if (k === 'D') S.g = (S.g + COLS < n) ? S.g + COLS : (Math.floor(S.g / COLS) < Math.floor((n - 1) / COLS) ? n - 1 : 0);
      else if (k === 'A') return openMenu();
      else if (k === 'Y') return openConsoleMenu();                // opções do console inteiro (não de um jogo só)
      renderGames();
    } else if (S.screen === 'shots') shotsKey(k);
    else if (S.screen === 'files') filesKey(k);
    else if (S.screen === 'store') storeKey(k);
    else if (S.screen === 'set') settingsKey(k);
  }
  const KEYS = { ArrowLeft: 'L', ArrowRight: 'R', ArrowUp: 'U', ArrowDown: 'D', Enter: 'A', z: 'A', Z: 'A', Escape: 'B', Backspace: 'B', x: 'B', X: 'B', PageUp: 'PL', PageDown: 'PR', '[': 'PL', ']': 'PR', y: 'Y', Y: 'Y', '/': 'X', Delete: 'X' };
  addEventListener('keydown', e => {
    if (e.target && e.target.tagName === 'SELECT') return;
    if (S.kb) {                                        // teclado físico (só para o protótipo): digita direto na busca
      if (e.key.length === 1 && /[A-Za-z0-9 ]/.test(e.key)) { e.preventDefault(); kbType(e.key.toUpperCase()); renderKb(); return; }
      if (e.key === 'Backspace') { e.preventDefault(); S.kb.text = S.kb.text.slice(0, -1); renderKb(); return; }
    }
    if (e.key === 'F1') { e.preventDefault(); if (!e.repeat) fnDown(); return; }                                // Fn: tap = system menu, hold 500 ms = hint
    if (e.key === 'F2' || e.key === 'F3') { e.preventDefault(); fnVolume(e.key === 'F2' ? 1 : -1); return; }   // Fn+Volume (simulated)
    if (e.key === 'F4') { e.preventDefault(); reportFailure(); return; }                                       // Fn+Select (simulated)
    if (e.key === 't' || e.key === 'T') { e.preventDefault(); cycleTheme(); return; }
    const k = KEYS[e.key]; if (k) { e.preventDefault(); press(k); }
  });

  let fnT = null, fnShown = false;                     // Fn press: released before 500 ms = tap; held = the shortcut hint
  function fnDown() { clearTimeout(fnT); fnShown = false; fnT = setTimeout(() => { fnT = null; if (!S.fnm) { showHint(); fnShown = $('#o-hint').classList.contains('on'); } }, 500); }
  function fnUp() { const tap = fnT !== null; clearTimeout(fnT); fnT = null; if (fnShown) { hideHint(); fnShown = false; } else if (tap) fnTap(); }
  addEventListener('keyup', e => { if (e.key === 'F1') { e.preventDefault(); fnUp(); } });

  /* gamepad: só consulta enquanto houver um conectado */
  let padT = null, last = {};
  function poll() {
    const gp = (navigator.getGamepads && navigator.getGamepads() || [])[0]; if (!gp) return;
    const b = i => gp.buttons[i] && gp.buttons[i].pressed;
    const now = { L: b(14) || gp.axes[0] < -.6, R: b(15) || gp.axes[0] > .6, U: b(12) || gp.axes[1] < -.6, D: b(13) || gp.axes[1] > .6, A: b(0), B: b(1), PL: b(4), PR: b(5), Y: b(3), X: b(2), SE: b(8), ST: b(9) };
    for (const k in now) if (now[k] && !last[k]) press(k);
    last = now;
  }
  addEventListener('gamepadconnected', () => { if (!padT) padT = setInterval(poll, 90); });
  addEventListener('gamepaddisconnected', () => { clearInterval(padT); padT = null; });

  /* ------------------------------------------------------------ barra de ferramentas e início */
  function bindTools() {
    const th = $('#theme'); th.innerHTML = themes.list().map(x => `<option value="${x.id}">${x.name}</option>`).join('');
    th.onchange = () => { env.theme = th.value; applyTheme(); };
    const r = $('#res'); r.value = env.res; r.onchange = () => { env.res = r.value; save('res', env.res); applyRes(); };
    const w = $('#dwifi'), b = $('#dbt');
    w.checked = env.wifi; b.checked = env.bt;
    w.onchange = () => { env.wifi = w.checked; save('dwifi', env.wifi); renderAll(); };
    b.onchange = () => { env.bt = b.checked; save('dbt', env.bt); renderAll(); };
    const dm = $('#demo'); dm.checked = env.demo; dm.onchange = () => { env.demo = dm.checked; save('demo', env.demo); renderAll(); };
    const rl = $('#real'), pp = $('#ppi'); rl.checked = env.real; pp.value = env.ppi;
    rl.onchange = () => { env.real = rl.checked; save('real', env.real); applyRes(); };
    pp.onchange = () => { env.ppi = Math.max(50, Math.min(400, +pp.value || 96)); save('ppi', env.ppi); applyRes(); };
    /* battery review controls (charge mark and low-battery warning) */
    const bp = $('#batp'), bs = $('#bats');
    bp.value = BAT.p; bs.value = BAT.st;
    const bset = () => { BAT.p = Math.max(0, Math.min(100, parseInt(bp.value, 10) || 0)); BAT.st = bs.value; status(); checkBattery(); };
    bp.onchange = bset; bs.onchange = bset;
    $('#batw').onclick = () => { BAT.p = Math.min(BAT.p, WARN_AT); BAT.st = 'discharging'; bp.value = BAT.p; bs.value = BAT.st; status(); checkBattery(true); };
    /* 3.1 review controls: clock position (or off) and the "time never set" state */
    const cp = $('#clkpos'), tnv = $('#tnever');
    cp.value = CLK.on ? CLK.pos : 'off'; tnv.checked = !CLK.set;
    cp.onchange = () => { if (cp.value === 'off') CLK.on = false; else { CLK.on = true; CLK.pos = cp.value; save('clkpos', CLK.pos); } save('clkon', CLK.on); renderAll(); };
    tnv.onchange = () => { CLK.set = !tnv.checked; renderAll(); };
    /* 4.1 review controls: card state, brightness-limit feature (D12), Fn shortcuts */
    const cs = $('#cardst');
    cs.value = CARD.run; cs.onchange = () => { CARD.run = cs.value; renderSettings(); };
    $('#fntap').onclick = () => fnTap();
    $('#fnhold').onmousedown = () => { fnShown = false; showHint(); fnShown = $('#o-hint').classList.contains('on'); };
    $('#fnhold').onmouseup = $('#fnhold').onmouseleave = () => { if (fnShown) { hideHint(); fnShown = false; } };
    $('#fnup').onclick = () => fnVolume(1); $('#fndn').onclick = () => fnVolume(-1); $('#fnrep').onclick = () => reportFailure();
    addEventListener('resize', applyRes);
    /* 2.4 review controls: risk-zone variation, colour, current level, threshold */
    BR.bindTools(stage, () => lvl(), v => { P.bri = v * 10; applyBri(); }, () => { if (S.screen === 'set') renderSettings(); if ($('#o-edge').classList.contains('on')) renderEdge(); });
  }
  /* ?tela=<name> jumps straight to a 4.1 screen, for the ruler and for review */
  function demoScreen(n) {
    const go = (key, sub) => { openSettings(); S.si = setKeys().indexOf(key); if (sub) S.sub = { k: key, i: sub.i }; renderSettings(); };
    /* second-card 1.1a (demo data only): sd2-grade = a game on both cards, SD2 focused; sd2-longo = with a long name;
       sd2-menu = its sheet; sd2-pos | sd2-vazio | sd2-verifica | sd2-tirado | sd2-jogo | sd2-ilegivel | sd2-port = the notices over the
       grid; sd2-cartao | sd2-remover | sd2-pode | sd2-formato | sd2-defeito | sd2-repetido = the Card panel */
    if (/^sd2-/.test(n || '')) {
      const k = n.slice(4), panel = { cartao: 'use', remover: 'use', pode: 'safe', formato: 'format', defeito: 'damaged', repetido: 'twin' }[k];
      const note = { pos: ['s2_in', 5], vazio: ['s2_in0'], verifica: ['s2_checking'], tirado: ['s2_out'], jogo: ['s2_outGame'], ilegivel: ['s2_bad'], port: ['s2_port'] }[k];
      if (panel) {
        SD2.st = panel; CARD.spare = ''; CARD.grow = ''; CARD2.size = panel === 'twin' ? '' : '31,9 GB';   // an unread card can still be installed on; one with the system's CID never
        go('card', { i: k === 'remover' || k === 'pode' ? cardActs().indexOf('eject') : 0 });
        if (k === 'pode') toast(t('s2_safe'), 3600000);
        return;
      }
      S.dock = dockItems().findIndex(x => x.kind === 'console'); renderDock();
      const list = gamesOf(dockItems()[S.dock].id), one = list[1];
      if (!['tirado', 'jogo', 'ilegivel', 'verifica', 'port'].includes(k)) {
        if (k === 'longo') one.title = 'Super Turbo Adventure: The Legend of the Crystal Kingdom Championship Edition';
        list.splice(2, 0, Object.assign({}, one, { id: one.id + ':sd2', sd: 'SD2', img: art(one), saves: [] })); one.sd = 'SD1';
      }
      openGames(); S.g = one.sd ? 2 : 1; renderGames();
      if (k === 'menu') press('A');
      if (note) toast(t(note[0]).replace('{n}', note[1]), 3600000);
      return;
    }
    /* second-card 1.3 (demo data only): arm-dock = the Dock on Storage; arm-<name> = a screen of src/storage.js;
       fmt2 | fmt2-pergunta | fmt2-ilegivel | fmt2-ilegivel-pergunta | fmt2-ok | fmt2-falha (&motivo=) = Formatar cartão 2 */
    if (/^arm-/.test(n || '')) {
      S.dock = dockItems().findIndex(x => x.kind === 'store'); renderDock();
      if (n === 'arm-dock') return;
      openStore(); const r = Lume.storage.demo(n.slice(4), t); renderStore();
      if (r && r.toast) toast(r.toast, 3600000);
      return;
    }
    if (/^fmt2/.test(n || '')) {
      const bad = n.includes('ilegivel');
      Object.assign(FMT, { on: true, res: n === 'fmt2-ok' ? 'ok' : n === 'fmt2-falha' ? 'fail' : '', why: QS.get('motivo') || 'write' }, bad ? { games: null, saves: null } : {});
      SD2.st = bad ? 'format' : n === 'fmt2-falha' ? 'damaged' : 'use'; if (n === 'fmt2-ok') SD2.free = FMT.free;
      CARD.spare = ''; CARD.grow = ''; CARD2.size = '31,9 GB';
      go('card', { i: cardActs().indexOf('format2') });
      if (n.includes('pergunta')) format2Now();
      return;
    }
    if (n === 'card') go('card');
    else if (n === 'card-act') go('card', { i: 0 });
    else if (n === 'card-ok') { CARD.run = 'ok'; CARD.trim = CARD.boot; go('card', { i: 0 }); }
    else if (n === 'card-fail') { CARD.run = 'fail'; go('card', { i: 0 }); }
    else if (n === 'card-confirm') { go('card', { i: 0 }); trimNow(); }   // 15.3: Otimizar agora asks to restart
    else if (n === 'card-sys') { CARD.run = 'ok'; CARD.trim = CARD.boot; CARD.sys = 'fixed'; go('card', { i: 0 }); }   // 15.12: lost clusters recovered
    else if (n === 'card-sys-ok') { CARD.run = 'ok'; CARD.trim = CARD.boot; CARD.sys = 'clean'; go('card', { i: 0 }); }   // 15.12: nothing to fix
    else if (n === 'card-sys-fail') { CARD.run = 'ok'; CARD.trim = CARD.boot; CARD.sys = 'fail'; go('card', { i: 0 }); }   // 15.12: not repaired
    else if (n === 'card-nospare') { CARD.spare = ''; go('card', { i: 0 }); }   // 15.3 (c): no unused space after ROMS
    // sdl3-runtime 7.1: Sobre (the preview) and its package list (&pacote=N focuses the Nth)
    else if (n === 'sobre') go('about');
    else if (n === 'sobre-lista') { go('about'); S.sub = { k: 'about', i: Math.max(0, (+QS.get('pacote') || 1) - 1), top: 0 }; renderSettings(); }
    // 15.10: Expandir até o fim do cartão (with &expande=parte|0 for the partial and the PC-only cases)
    else if (n === 'card-exp') go('card', { i: 1 });
    else if (n === 'card-exp-confirm') { go('card', { i: 1 }); expandNow(); }
    else if (n === 'card-exp-ok') { expandDone(); go('card', { i: 0 }); }
    else if (n === 'card-exp-fail') { CARD.exp = 'fail'; go('card', { i: 1 }); }
    // 20.1: Instalar no cartão 2 (a card in slot 2); card2-full = the fullest panel (expansion failed, offered again, run failed)
    else if (n === 'card2') go('card', { i: cardActs().indexOf('card2') });
    else if (n === 'card2-confirm') { go('card', { i: cardActs().indexOf('card2') }); card2Now(); }
    else if (n === 'card2-ok') { card2Done(''); go('card', { i: cardActs().indexOf('card2') }); }
    else if (n === 'card2-fail') { card2Done(QS.get('motivo') || 'small'); go('card', { i: cardActs().indexOf('card2') }); }
    else if (n === 'card2-full') { CARD.exp = 'fail'; CARD.sys = 'fail'; card2Done(QS.get('motivo') || 'write'); go('card', { i: cardActs().indexOf('card2') }); }
    /* 21.1 · Fotos: dock-fotos = the Dock on the item; dock-sem-fotos = the Dock with no picture (&fotos=0 is implied:
       no item, Configurações after the last console); fotos = the grid (with &fotos=corrompida the focus is on the
       unreadable one); fotos-fim = the last picture (the grid scrolled, with &fotos=muitas); fotos-ver = the full view;
       fotos-apagar / fotos-ver-apagar = the confirmation over the grid / over the full view */
    else if (/^(dock-fotos|dock-sem-fotos|fotos)/.test(n || '')) {
      if (n === 'dock-sem-fotos') { data.shots.length = 0; buildDock(); S.dock = dockItems().length - 2; renderDock(); }
      else {
        S.dock = dockItems().findIndex(x => x.kind === 'shots'); renderDock();
        if (n !== 'dock-fotos' && S.dock >= 0) {
          openShots();
          S.s = n === 'fotos-fim' ? data.shots.length - 1 : QS.get('fotos') === 'corrompida' ? 1 : 0; renderShots();
          if (n === 'fotos-ver' || n === 'fotos-ver-apagar') shotsKey('A');
          if (n === 'fotos-apagar' || n === 'fotos-ver-apagar') { if (S.view) viewKey('X'); else shotsKey('X'); }
        }
      }
    }
    else if (n === 'set') go('lang');
    else if (n === 'set-games') go('gamesRow');
    else if (n === 'bri') go('bri');
    else if (n === 'bri-act') go('bri', { i: 0 });
    else if (n === 'reset') { go('bri', { i: 0 }); askReset(); }
    else if (n === 'clk-grid') { S.dock = 1; openGames(); }                // clock over the game grid (also &relogio=a|b|c)
    else if (n === 'clk-search') { S.dock = 1; openGames(); openSearch(); }
    else if (n === 'lista') openGames();                                   // psp-n64-portmaster 2.8: the game list of the Dock focus (&dock=<id>)
    else if (n === 'clock') go('lite', { i: 1 });                          // Settings, "Tela" > "Mostrar relógio" (15.6)
    else if (n === 'clock-never') { CLK.set = false; $('#tnever').checked = true; go('lite', { i: 1 }); }
    else if (n === 'energia' || n === 'energia-prot' || n === 'energia-crit' || n === 'energia-oc' || n === 'energia-off') {   // battery-tracking 6.4 + overclock 2.5: Energy panel states
      if (n === 'energia-off') ENERGY.prot = false; else { ENERGY.prot = true; ENERGY.lvl = n === 'energia-prot' ? 85 : 80; }   // review only, not saved
      ENERGY.crit = n === 'energia-crit'; ENERGY.oc = n === 'energia-oc';
      go('energy', n === 'energia' ? null : { i: n === 'energia-crit' ? energyRows().indexOf('crit') : n === 'energia-oc' ? energyRows().indexOf('oc') : 0 });
    }
    else if (n === 'energia-susp' || n === 'energia-susp-tempo' || n === 'energia-susp-off') {   // launcher-adjustments 18.1 (review only, not saved)
      ENERGY.prot = true; ENERGY.susp = n !== 'energia-susp-off'; ENERGY.after = n === 'energia-susp-tempo' ? 30 : 5;
      go('energy', { i: energyRows().indexOf(n === 'energia-susp' ? 'susp' : 'after') });
    }
    /* overclock-and-factory-settings 6.1: the game sheet of a sample game with the Overclock row focused (review only, not saved).
       jogo-oc = libretro core (Snes9x), jogo-oc-psp = standalone (PPSSPP); suffix: (none) Default with the Energy line off, -glob Default
       with the Energy line on, -on / -off the game's own choice */
    else if (/^jogo-oc(-psp)?(-glob|-on|-off)?$/.test(n || '')) {
      const m = /^jogo-oc(-psp)?(-glob|-on|-off)?$/.exec(n), psp = !!m[1], sfx = m[2] || '';
      const c = psp ? data.consoleOf('psp') : CONSOLES[0];
      const g = { id: 'sample:oc' + (psp ? '-psp' : ''), cid: c.id, abbr: c.abbr, title: t('ss_sample'), img: null, saves: [] };
      ENERGY.oc = sfx === '-glob'; delete GOV[g.id]; if (sfx === '-on' || sfx === '-off') GOV[g.id] = { oc: sfx.slice(1) };
      S.menu = { g, i: 0, slots: false }; renderMenu(); S.menu.i = S.menu.opts.findIndex(o => o.k === 'oc'); renderMenu();
      $('#o-menu').classList.add('on');
    }
    /* overclock-and-factory-settings 8.1: performance mode (review only, not saved). desemp / desemp-on = the Energy line;
       desemp-sis[-on|-off] = the console options; desemp-jogo[-on|-off|-sis] = the game sheet, -sis following its system */
    else if (n === 'desemp' || n === 'desemp-on') {
      ENERGY.prot = true; ENERGY.perf = n === 'desemp-on'; go('energy', { i: energyRows().indexOf('perf') });
    }
    else if (/^desemp-(sis|jogo)(-on|-off|-sis)?$/.test(n || '')) {
      const m = /^desemp-(sis|jogo)(-on|-off|-sis)?$/.exec(n), v = m[2] ? m[2].slice(1) : '', cid = CONSOLES[0].id;
      ENERGY.perf = false; delete CDEF[cid];
      if (m[1] === 'sis') { if (v) CDEF[cid] = { perf: v }; S.menu = { kind: 'console', cid, i: 0 }; }
      else {
        const g = { id: 'sample:perf', cid, abbr: CONSOLES[0].abbr, title: t('ss_sample'), img: null, saves: [] };
        delete GOV[g.id]; if (v === 'sis') CDEF[cid] = { perf: 'on' }; else if (v) GOV[g.id] = { perf: v };
        S.menu = { g, i: 0, slots: false };
      }
      renderMenu(); S.menu.i = S.menu.opts.findIndex(o => o.k === 'perf'); renderMenu(); $('#o-menu').classList.add('on');
    }
    /* picture-smoothing 1.3 (review only, not saved): suave-sis[-off|-soft] = the console options; suave-jogo[-off|-soft] = the
       game's options, without a suffix following the console */
    else if (/^suave-(sis|jogo)(-off|-sharp|-soft)?$/.test(n || '')) {
      const m = /^suave-(sis|jogo)(-off|-sharp|-soft)?$/.exec(n), v = m[2] ? m[2].slice(1) : '', c = data.consoleOf('snes'), cid = c.id;
      delete CDEF[cid];
      if (m[1] === 'sis') { if (v) CDEF[cid] = { smooth: v }; S.menu = { kind: 'console', cid, i: 0 }; }
      else {
        const g = { id: 'sample:smooth', cid, abbr: c.abbr, title: t('ss_sample'), img: null, saves: [] };
        delete GOV[g.id]; if (v) GOV[g.id] = { smooth: v };
        S.menu = { g, i: 0, slots: false, sub: true };
      }
      renderMenu(); S.menu.i = S.menu.opts.findIndex(o => o.k === 'smooth'); renderMenu(); $('#o-menu').classList.add('on');
    }
    /* controller-profiles 1.3 (review only): pads-sis | pads-jogo = the options with the two rows, pads = the drawing;
       &sistema=, &controle=N, &perfil=N */
    else if (/^pads(-sis|-jogo)?$/.test(n || '')) {
      const sys = QS.get('sistema') || 'megadrive', own = QS.has('perfil') || QS.has('controle');
      PADS[n === 'pads-sis' ? sys : 'sample:pads'] = { sys, pad: +QS.get('controle') || 0, prof: +QS.get('perfil') || 0, row: 0, own };
      const g = { id: 'sample:pads', cid: sys, abbr: data.consoleOf(sys).abbr, title: t('ss_sample'), img: null, saves: [] };
      S.menu = n === 'pads-sis' ? { kind: 'console', cid: sys, i: 0 } : { g, i: 0, slots: false, sub: true };
      renderMenu(); S.menu.i = Math.max(0, S.menu.opts.findIndex(o => o.k === 'pad' || o.k === 'map')); renderMenu(); $('#o-menu').classList.add('on');
      if (n === 'pads') { S.menu.i = S.menu.opts.findIndex(o => o.k === 'map' || o.k === 'pad'); openPads(S.menu); }
    }
    else if (n === 'tela') go('lite');                                // 15.6: the "Tela" panel previewed from the list
    /* 23.2 (&cores=<look>, &ajuste=s,c,t): cores = the row in "Tela"; cores-lista = the looks; cores-ajuste[-con|-temp|-volta]
       = "Personalizado", the focus on saturation, contrast, temperature or back to default */
    else if (n === 'cores') go('lite', { i: TELA_COLORS });
    else if (/^cores-(lista|ajuste(-con|-temp|-volta)?)$/.test(n || '')) {
      go('lite'); openColors();
      if (n !== 'cores-lista') { Lume.colors.choose('custom', true); S.sub.col = { i: Lume.colors.LOOKS.length - 1, adj: { con: 1, temp: 2, volta: 3 }[n.split('-')[2]] || 0 }; }
      renderSettings();
    }
    else if (n === 'time') go('settime');                                 // "Acertar a hora", preview
    else if (n === 'time-set') { go('settime'); openTime(); renderSettings(); }
    else if (n === 'time-confirm') { go('settime'); openTime(); S.sub.f = 4; S.sub.v.mi = (S.sub.v.mi + 7) % 60; timeKey('A'); }
    else if (n === 'sys') openSys();                                      // over the Dock
    else if (n === 'sys-reboot' || n === 'sys-power') { openSys(); S.fnm.confirm = { kind: n === 'sys-reboot' ? 'reboot' : 'power', i: 1 }; renderSys(); }
    else if (n === 'sys-grid' || n === 'sys-sheet') { S.dock = 1; openGames(); if (n === 'sys-sheet') openMenu(); openSys(); }   // over the game grid / over an open game sheet
    else if (/^wifi(-|$)/.test(n || '')) {                                 // 6.1 Wi-Fi panel states (src/wifi.js)
      env.wifi = n !== 'wifi-noadapter'; $('#dwifi').checked = env.wifi;   // review only, not saved
      go('wifi'); if (n !== 'wifi' && n !== 'wifi-noadapter') S.sub = { k: 'wifi', i: 0 };
      wf().demo(n); renderSettings();
    }
    else if (n === 'hold') showHint();
    else if (/^bt(-|$)/.test(n || '')) { go('bt', n === 'bt' ? null : { i: 0 }); if (n !== 'bt') { BT.demo(n, S.sub); renderSettings(); } }   // 7.1 Bluetooth states
    else if (n === 'edge') { BL.stick = true; P.bri = BR.R.level ? BR.R.level * 10 : 80; applyBri(); showEdge(); }
    else if (n === 'report') { P.bri = 80; applyBri(); reportFailure(3600000); }
    /* 8.1 · Modo avançado: panel off / on, the confirmations, the toasts (state not saved) */
    // 8.3: the full RetroArch menu inside Games (row 1); with it on, Abrir o RetroArch is row 2
    else if (n === 'adv' || n === 'adv-on') { ADV.on = n === 'adv-on'; go('gamesRow', { i: 1 }); }
    else if (n === 'adv-ra') { ADV.on = true; go('gamesRow', { i: 2 }); }
    else if (n === 'adv-confirm') { ADV.on = false; go('gamesRow', { i: 1 }); advToggle(); }
    else if (n === 'adv-confirm-off') { ADV.on = true; ADV.offAsks = true; go('gamesRow', { i: 1 }); advToggle(); }
    else if (n === 'adv-toast-on' || n === 'adv-toast-off') { ADV.on = n === 'adv-toast-on'; go('gamesRow', { i: 1 }); toast(t(ADV.on ? 'advOnDone' : 'advOffDone'), 3600000); }
    /* lume-link 5.1 (review only, not saved): usbssh[-off][-lista]; link-menu = the game menu with a console on the cable;
       link-<step> = a sheet of src/link.js */
    else if (/^usbssh/.test(n || '')) { LINK.ssh = !n.includes('-off'); go('usbssh', n.endsWith('-lista') ? null : { i: 0 }); }
    else if (/^link-/.test(n || '')) {
      const step = n.slice(5), c = CONSOLES.find(x => x.id === 'gba') || CONSOLES[0];
      const g = { id: 'sample:link', cid: c.id, abbr: c.abbr, title: t('ss_sample'), img: null, saves: [] };
      LINK.on = true;
      if (step === 'menu') { S.menu = { g, i: 0, slots: false, linkable: true }; renderMenu(); S.menu.i = 1; }
      else if (Lume.link.DEMO.includes(step)) S.menu = Lume.link.open(g, step);
      if (S.menu) { renderMenu(); $('#o-menu').classList.add('on'); }
    }
    /* msx-core 2.3 (demo data only): msx-bios = a disk with no file on the card, msx-bios-fita = a tape, msx-bios-um = a disk with
       only the disk ROM missing; over the game list, opened as by Jogar. The third game of the list is a cartridge: it opens */
    else if (Lume.bios.DEMO.includes(n) && !data.real) {
      if (!CONSOLES.some(c => c.id === 'msx')) CONSOLES.push(Lume.bios.SAMPLE);
      const i = Lume.bios.demo(n, gamesOf('msx'), t('ss_sample'));
      buildDock(); S.dock = dockItems().findIndex(x => x.id === 'msx'); renderDock();
      openGames(); S.g = i; renderGames(); launch(curGames()[i], null);
    }
    /* 12.1 · save state slots of a sample game ("Jogo de exemplo", drawn pictures), over the Dock: no catalog game on screen */
    else if (/^slots-lista/.test(n || '')) {
      const SL = window.Lume.slots, c = CONSOLES[0], x = n.split('-').slice(2).join('-');
      const g = { id: 'sample:slots', cid: c.id, abbr: c.abbr, title: t('ss_sample'), img: null, saves: [] };
      const sample = SL.sampleSaves(x === 'nenhum' ? 'none' : x === 'muitos' ? 'many' : '');
      /* focus: Slot 1 (novo: "New slot"; auto / apagar-auto: Auto; muitos: Slot 10, scrolled; nenhum: "New slot" alone);
         apagar*: the delete confirmation of the focused slot, No focused */
      const i = { novo: 0, nenhum: 0, auto: 1, 'apagar-auto': 1, muitos: 11 }[x] ?? 2;
      S.menu = { g, i, slots: true, sample }; renderMenu();
      if (x.startsWith('apagar')) { window.Lume.slots.key(S.menu, 'X'); renderMenu(); }
      $('#o-menu').classList.add('on');
    }
    const cs = $('#cardst'); if (cs) cs.value = CARD.run;
  }

  /* imagem que não abre no visualizador (arquivo corrompido): avisa em vez de mostrar um ícone quebrado */
  $('#o-view').addEventListener('error', e => {
    const im = e.target; if (!im || im.tagName !== 'IMG') return;
    im.style.display = 'none'; const m = document.createElement('div'); m.className = 'vmsg'; m.textContent = t('badimg'); im.parentNode.insertBefore(m, im);
  }, true);
  /* a capa em destaque no menu do jogo também cai na caixa gerada se falhar */
  $('#o-menu').addEventListener('error', e => {
    const im = e.target; if (!im || im.tagName !== 'IMG' || !im.classList.contains('big') || !S.menu || !S.menu.g) return;
    im.src = art(Object.assign({}, S.menu.g, { img: null }));
  }, true);

  /* se uma capa falhar ao carregar (arquivo corrompido ou ausente), cai na caixa gerada */
  $('#grid').addEventListener('error', e => {
    const im = e.target; if (!im || im.tagName !== 'IMG' || im.dataset.fb) return;
    const g = curGames()[+im.dataset.i]; if (!g) return;
    im.dataset.fb = '1'; im.src = art(Object.assign({}, g, { img: null }));
  }, true);

  BR.apply(stage); Lume.colors.apply(stage);
  if (QS.has('limpo')) document.body.classList.add('clean');   // review page (revisao.html): only the screen, no tools
  buildDock(); bindTools(); applyBri(); applyTheme(); applyRes(); checkBattery();
  /* 1.3 review: &dock=<system id> starts the Dock focused on that system (with &consoles=catalogo for the whole catalog) */
  if (QS.has('dock')) { const di = dockItems().findIndex(x => x.id === QS.get('dock')); if (di >= 0) { S.dock = di; renderDock(); } }
  demoScreen(QS.get('tela'));
  /* the clock text only changes once a minute: redraw just when it did (the device redraws once a minute, screen on only) */
  let clkShown = clockText();
  setInterval(() => { const c = clockText(); if (c !== clkShown && !S.off) { clkShown = c; status(); } }, 5000);
})();
