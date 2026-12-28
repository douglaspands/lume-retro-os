/* Lume Brands theme of the image (launcher-adjustments 14.2, D12): a mirror of
   aports/lume-launcher-data/files/usr/share/lume/themes/lume-marcas/theme.toml. It extends lume: the tiles stay
   in the general Lume blue (icon-bg #1A252F, focus #4DB3FF) and the console's acronym carries the brand color
   of the Lume table, or a tone of the same hue derived for 3:1 (comments of the TOML). Keep both files equal.
   Prototype only: 'logo-set': 'color' and 'logo-filter': 'none' stand for the user's colored logos on the
   card (themes/lume-marcas/icons/<system>.color.png), drawn with their own colors. The repository brings no
   logo: without a local catalog.js (out of git) every console shows its acronym. */
(function () {
  const t = (fg, sel) => ({ 'icon-bg': '#1A252F', 'icon-fg': fg, 'icon-sel-bg': '#4DB3FF', 'icon-sel-fg': sel });
  const nintendo = t('#e60012', '#b8000e'), sega = t('#117bbd', '#0d5d8e'), pce = t('#ee3c20', '#af230d'), capcom = t('#3e65e5', '#15359e');
  Lume.themes.register({
    id: 'lume-marcas', name: 'Lume Marcas', extends: 'lume',
    description: 'O tema Lume Marcas da imagem (themes/lume-marcas/theme.toml): tiles no azul geral do Lume e a sigla de cada console na cor da marca; os logos vêm só do cartão.',
    tokens: { 'logo-set': 'color', 'logo-filter': 'none' },
    systems: {
      nes: nintendo,
      snes: t('#6c62c2', '#4f43ae'),
      mastersystem: sega, gamegear: sega, sg1000: sega, megadrive: sega, segacd: sega, sega32x: sega,
      gb: nintendo,
      gbc: t('#009494', '#006161'),
      gba: t('#694eff', '#13007c'),
      wonderswan: t('#e60012', '#b8000e'),   // wonderswan-core D7
      ngp: t('#1e61f4', '#052468'),   // neogeo-pocket-core D9
      ngpc: t('#0097e0', '#00608e'),   // neogeo-pocket-core D2
      saturn: t('#a63dc0', '#7b2d8e'),   // saturn-emulator 3.1
      pcengine: pce, pcenginecd: pce,
      atari2600: t('#e41b23', '#b2151b'),
      arcade: t('#4DB3FF', '#0F171E'),
      cps1: capcom, cps2: capcom, cps3: capcom,
      neogeo: t('#0080bf', '#005e8c'),
      psx: t('#0070d1', '#005aa8'),
      n64: nintendo, psp: t('#0070d1', '#005aa8'),   // psp-n64-portmaster 2.8
      msx: t('#ffffff', '#000000'), msx2: t('#db0b17', '#b70913'), colecovision: t('#ffb74d', '#0F171E'), tamagotchi: t('#ff8a80', '#0F171E'),   // msx-core D9, D10
      love: t('#e74a99', '#aa1761'),
      ports: t('#AEB9C2', '#0F171E')
    }
  });
})();
