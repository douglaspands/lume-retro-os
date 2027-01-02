# Tipo de controle e perfis de botões

## Why

Pedido do usuário (2027-01-01): vários consoles tiveram mais de um controle, e o de mais botões não cabe
direto no GA36 e no R36S, que têm quatro botões na frente, L1, R1, L2 e R2. Um arranjo só não serve a
todos os jogos: um jogo de luta de seis botões, um de plataforma 3D e um de tiro pedem botões diferentes.

O que a imagem faz hoje, lido no código dos cores fixados:

| Sistema | Controles que existiram | Hoje |
|---|---|---|
| Mega Drive e Sega CD | 3 e 6 botões | o core escolhe pelo cabeçalho do jogo; um arranjo só |
| 32X, e Mega Drive com o chip do PicoDrive | 3 e 6 botões | **sempre 3**: X, Y, Z e Mode não chegam ao jogo |
| TurboGrafx-16 e CD | 2 e 6 botões | **sempre 2**: um jogo de seis botões fica sem quatro deles |
| Saturn | digital de 8 botões e o 3D com analógico | só o digital; um arranjo só |
| Nintendo 64 | um, com três pegadas | C no analógico direito ou com R2 apertado; um arranjo só |
| PlayStation | digital e DualShock | só o digital; os analógicos não chegam ao jogo |

## What Changes

- **Linha "Controle"** nas opções do console e do jogo, só nos sistemas que tiveram mais de um tipo:
  o de fábrica e o de mais botões.
- **Linha "Botões"**: o perfil, com um desenho que mostra o que cada botão do aparelho faz. Os perfis
  são dados do catálogo; a lista inicial está no `design.md` (D5) e inclui os dois que o usuário ditou.
- **Escolha em três camadas**, como as outras opções: jogo, console e padrão do catálogo.
- **Troca durante o jogo** pelo menu do Fn.
- **Turbo no X e no Y** continua, só com o controle de dois botões.
- **Partidas entre consoles:** cada aparelho usa o seu perfil; o tipo de controle é o mesmo nos dois.

Fora do escopo: perfil montado pelo jogador botão a botão, arcades, mouse, pistola, volante, e o mapa de
teclas do MSX e do ColecoVision, que já existe.

## Capabilities

### New Capabilities

- `controller-profiles`: o tipo de controle e o perfil de botões por console e por jogo, de onde vêm,
  como chegam ao emulador e o que vale numa partida.

### Modified Capabilities

Nenhuma: as opções em três camadas e o menu do Fn ganham linhas, sem mudar os requisitos atuais.

## Impact

- **Catálogo:** `systems.json`, `src/lume_tool/catalog.py`, `lume-core/src/catalog.rs`, `docs/CATALOG.md`.
- **Launcher e menu:** `lume-core/src/options.rs`, `lume-ui` (opções e `launch.rs`), `lume-run`, `lume-menu`.
- **RetroArch:** um patch numerado novo. Nenhum patch nos cores.
- **Saturn no R36S:** o `saturn-run` gera o arquivo de botões do perfil.
- **`lume-link`:** o tipo de controle entra no acerto da partida.
- **Wiki:** página dos controles.
