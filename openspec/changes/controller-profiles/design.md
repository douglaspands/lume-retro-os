# Desenho

## Context

- As opções têm três camadas (`lume-core/src/options.rs`): `games/<id>.toml`, `systems/<id>.toml` e o catálogo.
  Um campo desconhecido é ignorado, então um arquivo novo num sistema antigo não quebra.
- O launcher passa ajustes de uma partida ao RetroArch com `--lume-set CHAVE=VALOR`, sem gravar.
- O patch 0033 do RetroArch (turbo) já age antes do netplay: a partida manda o botão traduzido.
- O Saturn do R36S é um programa à parte. O `saturn-run` copia um `es_input.cfg` a cada abertura.
- Os botões de tela seguem a ordem Nintendo: Y à esquerda, B embaixo, A à direita, X em cima.

## Goals / Non-Goals

**Goals:** o jogador escolhe controle e perfil sem entender de mapeamento; nada muda para quem não mexe;
um sistema novo ganha perfis só com dados.

**Non-Goals:** perfil livre botão a botão; adivinhar o perfil pelo nome do jogo; arcades.

## Decisions

### D1. O perfil é dado do catálogo

Cada sistema ganha `pads`: uma lista de controles, cada um com `id`, nome em en, pt e es, o que liga o
controle no emulador e os seus perfis. Um perfil diz, para cada botão do aparelho, o botão do console
original. O nome do perfil descreve o uso ("Luta", "Tiro"), nunca um jogo.

Alternativa recusada: um arquivo de remapeamento do RetroArch por perfil. Não serve ao Saturn do R36S nem
ao desenho da tela, e os textos ficariam em outro lugar.

### D2. Duas linhas: "Controle" e "Botões"

"Controle" só aparece com mais de um tipo; "Botões", com mais de um perfil. Trocar o controle volta o
perfil ao primeiro dele. De fábrica vale o de hoje: no Mega Drive, **Automático**, em que o core lê no
cabeçalho do jogo se ele aceita seis botões. Forçar seis botões em todo jogo foi recusado: há jogos
antigos que leem errado o controle de seis.

### D3. Como o perfil chega ao RetroArch

O RetroArch já tem uma tabela que troca botão por botão e direção de analógico por botão, aplicada antes
do netplay. Um patch novo preenche essa tabela pela chave `lume_pad_map`, só naquela partida, sem ler
nem gravar os `.rmp` do cartão. Sem a chave, o comportamento é o do upstream. A tarefa 1.1 prova se a
tabela também troca um analógico pelo outro; se não, o patch faz isso.

Um `.rmp` que o jogador tenha salvo no menu completo perde para um perfil escolhido no Lume e continua
valendo quando não há escolha.

### D4. Como o tipo de controle chega ao core

- Mega Drive, Sega CD, Saturn do GA36 e PlayStation: `input_libretro_device_p1` e `_p2`, que o RetroArch
  já lê da configuração.
- 32X e TurboGrafx: uma opção do core. O mesmo patch da D3 ganha `lume_core_options`, que responde ao
  core no lugar do valor do cartão, só naquela partida.
- Saturn do R36S: o arquivo de botões que o `saturn-run` monta.

### D5. Os perfis propostos

Colunas: o que cada botão do aparelho vira. **O usuário aprova ou troca antes do código (1.2).**

**Mega Drive, Sega CD e 32X, 6 botões** (1 e 2 ditados pelo usuário nos botões L1 e R1):

| Perfil | Y (esq.) | X (cima) | B (baixo) | A (dir.) | L1 | R1 | L2 | R2 |
|---|---|---|---|---|---|---|---|---|
| 1. Luta | X | Y | A | B | **Z** | **C** | — | — |
| 2. Luta com defesa e corrida | A | C | X | Z | **Y** | **B** | — | — |
| 3. Luta, fortes à direita | X | Y | A | B | — | Z | — | C |
| 4. Por posição (o de hoje) | A | Y | B | C | X | Z | — | — |

Select continua sendo o Mode. **3 botões:** por posição (A, B, C em Y, B, A; o de hoje) e "Ação" (B em Y, C em B, A em A).

**Saturn:**

| Perfil | Y | X | B | A | L1 | R1 | L2 | R2 |
|---|---|---|---|---|---|---|---|---|
| 1. Por posição (o de hoje) | A | Y | B | C | X | Z | L | R |
| 2. Luta | X | Y | A | B | Z | C | L | R |
| 3. Luta, fortes à direita | X | Y | A | B | L | Z | R | C |
| 4. Corrida e 3D | A | Y | B | C | L | R | X | Z |

Controle 3D: os mesmos perfis, com o analógico esquerdo no analógico do controle.

**Nintendo 64** (analógico esquerdo = o do N64, salvo onde dito):

| Perfil | Y | X | B | A | L1 | R1 | L2 | R2 | Analógico direito |
|---|---|---|---|---|---|---|---|---|---|
| 1. Plataforma 3D (o de hoje) | B | — | A | — | L | R | Z | C com os da frente | C |
| 2. Luta | B | C esq. | A | C baixo | C cima | C dir. | Z | R | C |
| 3. Tiro, dois analógicos | B | C cima | A | C baixo | L | R | R | Z | mira (o do N64); o esquerdo vira C |
| 4. Tiro, clássico | B | C cima | A | C baixo | C esq. | C dir. | R | Z | C |
| 5. C na frente | C esq. | C cima | C baixo | C dir. | B | A | Z | R | C |

**TurboGrafx, 6 botões:** por posição (III, II, I em Y, B, A; IV, V, VI em L1, X, R1), luta (IV, V, VI em
Y, X, L1; III, II, I em B, A, R1) e luta com fortes à direita (VI em R1, I em R2). **2 botões:** o de hoje, com turbo.

**PlayStation:** digital (o de hoje) e DualShock, com um perfil só: os botões têm a mesma posição.

NES, Master System, Game Gear, SG-1000, SNES, Atari e portáteis ficam de fora: um arranjo só cobre todos
os botões que o jogo lê.

### D6. Partidas

O perfil é de cada aparelho, porque a troca vem antes do netplay. O tipo de controle muda o que o jogo
emulado vê, então tem de ser igual nos dois: vale o do anfitrião, que vai no acerto da partida. Uma
versão antiga, que não manda o campo, joga com o controle de fábrica.

### D7. Troca durante o jogo

O menu do Fn ganha a linha "Botões" (o texto é diferente de "Controles", que é o mapa de teclas). O perfil
muda na hora no RetroArch. O tipo de controle, e tudo no Saturn do R36S, vale na próxima abertura, e a
tela diz isso. Numa partida a linha troca só o perfil.

## Risks / Trade-offs

- **Seis botões forçado estraga um jogo antigo** → o de fábrica não muda; a tela diz que é para jogos que pedem.
- **Jogo de PlayStation que não aceita o DualShock** → digital continua o de fábrica.
- **Save state e tipo de controle:** o estado do core guarda o controle → a 1.1 confere carregar um estado
  feito com o outro tipo; se não der, o do estado vale.
- **Analógico direito ausente** num modelo → o perfil que depende dele não aparece ali.

## Migration Plan

Nenhum arquivo do cartão muda. Voltar atrás é tirar `pads` do catálogo.

## Open Questions

- Os perfis da D5 servem, ou algum botão muda? (usuário, 1.2)
- Os arcades de seis botões também querem perfis? Fica para depois, se o usuário quiser.
