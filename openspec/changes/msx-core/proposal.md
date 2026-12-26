# Proposal

## Why

O usuário pediu (2026-12-26) o MSX no RetroArch, bem otimizado e com os controles prontos para a
grande maioria dos jogos. O Lume não tem nenhum sistema MSX hoje. Entre os dois cores do libretro,
o usuário escolheu o `bluemsx` (GPLv2), porque a licença do `fmsx` só permite uso não comercial.

O MSX é um computador: muitos jogos começam, pausam ou trocam de arma pelo teclado. Com o core como
vem do upstream, o controle só entrega a direção e dois botões, e o Start não faz nada no MSX.

## What Changes

- Aport local `libretro-bluemsx` (commit fixo do `libretro/blueMSX-libretro`, com patches
  numerados) e os builds `_lume` e `_lto_lume` com as flags de CPU de cada console. O A/B nos dois
  consoles escolhe **um** build, e só ele entra na imagem.
- Sistema novo `msx` no catálogo ("MSX", um só para MSX, MSX2 e MSX2+): pasta `roms/msx/`, extensões
  `rom`, `mx1`, `mx2`, `dsk`, `cas`, `m3u`, `zip` e `7z`. O uso normal é com os jogos zipados (usuário, 2026-12-26).
- **Controle pronto para jogar:** um perfil novo no core em que o mesmo botão aciona o joystick e a
  tecla equivalente do MSX (direção e setas, A e espaço), com as teclas mais usadas nos outros
  botões. O teclado na tela, que o core já tem, continua no Select. Dois perfis alternativos, só
  joystick e só teclado, ficam nas opções do core, por jogo.
- **Controles por jogo** (pedido do usuário, 2026-12-26), no MSX, no MSX2 e no ColecoVision: o menu do Fn
  ganha a linha "Controles", em que o usuário escolhe a tecla de cada botão com o jogo aberto. A escolha
  vale só para aquele jogo e tem "Voltar ao padrão". Jogos conhecidos já vêm com o mapa certo,
  reconhecidos pelo conteúdo do arquivo.
- **Pronto só com os jogos** (pedido do usuário, 2026-12-26): o usuário põe os cartuchos na pasta e joga,
  com máquina, controle, imagem e som configurados de fábrica.
- **BIOS original primeiro:** se os arquivos dela estiverem em `bios/`, valem eles; sem eles, entra a
  C-BIOS (livre, licença BSD), que vem da imagem.
- **Save state como nos outros sistemas**, pelos atalhos, pelo menu do Fn e pelo launcher.
- **Disquete e fita com a BIOS original do usuário:** a C-BIOS só abre cartucho. Sem os arquivos, o launcher
  diz quais faltam e onde colocar, em vez de abrir uma tela preta.
- O repositório do core traz BIOS proprietárias. Elas MUST NOT entrar no pacote nem na imagem.
- Opções de fábrica escolhidas por medição, cor do sistema nos temas, `LEIA-ME.txt` e
  `docs/CATALOG.md`.

- **ColecoVision com o mesmo core** (pedido do usuário, 2026-12-26): sistema novo `colecovision`, pasta
  `roms/colecovision/`, extensões `col`, `zip` e `7z`, com mapa de botões, cor no tema e aviso de BIOS
  próprios. A BIOS `coleco.rom` é do usuário e obrigatória: não há uma livre de reserva.

Fora do escopo: SVI e SC-3000 (o mesmo core os abre, mas seriam sistemas novos); o
SG-1000, que continua no Genesis Plus GX; MSX turbo R; discos rígidos (`SUNRISEIDE`); mouse e
pistola; e a partida de MSX pelo `lume-link`, que fica para depois da prova deste core.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos dos sistemas MSX, MSX2 e ColecoVision (pasta, extensões, core, BIOS livre, aviso de BIOS
  faltando, controle, controles por jogo, teclado na tela, desempenho e saves). Entram como ADDED, como na `doom-core`.

## Impact

- **Pacotes:** `aports/libretro-bluemsx/` (novo) e os gerados `-lume` e `-lto-lume`;
  `src/lume_tool/cores_lume.py`; `rootfs/packages.txt`.
- **Catálogo e dados:** `aports/lume-games/files/usr/share/lume/systems.json`, o semeador de `bios/`
  (`aports/lume-saves/files/usr/libexec/lume/persist`), `src/lume_tool/leiame.py`,
  `src/lume_tool/testdata.py`.
- **Menu do Fn:** `lume-run` e `lume-menu` (linha e tela "Controles"), textos em en, pt e es, protótipo.
- **Partidas do `lume-link`:** o mapa de cada jogador não pode mudar a máquina emulada (D11).
- **RetroArch:** opções de fábrica do `blueMSX` em `aports/lume-retroarch-cfg/`.
- **Launcher:** `lume-core` (catálogo: BIOS exigida por extensão), `lume-ui` (aviso), textos em en,
  pt e es, temas e protótipo.
- **Testes e documentos:** testes de catálogo, de imagem e do patch de controle; roteiro em
  `tests/device/`; `docs/CATALOG.md` e `docs/PENDENCIAS.md` (P-24).
- **Consoles:** divide o GA36 e o R36S com as provas do `lume-link`.
