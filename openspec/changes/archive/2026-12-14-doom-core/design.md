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
estados, Fn+Start, métricas) nos dois consoles, sem nada para o usuário copiar além do WAD; os
textos do motor no idioma do sistema (`en`, `pt-BR`, `es`), e o motor pronto para um WAD de
tradução nesses idiomas.

**Non-Goals:** traduzir o que mora dentro do WAD (imagens com palavras, a fonte e seus acentos,
o `DEHACKED` de um IWAD), que fica para o projeto de tradução do WAD do usuário; os textos dos
modos de outros jogos do mesmo motor; escolher motor por jogo, música por soundfont, opções finas
do core, medir A/B
`_lume` contra upstream nesta change (vale a regra do projeto: o `_lume` é o padrão e o upstream
fica como alternativo e base de comparação para depois).

## Decisions

**D1. Core `prboom` (libretro) em vez de outro motor.** É o core de Doom do RetroArch mantido
pelo libretro, renderiza em software (não depende do `lima` nem do PanVK), e foi o alternativo
do Doom no EmuELEC de fábrica do GA36. Alternativas: `dsda-doom`/`crispy` como port nativo (P-124,
outra change, fora do RetroArch); `gzdoom` (só glibc aarch64, já é port). 

**D2. Aport local com commit fixo e build do Makefile do upstream** (`platform=unix`), como o
Stella. O commit é o mais recente do `master` do `libretro/libretro-prboom` no dia da 1.1,
fixado com o sha512 do tarball. Revisto em 2026-12-13 com o idioma (D9 a D12): um único patch
numerado, `0001-lume-language.patch`, no aport do upstream. O gerador leva os patches do aport
para os `_lume`, como faz com os outros cores. O código do upstream continua fixo e intocado.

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

**D9. O idioma vem do `LANG`** (decisão do usuário, 2026-12-13; parte do Doom da P-141). O
`lume-run` já põe `LANG` e `LANGUAGE` no ambiente de todo jogo a partir do idioma do launcher
(`lume/lume-run/src/gameenv.rs`: `pt` vira `pt_BR.UTF-8`, `es` vira `es_ES.UTF-8`, o resto vira
inglês). O RetroArch roda sob o `lume-run`, e o core herda o ambiente. O patch lê o `LANG` uma
vez, ao carregar o jogo:
- `pt*` vira o idioma `ptb`, com `pt` como alternativa;
- `es*` vira `es`, o espanhol da Espanha do `es_ES` do Lume, com `esm` (latino-americano) como
  alternativa;
- qualquer outro valor vira `enu`.

A alternativa era o `RETRO_ENVIRONMENT_GET_LANGUAGE` do RetroArch, que lê o `user_language`.
O `LANG` foi o escolhido porque é a mesma fonte dos ports e do resto do sistema. Trocar o idioma
vale a partir do próximo jogo, como nos outros sistemas.

**D10. O lump `LANGUAGE` passa a respeitar a seção do idioma.** Hoje o
`Z_ParseLanguageLump` (`src/u_zmapinfo.c`) pula os cabeçalhos `[enu default]`, `[ptb]` etc. e
junta as entradas de todas as seções: a última vence, qualquer que seja o idioma. O patch guarda
cada entrada com o idioma da seção e resolve cada chave como o ZDoom:
1. a seção do idioma escolhido;
2. a do idioma de base (`pt` para `ptb`, `esm` para `es`);
3. a marcada `default`;
4. a `enu`.

Entre as fontes vale a ordem de carga: uma fonte posterior que tenha a chave vence, em qualquer
seção que sirva; dentro de uma fonte, a melhor seção. Com isso, um WAD de tradução (o projeto do
usuário, ou um mod) com `[ptb]` e `[es]` funciona sem mais nada, e um mod que só reescreve o
inglês de uma chave continua mostrando o texto dele. Entradas fora de qualquer seção valem como
`default`, como antes.
O `DEHACKED` dos WADs continua sendo aplicado depois do `LANGUAGE` (`d_main.c`), como no ZDoom.

**D11. A tradução dos textos do motor vem com o core.** São os textos que moram no código:
- os de `d_englsh.h`, pela tabela `deh_strlookup` de `d_deh.c`: mensagens de item e de chave,
  HUD, trapaças, nomes das fases no mapa, textos da história entre episódios, perguntas de sair,
  salvar e confirmar;
- as legendas e os valores dos menus de opções do PrBoom em `m_menu.c`, que hoje são texto fixo.
  O patch faz esses textos passarem por uma consulta por chave, com o inglês original como
  padrão. A chave é `LUME_M_` mais o texto em inglês em maiúsculas, com `_` no lugar de cada
  trecho que não é letra ou número ("Always Mlook" vira `LUME_M_ALWAYS_MLOOK`). Assim nenhuma
  tabela de chaves precisa acompanhar o upstream.

As traduções `pt-BR` e `es` ficam num arquivo do projeto no formato do `LANGUAGE`, só com
`[ptb]` e `[es]`, escritas por nós. Em inglês o arquivo nem é lido: os textos são os do motor.
Ele é instalado pelos dois pacotes do
core em `/usr/share/lume/prboom/language.txt` e se substituem nesse arquivo (`replaces`, como o
`prboom.wad`).

O motor lê esse arquivo antes dos `LANGUAGE` dos WADs. Assim vale a ordem:
1. o texto original do código;
2. a nossa tradução;
3. a tradução de um WAD (o projeto do usuário);
4. o `DEHACKED` dos WADs;
5. os `.deh`/`.bex` do usuário.

Um IWAD que muda textos no próprio `DEHACKED`, como o Freedoom com os nomes das fases, mostra
esses textos em inglês até que um WAD de tradução os cubra: isso é conteúdo do WAD, fora desta
change. Nenhum arquivo é procurado no cartão: o caminho é fixo, da imagem.

**D12. Fonte com acentos: o motor aceita, o WAD desenha.** A fonte do HUD e dos textos são as
imagens `STCFN033` a `STCFN127` do WAD (`HU_FONTSTART` `!` a `HU_FONTEND` `0x7F`), e todo texto
passa por `toupper` antes de virar índice da fonte. Nenhum WAD de fábrica tem letra acentuada.
O patch faz quatro coisas:
- decodifica UTF-8 nos textos que vêm do `LANGUAGE` e da nossa tradução para o código Latin-1
  (até `0xFF`);
- estende a faixa da fonte até `0xFF`, carregando `STCFN161` a `STCFN255` quando o WAD as tiver;
- usa uma tabela própria de maiúsculas para o Latin-1, porque o `toupper` do C só conhece ASCII;
- quando o desenho não existe, mostra a letra de base: `Ç` vira `C`, `Ã` e `Á` viram `A`, `Ñ`
  vira `N`, e `¿` e `¡` somem.

O texto fica legível desde já, e os acentos aparecem sozinhos quando o projeto de tradução do
WAD trouxer os desenhos. Os textos que vêm de `.deh`/`.bex` continuam bytes, sem decodificação,
para não mudar o comportamento dos patches antigos em Latin-1.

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

- [O patch mexe no parser e no desenho de texto de um core que o upstream muda com frequência] →
  um patch só, pequeno nas funções do upstream (a consulta e a decodificação em funções novas),
  refeito quando o commit fixado subir. O teste de cobertura (2.5) aponta textos novos do
  upstream sem tradução.
- [Texto traduzido mais longo que o original passa da largura da tela ou do menu] → a prova 4.5
  olha as telas com texto em `pt` e `es`; um texto que não cabe ganha uma forma mais curta na
  tradução.
- [O `LANG` pode não chegar ao core, se o RetroArch ou o frontend limparem o ambiente] → a 4.5
  confere o `/proc/<pid>/environ` do RetroArch antes de olhar a tela.
- [Mods que usam o `LANGUAGE` de um jeito que dependia da mistura de seções] → o comportamento
  com `LANG` em inglês não muda para um WAD com só `[enu]` ou sem seção; a 2.5 testa os dois.

## Migration Plan

Atualização comum pelo `lume push`: o slot de jogos ganha os dois cores e o seed; no boot o
`persist` copia o `prboom.wad` e a pasta `roms/doom/` é criada. Para voltar atrás basta o push
de um build anterior; a pasta e o `bios/prboom.wad` ficam no cartão sem efeito.
