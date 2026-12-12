# Formato de tema

Objetivo: **versátil para criar** e **barato de interpretar**. Declarativo, em TOML, sem
scripts. Implementado em `lume/lume-ui/src/theme.rs` (change `lume-launcher`, D11, tarefa 7.2).

## Onde ficam

| Lugar | Quem traz |
|---|---|
| `/usr/share/lume/themes/base.toml` | a imagem: o tema padrão e o valor-base de cada token |
| `/usr/share/lume/themes/<id>/theme.toml` | a imagem: `lume` (o padrão), `material-dark` e `material-light` |
| `ROMS/system/lume/themes/<id>/theme.toml` | o usuário, no cartão (vence o da imagem com o mesmo `id`). A pasta `themes/` é criada no boot (serviço `lume-index`) com um `LEIA-ME.txt` que explica o formato, em cartão novo ou antigo, e nunca mais é tocada |

Uma pasta cujo nome começa com `_` não é tema: o launcher não a lista nem a carrega. É lá que
fica o modelo `ROMS/system/lume/themes/_lume-original/theme.toml`, o tema original (Lume) com
todos os tokens e os valores dele, comentados, para o usuário copiar com outro nome. O
`lume-index` o mantém igual ao da imagem (grava só quando difere); um teste garante que uma
cópia dele dá exatamente o tema `lume`.

O `lume-ui` não conhece nenhum tema nem valor de token: tudo vem desses arquivos. Criar um
tema é criar uma pasta com um `theme.toml`; ele aparece em Configurações → Tema sem mudar
código nem tradução. Trocar o tema padrão da imagem é mudar o `default` do `base.toml`.

## Base (`base.toml`)

```toml
default = "lume"               # tema de quem não escolheu nenhum, e do tema inválido

[tokens]                       # valor de cada token que o tema não define
bg = "#14161a"
icon = 5.8
```

A lista de `[tokens]` é também a lista dos tokens que existem e dos seus tipos (texto é cor,
número é tamanho ou contagem): um tema com outro token, ou com o tipo errado, é recusado. Só
a imagem traz a base; um tema do cartão não a muda. Sem a base (imagem quebrada), o erro vai
para o log e as cores aparecem em magenta.

Um tema do cartão pode trazer `icons/<sistema>.png` (máscara) ou `icons/<sistema>.color.png`
(logo colorido) para o Dock. A distro não traz nenhum ícone nem logotipo de fabricante, nem
máscara nem logo colorido: sem ícone, cada console é um tile com a sigla (`abbr` do
catálogo).

- Os logos fazem parte do tema (escolha do usuário, 2026-11-15): a pasta
  `ROMS/system/lume/themes/<id>/icons/` vale para o tema `<id>` e para os temas que herdam
  dele, mesmo sem `theme.toml` ao lado. Exemplo: logos em
  `ROMS/system/lume/themes/lume/icons/snes.png` aparecem com o tema padrão.
- Ordem de busca: o tema, cada tema de quem ele herda (`extends`) e, por último, o tema padrão
  (`default` do `base.toml`). Um tema feito a partir do `_lume-original`, que não herda de
  ninguém, continua com os logos do tema padrão até ter `icons/` própria.
- O PNG é lido como máscara: vale a transparência (ou o brilho, num PNG sem transparência,
  como um logo branco sobre preto). O logo é pintado numa cor só, a do texto do ícone
  (`icon_fg`, ou `icon_sel_fg` no foco, já resolvidos para o sistema, ver
  [Cores por console](#cores-por-console)), e cabe em 78% x 56% do tile. Um logo branco ou
  preto com fundo transparente funciona em qualquer tema.

### Logo colorido (`icons/<sistema>.color.png`)

Um PNG RGBA com o sufixo `.color.png` é desenhado como imagem, com as cores do arquivo, no
lugar da máscara pintada (change `launcher-adjustments`, D7). O tile continua com o
`icon_bg`/`icon_sel_bg` do sistema, e o logo cabe nos mesmos 78% x 56%. Um tema pode misturar
os dois tipos: por exemplo, `snes.color.png` e só `nes.png`.

Ordem de busca do logo de um sistema, tema a tema, na mesma ordem da máscara (o tema, cada
tema da cadeia `extends` e por último o tema padrão; em cada tema, o cartão antes da imagem):

1. `icons/<sistema>.color.png` do tema;
2. `icons/<sistema>.png` do mesmo tema;
3. o próximo tema da ordem, de novo pelos passos 1 e 2.

O colorido vence a máscara só dentro do mesmo tema: a máscara de um tema filho vem antes do
logo colorido do tema pai. Sem nenhum dos dois, o tile mostra a sigla.

**A distro não traz logos coloridos**: os temas da imagem não têm PNG nenhum em `themes/`; o
logo colorido é só de tema do cartão.

## Arquivo

```toml
[theme]
id = "material-light"          # igual ao nome da pasta
name = { en = "Light", pt = "Claro", es = "Claro" }   # opcional: nome nas Configurações
extends = "material-dark"      # opcional: herda tudo e muda só o que vier abaixo

[tokens]
bg = "#FEF7FF"
accent = "#6750A4"
```

- **Cores**: `#rrggbb` ou `#rrggbbaa` (com transparência).
- **Tamanhos**: em `em`, 1/40 da largura da tela (16 px a 640x480). O layout acompanha a
  resolução (640x480, 854x480, 720x720).
- **Nome**: um por idioma (`en`, `pt`, `es`); falta o idioma, vale o `en`; falta o `name`,
  aparece o `id`.
- **Herança**: a cadeia vai até o `base.toml`; um tema declara só o que muda. Herança
  circular é recusada.
- **Validação**: token desconhecido, cor inválida, tipo errado ou `cols`/`rows` fora de 1 a 8
  em `[tokens]` recusam o tema. O launcher registra o erro no log e usa o `default` do
  `base.toml` (`lume`). Os erros em `[systems.*]` não recusam o tema (ver abaixo).

## Cores por console

O tema pode dar ao item do Dock de cada sistema as suas cores, numa tabela
`[systems.<id>]` (o `<id>` é o do catálogo `systems.json`), com até quatro chaves:

| Chave | Uso |
|---|---|
| `icon_bg` | fundo do tile do sistema, sem foco |
| `icon_fg` | máscara do logo e sigla, sem foco |
| `icon_sel_bg` | fundo do tile do sistema, em foco |
| `icon_sel_fg` | máscara do logo e sigla, em foco |

```toml
[theme]
id = "meu-tema"
extends = "lume"

[systems.snes]
icon_bg = "#4f43ae"
icon_fg = "#ffffff"
icon_sel_bg = "#ffffff"
icon_sel_fg = "#4f43ae"

[systems.megadrive]
icon_bg = "#000000"            # só o fundo; o resto vem da herança
```

- **Resolução, uma chave por vez**: `systems.<id>.<chave>` do tema, depois o de cada tema da
  cadeia `extends`, depois o token geral `<chave>` (que já tem a cadeia até o `base.toml`).
  Um tema pode mudar só o `icon_bg` de um sistema e herdar as outras três. Um token geral de
  um tema filho não passa na frente do `[systems.*]` do pai.
- **Sistema sem tabela** usa os tokens gerais `icon_bg`, `icon_fg`, `icon_sel_bg` e
  `icon_sel_fg`, como antes.
- **Validação** (não recusa o tema; vai para o log no carregamento):
  - sistema que não está no catálogo: aviso (o tema pode ser de outra versão); as cores dele
    valem mesmo assim;
  - chave fora das quatro: aviso, e a chave é ignorada;
  - cor inválida: erro, e aquela chave cai para o valor herdado.

O `lume` usa os tons azuis do Lume TV launcher (`themes/lume/theme.css` do projeto
`douglaspands/lume-tv-launcher`, do mesmo autor) e herda do `material-dark` as formas, os
tamanhos e as posições: é o exemplo de um tema que muda só as cores.

## Tokens

| Token | Tipo | Uso |
|---|---|---|
| `bg`, `fg`, `muted` | cor | fundo, texto, texto secundário |
| `accent`, `accent_fg` | cor | destaque (botões das dicas, foco da grade) e o texto sobre ele |
| `overlay` | cor | escurece a tela por trás dos menus |
| `icon_bg`, `icon_fg`, `icon_sel_bg`, `icon_sel_fg` | cor | tiles do Dock, normal e em foco |
| `tile_bg`, `tile_bg_sel`, `tile_bg_opaque` | cor | quadrados da grade; `_opaque`: teclas da busca, fundo da imagem do save state, trilhas das barras |
| `panel_bg`, `panel_bg_opaque` | cor | painéis (menu do jogo, Configurações); `_opaque`: campo da busca |
| `sel_bg`, `sel_fg` | cor | linha em foco das listas |
| `toast_bg`, `toast_fg` | cor | avisos curtos |
| `brightness_bar` | cor | a linha do brilho na borda esquerda (Fn + volume); a do volume usa o `accent` |
| `caution`, `warn` | cor | cores de risco (change `launcher-adjustments`, tarefa 2.4). `caution` (âmbar) pinta a **zona de risco do brilho** nas duas barras de brilho (a linha da borda e a barra de Brilho das Configurações) num console cujo perfil do `lume-input` declara `backlight_warn` (o GA36: do nível 8 para cima); `warn` é o vermelho de erro. Padrões: Lume `#ffb74d` e `#ff8a80`; Material escuro `#FFB95C` e `#F2B8B5`; Material claro `#8B5000` e `#B3261E`. O `lume-ui` grava o `caution` no `level-colors` do cartão para a linha sobre um jogo (`lume-menu` e RetroArch) |
| `radius_icon`, `radius_tile`, `radius_panel`, `radius_item` | em | cantos arredondados |
| `icon` | em | tamanho do ícone do Dock em repouso (a base da ampliação) |
| `dock_gap` | em | espaço entre ícones do Dock (0,5 = 8 px a 640x480, como no protótipo) |
| `mag_peak`, `mag_base`, `mag_spread` | número | ampliação do Dock: o ícone em foco cresce `mag_peak` vezes, os distantes ficam em `mag_base`, numa curva gaussiana de largura `mag_spread` |
| `dock_top`, `dock_origin` | número | a linha por onde passam os ícones (fração da altura da tela) e o ponto de cada ícone que fica nela (fração da altura do ícone): um ícone maior sobe |
| `dock_name_px`, `dock_sub_px` | em | nome do item em foco e a linha embaixo dele (jogos, ou o que o item faz) |
| `list_name_px`, `status_px`, `hint_px` | em | nome do jogo em foco na lista; `status_px` é o **estilo único do cabeçalho** de todas as telas (desde 2026-12-02: o título da lista e das Configurações, o relógio, o percentual da bateria e o contador, Roboto Medium, na mesma linha a 1 em do topo; o `list_title_px` saiu e é ignorado se um tema antigo o trouxer); e o texto dos botões do rodapé em todas as telas |
| `nav_bg`, `nav_fg` | cor | chip das setas (◀▶, ▲▼) no rodapé |
| `cols`, `rows` | inteiro | colunas e linhas mínimas da grade (uma tela mais alta ganha linhas) |
| `label_px`, `title_px` | em | tamanho dos textos das outras telas |
| `anim_ms` | inteiro | duração das animações; 0 desliga |
| `cache_bytes` | inteiro | teto do cache de capas na RAM (padrão 4 MiB) |

## Sem Modo lite

O Modo lite saiu em 2026-11-14, a pedido do usuário: não há mais a opção nas Configurações
nem a seção `[features]` (um tema com ela é recusado). Animação e transparência são tokens
como os outros: `anim_ms = 0` desliga a animação, e um tema opaco não usa cores com alfa.

## Por que TOML

É o formato que o usuário edita com mais facilidade num PC, e o mesmo dos runners e das
configurações do launcher.

Voltar: [Visão geral](visao-geral.md)
