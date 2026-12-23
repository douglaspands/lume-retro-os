/* lume-link 5.1 (change lume-link, design D3, D5, D7, D8, D13): playing with another console over the cable.
   Sheets opened from the game menu ("Jogar com outro console") and by an invitation that arrives; the "USB" item of the
   Settings; the copies of the save made before a match. Everything here is simulated: on the device the state comes from
   /run/lume/link/ and the answers go to the lume-link program. The other console is a sample one, with a sample game.
   Sheets follow the launcher's rules: the affirmative on top, Cancelar below; a question that interrupts the user opens with
   the focus on the negative (confirm-yes-on-top). Strings: the lk* keys of src/i18n.js.
   Review screens: ?tela=link-<name>, listed in DEMO below. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const PEER = { name: 'GA36', model: 'GA36' }, ADDR = '10.55.237.17';
  const COPIES = [['2026-12-20', '16:40'], ['2026-12-19', '21:05'], ['2026-12-17', '20:12']];

  /* step -> what the sheet shows. title/text are keys; opts: [key, what A does]; i: the row focused when it opens;
     wait: a line with the moving dots; game: the game shown big on the left */
  const STEP = {
    waiting: { title: 'lkWaitT', text: 'lkWaitX', wait: true, opts: [['lkCancel', 'close']], i: 0 },
    /* the user's rule of 2026-12-23: a game of this console with the invitation's name is taken at once (Accept goes
       straight to the save copy); the list to pick from only when no game has that name (invite-other, pick) */
    invite: { title: 'lkInvT', text: 'lkInvX', opts: [['lkAccept', 'copying'], ['lkRefuse', 'close']], i: 1 },
    'invite-other': { title: 'lkInvT', text: 'lkInvX', opts: [['lkAccept', 'pick'], ['lkRefuse', 'close']], i: 1 },
    pick: { title: 'lkPickT', text: 'lkPickX', opts: [['lkGameSame', 'copying'], ['lkGameOther', 'copying'], ['lkRefuse', 'close']], i: 0 },
    copying: { title: 'lkCopyT', text: 'lkCopyX', wait: true, opts: [['lkCancel', 'close']], i: 0 },
    refused: { title: 'lkRefT', text: 'lkRefX', opts: [['lkAgain', 'waiting'], ['lkOk', 'close']], i: 1, warn: true },
    busy: { title: 'lkBusyT', text: 'lkBusyX', opts: [['lkOk', 'close']], i: 0, warn: true },
    nomode: { title: 'lkNoT', text: 'lkNoX', opts: [['lkOk', 'close']], i: 0, warn: true },
    nospace: { title: 'lkFullT', text: 'lkFullX', opts: [['lkOk', 'close']], i: 0, warn: true },
    old: { title: 'lkOldT', text: 'lkOldX', opts: [['lkOk', 'close']], i: 0, warn: true },
    power: { title: 'lkPowT', text: 'lkPowX', opts: [['lkOk', 'close']], i: 0, warn: true },
    restore: { title: 'lkRstT', text: 'lkRstX', opts: [['lkRstYes', 'restored'], ['no', 'copies']], i: 1 },
    /* P-150 (2026-12-21, for the user's review): joining without the game, the GBA single-pak start. The invitation of a
       game this console lacks: the note of the other console's single-pak menu, the focus on Recusar; with other games of
       the system, "Entrar sem o jogo" after them in the list; the wait says what to do on the other console; no BIOS. */
    'sem-jogo': { title: 'lkNoGameT', text: 'lkNoGameX', opts: [['lkNoGame', 'sem-jogo-espera'], ['lkRefuse', 'close']], i: 1 },
    'sem-jogo-lista': { title: 'lkPickT', text: 'lkPickX', opts: [['lkGameOther', 'copying'], ['lkNoGame', 'sem-jogo'], ['lkRefuse', 'close']], i: 0 },
    'sem-jogo-espera': { title: 'lkCopyT', text: 'lkNoGameX', wait: true, opts: [['lkCancel', 'close']], i: 0 },
    'sem-jogo-bios': { title: 'lkNoBiosT', text: 'lkNoBiosX', opts: [['lkOk', 'close']], i: 0, warn: true },
  };
  const fill = (s, m) => esc(s).replace('{c}', '<b>' + esc(PEER.name) + '</b>').replace('{g}', '<b>' + esc(m.g.title) + '</b>')
    .replace(/\d{4}-\d\d-\d\d \d\d:\d\d/, d => `<span class="nb">${d}</span>`);

  function html(m, t, art) {
    if (m.step === 'copies') {
      m.opts = COPIES.map(([d, h]) => ({ l: d, v: h, to: 'restore' }));
      return `<div class="cover"><img class="big" alt="" src="${art(m.g)}"></div><div class="sbody"><h2>${t('lkCopies')}</h2><div class="sub">${t('lkCopiesX')}</div>` + rows(m) + '</div>';
    }
    const s = STEP[m.step];
    m.opts = s.opts.map(([k, to]) => ({ l: t(k), to }));
    return `<div class="sbody lk${s.warn ? ' warn' : ''}"><h2>${fill(t(s.title), m)}</h2><div class="sub lktext">${fill(t(s.text), m)}</div>` +
      (s.wait ? '<div class="lkwait" aria-hidden="true"><i></i><i></i><i></i></div>' : '') + rows(m) + '</div>';
  }
  const rows = m => m.opts.map((o, i) => `<div class="opt${i === m.i ? ' sel' : ''}"><span class="l"><span class="lt">${o.l}</span></span><span class="v">${o.v || ''}</span></div>`).join('');

  /* returns 'close', 'restored' or '' (the sheet goes on) */
  function key(m, k) {
    const n = m.opts.length;
    if (k === 'U') m.i = (m.i + n - 1) % n;
    else if (k === 'D') m.i = (m.i + 1) % n;
    else if (k === 'B') { if (m.step === 'restore') { m.step = 'copies'; m.i = 0; return ''; } return 'close'; }
    else if (k === 'A') {
      const to = m.opts[m.i].to;
      if (to === 'close' || to === 'restored') return to;
      m.step = to; m.i = to === 'copies' ? 0 : STEP[to].i;
    }
    return '';
  }
  const open = (g, step) => ({ kind: 'link', g, step, i: step === 'copies' ? 0 : STEP[step].i });

  /* Settings > USB: i = -1 in the list, 0 inside the panel */
  function panel(t, on, i) {
    return `<h3>${t('usbssh')}</h3><div class="row act${i === 0 ? ' sel' : ''}"><span>${t('lkPc')}</span><span class="st">${t(on ? 'on' : 'off')}</span></div>` +
      (on ? `<div class="row"><span class="muted">${t('lkAddr')}</span><span>${ADDR}</span></div>` : '') +
      `<p class="note">${t(on ? 'lkOnNote' : 'lkOffNote')}</p>`;
  }

  Lume.link = { PEER, html, key, open, panel,
    DEMO: ['waiting', 'invite', 'invite-other', 'pick', 'copying', 'refused', 'busy', 'nomode', 'nospace', 'old', 'power', 'copies', 'restore',
      'sem-jogo', 'sem-jogo-lista', 'sem-jogo-espera', 'sem-jogo-bios'] };
})();
