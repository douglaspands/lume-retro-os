/* Lume theme of the image: a mirror of aports/lume-launcher-data/files/usr/share/lume/themes/lume/theme.toml
   (the blue tones of the Lume TV launcher; shapes, sizes and positions from material-dark = material-escuro here).
   Token names use '-' where the TOML uses '_'. Keep both files equal: the values below are copied, not derived.
   Listed after the Material themes, so the prototype default stays material-escuro.
   (jogo.html and carregamento.html still register their own 'lume' with the DEFAULTS of src/themes.js.) */
(function () {
  const sega = { 'icon-bg': '#117bbd', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#117bbd' };
  const capcom = { 'icon-bg': '#15359e', 'icon-fg': '#fdd400', 'icon-sel-bg': '#fdd400', 'icon-sel-fg': '#15359e' };
  const pce = { 'icon-bg': '#ee3c20', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#ee3c20' };
  Lume.themes.register({
    id: 'lume', name: 'Lume (padrão da imagem)', extends: 'material-escuro',
    description: 'O tema Lume da imagem (themes/lume/theme.toml): tons azuis do Lume TV e as cores oficiais de cada console no Dock ([systems.*], launcher-adjustments D6).',
    tokens: {
      'bg': '#0F171E', 'fg': '#F2F5F7', 'muted': '#AEB9C2',
      'accent': '#4DB3FF', 'accent-fg': '#0F171E',
      'icon-bg': '#1A252F', 'icon-fg': '#F2F5F7', 'icon-sel-bg': '#4DB3FF', 'icon-sel-fg': '#0F171E',
      'tile-bg': '#17222C', 'tile-bg-sel': '#1F3040', 'tile-bg-opaque': '#17222C',
      'panel-bg': '#1A252F', 'panel-bg-opaque': '#1A252F',
      'sel-bg': '#4DB3FF', 'sel-fg': '#0F171E',
      'nav-bg': '#4DB3FF', 'nav-fg': '#0F171E',
      'toast-bg': '#1F3040', 'toast-fg': '#F2F5F7'
    },
    /* [systems.*] of theme.toml (sources in its comments; snes is "source: unconfirmed").
       Every catalog system has a table; arcade, colecovision and ports take colors of the Lume palette. */
    systems: {
      nes: { 'icon-bg': '#e60012', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e60012' },
      snes: { 'icon-bg': '#4f43ae', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#4f43ae' },
      mastersystem: sega, gamegear: sega, sg1000: sega, megadrive: sega, segacd: sega, sega32x: sega,
      gb: { 'icon-bg': '#e60012', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e60012' },
      gbc: { 'icon-bg': '#009494', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#009494' },
      gba: { 'icon-bg': '#13007c', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#13007c' },
      /* wonderswan-core D7: the Bandai red of the company logo */
      wonderswan: { 'icon-bg': '#e60012', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e60012' },
      /* neogeo-pocket-core D9: the navy plate of the NEOGEO POCKET COLOR SELECTION logo */
      ngp: { 'icon-bg': '#052468', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#052468' },
      /* neogeo-pocket-core D2: the blue of the SNK mark in the Color logo */
      ngpc: { 'icon-bg': '#0097e0', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#0097e0' },
      /* saturn-emulator 3.1: a violet of the Lume palette */
      saturn: { 'icon-bg': '#7b2d8e', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#7b2d8e' },
      pcengine: pce, pcenginecd: pce,
      atari2600: { 'icon-bg': '#e41b23', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e41b23' },
      arcade: { 'icon-bg': '#4DB3FF', 'icon-fg': '#0F171E', 'icon-sel-bg': '#F2F5F7', 'icon-sel-fg': '#0F171E' },
      cps1: capcom, cps2: capcom, cps3: capcom,
      neogeo: { 'icon-bg': '#0080bf', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#0080bf' },
      psx: { 'icon-bg': '#0070d1', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#0070d1' },
      /* psp-n64-portmaster 2.8: the maker's colors, as gb (Nintendo red) and the Sega systems (one blue) */
      n64: { 'icon-bg': '#e60012', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e60012' },
      psp: { 'icon-bg': '#0070d1', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#0070d1' },
      /* msx-core D9, D10: the black of the first MSX logo, the red of the MSX2 one; the Lume amber for ColecoVision */
      msx: { 'icon-bg': '#000000', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#000000' },
      msx2: { 'icon-bg': '#da0b17', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#da0b17' },
      colecovision: { 'icon-bg': '#ffb74d', 'icon-fg': '#0F171E', 'icon-sel-bg': '#F2F5F7', 'icon-sel-fg': '#0F171E' },
      tamagotchi: { 'icon-bg': '#ff8a80', 'icon-fg': '#0F171E', 'icon-sel-bg': '#F2F5F7', 'icon-sel-fg': '#0F171E' },
      love: { 'icon-bg': '#e74a99', 'icon-fg': '#ffffff', 'icon-sel-bg': '#ffffff', 'icon-sel-fg': '#e74a99' },
      ports: { 'icon-bg': '#AEB9C2', 'icon-fg': '#0F171E', 'icon-sel-bg': '#F2F5F7', 'icon-sel-fg': '#0F171E' }
    }
  });
})();
