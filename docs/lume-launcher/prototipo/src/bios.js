/* msx-core 2.3 (change msx-core, design D5, D6): the sheet "MSX files are missing", shown instead of opening an MSX disk or
   tape game when the original BIOS is not on the card. It names the missing files and the folder, with one OK that goes back
   to the same game. A cartridge never shows it (the free C-BIOS opens it). Any complete generation is enough to open the
   game; the sheet asks for one clear set, the MSX2+ one, plus the disk ROM for a disk.
   Simulated: on the device lume-ui looks in bios/ before it opens the game. Strings: the ms* keys of src/i18n.js.
   Review screens: ?tela=<name of DEMO>. */
(function () {
  'use strict';
  const Lume = (window.Lume = window.Lume || {});
  const MAIN = ['MSX2P.rom', 'MSX2PEXT.rom'], DISK = 'PANASONICDISK.rom';
  const NEEDS = { dsk: [...MAIN, DISK], m3u: [...MAIN, DISK], cas: MAIN };   // by extension; any other opens with the C-BIOS
  /* review screen -> the sample game it opens (0 a disk, 1 a tape, 2 a cartridge) and the files already on the card */
  const DEMO = { 'msx-bios': { i: 0, have: [] }, 'msx-bios-fita': { i: 1, have: [] }, 'msx-bios-um': { i: 0, have: MAIN } };
  const EXT = ['dsk', 'cas', 'rom'];
  let have = [...MAIN, DISK];                          // the files on the card: all of them outside the review screens

  const ext = g => ((/\.([^.]+)$/.exec(g.file || '') || [])[1] || '').toLowerCase();
  const missing = g => (g.cid === 'msx' ? NEEDS[ext(g)] || [] : []).filter(f => !have.includes(f));
  const open = g => ({ kind: 'bios', g, files: missing(g), i: 0 });

  function html(m, t) {
    const one = m.files.length === 1;
    const text = t(ext(m.g) === 'cas' ? 'msTape' : 'msDisk') + ' ' + t(one ? 'msCopy1' : 'msCopy').replace('{d}', '<b class="nb">bios/</b>');
    return `<div class="sbody lk warn bios"><h2>${t(one ? 'msT1' : 'msT')}</h2><div class="sub lktext">${text}</div>` +
      `<ul class="flist">${m.files.map(f => `<li>${f}</li>`).join('')}</ul>` +
      `<div class="opt sel"><span class="l"><span class="lt">${t('msOk')}</span></span></div></div>`;
  }

  /* the sample system of the review screens: neutral titles, a disk, a tape and a cartridge in turn */
  const SAMPLE = { id: 'msx', abbr: 'MSX', sub: 'MSX', hue: 0, cores: ['blueMSX'] };
  function demo(name, games, title) {
    have = DEMO[name].have;
    games.forEach((g, i) => { g.title = title + ' ' + (i + 1); g.file = 'sample' + (i + 1) + '.' + EXT[i % 3]; g.saves = []; });
    return DEMO[name].i;
  }

  Lume.bios = { missing, open, html, demo, SAMPLE, DEMO: Object.keys(DEMO) };
})();
