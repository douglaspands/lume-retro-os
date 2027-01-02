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

O RetroArch já tem uma tabela (`input_remap_ids`) que troca botão por botão. **Provado no PC (1.1), no
RetroArch do Lume sem tela, com um controle simulado:** ela também faz direção de analógico virar botão
(passado o limiar: 15000 de 32767 não aciona, 17000 aciona), botão virar direção (sempre no máximo), um
analógico virar o outro com o valor inteiro, dois botões irem ao mesmo destino e um botão não fazer nada.
Ela age antes do turbo (patch 0033) e do netplay: o anfitrião recebeu os botões já traduzidos.
Nenhum patch é preciso para a troca em si; um botão só não pode ter dois destinos.

Um patch novo preenche essa tabela pela chave `lume_pad_map`, só naquela partida. Ele age **depois** da
carga do `.rmp` (`runloop.c`, após `config_load_remap`) e solta o arquivo antes de preencher
(`input_remapping_deinit(false)` e `input_remapping_set_defaults(false)`): o RetroArch regrava o `.rmp`
carregado ao fechar, com a tabela e o controle que estão na memória (provado), e o perfil iria para o
cartão. Sem a chave, o comportamento é o do upstream.

**Feito no patch 0045 (2.2).** As chaves não são ajustes do RetroArch: ele as lê e nunca as grava, nem o que elas
mudam. Um mapa com uma parte que não se entende é ignorado inteiro, com uma linha no log. Sem mapa, o `.rmp` fica.

Um `.rmp` que o jogador tenha salvo no menu completo perde para um perfil escolhido no Lume e continua
valendo quando não há escolha. No Nintendo 64 ele nunca vale, porque ali o perfil é sempre mandado (D4). O "Salvar
arquivo de remapeamento" do menu completo, com um perfil em uso, grava a tabela do perfil: só por pedido do jogador.

O turbo lê X e Y **depois** da tabela: só pode ficar ligado num perfil que não use X nem Y.

### D4. Como o tipo de controle chega ao core

`input_libretro_device_p1` na configuração **não funciona** (provado): o RetroArch 1.22.2 só lê essa chave
de um `.rmp`. `--device PORTA:TIPO` na linha de comando funciona, mas perde para qualquer `.rmp`, que sempre
traz o tipo gravado. Por isso o patch da D3 ganha também `lume_pad_type_p1` e `_p2`, aplicados no mesmo ponto.

| Sistema | De fábrica hoje | Como trocar |
|---|---|---|
| Mega Drive, Sega CD | automático, pelo cabeçalho do jogo | tipo 257 (3 botões), 513 (6 botões), 1 (automático) |
| 32X | 3 botões, sempre | opção `picodrive_input1`/`2` = `3 button pad` ou `6 button pad`; muda também com o jogo aberto |
| TurboGrafx | 2 botões, sempre | opção `pce_fast_default_joypad_type_p1`/`p2` = `2 Buttons` ou `6 Buttons`; lida só na abertura |
| PlayStation | digital | tipo 517 (DualShock), 1 (digital); nunca o 5, que desliga o controle |
| Saturn do GA36 | digital | tipo 5 (controle 3D), 1 (digital) |
| Nintendo 64 | um tipo só | opção `parallel-n64-alt-map` = `enabled`, ver abaixo |
| Saturn do R36S | digital, sempre | patch no emulador, ver abaixo |

As opções de core vão por `lume_core_options`, no mesmo patch, que responde ao core no lugar do valor do cartão.
Só a resposta muda: o arquivo `.opt` guarda o valor do jogador, e é esse que o menu completo mostra. Um valor que o
core não tem é ignorado.

**Exceção ao "sem escolha, nada é mandado": o Nintendo 64** (decisão da coordenadora, 2027-01-01). Ali o perfil de
fábrica é mandado também quando ninguém escolheu (`pads_always` no catálogo), para o R2 ser o Z que a tela mostra e os
dois consoles de uma partida terem o mesmo `alt-map`. Nos outros sistemas, sem escolha nada é mandado.

- **TurboGrafx:** o L2 do core é a chave de 2 e 6 botões, e um toque nele troca o controle no meio do jogo
  (provado; acontece hoje). Todo perfil, também o de fábrica, deixa o L2 do core sem botão, e o patch 0001 do core
  (2.2) tira essa função dele: sem escolha não há mapa, e o L2 trocaria o controle do mesmo jeito.
- **DualShock:** começa digital, como o de verdade; o jogo que usa o analógico o liga. L1+R1+Select liga e
  desliga à mão. Com ele, e com o controle 3D do Saturn, o analógico esquerdo deixa de servir de direcional
  num jogo que só lê o direcional (hoje serve).
- **Nintendo 64:** com `alt-map` ligado, cada botão do N64 tem um botão próprio no core (A=B, B=Y, C baixo=A,
  C cima=X, C esquerda=L1, C direita=R1, Z=L2, R=R2, L=Select) e o "Select troca os controles" some. Os cinco
  perfis usam `alt-map` ligado e a tabela da D3: nada é traduzido duas vezes, e os dois lados de uma partida têm
  a mesma opção. O modo "C com os da frente" do R2 está quebrado no core (os quatro índices nunca recebem valor:
  R2+B aperta os quatro C; lido no código), então o R2 do perfil 1 vira um segundo Z
  (decisão da coordenadora, 2027-01-01, para o usuário confirmar no protótipo); os C continuam no analógico direito.
- **Saturn do R36S (lido, não rodado):** os botões dos perfis saem só do `es_input.cfg`. O controle 3D não: a
  conversão desse arquivo grava sempre `padmode` 0 no `keymapv2.json`, que o `saturn-run` apaga a cada abertura
  (ele guarda o número do controle na sessão). Além disso, os gatilhos do controle 3D vêm dos eixos 4 e 5, que o
  controle do Lume não tem, e ficariam parados no meio do curso. A 2.3 precisa de um patch pequeno: `padmode` por
  variável de ambiente, e L e R digitais levando o gatilho a 0 ou 255.
  **Feito na 2.3 (2027-01-02, rodado no PC):** patch 0015 do emulador. Um estado salvo com um controle e aberto com
  outro fica com o escolhido agora, nos dois sentidos (`tests/saturn/pad_proof.py`).

### D5. Os perfis

Colunas: o que cada botão do aparelho vira. **Aprovados pelo usuário em 2027-01-01 (1.2).**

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
| 1. Plataforma 3D (o de hoje) | B | — | A | — | L | R | Z | Z | C |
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
emulado vê, então tem de ser igual nos dois: vale o do anfitrião. Nos sistemas de tipo por porta (Mega Drive,
PlayStation, Saturn do GA36) o netplay do RetroArch já manda o do anfitrião (provado); nos de opção do core
(32X, TurboGrafx) ele vai no acerto da partida. Uma versão antiga, que não manda o campo, joga com o controle
de fábrica.

Com o patch do `pce_fast` (2.2) o estado que o anfitrião manda não leva mais o controle junto. No TurboGrafx os
dois lados têm de abrir com a mesma opção, senão a partida sai de sincronia.

**Como ficou (3.3, 2027-01-02):**

- **Acerto:** o convidado diz ao centro, ao entrar na sessão, que abre com o controle do anfitrião (`takes_pad`).
  O `lume-run` do anfitrião abre o jogo e diz com qual controle (`pad` no pedido `serving`); o `lume-link` o repassa
  no `start`, antes de o convidado abrir. Só o id do catálogo viaja, nunca o perfil. Formato em `docs/LUME-LINK.md`.
- **Quem aplica:** o `lume-run`, ao montar a partida. Ele tira dos argumentos as chaves do controle do jogo sozinho e
  põe as da partida, então vale para o jogo aberto pelo launcher e para o que reabre pelo menu do Fn. As escolhas do
  cartão só são lidas.
- **Perfil de cada lado:** se o controle da partida é o do jogo, o perfil em uso; senão, o que o console tem escolhido
  para aquele controle; senão, o primeiro dele. Nunca o de outro controle.
- **Controle de fábrica sem escolha:** vai só a opção do core (o cartão pode ter outro valor gravado), sem mapa: os
  botões são os de um jogo sozinho.
- **Regra única:** vale em todo sistema com dois controles ou mais no catálogo, também nos de tipo por porta. Neles o
  netplay já iguala o tipo; o acerto serve para o convidado usar o perfil do controle certo.

| Anfitrião | Convidado | O que acontece |
|---|---|---|
| novo | novo | os dois com o controle do anfitrião |
| novo | antigo | o anfitrião não ouviu `takes_pad`: abre com o de fábrica, mesmo tendo escolhido outro |
| antigo | novo | o `start` vem sem `pad`: o convidado abre com o de fábrica |

- **Valor desconhecido ou inválido:** ignorado, controle de fábrica, e a partida continua. O texto recebido não vai a
  arquivo, comando nem log: o `lume-link` procura o id no catálogo e guarda o do catálogo.
- **Limites:** (1) "antigo" quer dizer sem os perfis. Uma imagem com os perfis e sem a 3.3 parece antiga, mas abriria
  com o controle que o usuário escolheu: não instalar uma assim. (2) Uma versão antiga com a opção do core trocada à
  mão no cartão não dá para detectar. (3) Um controle novo no catálogo de um só dos lados deixa os dois diferentes (o
  anfitrião com o dele, o convidado com o de fábrica): quem acrescentar um controle a um sistema que já os tem precisa
  de outra regra aqui.

### D7. Troca durante o jogo

O menu do Fn ganha a linha "Botões" (o texto é diferente de "Controles", que é o mapa de teclas). O perfil
muda na hora no RetroArch. O tipo de controle, e tudo no Saturn do R36S, vale na próxima abertura, e a
tela diz isso. Numa partida a linha troca só o perfil.

O comando é `LUME_PAD_MAP <mapa>`, na porta de comandos do RetroArch (patch 0045; formato em `docs/CATALOG.md`). Vale
do quadro seguinte em diante, também em pausa, e só troca os botões. Para voltar ao "sem escolha" manda-se o mapa do
perfil de fábrica. No TurboGrafx de 2 botões o turbo continua, e só há um perfil.

**Como ficou (3.2, 2027-01-02):**

- **Quando age:** ao fechar o menu. O jogo fica parado embaixo do menu e o RetroArch não responde até voltar a rodar.
  O perfil só vai para o cartão depois do `OK`. Com erro ou sem resposta nada é gravado, a linha volta ao perfil
  anterior e um aviso diz que os botões não mudaram. Sem resposta, o mapa antigo é mandado de novo, para um comando
  atrasado não deixar o jogo com um perfil que a tela não mostra.
- **Tela:** a linha mostra o perfil em uso, e A abre o desenho do protótipo, sem a linha "Controle" (o tipo só muda no
  launcher). Na tela, ◀▶ passam pelos perfis, A escolhe e B não. Fechar com o Fn também não escolhe.
- **Partida:** o jogo não para e quem desenha é o RetroArch, só com texto. ◀▶ trocam o perfil na própria linha
  (`Botões: < Luta >`), e ele vale ao fechar o menu. Os perfis são os do controle da partida (D6).
- **Partida com outro controle que o do cartão:** o perfil vale só nela e não é gravado, porque o arquivo do jogo guarda
  um controle só e gravar trocaria o tipo. O aviso diz "Só nesta partida".
- **Saturn do R36S:** a tela do desenho diz que o perfil vale na próxima abertura, e o aviso repete ao fechar.
- **Gravação:** a mesma do launcher (`Options::set_game`); escolher o que o console já tem tira a exceção do jogo.

## Risks / Trade-offs

- **Seis botões forçado estraga um jogo antigo** → o de fábrica não muda; a tela diz que é para jogos que pedem.
- **Jogo de PlayStation que não aceita o DualShock** → digital continua o de fábrica.
- **Save state e tipo de controle** (provado, com programas de teste nossos, nos dois sentidos): todo estado
  carrega. No Mega Drive, no 32X e no Saturn do GA36 vale o controle escolhido agora. No **TurboGrafx vale o do
  estado** → um patch pequeno no core mantém o escolhido (2.2, provado nos dois sentidos, também com estado antigo). No **PlayStation** vale o
  escolhido, mas o DualShock volta ao digital e um jogo que só o configura na abertura fica sem analógico →
  L1+R1+Select liga (provado).
- **O 32X foi provado com um programa de Mega Drive no picodrive**, que usa o mesmo código de controle; o
  lado do 32X fica para a 4.2.
- **Analógico direito ausente** num modelo → o perfil que depende dele não aparece ali.

## Migration Plan

Nenhum arquivo do cartão muda. Voltar atrás é tirar `pads` do catálogo.

## Open Questions

- Os arcades de seis botões também querem perfis? Fica para depois, se o usuário quiser.
