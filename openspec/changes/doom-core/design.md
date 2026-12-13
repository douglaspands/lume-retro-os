# Design

## Context

Motivação em `proposal.md`. Estado atual que molda o plano:

- Cada core libretro do projeto tem um aport do upstream e um `_lume` gerado por
  `lume cores-lume` (`src/lume_tool/cores_lume.py`: lista `CORES`, as variantes LTO e PGO, e as
  listas `ADOPTED` e `UPSTREAM_ALSO_IN_IMAGE`, que dizem o que vai para a imagem). O Stella
  (Atari 2600) é o modelo mais próximo: aport local com commit fixo, build padrão do Makefile do
  upstream, `_lume` adotado como padrão e upstream como alternativo.
- O catálogo é o `aports/lume-games/files/usr/share/lume/systems.json`; o launcher, as listas de
  jogos, o `LEIA-ME.txt` e a criação das pastas saem dele.
- O `persist` (lume-saves) copia uma vez para `ROMS/bios/` todo arquivo de
  `/usr/share/lume/bios-seed/` que falta lá, sem sobrescrever (feito para o PPSSPP, D3 da
  `psp-n64-portmaster`); os dois pacotes do PPSSPP instalam o mesmo seed e se substituem
  (`replaces`).
- O RetroArch usa `system_directory = "/storage/bios"`.
- O Alpine não tem `libretro-prboom`. O `libretro-core-info` do Alpine traz o
  `prboom_libretro.info` (conferir na 1.1).

## Goals / Non-Goals

**Goals:** o Doom com o mesmo caminho de qualquer sistema do RetroArch (launcher, saves,
estados, Fn+Start, métricas) nos dois consoles, sem nada para o usuário copiar além do WAD.

**Non-Goals:** escolher motor por jogo, música por soundfont, opções finas do core, medir A/B
`_lume` contra upstream nesta change (vale a regra do projeto: o `_lume` é o padrão e o upstream
fica como alternativo e base de comparação para depois).

## Decisions

**D1. Core `prboom` (libretro) em vez de outro motor.** É o core de Doom do RetroArch mantido
pelo libretro, renderiza em software (não depende do `lima` nem do PanVK), e foi o alternativo
do Doom no EmuELEC de fábrica do GA36. Alternativas: `dsda-doom`/`crispy` como port nativo (P-124,
outra change, fora do RetroArch); `gzdoom` (só glibc aarch64, já é port). 

**D2. Aport local com commit fixo e build do Makefile do upstream** (`platform=unix`), como o
Stella. O commit é o mais recente do `master` do `libretro/libretro-prboom` no dia da 1.1,
fixado com o sha512 do tarball. Sem patches nesta change.

**D3. `_lume` pelo gerador, adotado como padrão.** `libretro-prboom` entra em `CORES`,
`libretro-prboom-lume` em `ADOPTED` e `libretro-prboom` em `UPSTREAM_ALSO_IN_IMAGE`; a variante
LTO nasce sozinha (fora da imagem). Catálogo: `core` `prboom_lume`, `alt_cores` `["prboom"]`,
sem `core_by_arch`.

**D4. `prboom.wad` pelo `bios-seed`.** O core procura o `prboom.wad` na pasta do WAD e no
diretório de sistema do RetroArch. Os dois pacotes instalam o arquivo do próprio tarball do core
em `/usr/share/lume/bios-seed/prboom.wad` e se substituem nesse arquivo (`replaces`, como o
PPSSPP); o `persist` copia para `ROMS/bios/` e nunca sobrescreve. Alternativas: um link na
pasta do jogo (suja a pasta do usuário e não funciona em FAT/exFAT); gerar no boot (custo no
caminho do boot, P-58). Como o upstream aport instala o seed, o `package()` gerado do `_lume`
mantém o arquivo sem mudar o gerador; se a geração tirar o `replaces`, a 1.2 acrescenta isso ao
gerador para aports que declaram seed.

**D5. Sistema `doom`.** `id` `doom`, `name` "Doom", `abbr` `DOOM`, `extensions` `["wad"]`
(o `prboom` também aceita `.lmp` de demos, que não é jogo; `.zip` não, o core não lê
compactado), `screen_aspect` `4:3`, sem `bios` do usuário (o `prboom.wad` é de fábrica, não
entra na lista de BIOS). PWAD solto na mesma pasta aparece como jogo e abre no IWAD que o core
achar: aceito, o `LEIA-ME.txt` explica.

**D6. Cor do tema pelo vermelho do logo do DOOM; o logo só no cartão.** Revisto em 2026-12-13,
a pedido do usuário (um ícone do Doom em todos os temas). A ideia inicial era a paleta do Lume,
sem marca, como o `arcade`. No `lume`, o fundo é o vermelho do topo do degradê do logo (`#e4000f`)
com o símbolo branco; no `lume-marcas`, o mesmo vermelho é o símbolo, com o tom escurecido no
foco. Os temas Material usam as cores gerais. O logo segue a D7 da `launcher-adjustments`:
fica só no cartão (`themes/lume/icons/doom.png` em máscara branca,
`themes/lume-marcas/icons/doom.color.png` colorido) e nunca entra no repositório nem na imagem.
Sem o arquivo no cartão, o Dock mostra a sigla `DOOM`.

**D7. Freedoom como conteúdo de teste.** Freedoom Phase 1 e Phase 2 (BSD-3-Clause), da última
versão estável publicada, baixados com o sha256 da página de lançamento, ficam em
`var/roms_default/doom/` com a licença, fora do git como o resto dessa pasta, e vão ao cartão
pelo `lume dev roms` ou `release --roms`. Nenhum WAD comercial em nenhum registro (regra de
privacidade dos jogos de teste).

**D8. Classe de energia padrão.** Sem entrada própria no `power/<console>.conf`: o Doom em
software a 35 fps de lógica é leve; se a prova da 3.x mostrar `slow`, a classe entra como
correção nesta change.

## Risks / Trade-offs

- [O Makefile do upstream pode não aceitar as flags `-marm`/NEON do armv7 sem ajuste] → a 2.1
  compila os dois arches; erro vira patch numerado no aport.
- [O `prboom.wad` do tarball pode diferir da versão que o core espera] → o core confere a versão
  do `prboom.wad` ao abrir; a prova 3.1 abre um jogo de um cartão sem o arquivo.
- [Arquivo duplicado entre os dois pacotes] → `replaces` nos dois sentidos; o teste de imagem
  confere que `apk` aceita os dois juntos.
- [Freedoom não é Doom: um WAD comercial do usuário pode exercitar caminhos que o Freedoom não
  usa] → a prova no aparelho usa também um WAD do conjunto de teste privado do usuário, se
  houver, sem nome em nenhum registro.

## Migration Plan

Atualização comum pelo `lume push`: o slot de jogos ganha os dois cores e o seed; no boot o
`persist` copia o `prboom.wad` e a pasta `roms/doom/` é criada. Para voltar atrás basta o push
de um build anterior; a pasta e o `bios/prboom.wad` ficam no cartão sem efeito.
