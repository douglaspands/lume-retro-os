# lume-launcher: guia do usuário

O lume-launcher é a interface do Lume Retro OS: um Dock de consoles, a grade de jogos com
capas e o menu de cada jogo. Ele abre o jogo no emulador certo e, quando o jogo termina, volta
ao mesmo lugar. Durante o jogo, a interface sai da memória. Planejamento e decisões:
[`docs/lume-launcher/`](lume-launcher/README.md) e a change `lume-launcher`.

## Controles

| Botão | Dock | Grade de jogos | Menus |
|---|---|---|---|
| Direcional | gira o Dock (sem fim) | move o foco; ▲ na primeira linha vai ao último jogo e ▼ na última volta ao primeiro (segurado, para nas pontas) | sobe e desce; ‹ › muda o valor |
| A | entra no item | abre o menu do jogo | escolhe |
| B | — | limpa a busca; sem busca, volta ao Dock | fecha |
| X | — | busca por nome (teclado na tela) | — |
| Y | — | opções do console (só nas listas de um console; não em Favoritos nem em Recentes) | — |
| L1 / R1 | — | salta uma parte da lista (mais longe se repetir rápido) | — |
| Fn (toque) | abre e fecha o [menu do sistema](#menu-do-sistema-pelo-fn) | idem | idem (por cima da folha aberta) |
| **Fn+Start** | nada | nada | **encerra o jogo aberto e volta ao launcher** |
| Volume + / − | volume do sistema, em qualquer tela e em qualquer jogo | | |
| Fn + Volume + / − | brilho da tela, em passos de 5%, em qualquer tela e em qualquer jogo | | |
| Energia (toque) | suspende o console; outro toque acorda (ver [Suspender](#suspender-e-desligar-pelo-botão-de-energia)); o menu do sistema não tem item de suspensão | | |
| Energia (segurar 2 s) | desliga, como o item Desligar do menu do sistema | | |

### Atalhos dentro do jogo (o Fn é o botão do sistema)

O Fn funciona como o botão Steam do SteamOS: **tocar** abre o menu do Lume, **segurar** mostra
os atalhos e **segurar + outro botão** faz o atalho. Um atalho nunca vira toque.

| Gesto | O que faz |
|---|---|
| Tocar no Fn | abre e fecha o **menu do Lume** sobre o jogo, com o jogo pausado: Voltar ao jogo, Gravar estado, Carregar estado, ◀ Slot N ▶, Encerrar jogo, Reiniciar e, com o Menu completo ligado, Menu do RetroArch (Reiniciar e Encerrar pedem confirmação: Sim em cima, Não embaixo e em foco). No MSX, MSX2 e ColecoVision há também **Controles**, a tecla de cada botão por jogo (fora das partidas e dos jogos em `.7z`). Nos sistemas com mais de um perfil de botões há **Botões**, que troca o perfil do jogo ao fechar o menu, também numa partida; no Saturn do R36S ele vale na próxima abertura. Com o menu aberto, os botões não chegam ao jogo |
| Segurar o Fn (meio segundo) | mostra a lista dos atalhos que valem neste jogo, com o slot atual na linha do Fn+◀▶; soltar a esconde |
| Fn+B | menu do programa do jogo (abre e fecha): o do PSP e o do Saturn no R36S; o do RetroArch, só com o Menu completo ligado ou num jogo de vários discos (`.m3u`) |
| Fn+R1 / Fn+L1 | grava / carrega o estado no slot atual (o slot com que o jogo abriu, o Slot 1 pela grade, ou o escolhido pelo Fn+◀▶ ou no menu do Lume), com um aviso na tela |
| Fn+◀ / Fn+▶ | slot anterior / seguinte, com o aviso "◀ Slot N ▶" e a data do slot (ou "Vazio"); Fn+▲ e Fn+▼ ficam livres |
| Fn+Y | foto do jogo em `ROMS/screenshots/`, com o jogo, a data, a hora e o sistema no nome, sem a barra nem os menus; aparece em [Fotos](#fotos), no Dock |
| Fn+X | mostra e esconde a barra de status no topo (continua ligada no jogo seguinte) |
| Fn+Start | encerra o jogo na hora, também com o menu aberto (saída de emergência) |

Os outros Fn + botão (Fn+A, Fn+Select, Fn+▲▼...) ficam reservados e não fazem nada. Start + Select
voltou a ser do jogo. Se o programa do jogo travar, o toque no Fn mostra "Forçar fechamento".
A barra, a lista de atalhos e o menu aparecem nos jogos do RetroArch; num Port ou num jogo LÖVE,
só Fn+Start vale nesta versão (os outros atalhos só deixam uma linha no log).

A barra, a dica dos acordes e a foto do Fn+Y são do sistema, não do emulador (decisão do
usuário, 2026-11-17): o `lume-menu` desenha a barra (`--hud`) e a dica (`--hint`) num plano de
sobreposição da tela por cima de qualquer jogo, sem pausá-lo, e grava a foto (`--shot`, PNG da
imagem do jogo, sem a barra) em `ROMS/screenshots/`. Cada um só roda enquanto pedido: a barra
enquanto ligada, a dica enquanto o Fn está segurado, a foto uma vez por aperto.

A barra serve para avaliar o desempenho do jogo e achar o gargalo. Ela mostra
`FPS 59.7 │ CPU 47% 1008 │ GPU 62% 38M │ MEM 124/492 sw 20 │ 52° │ BAT 74% 1.9W 2:40`, espalhada
pela largura da tela numa faixa preta a 92%, com os rótulos na cor de destaque e uma divisória
entre os grupos: quadros por segundo do jogo (as trocas de quadro que o kernel conta para os
arquivos DRM do jogo, `drm-page-flips` no `fdinfo`, patch 0036, a cada segundo), uso (média dos
núcleos) e clock da CPU em MHz, uso
da GPU e a memória que o jogo ocupa nela, em MiB (pelo `fdinfo` do arquivo DRM do jogo; a GPU
não tem memória própria, são buffers na RAM do sistema; no GA36 isso vem do patch 0035 do
kernel, e sem ele aparece o clock da GPU em MHz), memória usada/total e o swap só quando em uso,
em MiB, temperatura do SoC em °C inteiros (`52°`, de `thermal_zone0`, lida na mesma amostra de
1 s e só com a barra ligada; sem o rótulo `TMP`, porque com ele a barra não cabe a 640x480, e `--`
sem zona ou sem leitura; o espaço mínimo entre grupos é de 14 px), e bateria (nível, potência e tempo restante;
carregando, `BAT 74% + 0:50`, o tempo até encher). `--` é um valor que o aparelho não informa e
`--:--` aparece nos primeiros 30 s, até haver uma estimativa.

Fora das Configurações, o volume aparece como uma linha na borda direita da tela e o brilho
como uma linha branca na borda esquerda; as duas somem logo depois do último aperto.

Sobre um jogo, a linha aparece em qualquer runner (tarefa 18.5 da `game-experience-tuning`). No
RetroArch, quem a desenha é o próprio RetroArch (`LUME_LEVEL`, patch 0011, pedido pelo
`lume-input`). Nos outros (um Port, um jogo LÖVE, um emulador nativo), o `lume-input` manda o
nível ao `lume-run` (`volume 40`, `brightness 65`) e o `lume-run` pede a mesma linha ao
`lume-menu --serve` do jogo (`level right 40 4db3ff`), nas cores do tema gravadas em
`level-colors`. O `lume-run` trata como RetroArch o runner que declara `overlay = "retroarch"`, o
`quit` `retroarch-cmd` ou o `pause` `retroarch-pause`, e nesse caso não pede nada: nunca aparecem
duas linhas. O `lume-menu` desenha a linha igual à do RetroArch (5 px a 640x480, trilho cinza a
30%, preenchida de baixo para cima) no mesmo plano de sobreposição da dica do Fn, junto com ela
quando as duas aparecem, e a apaga 1,5 s depois do último aperto; a barra de status continua no
plano dela. Sem linha na tela, o `lume-menu` volta a esperar sem nenhum temporizador. Com o menu
do Lume aberto, a linha não aparece (o jogo está parado embaixo do menu).

**Zona de risco do brilho** (tarefa 2.4 da `launcher-adjustments`, P-95). Um perfil do
`lume-input` pode declarar `backlight_warn <nível bruto>`: do nível dado para cima o painel pode
quebrar a imagem (o GA36 declara `backlight_warn 8`; o R36S não declara nada e não tem zona). O
brilho na zona continua permitido; as duas barras só avisam, na cor `caution` do tema (âmbar):
o trilho fica na cor a 40% do início da zona para cima, e a parte preenchida acima dele fica na
cor. Na linha da borda a zona começa no percentual do nível de baixo do limite, como o
`lume-input` arredonda (GA36: 70%, a faixa do nível 8); nas Configurações começa no passo de 5%
abaixo do primeiro percentual que dá o nível do limite (GA36: 75%, porque o `lume-ui` trunca e
75% ainda é o nível 7), e o valor "80%" e acima aparece na cor `caution` (com a linha do valor
em foco, na pílula, fica em `sel_fg` pela leitura). A zona chega à linha sobre um jogo assim: o
`lume-input` acrescenta `<zona> <rrggbb>` ao `LUME_LEVEL` do brilho (patch 0019 do RetroArch),
com a cor `caution=` do `level-colors`; o `lume-ui` grava no `level-colors` o `caution=` do tema
e, num console com o limite, `brightness_zone=<percentual>`, que o `lume-run` acrescenta à
linha do `lume-menu` (`level left 80 ffffff 70 ffb74d`). Sem o limite, as barras são as de antes.

### Save states no jogo: slot atual, menu do Lume e avisos (change `launcher-adjustments`, 12.3; D10)

O **slot atual** é o que o Fn+R1, o Fn+L1 e os itens "Gravar estado" e "Carregar estado" do menu
do Lume usam. Os números mostrados começam em 1: o Slot 1 é o slot 0 do RetroArch (o arquivo
`<jogo>.state`), o Slot 2 é o `.state1`, e assim por diante. O jogo abre no slot de onde foi
iniciado (pela lista de save states) ou no Slot 1. O Fn+◀▶ e o ◀▶ na linha "◀ Slot N ▶" do menu
andam no mesmo ciclo: até um slot vazio depois do último usado, e de volta ao Slot 1 (o Auto,
gravado ao sair, não entra no ciclo).

No menu do Lume, os três itens vêm logo depois de "Voltar ao jogo": **Gravar estado** e
**Carregar estado** fecham o menu primeiro (a imagem do slot é a do jogo, não a do menu) e depois
gravam ou carregam; **◀ Slot N ▶** mostra a data e a hora do slot à direita, ou "Vazio", e com o
foco nela a dica do rodapé troca "A Escolher" por "◀▶ Trocar de slot" (o A não faz nada ali).
"Carregar estado" num slot vazio não fica apagado: mostra o aviso "Nada para carregar". Com 7
itens as linhas do menu ficam mais baixas (passo de 41,2 px a 640x480, régua em
`docs/lume-launcher/design-das-telas.md`). Um runner sem save state (Port, LÖVE), o menu "RetroArch
não responde" e o menu reserva do RetroArch (`LUME_MENU`, patch 0012, quando o `lume-menu` falha)
não têm esses itens nem avisos.

Depois de cada ação de estado (pelo Fn ou pelo menu), o `lume-run` confere o arquivo do slot e
manda o aviso ao `lume-menu`, que o desenha no canto inferior esquerdo, por cima do jogo (que
continua rodando), no mesmo plano da dica do Fn:

| Aviso | Linhas (pt) | Tempo |
| :--- | :--- | ---: |
| Gravado (o arquivo mudou) | Estado gravado / Slot N · hh:mm, com a imagem nova | 2 s |
| Carregado (o arquivo existe) | Estado carregado / Slot N · dd/mm hh:mm, com a imagem do slot | 2 s |
| Slot trocado | ◀ Slot N ▶ / dd/mm hh:mm ou Vazio (moldura tracejada) | 1,5 s |
| Slot vazio ao carregar | Nada para carregar / Slot N · vazio, com "!" | 3 s |
| Erro de gravação (o arquivo não mudou em 5 s) | Não foi possível gravar / Slot N · erro no cartão (ou "cartão cheio", com menos de 16 MB livres), com "!" | 3 s |

Um aviso novo substitui o anterior (sem fila); abrir o menu do Lume apaga o aviso. O pop-up de
save state do próprio RetroArch foi desligado (`notification_show_save_state = "false"`), como os
outros (P-99).

Para quem programa: o RetroArch 1.22.2 não tem comando de rede que escolha o slot pelo número; só
`STATE_SLOT_PLUS` e `STATE_SLOT_MINUS` (conferidos no `command.h` do fixado), lidos na borda de
subida de cada quadro. Por isso o `lume-run` guarda o slot atual e leva o do RetroArch até ele um
passo por vez, com 100 ms entre os comandos (`lume-run/src/slots.rs`), e só com o jogo rodando
(com o menu aberto o jogo está parado: os passos saem quando ele fecha). O carregar de um slot
vazio não manda nada ao RetroArch. O aviso vai ao `lume-menu` como `note ok|fail|slot MS
TÍTULO|LINHA2|IMAGEM` (`lume-menu/src/note.rs`); `LUME_SAVE_WAIT_MS` muda a espera da gravação
nos testes. Limite conhecido: a cada passo o RetroArch mostra o seu próprio aviso "State slot: N"
(numerado a partir de 0, `runloop.c`), que nenhuma opção do `retroarch.cfg` desliga sem desligar
também os widgets (de que o `LUME_MENU` precisa): tirá-lo pede um patch; e se o slot for trocado
no menu do próprio RetroArch, o `lume-run` não fica sabendo.

A busca ignora maiúsculas e acentos e exige todas as palavras: "super bros" acha "Súper Bros".

**Fn+Start** funciona com qualquer programa aberto pelo launcher: RetroArch, LÖVE, um script de
Ports ou um emulador travado. Primeiro o programa recebe um pedido para sair (o RetroArch grava o
save interno nessa hora); se não sair em alguns segundos, ele e tudo o que abriu são encerrados.

### Controle externo: o botão central é o Fn dele (P-120)

Num controle externo (USB pela OTG; Bluetooth quando a P-67 existir) que tem **botão central**
(o botão Xbox, o Home dos 8BitDo, o PS), esse botão faz o papel do Fn, com os botões **do
próprio controle**: tocar abre o menu do Lume (no jogo e no launcher), segurar mostra a dica,
central + B abre o menu do RetroArch, central + Start encerra o jogo, e os outros atalhos da
tabela acima valem do mesmo jeito (central + R1, L1, Y, X; os outros ficam reservados). O B e o
Y são os dos rótulos de um controle Xbox (`BTN_EAST` e `BTN_WEST`). O botão central nunca chega
ao jogo nem ao RetroArch. Cada controle externo tem o seu Fn, e o Fn do console continua igual:
dois Fn ao mesmo tempo valem cada um sozinho (o central de um controle não transforma em atalho
os botões de outro). Com o menu do Lume aberto, o direcional (também o digital em forma de
chapéu) e os botões A e B do controle externo navegam nele. Um controle **sem** botão central
fica como sempre foi, sem Fn.

Como funciona (para quem programa; `aports/lume-input/input.c`, regra em
`61-lume-input.rules`):

- **Quem é externo:** um dispositivo de entrada no barramento USB ou Bluetooth, com `BTN_MODE`
  e um botão de controle (`BTN_SOUTH` ou `BTN_TRIGGER`), que não seja uma cópia do próprio
  `lume-input`. Os controles do console (barramento do host) e o controle virtual (barramento
  virtual) nunca entram. O `lume-input` observa `/dev/input` (inotify) e olha tudo o que já
  estava lá ao subir, depois de criar o controle virtual.
- **Captura e cópia:** o controle externo é agarrado (`EVIOCGRAB`) e ganha uma **cópia própria**
  pelo `uinput`, com o mesmo nome, os mesmos ids (barramento, fabricante, produto, versão) e as
  mesmas capacidades (botões, eixos com as faixas, propriedades), com `phys` `lume-input/fn`. O
  `BTN_MODE` continua declarado na cópia (sem ele os índices dos botões que o RetroArch dá ao
  controle mudariam), mas nunca é enviado. Assim a autoconfiguração do RetroArch acha o perfil do
  controle como antes. A vibração que o jogo pede à cópia vai ao controle (os pedidos de
  `upload`/`erase` do `uinput`, com os ids dos efeitos traduzidos).
- **Jogadores:** a cópia é um controle separado, não entra no controle virtual do console
  (que é o jogador 1); cada controle externo continua sendo um jogador do RetroArch (2, 3...).
  Conectado com um jogo aberto, ele entra na primeira porta livre, como antes. Ao abrir um jogo
  com o controle já conectado, a ordem das portas é a da lista do `udev` (ordenada pelo
  caminho do dispositivo), como antes desta mudança, que já não fixava o console no jogador 1;
  fixar isso é uma decisão à parte (reserva de porta do RetroArch).
- **O nó original some para os jogos:** a regra do udev apaga o `ID_INPUT_JOYSTICK` do nó real
  quando `lume-input --probe <nó>` diz que ele é um controle que o `lume-input` pega (o mesmo
  teste do daemon), antes de o RetroArch ver o nó; sem isso o controle ocuparia duas portas. A
  cópia fica em `/devices/virtual` e nunca é escondida. Se o `lume-input` não conseguir pegar
  um controle escondido (não deu para agarrar, sem `uinput`), ele fica sem jogo e o log diz
  `not taken` (ver `docs/LOGS.md`).
- **Desconectar:** o controle que some no meio de um gesto tira a dica da tela
  (`fn_release`) e solta na cópia os botões e o chapéu que estavam apertados antes de ela
  sumir; o RetroArch vê a cópia sair como via o controle sair. Plugar de novo cria outra cópia.
- **Sono e menu:** dormindo, o controle externo é lido e descartado como o do console; na volta
  a cópia solta o que ficou apertado. Com o menu do Lume aberto (captura), nada do controle
  externo chega ao jogo, os botões apertados são soltos e os botões e o chapéu viram `nav`.
- **Atalhos:** os do perfil que são botões de controle (os mesmos do console, na mesma ordem);
  um perfil sem eles (o teclado da `vm`) dá ao controle externo a tabela de controle dos
  consoles. A dica (`fn_hold ...`) do controle externo não traz o `Vol=brightness`, porque ele
  não tem teclas de volume.
- **Testes:** `tests/unit/test_lume_input.py` roda o daemon com `--external <pasta>`: cada
  controle é um FIFO `<nome>.ev` com as capacidades em `<nome>.caps` e a cópia em `<nome>.out`.

## Suspender e desligar pelo botão de energia

- **Tocar** no botão de energia (soltar antes de 1 s) suspende o console, com o launcher ou
  com um jogo na tela: o jogo pausa, a tela, a luz e o som se apagam. Outro toque acorda o
  console no mesmo ponto, com o mesmo brilho e volume, e **o jogo continua sozinho**. Os
  outros botões não acordam o console, e o que for apertado com ele suspenso é descartado.
- **Segurar** o botão por 2 s desliga, pelo mesmo caminho do item Desligar (grava o pendente
  antes). Segurar por vários segundos continua desligando à força pelo hardware, como reserva.
- **Sozinho, com o launcher parado** (launcher-adjustments 18): depois de 120 s sem botão a tela
  escurece e, passados mais N min (o "Suspender depois de", 5 min de fábrica; ligado de fábrica), o
  console suspende como no toque. Em Configurações → Energia,
  "Suspender sem uso" liga e desliga, e "Suspender depois de" escolhe 5, 10, 15 ou 30 min
  (`idle_suspend` e `idle_suspend_min` do `settings.toml`). Nunca suspende com um jogo aberto; com
  o cabo do PC ligado ou uma tarefa demorada na tela, olha de novo a cada minuto. O `events.log`
  registra `sleep OK idle suspend after <s>` (segundos desde o último botão). Com `idle after=0`
  no `power.conf` não há tela escurecida, e o console também não suspende sozinho.
- Antes de suspender, o que estava pendente de gravação vai para o cartão (`sync`): acabar a
  bateria com o console suspenso não perde o save.
- Se o cartão sair do console suspenso e iniciar no outro console, ao voltar e acordar o
  console reinicia em vez de continuar o jogo: seguir com a memória de antes da troca estragaria
  os arquivos que o outro console gravou (ver "Cartão trocado durante o sono", abaixo).
- Se a suspensão falhar, o console volta ao estado de antes com a tela acesa, e o
  `events.log` registra o motivo (`sleep FAIL ...`, ver [`docs/LOGS.md`](LOGS.md#eventslog)).

### Protocolo do sono (para quem programa)

Congelado na change `device-fixes` (D11, tarefa 3.2). Código de referência:
`lume/lume-core/src/sleep.rs` (tipos, leitura e escrita, prazo da resposta, admissão do
pedido) e `lume/lume-core/src/input.rs` (o socket); `aports/lume-input/input.c` e o serviço
`lume-sleep` (pacote `lume-power`, em shell) seguem o mesmo protocolo e mudam junto.

```
 toque no botão (solto antes de 1 s)  lume-input -> pedido   /run/lume/sleep/suspend
                                      lume-input -> clientes power_tap
 botão segurado 2 s                   lume-input -> pedido   /run/lume/sleep/poweroff
                                      lume-input -> clientes power_hold
 launcher parado ("sem uso")          lume-ui    -> pedido   /run/lume/sleep/suspend

 lume-sleep (inotifyd)                grava phase    "suspend <seq>"
 lume-input repassa                   socket         "suspend <seq>"
 cada cliente, já pausado             socket         "suspend_ok <seq>"
 lume-input (todos ou 2 s)            grava clients  "suspend <seq> ok|timeout <a>/<n>"
 lume-sleep: som, hora, sync, luz, Wi-Fi, governor, gadget USB solto, /sys/power/state
 ... o botão de energia acorda ...
 lume-sleep: os mesmos passos na ordem inversa, por último phase "resume <seq>"
 lume-input descarta a entrada acumulada e repassa "resume <seq>"
```

**Socket do `lume-input`** (`/run/lume/input.sock`, `SOCK_SEQPACKET`, uma mensagem por
pacote, sem quebra de linha):

| Mensagem | Sentido | Significado |
|---|---|---|
| `power_tap` | daemon → clientes | o botão foi tocado. Só aviso: o `lume-input` já fez o pedido `suspend`, e o cliente **não** faz outro |
| `power_hold` | daemon → clientes | o botão ficou segurado 2 s (o pedido `poweroff` já foi feito). Só aviso |
| `suspend <seq>` | daemon → clientes | pausar o jogo (`lume-run`, pelo caminho de pausa da `lume-hud-actions`) ou parar de desenhar (`lume-ui`) e então responder |
| `suspend_ok <seq>` | cliente → daemon | pronto para suspender, com o mesmo `<seq>` |
| `resume <seq>` | daemon → clientes | o console voltou: continuar (o jogo continua sozinho; o `lume-ui` redesenha). Sem resposta |
| `wait <n>` | daemon → clientes | o pedido de dormir espera um trabalho no cartão 2 (`second-card` D12): avisar na tela que o console dorme quando ele terminar. Nada para, e não há resposta; o número só distingue um pedido do outro |
| `stay <n>` | daemon → clientes | um novo toque no botão cancelou esse pedido: avisar que a suspensão foi cancelada. Sem resposta |

`<seq>` é um inteiro decimal positivo, crescente a cada suspensão desde que o `lume-sleep`
subiu; os lados só comparam igualdade. Uma mensagem com `<seq>` ausente, zero ou com outro
texto não é do protocolo e é ignorada.

**Prazos:**

| Prazo | Valor | Quem espera | Ao estourar |
|---|---|---|---|
| resposta dos clientes | 2 s | `lume-input`, pelo `suspend_ok <seq>` de cada cliente ligado quando o aviso saiu | grava `clients` com `timeout <respondidos>/<total>` e a suspensão segue |
| resposta do `lume-input` | 3 s | `lume-sleep`, pelo `clients` do seu `<seq>` | segue sem ele (`sleep FAIL clients: lume-input did not answer within 3s`) |
| guarda do despertar | 1 s | `lume-sleep` | um `suspend` até 1 s depois de voltar a `awake` é o toque que acordou o console: apagado sem rodar |
| religar o gadget USB | ~1 s | `lume-sleep`, em segundo plano | — (não atrasa a tela) |
| toque / segurar | solto antes de 1 s / 2 s | `lume-input` | — |

Um cliente que se desliga durante a espera deixa de ser esperado. Uma resposta de outro
`<seq>`, uma segunda resposta do mesmo cliente ou de um cliente que não foi avisado não conta.
Sem nenhum cliente ligado, o `clients` sai na hora com `ok 0/0`.

**Pasta `/run/lume/sleep/`** (criada pelo `lume-sleep` ao subir, `root:game`, modo `1770`;
sem ela não há serviço, e o toque só deixa uma linha no log do `lume-input`):

| Arquivo | Quem grava | Conteúdo |
|---|---|---|
| `suspend` | `lume-input` (toque), `lume-ui` (launcher sem uso) | vazio: o pedido. Criado com `O_EXCL`: se já existe, o pedido está pendente e nada novo é feito |
| `poweroff` | `lume-input` (segurado 2 s) | vazio: o pedido |
| `phase` | `lume-sleep` (root, por `rename`) | `suspend <seq>`, `resume <seq>` ou `wait <n>`: o aviso ao `lume-input`, que observa a pasta |
| `clients` | `lume-input` (root, por `rename`) | `suspend <seq> ok <n>/<n>` ou `suspend <seq> timeout <a>/<n>` |
| `state` | `lume-sleep` (root, por `rename`) | o `state` do contrato dos canais (`lume-integration` 3.2, [`SERVICOS.md`](SERVICOS.md) seção 2): `version 1`, `phase awake\|suspending\|suspended\|resuming\|poweroff`, `seq <seq>` durante uma sequência, `mode <modo>` em `suspended` e `pid` do serviço. Lido pelo `usb-gadget` e pelo PC |

O "status" abaixo é a linha privada `/run/lume/sleep.status` (`awake`, `suspending <seq>`,
`suspended <seq> <modo>`, `resuming <seq>` ou `poweroff`), fora da pasta e só do `lume-sleep`, que a
usa na admissão; o `state` da pasta diz o mesmo para os outros. Até a 3.2 havia uma cópia dela na pasta,
`status`, que ninguém lia.

O `lume-sleep` e o `lume-input` só confiam em `phase`, `clients` e `state` do dono root (o
grupo `game` pode criar arquivos na pasta). Nomes começados por `.` (temporários, trava) não
são pedidos. Qualquer outro nome é apagado e registrado (`sleep FAIL refused request: <nome>`).

**Admissão do pedido** (o arquivo é apagado em todo caso): `suspend` roda com o `status` em
`awake`; durante uma sequência (`suspending`, `suspended`, `resuming`) o pedido em dobro é
apagado sem rodar, só com uma linha no log do kernel; dentro da guarda de 1 s depois de
acordar também, e com um trabalho no cartão 2 que não acaba em 5 s (abaixo). `poweroff` roda em qualquer estado, menos depois de outro `poweroff`. O
`poweroff` leva ao desligamento da sessão, pelo mesmo caminho do item Desligar.

**Como o `poweroff` chega à sessão (8.3):** o `lume-sleep` grava `status` `poweroff`, registra
`sleep OK poweroff: power button held` e manda `SIGUSR1` ao `session` (o pid de
`/run/frontend.pid`). O `session` termina o frontend com `SIGTERM`, como quando o serviço o
para (o `lume-run` fecha o jogo pelo pedido educado do runner, o RetroArch grava o save), espera
o frontend acabar e chama a mesma `power_off` do código 0: `persist flush`, a hora (9.1),
`sync`, `release_storage` (para o `lume-logd`, remonta a `ROMS` só leitura) e `poweroff`. O
evento do frontend sai como `closed by the power button: shutting down`. Sem sessão viva, ou
se ela não desligar em 30 s (frontend travado), o `lume-sleep` chama `poweroff` sozinho, e a
`ROMS` fica com o `mount-ro` do runlevel `shutdown`.

**Ordem da suspensão no `lume-sleep` (8.3):** `status` `suspending <seq>` e `phase`
`suspend <seq>`; espera o `clients` (3 s); som: nada (a pausa do jogo já fecha o PCM, D9);
`lume-clock save` se a imagem tiver (9.1); `persist flush` se a imagem tiver; o cartão 2, se
houver um em uso (second-card D12, abaixo); `sync`; o
cartão (game-experience-tuning D11, abaixo): marca da suspensão, `ROMS` remontada só leitura
e a impressão digital do cartão; luz em 0 (o nível
guardado); rádio do Wi-Fi desligado, se estava ligado (`nmcli`); `suspend` na FIFO do
`lume-power` (`/run/lume/power/cmd`); gadget USB solto do UDC (nome guardado); as fontes de
despertar da lista do console desligadas (8.1, abaixo); o modo do console
(`deep` em `mem_sleep` antes do `mem`); `sleep OK suspend <modo>`, `status`
`suspended <seq> <modo>` e a gravação em `/sys/power/state`. Na volta, antes de tudo, a
conferência do cartão (abaixo): se ele mudou, o console reinicia ali. Na volta com o mesmo
cartão (ou na recusa do kernel), ao contrário: `ROMS` gravável de novo e a marca apagada, o cartão 2,
fontes de despertar religadas, gadget religado em segundo plano ~1 s depois, `resume` na FIFO do
`lume-power`, Wi-Fi, luz no nível guardado, `status` `resuming`, `phase` `resume <seq>`,
`status` `awake` e `sleep OK resume after <s>` (ou `sleep FAIL suspend <modo>: <motivo>`).
Cada comando externo tem prazo de 5 s, para nenhum segurar a suspensão.

**Cartão trocado durante o sono (game-experience-tuning D11, tarefa 9.3).** Um cartão serve os
dois consoles. Enquanto um dorme, o kernel guarda na RAM a tabela de alocação do exFAT da
`ROMS`; se o cartão inicia no outro console e volta, as primeiras gravações depois de acordar
caem em clusters que o outro console deu a outros arquivos (as listas de jogos e o
`events.log` de 2026-11-19). O kernel não percebe (é o mesmo cartão, mesmo CID), e uma
leitura pelo sistema de arquivos pode vir dos caches dele (dentry, inode, buffers). Por isso:

1. **Antes de suspender**, depois do `sync`: a marca `ROMS/logs/.suspended-<console>` com o
   número do boot (gravada com o cartão ainda coerente); a `ROMS` remontada **só leitura**
   (`mount -o remount,ro /storage`, até 5 tentativas): nenhum processo grava no cartão até a
   conferência, e os arquivos abertos e o ponto do jogo ficam como estão; a remontagem também
   limpa o `VolumeDirty`, então o cartão tirado do console suspenso inicia no outro sem
   `fsck`. Por fim a impressão digital do cartão, pelo `lume-cardid` (pacote `lume-cardid`):
   uma linha `boot=<contador> at=<cluster>:<tamanho>:<mtime> bitmap=<hash>` lida do
   dispositivo de bloco com `O_DIRECT`, sem nenhum cache do kernel: o contador
   `ROMS/logs/.boot` achado pelo diretório que está no cartão, a entrada dele e um hash do
   bitmap de alocação (muda com qualquer arquivo criado ou apagado, até por um PC).
2. **Ao acordar**, antes de qualquer outro passo: a mesma leitura. Com a `ROMS` só leitura, os
   processos já descongelados não gravam nada até lá (o `lume-logd` e o `lume-persist` veem a
   `ROMS` só leitura e guardam o pendente na RAM). Linha igual: `ROMS` gravável de novo, marca
   apagada, e o resto da volta. Linha diferente, ou cartão ilegível em 5 leituras: o exFAT é
   desligado (`lume-cardid --shutdown`, `EXFAT_IOC_SHUTDOWN` sem `sync`: nenhuma gravação passa,
   mesmo que a `ROMS` tenha ficado gravável) e o console reinicia na hora com `reboot -n -f`
   (sem `sync`, sem o runlevel de desligamento, sem o `logd stop`).
3. **No boot seguinte**, o `logd start` lê as marcas: a do próprio console com o contador do
   cartão à frente dela vira `sleep FAIL card changed during suspend ...` e é apagada; a de
   outro console cujo boot é o anterior do cartão vira, uma vez,
   `sleep FAIL card left a suspended console: <console>, boot <n>` (e fica no cartão, para o
   console que dorme achar a sua); o desligamento anterior que ficou suspenso sai como
   `shutdown FAIL previous abrupt (boot <n>): it was suspended`.

Se a remontagem só leitura falhar (um arquivo aberto para escrita), a suspensão segue e a
conferência roda do mesmo jeito, mas sem a garantia de que nada gravou antes dela
(`sleep FAIL card: /storage not read-only ...`). Sem o `lume-cardid`, nada é conferido
(`sleep FAIL card: no fingerprint ...`). O custo de um despertar normal: duas remontagens e a
leitura de alguns setores mais o bitmap (o número de clusters dividido por 8: 128 KiB num
cartão de 128 GB com clusters de 128 KiB).

**Cartão 2 durante o sono (second-card D12).** O cartão 2 também dorme só leitura e com a impressão
guardada, mas a regra dele é outra: se ele foi trocado, retirado ou gravado por outro aparelho, o console
**não** reinicia. O `slot2` vira `gone`, o jogo dele termina, nada da memória é gravado nele e o cartão que
estiver lá é lido de novo. O launcher vê, nesse caso, `gone` e depois `mounting` e `ready` com outro
`slot2-id`, sem ninguém ter tirado o cartão com o console ligado. Com o mesmo cartão nada é publicado e o jogo
segue. Um trabalho em andamento no cartão 2 é esperado por 5 s; depois disso o pedido de suspensão é
descartado (só uma linha no log do kernel) e o console fica ligado. Detalhes em
[`SERVICOS.md`](SERVICOS.md), 9.5.

**Modo de cada console:** `/usr/share/lume/sleep/<placa>.conf` (pacote `lume-power`), linha
`mode freeze` ou `mode mem` (`#` comenta); sem arquivo ou com valor inválido, `freeze`.
`freeze` grava `freeze` em `/sys/power/state`; `mem` grava `deep` em `/sys/power/mem_sleep` e
depois `mem` em `/sys/power/state`, e só vale num console que acordou 10 vezes em 10.

| Console | Modo | Origem |
|---|---|---|
| GA36 | `freeze` | medido (2.3, J1, 2026-11-18): `mem_sleep` só oferece `[s2idle]`; 10 de 10 despertares pelo botão |
| R36S | `freeze` | padrão, ainda não medido: a J1 do R36S (2.3) confere o `mem_sleep` e preenche o arquivo |
| VM | `freeze` | padrão (sem arquivo) |

**Só o botão de energia acorda (8.1):** o mesmo arquivo do console lista, em linhas
`nowake <pasta do dispositivo em /sys>` (padrões do shell valem), as fontes de despertar que
não podem acordar o console. Antes de gravar em `/sys/power/state`, o `lume-sleep` grava
`disabled` no `power/wakeup` de cada uma que estava `enabled` e, na volta (ou na recusa do
kernel), grava `enabled` de novo só nessas. Pasta que não existe é pulada; caminho absoluto ou
com `..` é recusado (`sleep FAIL wakeup: refused path <caminho>`). O botão de energia nunca
entra na lista: no GA36 o driver `axp20x-pek` se faz fonte de despertar sozinho (o
`axp221-pek` não tem nó no DTS), e no R36S o `rk805-pwrkey` acorda pela interrupção do RK817,
armada pelo `wakeup-source` no nó do PMIC (o cliente I2C `0-0020`, que também nunca entra na
lista). Nenhum outro nó dos dois DTS tem `wakeup-source` (botões, analógicos, cartão).

| Console | Fonte | Como fica |
|---|---|---|
| GA36 | `axp221-pek` (botão) | acorda (o driver liga; J1: 10 de 10) |
| GA36 | `axp20x-usb` (entrada do carregador, a porta DC) | `nowake`: o driver só arma o `VBUS_PLUGIN` com o `power/wakeup` ligado, e a varredura dele (AXP221/223) não segura mais a suspensão |
| GA36 | `axp20x-battery` | `nowake` (sem interrupção; só a fonte do `power_supply_changed`) |
| GA36 | `1f00000.rtc` | `nowake`: nada no sistema arma alarme (sem `rtcwake`, sem timers de alarme) |
| GA36 | `alarmtimer` | nada a fazer: só arma o RTC acima |
| GA36 | `mmc0` | nada a fazer: detecção do cartão, e o cartão de boot é fixo (`non-removable`) |
| GA36 | `musb-hdrc.2.auto` | não acorda pelo cabo (ver nota abaixo): o `probe` arma `enable_irq_wake`, mas o gadget sai do UDC antes (passo 8), não há leitura de VBUS na porta OTG e o `musb_suspend` desliga as interrupções e zera `MUSB_DEVCTL` |
| R36S | `rk805-pwrkey` pelo PMIC `0-0020` | acorda (`wakeup-source` no DTS) |
| R36S | `rk817-charger`, `rk817-battery` | `nowake`; as interrupções de ligar e tirar o carregador dividem a linha do PMIC e não se mascaram pelo sysfs: conferir na J1 do R36S |
| R36S | `rk808-rtc.*` | `nowake`: nada arma alarme (exceto `sleep.test-wake` de teste) |
| R36S | `usb20_otg` (`dwc2`) | não acorda pelo cabo (ver nota abaixo): sem `snps,need-phy-for-wake`, gadget solto antes, sem VBUS da porta OTG (`vbus-always-on`) e `dwc2_suspend` desconecta (`DCTL_SFTDISCON`) e desliga PHY e clock |

As opções do kernel seguem: no GA36 entra `CONFIG_RTC_INTF_SYSFS=y` sobre o `sunxi_defconfig`
(para o `/sys/class/rtc/rtc0/wakealarm` do modo de teste abaixo), e o R36S fica com o
`defconfig` arm64 (`SUSPEND`, PSCI, `rk805-pwrkey` como módulo) até a J1 dele dizer se o `mem`
serve.

**Modo de teste pelo RTC (`game-experience-tuning` 9.5):** para provas automáticas de suspensão
(`lume dev run`, passo `suspend` com `wake_after`), o arquivo `/run/lume/sleep.test-wake`
(arquivo comum, não symlink, dono `root`, modo `0600`, inteiro positivo em segundos) faz a
suspensão seguinte manter o RTC (`rtc0`) fora da lista `nowake`, zerar e armar
`/sys/class/rtc/rtc0/wakealarm` com `+<s>`, apagar o arquivo e registrar
`sleep OK test wake armed <s>`. Arquivo com outro dono, modo, symlink ou conteúdo inválido é
ignorado e registrado (`sleep FAIL test wake: ...`). Sem o arquivo, nada muda no uso normal.

**Despertar pelo cabo USB não é viável (investigação da 9.5):** além de nenhuma das duas placas
levar o VBUS da porta OTG ao kernel (`axp20x-usb` lê só a entrada DC no GA36; `u2phy_otg` usa
`rockchip,vbus-always-on` no R36S) e de o `lume-sleep` soltar o gadget do UDC antes de dormir
(necessário no GA36 porque senão o `musb` volta preso em `b_peripheral`), os próprios drivers
não mantêm recepção ativa no sono: no GA36 o `musb_suspend` chama `musb_disable_interrupts`
(`MUSB_INTRUSBE = 0`) e zera `MUSB_DEVCTL` (`sunxi_musb_ops` não marca `MUSB_PRESERVE_SESSION`);
no R36S o `usb20_otg` não tem `snps,need-phy-for-wake`, entra em `dwc2_hsotg_core_disconnect`
(`DCTL_SFTDISCON`), chama `__dwc2_lowlevel_hw_disable` (desliga PHY e `otg` clock) e fica no
domínio `PX30_PD_USB`. Por isso só o despertar pelo alarme do RTC atende às provas automáticas.

**Dois achados da J1 no GA36 que o `lume-sleep` (8.3) e o `lume-input` (8.2) cumprem:**

1. **Gadget USB:** depois de um `freeze` o `musb` fica em `b_peripheral` com o UDC
   `not_attached`, e o PC não enumera nem com o cabo recolocado. Antes de gravar em
   `/sys/power/state`, o `lume-sleep` guarda o conteúdo de
   `/sys/kernel/config/usb_gadget/lume/UDC` e grava vazio nele (solta o gadget); ~1 s depois
   de acordar, em segundo plano, grava de volta o nome guardado (só se estava ligado). Falha:
   `sleep FAIL usb: <motivo>`, sem impedir a suspensão.
2. **Entrada acumulada:** ao acordar, a interface "andava" sozinha com os eventos do controle
   da suspensão. Entre o `phase suspend` e o `phase resume` o `lume-input` não repassa nada
   (nem toque, nem acorde, nem pedido); no `resume`, antes de avisar os clientes, ele lê e
   descarta tudo o que está na fila das origens, solta as teclas seguradas no controle virtual
   e ignora o botão de energia até vê-lo solto (o toque que acordou não vira outro pedido).

**Lado do `lume-input` (tarefa 8.2):** a origem do botão vem da linha `power <nome>` do
perfil (`axp20x-pek` no GA36, `rk805 pwrkey` no R36S; opcional, só a tecla `KEY_POWER` dela é
lida); um `KEY_POWER` de outra origem também é o botão, e nunca vai para os jogos. O aviso
`power_tap`/`power_hold` só sai quando o pedido foi criado (sem a pasta, ou com o pedido ainda
pendente, fica só a linha no log). Soltar entre 1 s e 2 s não faz nada; segurado, o
`power_hold` sai uma vez por aperto. Ao acordar, além do que está acima, os analógicos são
relidos do kernel (o movimento feito dormindo foi descartado) e um toque começado até 1 s
depois do `resume` não vira pedido (a mesma guarda do `lume-sleep`); segurar 2 s ainda
desliga. Um `phase` repetido igual é ignorado, e um `phase` existente quando a pasta aparece
não é seguido. Sem `resume` em 60 s de tempo acordado depois do `suspend`, o controle volta
sozinho e os clientes recebem `resume <seq>`.

## Dock

Favoritos (primeiro), os consoles que têm jogos, Recentes, [Fotos](#fotos) (só com ao menos uma
foto do Fn+Y), [Armazenamento](#armazenamento) e Configurações (último). Um console sem jogos não aparece. Cada console é um tile com a sigla dele; os logos fazem parte do tema,
na pasta `icons/` dele no cartão (`ROMS/system/lume/themes/<tema>/icons/<id>.png`). Um tema sem
`icons/` usa os do tema de quem herda e, por último, os do tema padrão, então um tema copiado
do modelo continua com os logos até trazer os próprios (a imagem não traz logo de fabricante;
ver o [formato de tema](lume-launcher/formato-de-tema.md)).

## Fotos

As fotos do Fn+Y (change `launcher-adjustments`, 21.2; protótipo aprovado da 21.1, `?tela=fotos*`).
O item "Fotos" (en "Screenshots", es "Capturas") fica no Dock entre Recentes e Armazenamento, com
o número de fotos embaixo, e só existe com ao menos uma foto em `ROMS/screenshots/`; quando a
última é apagada, ele some e o foco vai para o item seguinte.

- **Grade:** a da grade de jogos, com 3 fotos por linha (as fotos são 4:3), da mais nova para a
  mais velha. Embaixo, o jogo e o sistema da foto em foco e, na linha do contador, a data à
  esquerda e "n / N" à direita. Direcional move, L1/R1 saltam uma página, A abre a foto, X apaga,
  B volta ao Dock.
- **Tela cheia:** a foto na tela toda, com o jogo e o sistema, a data e a posição numa faixa
  escura embaixo. ◀▶ passam (dão a volta), X apaga, A ou B voltam à grade na última foto vista.
- **Apagar:** a confirmação de sempre: "Apagar esta foto?", o jogo, a data e "A foto sai do
  cartão.", com "Apagar" em cima e Cancelar embaixo e em foco. A foto e a miniatura dela saem do
  cartão; a seguinte toma o lugar.
- **Foto ilegível** (arquivo corrompido ou que não é imagem): aparece na grade com o aviso no
  lugar da imagem, abre com "Não foi possível abrir esta imagem" e pode ser apagada.

**Nome da foto (decisão de 2026-12-21, aprovada com o protótipo):** o `lume-run` grava
`<jogo>-AAMMDD-HHMMSS.<sistema>.png` (hora local, o id do sistema do catálogo), e as Fotos leem o
jogo e o sistema do próprio nome, sem arquivo ao lado: copiar ou apagar fotos no PC não deixa
nada sobrando. As fotos de antes (`<jogo>-AAMMDD-HHMMSS.png`, do `lume-run` antigo e do próprio
RetroArch) mostram o jogo e a data, sem o sistema; uma foto de outro nome (copiada de um PC)
mostra só a data do arquivo. Formatos listados: PNG, JPEG e WebP.

**Custo (para quem programa):** a pasta é lida por uma thread depois do primeiro quadro do
launcher e de novo a cada mudança dela (inotify; sem a pasta, inotify na pasta de cima até ela
ser criada): nada novo no boot e nada rodando com o launcher parado. A miniatura de cada foto é
feita quando o quadro dela aparece pela primeira vez e fica no cartão, em
`ROMS/system/lume/cache/shots/<foto>.thumb` (chave: tamanho e data da foto e o tamanho do
quadro; uma foto ilegível fica marcada e não é lida de novo). Só os quadros na tela e a foto em
tela cheia têm textura; sair das Fotos solta tudo. Ao entrar nas Fotos, as miniaturas de fotos
que não existem mais saem do cartão. Como o launcher sai da memória durante o jogo, a foto nova
do Fn+Y aparece na leitura da volta.

## Armazenamento

O app que copia, muda de cartão e apaga jogos, saves e save states (change `second-card`, D7 a D10, tarefa 4.3; protótipo
`?tela=arm-*`, medidas em [`design-das-telas.md`](lume-launcher/design-das-telas.md)). Fica no Dock logo antes de
Configurações, sempre. Um item por vez.

- **Caminho:** espaço de cada cartão e o tipo (Jogos, Saves, Save states) -> console -> lista -> opções do item. ◀▶ escolhe
  os dois cartões, só o 1 ou só o 2; X troca entre nome e tamanho; L1/R1 saltam uma página. Sem cartão 2, somem a
  escolha, o SD1/SD2 e o que depende dele.
- **Jogo:** copiar ou mover para o outro cartão, fazer outra cópia no mesmo cartão, apagar. Vão juntos a capa, o save, os
  states e as opções dele. O que não vai é dito na pergunta. Se já há um igual, a cópia ganha um número.
- **Save:** copiar ou mover. O que estava no destino fica guardado, e "Voltar ao save anterior" troca os dois de lugar.
- **Save state:** vai para o primeiro slot livre; nunca toma o lugar de outro.
- **Apagar um jogo:** pergunta o quê (tudo, ou só o jogo) e pergunta de novo, com o nome do que some e do que fica.
- **Toda pergunta** tem a ação em cima e Cancelar embaixo, com o foco.
- **Mover só apaga o original depois de a cópia ser lida de volta e conferida.** O motor é o `lume_core::cardjob`, com um
  diário no cartão: um corte de energia é desfeito ou terminado no começo seguinte do launcher, depois da primeira tela.
  Se o original mudou durante a cópia, ele fica. Uma remoção cortada nunca apaga saves nem states depois.
- **Dois jogos com o mesmo save** (mesmo nome de arquivo, ou o mesmo disco): o save e os states nunca saem de quem fica.

**Durante uma cópia** (para quem programa: `lume-ui/src/storage.rs` e `app/storage_panel.rs`):

- O trabalho roda numa thread, e a tela mostra uma barra: metade copiando, metade conferindo. B pergunta antes de parar.
- Nada mais abre: nem jogo, nem menu do Fn, nem convite de partida, que espera o fim. Brilho e volume continuam.
- Ele segura a trava `use/copy` do cartão 2 ([`SERVICOS.md`](SERVICOS.md), 9.3), também quando só o cartão 1 muda, e a dos
  jogos: com um jogo aberto, ou com o cartão 2 saindo, responde "O cartão está em uso" e nada muda.
- A programação dos bichinhos virtuais (`lume-pet-live`) para antes e volta depois, porque escreve nos mesmos saves.
- O console não dorme: um pedido de sono espera o fim (SERVICOS.md, 9.5).
- Cada resposta é do cartão 2 que estava lá na pergunta: se ele saiu ou é outro, nada é feito.

## Menu do jogo

- **Iniciar jogo**.
- **Jogar com outro console** (com o nome do outro console à direita): logo depois de Iniciar
  jogo, só quando há outro console na sessão do cabo USB e o jogo se liga a algum jogo dele
  (change `lume-link`; ver [`LUME-LINK.md`](LUME-LINK.md)). Abre o convite; o jogo abre ligado
  ao outro console.
- **Save states**: a lista abre com **Novo slot** (o primeiro slot livre; "Começar aqui"), o
  **Auto** (gravado ao sair) e os slots do core que vai abrir o jogo, cada um com a data, e a
  imagem do slot em foco ao lado (o RetroArch grava `<estado>.png` com "Save State Thumbnails",
  ligado de fábrica). **X** apaga o slot em foco, com a confirmação de sempre (Apagar em cima,
  Cancelar embaixo); L1/R1 saltam uma página. No fim da lista, **Cópias do save** (quando há
  cópias guardadas antes das partidas com outro console) volta o save a uma delas. A linha fica
  apagada, com "sem save states", quando o jogo não tem nenhum; slots feitos com outro core
  aparecem como "N em outro core" e não abrem (um save state só funciona no core que o gravou).
- **Configurações**: só para esse jogo, **Emulador**, **Aspecto**, **Suavizar**,
  **Overclock** e **Desempenho**. "Padrão" apaga a escolha do jogo, e ele volta a seguir o console (o valor que
  o padrão dá aparece entre parênteses). Aspecto e Suavizar aparecem só nos cores do RetroArch;
  Overclock só num console que tem um ponto de fábrica para liberar; Overclock e Desempenho
  ciclam Padrão, Ligado e Desligado. Um jogo com opção própria ganha um ponto no canto da capa.
  B volta ao menu do jogo. **Suavizar** (`picture-smoothing`) é Desligado ou Suave, com o
  padrão de fábrica por sistema no catálogo (`smooth`, `docs/CATALOG.md`), e vale só na execução:
  Suave liga o `video_smooth`. **Tipo de tela** (`game-integrity-effects`, D22), no Game Gear, Neo Geo Pocket e
  WonderSwan: Transp. firme (de fábrica), Menos rastro ou Mais rastro. Vale só na execução
  ("Tipo de tela", `docs/CATALOG.md`).
  **Linhas** (linhas da tela, D23), em todo sistema do RetroArch: Desligado (de fábrica), Horizontais, Verticais ou
  Pixels separados. Vale só na execução: vai em `lume_lines` (`rows`, `cols`, `grid`; patch 0047 do RetroArch), e
  desligado nada é mandado. No cartão é o campo `lines` dos arquivos de opções. A lista é o `Lines` do `lume-core`.
- **Incluir em favoritos** / **Remover dos favoritos**.

As listas dos menus e das Configurações dão a volta: para baixo no último item vai ao primeiro.

As **opções do console** (Y na grade de um console) definem o padrão de todos os jogos daquele
console (Emulador, Aspecto, Suavizar, Overclock e Desempenho, com as mesmas regras acima), e
"Limpar opções dos jogos" (com o número de jogos que têm opção própria; apagada quando são
zero) apaga as escolhas de cada jogo, depois de uma confirmação ("Limpar" em cima, Cancelar com o foco). A
ordem é sempre: jogo, console, catálogo.

## Configurações

A lista fica à esquerda; à direita, o painel do item em foco mostra o valor, a barra do nível
ou o que o item faz. Os itens, nesta ordem:

- **Wi-Fi** e **Bluetooth**: só aparecem com o adaptador USB conectado (a lista se ajusta quando
  o adaptador entra ou sai, e o foco fica no mesmo item). O painel do Wi-Fi liga e desliga o
  rádio e lista a rede conectada, as **Redes salvas** e as **Redes próximas** (A abre as ações
  da rede: Conectar ou Desconectar, Esquecer; uma rede com senha pede o teclado da tela, ou um
  teclado USB/Bluetooth); depois, **Procurar redes**, **Adicionar rede** (**Botão WPS do
  roteador** ou **Arquivo no cartão**, um `.txt` com `rede` e `senha`), o
  [SSH pela rede](#ssh-pela-rede-wi-fi) e **Esquecer todas as redes**. O painel do Bluetooth
  liga e desliga o rádio e oferece **Parear fone**, **Parear controle**, os **Pareados**
  (Conectar, Desconectar, Esquecer), **Procurar aparelhos** (15 s, com os **Encontrados**) e
  **Esquecer todos os aparelhos** (ver "Fone Bluetooth" e "Pedidos de Wi-Fi" e "de Bluetooth",
  abaixo).
- **Idioma** (vale também para o RetroArch e para as mensagens do sistema).
- **Tema** (Lume, o padrão; Lume Marcas, com a sigla de cada console na cor da marca e os logos
  que você puser em `ROMS/system/lume/themes/lume-marcas/icons/<sistema>.color.png`; e Material
  escuro e claro).
- **Tela**: **Percentual da bateria** (mostrar ou não o número ao lado da bateria) e **Mostrar
  relógio**; o relógio só aparece depois de a hora ser acertada.
- **Acertar a hora**: os campos ano, mês, dia, hora e minuto (▲▼ mudam o valor, ◀▶ trocam de campo,
  L1/R1 saltam); A pede a confirmação vertical ("Acertar" em cima, Cancelar embaixo e em foco) e
  o pedido segue ao serviço da hora (ver "Pedido de acerto da hora").
- **Volume** e **Brilho** (◀▶ mudam, em passos de 5%; com a barra do nível, e a zona de risco do
  brilho em âmbar num console que a declara).
- **Energia**: **Proteção da bateria** (liga e desliga o limite da carga), **Parar a carga em**
  (80, 85 ou 90%; só com a proteção ligada e num console que sabe pausar a carga),
  **Desligamento automático** (com a bateria crítica), **Overclock** (só num console com um
  ponto de fábrica para liberar), **Modo desempenho** (processador sempre no máximo nos jogos),
  **Suspender sem uso** e **Suspender depois de** (ver [Suspender](#suspender-e-desligar-pelo-botão-de-energia)).
- **Sistema** (só mostra valores, lidos enquanto o item está selecionado: modelo, CPU,
  temperatura, memória, a memória do próprio launcher, cartão e bateria).
- **Sobre** (o sistema, o build, o console, o kernel, as versões das bibliotecas principais e da
  base dos ports; A ou ▶ abrem **Todos os pacotes**, com ▲▼, L1/R1 de 10 em 10 e B; tudo lido
  quando o item recebe o foco, nada no boot).
- **Cartão** (abaixo).
- **USB**: **Acesso do PC pelo cabo** liga e desliga o acesso do PC ao console pelo cabo USB (sem
  confirmação, vale na hora), mostra o **Endereço** do console no cabo enquanto está ligado e
  diz o que o cabo faz em cada estado; desligado, o cabo só serve para jogar com outro console
  (ver [`LUME-LINK.md`](LUME-LINK.md), "Opção USB").
- **Games**, o último (**Atualizar listas**, **Menu completo** e, com ele ligado, **Abrir o
  RetroArch**).

A lista dá a volta no último item. **Desligar** e **Reiniciar** não ficam aqui: moram no
[menu do sistema](#menu-do-sistema-pelo-fn). Dentro de um jogo, o menu do RetroArch fica
escondido enquanto o Menu completo estiver desligado, menos num jogo de vários discos (`.m3u`).

**Cartão:** espaço livre, a última otimização e "Otimizar agora", "Expandir até o fim do cartão"
quando sobra espaço depois da partição dos jogos e, com um cartão no slot 2, **Instalar no cartão 2**
(launcher-adjustments 20.2): o cartão 2 é **apagado** e recebe o Lume dos dois consoles, com a
partição de jogos vazia até o fim; nada dos jogos, saves ou configurações do cartão do sistema vai
junto. Ao terminar, o cartão 2 já dá boot no slot 1 do GA36 e do R36S. Detalhes em
["Pedidos de manutenção do cartão"](#pedidos-de-manutenção-do-cartão-interface-congelada).

**Menu completo** (launcher-adjustments 8.2 e 8.4, P-101), em Games, desligado de fábrica: a linha
tem Desligado / Ligado (◀▶ ou A mudam) e diz o que o estado faz e que vale a partir do próximo jogo.
Ligar pede a confirmação vertical ("Ligar" em cima, Cancelar embaixo com o foco; só ▲▼ movem,
B ou Cancelar deixam como estava) com o aviso do que muda: o menu completo do RetroArch durante o
jogo, uma mudança errada no RetroArch afeta todos os jogos, vale a partir do próximo jogo, e
também libera **Abrir o RetroArch** em Games (o menu do RetroArch sem jogo, saída 65) e
os avisos do próprio RetroArch. Desligar não pergunta: volta à trava na hora, com o aviso curto
"Menu do RetroArch: rápido". O valor fica no cartão (`advanced_mode` do `settings.toml`) e é lido pelo
script do frontend do RetroArch a cada início ([FRONTEND.md](FRONTEND.md#menu-do-retroarch-num-jogo-e-modo-avançado)). O
idioma do RetroArch continua vindo do Lume mesmo no modo (o item Idioma do RetroArch fica
escondido).

Na lista, ▲▼ escolhem o item e A ou ▶ entram no painel dele; no painel, ▲▼ trocam a linha, ◀▶
mudam o valor, A executa e B volta à lista. Sistema só mostra valores. Na lista, **B volta à tela
de onde as Configurações foram abertas**: ao Dock, se vieram do Dock; à grade (com a folha do jogo
aberta, se havia uma) se vieram do menu do sistema.

## Menu do sistema pelo Fn

Fora de um jogo, **tocar no Fn** abre o menu do sistema por cima de qualquer tela (Dock, grade,
Configurações) ou folha (a do jogo aberta, por exemplo); outro toque no Fn ou B fecha, e a tela
de baixo continua exatamente como estava (a grade no mesmo jogo, a folha aberta). Enquanto ele
está aberto, os botões são só dele. Itens, nesta ordem, com o foco inicial em Desligar (a
lista dá a volta):

| Item | O que faz |
|---|---|
| Desligar | confirmação (Desligar em cima, Cancelar embaixo e em foco); ao confirmar, o launcher sai com 0 e o console desliga |
| Reiniciar | confirmação (Reiniciar em cima, Cancelar embaixo e em foco); ao confirmar, o launcher sai com o código 66 e a sessão reinicia |
| Configurações | abre as Configurações; B na lista volta à tela de origem |

Não há item de suspensão: o toque no botão de energia suspende e acorda (ver
[Suspender](#suspender-e-desligar-pelo-botão-de-energia)). Nas duas confirmações só ▲▼ mudam a escolha (◀▶ não fazem nada) e B volta ao menu. A tela do
Dock mostra no rodapé a dica **Fn Menu**, depois de ◀▶ e A. O Fn tem três gestos no launcher
(os mesmos do jogo, com tabela própria): **tocar** abre e fecha o menu do sistema; **segurar** (meio
segundo) mostra a dica dos atalhos que valem (no launcher, só Fn+Volume: brilho, mais o toque do
Fn) e soltar a esconde; **Fn+Volume** muda o brilho.

### SSH pela rede Wi-Fi

No painel do Wi-Fi, **SSH pela rede** (desligado de fábrica) deixa entrar no console como root
pela rede Wi-Fi, sem preparar nada no PC:

1. Ligue **SSH pela rede** no painel do Wi-Fi (◀▶ ou A).
2. O painel mostra o comando e o **código**, por exemplo `ssh console@192.168.1.20` e
   `7K4M-9Q2X`.
3. No PC (o `ssh` já vem no Windows, no macOS e no Linux), digite o comando e, quando pedir a
   senha, o código.

O código fica o mesmo, também depois de reiniciar, até você escolher **Gerar novo código** no
painel; aí o antigo deixa de valer. Ele fica no cartão (`ROMS/system/ssh/wifi-code`), então
quem tem o cartão na mão também pode lê-lo. O console só escuta no endereço da rede Wi-Fi
(nunca numa ligação Wi-Fi Direct) e para quando o Wi-Fi cai ou a opção é desligada; o root sem
senha continua valendo só pelo cabo USB. A chave do console
(`ROMS/system/ssh/dropbear_ed25519_host_key`) é criada na primeira vez e não muda a cada boot.

Avançado: quem tem uma chave SSH pode pô-la em `ROMS/system/ssh/authorized_keys` (uma por
linha) e entrar como `root` sem o código.

### Pelo cabo USB: scp, sftp e rsync

Com o cabo USB ligado, o console responde no `.1` da rede do cabo dele, um /30 de `10.55.0.0/16`
próprio de cada aparelho (o PC recebe o `.2`: `ip -br addr | grep 10.55` mostra; nos exemplos
abaixo, troque `10.55.0.1` pelo endereço do seu console) e o root entra sem senha. Os jogos ficam em `/storage` (a partição `ROMS`). O console traz o servidor
sftp e o `rsync`; nada deles roda sem o cabo (só existem durante uma sessão SSH).

- **scp** (sem a opção `-O`; o `scp` moderno já usa sftp):
  `scp jogo.zip root@10.55.0.1:/storage/roms/<sistema>/`
- **Gerenciador de arquivos** (Nautilus, Dolphin, Thunar...): abra o endereço
  `sftp://root@10.55.0.1/storage`.
- **rsync** (copia só o que falta e retoma uma cópia interrompida; rode de novo o mesmo
  comando):
  `rsync -av --partial --progress jogo.zip root@10.55.0.1:/storage/roms/<sistema>/`

Para conferir a cópia: `sha256sum jogo.zip` no PC e `ssh root@10.55.0.1 sha256sum /storage/roms/<sistema>/jogo.zip`.
Os dois pacotes (`openssh-sftp-server` e `rsync`) ocupam poucos MB na partição SYSTEM; o
tamanho exato sai do manifesto da imagem (não medido ainda).

## Listas de jogos (`gamelist.xml`)

Cada console tem `ROMS/roms/<id>/gamelist.xml`, no formato do EmulationStation. As listas são
atualizadas no boot (em segundo plano: a primeira tela usa o índice anterior), quando o cabo USB
do PC é desligado e por "Atualizar listas", no item Games das Configurações.

- Um jogo novo entra com o nome do arquivo, sem a extensão.
- Antes de cada mudança, a lista boa que estava lá vira `gamelist.xml.prev`. Se a lista deixar de ser XML (um cartão que
  perdeu gravações), a versão anterior volta sozinha, e o arquivo ruim fica ao lado, como `gamelist.xml.bad` (até nove, nunca
  um por cima do outro). Perde-se no máximo a última mudança. Sem uma versão anterior boa, o arquivo ruim fica onde está e
  os jogos aparecem pelo nome do arquivo. Vale nos dois cartões (second-card, D13).
- No arcade (sistemas com `romset` no catálogo) o arquivo tem o nome curto do romset (`1941.zip`),
  então a tela mostra o título da tabela da imagem (`/usr/share/lume/arcade-titles.tsv`, feita das
  listas dos próprios cores por `python -m lume_tool.arcade_titles`), sem a região e a versão
  entre parênteses, a não ser que dois jogos da pasta fiquem iguais. Um nome seu no XML vence.
- Um jogo de arcade que o core padrão não conhece abre no primeiro core da lista de opções que o
  conhece (`arcade-cores.tsv`, feita junto com a dos títulos). O core escolhido por você vence.
- Um jogo da placa M92 abre no MAME 2003-Plus, porque o FB Alpha não alcança a velocidade dela, se o
  `.zip` tiver todos os arquivos que o MAME pede; senão fica no FB Alpha. O core escolhido por você
  vence aqui também, e a partida com outro console continua no FB Alpha
  (`docs/tuning/arcade-core-por-placa.md`).
- No R36S, um cartucho de Mega Drive com o chip SVP abre no PicoDrive (`chip_cores` em `docs/CATALOG.md`), porque o Genesis Plus GX não alcança a velocidade dele. O launcher lê o chip no começo do arquivo, também dentro de um `.zip`; num `.7z` ou `.smd` ele não lê, e o jogo fica no Genesis Plus GX. O core escolhido por você vence, e a partida com outro console continua no Genesis Plus GX.
- Quando o Slot 1 tem um save state de outro core, "Iniciar jogo" começa no primeiro slot do core atual, ou num livre, para o Fn+R1 não gravar por cima. O state antigo fica no cartão e volta a abrir no core dele.
- Um jogo que já está no XML nunca é reescrito: nome, capa, descrição e os campos de um scraper
  ficam como estão.
- Um jogo cuja ROM sumiu sai da lista, mas a entrada e as imagens ficam. Se a ROM voltar, ele
  volta com a mesma capa.
- Um XML sem mudança não é regravado. Um XML com erro não é tocado (o log diz qual).

Campos lidos pelo launcher:

```xml
<game>
	<path>./Jogo (USA).sfc</path>         <!-- relativo à pasta do console -->
	<name>Jogo</name>
	<image>./images/Jogo (USA).png</image> <!-- PNG, JPEG ou WebP; outro arquivo vira a caixa com o nome -->
	<favorite>true</favorite>
	<playcount>3</playcount>
	<lastplayed>20261114T183000</lastplayed>
</game>
```

`favorite`, `playcount` e `lastplayed` são gravados pelo launcher no próprio XML, para um
scraper ou outro EmulationStation verem os mesmos dados. As pastas `images`, `img`, `media`,
`videos` e `manuals` de cada console nunca são lidas como jogos.

## Ports e PortMaster (change `game-experience-tuning`, D18)

O console **Ports** abre os `.sh` de `ROMS/roms/ports/`: jogos de Linux compilados para ARM e
ports no padrão do **PortMaster**, feitos para musl (o Lume é Alpine) ou para glibc (pela base
glibc do console, change `psp-n64-portmaster`, D0 a D7). Fn+Start e "Encerrar jogo" saem como em
qualquer console: tudo o que o script abre fica no cgroup do jogo e sai junto.

**Como um port roda (runner `port`).** `/usr/libexec/lume/port-run <script>`:

- entra na pasta do script, exporta `PORT_RUNNER=lume`, `HOME`/`XDG_DATA_HOME` do usuário
  `game` e o mapeamento SDL do controle virtual do console (`SDL_GAMECONTROLLERCONFIG` e
  `SDL_GAMECONTROLLERCONFIG_FILE`), e roda o script com o `bash` (o shebang não é seguido:
  `#!/bin/bash`, `#!/usr/bin/env bash` e scripts POSIX rodam igual);
- antes disso, um port instalado pelo app PortMaster (uma pasta com `port.json` que cita o
  script) é conferido, e o ambiente é escolhido sozinho, pelo carregador dos programas dele
  (D7; um script sem `port.json` não é conferido e roda direto):

  | O port traz | Como abre |
  |---|---|
  | programa musl da arquitetura do console, só script, ou o runtime `love_11.5` (o LÖVE do sistema) | direto no sistema, nada montado |
  | os dois (`nome.<arq>.musl` e `nome.<arq>.glibc`), sem runtime | direto: o script escolhe pela libc |
  | programa ou biblioteca glibc da arquitetura do console (`ld-linux-aarch64.so.1`, `ld-linux-armhf.so.3` ou `libc.so.6`), ou um runtime `.squashfs` do PortMaster da lista do `lume-glibc` (hoje `frt_3.5.2`) | `lume-glibc run [--runtime NOME]... <pasta do port> -- bash <script>`, com a base e o runtime montados só no namespace do port, e `__EGL_VENDOR_LIBRARY_DIRS` apontando a pasta do glvnd da base (o Mesa dela) |
  | só programas da outra arquitetura ARM (port só aarch64 no GA36) | não abre: aviso "arquitetura" |
  | glibc, mas sem o slot `glibc` no `SLOTS` (ou `SLOTS.old`) do console, ou sem o `lume-glibc` (a `vm`) | não abre: aviso "base" |
  | runtime fora da lista do `lume-glibc`, ou ausente de `ports/PortMaster/libs/` | não abre: aviso "runtime" |

  O aviso é uma tela no idioma do sistema (sai com qualquer botão ou em 10 s), o `port-run` sai
  com 3 e o log ganha uma linha com o motivo, sem o nome do port. Uma falha do próprio
  `lume-glibc` (base corrompida, por exemplo) só vai para o log dele (tag `lume-glibc`).

**A pasta de controle do Lume.** Os scripts do PortMaster procuram a pasta de controle e fazem
`source` do `control.txt`. A imagem tem a do Lume em `/usr/share/lume/ports/control/` (só
leitura) e o link `/home/game/.local/share/PortMaster` para ela, que os scripts acham antes de
`/roms/ports/PortMaster`. Os arquivos são escritos pelo Lume no formato do PortMaster (MIT, com
crédito em `licenses/`); nada imita outro sistema:

| Arquivo | O que diz |
|---|---|
| `control.txt` | `directory="storage/roms"` (`GAMEDIR=/storage/roms/ports/<pasta>`), sem `sudo` (`ESUDO=""`, `ESUDOKILL="-1"`), `CUR_TTY=/dev/null`, `get_controls` pelo link `by-path` do controle do ArkOS (`DEVICE`, `param_device="ogs"`), `raloc`/`raconf` do RetroArch do Lume, `GPTOKEYB`/`GPTOKEYB2` = o cliente do `lume-input` |
| `device_info.txt` | `CFW_NAME=Lume`, `DEVICE_NAME` (`GA36`, `R36S`, `vm`), `DEVICE_ARCH` (`armhf` no GA36, `aarch64` no R36S), 640x480, `ANALOG_STICKS`, `DEVICE_RAM`, `CFW_GLIBC` (a versão da glibc da base, lida de `/opt/lume-glibc/VERSION`, que só existe dentro do namespace de um port glibc; `0.0.0` fora dele) e as `DEVICE_CAPABILITIES` com que o app PortMaster filtra o catálogo |
| `funcs.txt` | `pm_message` e `pm_show_error` só no log, `pm_finish` encerra o cliente `gptokeyb`, `bind_directories`/`bind_files` por link; o `$ESUDO mount <libs>/<runtime>.squashfs <pasta>` dos scripts vira `lume-glibc runtime NOME`, que só confirma que o `port-run` já montou o runtime; `umount` não faz nada (o runtime some com o namespace) |
| `libs` | link para `/storage/roms/ports/PortMaster/libs`, onde o app PortMaster grava os runtimes e os scripts os procuram (`$controlfolder/libs/<runtime>.squashfs`) |
| `mod_Lume.txt` | `GODOT_OPTS` em tela cheia e um `pm_platform_helper` vazio |
| `libgl_Lume.txt` | só as bibliotecas do próprio port (`libs.<arch>`): o GLES é o nativo do Mesa, sem gl4es |
| `gamecontrollerdb.txt` | a linha SDL do PortMaster para o "GO-Super Gamepad", a persona do ArkOS que o `lume-input` publica enquanto um port roda (D19, abaixo) |
| `runtimes/love_11.5/love.txt` | `LOVE_RUN=/usr/bin/love`: os ports LÖVE usam o LÖVE 11.5 do sistema e rodam nos dois consoles |
| `utils/pm_launch.txt` | o lançador do app PortMaster (abaixo) |

**O `gptokeyb` é o `lume-input`.** Os ports chamam `$GPTOKEYB "<programa>" -c "<port>.gptk" &`
para o controle virar teclado e mouse. No Lume, `gptokeyb` (e `gptokeyb2`) é um cliente pequeno
(`/usr/libexec/lume/gptokeyb`) que lê o `.gptk` como usuário `game` e entrega as linhas ao
`lume-input` pelo socket de entrada. Enquanto o cliente está conectado, o `lume-input` manda os
botões e os analógicos do controle embutido também como teclas e mouse num teclado virtual
próprio ("Lume gptokeyb"); o controle continua chegando ao jogo, como no `gptokeyb`. Quando o
cliente sai (o `pm_finish` do port, o fim do port pelo cgroup, ou outro port carregando o seu
mapeamento), o mapeamento cai, as teclas presas são soltas e o teclado some. O Fn, os atalhos do
Fn, o volume e o botão de energia nunca são mapeados; o menu do Lume e a suspensão soltam tudo.

- Do formato `.gptk` valem: os botões (`back`, `start`, `a`, `b`, `x`, `y`, `l1`, `l2`, `l3`,
  `r1`, `r2`, `r3`, `up`, `down`, `left`, `right`), as combinações com o hotkey (`a_hk` a
  `r2_hk`; o hotkey é o Select, ou o `l3` com `HOTKEY=l3`/`-hotkey l3`), os analógicos como teclas
  ou como mouse (`left_analog_up = mouse_movement_up`), o direcional como mouse, `mouse_left`,
  `mouse_right`, `add_alt`/`add_ctrl`/`add_shift`, `mouse_slow`, `deadzone`, `deadzone_x/y`,
  `deadzone_mode`, `deadzone_scale`, `mouse_scale`, `mouse_delay`, `dpad_mouse_step`,
  `mouse_slow_scale`; um botão que o arquivo não cita fica com o padrão do `gptokeyb`. Do
  `gptokeyb2` (`.ini`) valem as linhas das seções `[config]` e `[controls]`.
- Com `-1`/`-k`/`-sudokill <programa>` (o padrão do `$GPTOKEYB`), Select+Start encerra **só o
  programa**, como o `gptokeyb` original (`util.cpp`, `doKillMode`; decisão D19-d): o cliente manda
  SIGTERM a todo processo cuja linha de comando casa com `<programa>` (como `pkill -f`, expressão
  regular estendida), espera até 3 s, manda SIGKILL aos que sobraram e sai. O script do port
  **continua** e roda o que vem depois do programa (copiar saves, `pm_finish`). Com o nome vazio
  (`$GPTOKEYB "" ...`) Select+Start é o "quit" do sistema. O **Fn+Start** e o "Encerrar jogo"
  continuam encerrando o port inteiro (o cgroup). Com `HOTKEY=guide` não há hotkey (o guide é o Fn):
  o Fn+Start encerra.
- Não valem: `repeat`, o botão `guide` (é o Fn), gatilhos analógicos (L2/R2 dos consoles são
  botões), os modos de texto (`textinput`, `TEXTINPUT*`), o modo `xbox360` (o controle do console
  já é um controle de jogo; o cliente não carrega nada) e os controles externos.
- O `/dev/uinput` continua só do root: quem cria o teclado é o `lume-input`; o cliente só fala
  pelo socket (`root:game 0660`). Nenhum programa de um port cria dispositivos de entrada (a
  decisão D18-b, abrir o `uinput` ao grupo `input`, ficou desnecessária).
- Protocolo (cliente para o daemon): `gptk_begin`, uma `gptk_line <linha>` por linha,
  `gptk_on [kill|kill=app] [hotkey=back|l3|none]`, `gptk_off`; o daemon responde `gptk_replaced`
  ao cliente cujo mapeamento outro substituiu e `gptk_kill` (hotkey+Start com `kill=app`) ao
  cliente que deve encerrar o programa. O cliente responde `suspend <seq>` com
  `suspend_ok <seq>` como qualquer cliente.

**O controle do ArkOS enquanto um port roda (D19, tarefa 18.7a).** Os ports feitos ou testados no
ArkOS, no dArkOS e nos derivados (AmberELEC, ROCKNIX, arkos4clone) esperam o controle embutido como
esses sistemas o publicam: o "GO-Super Gamepad" do driver `odroidgo3-joypad`. Por isso o
`port-run` abre o port por `/usr/libexec/lume/lume-persona arkos bash <script>` e, **só enquanto o
port roda e nos dois consoles** (D19-a, D19-b), o `lume-input` publica o controle exatamente assim;
o "R36S Gamepad"/"GA36-MB Gamepad" some nesse tempo e volta no fim. RetroArch, `lume-ui` e o boot
nunca veem a persona. Valores, das fontes oficiais (sem leitura do cartão de fábrica):

| Item | Valor | Fonte |
|---|---|---|
| Nome, produto, versão | `GO-Super Gamepad`, 0x1100, 0x0100 | DTS do R36S do dArkOS para clones (`djparentx/dArkOSen-R36S`, `rk3326-r36s-linux.dts`: `joypad-name`, `joypad-product`, `joypad-revision`) |
| Barramento, fabricante | `BUS_HOST` 0x19, 0x484B | `odroidgo3-joypad.c` (`AmberELEC/kernel_rg351`, `joypad_input_setup`) |
| A, B, X, Y | `BTN_EAST`, `BTN_SOUTH`, `BTN_NORTH`, `BTN_WEST` (pelo rótulo) | `linux,code` do DTS |
| L1, R1, L2, R2, direcional | `BTN_TL`, `BTN_TR`, `BTN_TL2`, `BTN_TR2`, `BTN_DPAD_*` | idem |
| Select, Start, L3, R3, F5 | `BTN_TRIGGER_HAPPY1` a `5` (o F5 é declarado mas nunca sai: é o Fn) | idem |
| Analógicos | `ABS_X`, `ABS_Y`, `ABS_RX`, `ABS_RY`, -1800 a 1800, fuzz e flat 32 | `ADC_MAX_VOLTAGE / 2` × `button-adc-scale` 2; `button-adc-fuzz`/`-flat` |
| Teclas de teclado, vibração, *hat* | nenhuma | o driver não tem `KEY_*` nem *hat*; o `FF_RUMBLE` dele não é copiado (o R36S não tem motor) |
| Nó | `/dev/input/by-path/platform-odroidgo3-joypad-event-joystick`, `0640`, `ID_INPUT_JOYSTICK=1` | regra do udev `61-lume-input.rules` (como a `99-odroidgo3.rules` do arkos4clone) |
| Linha SDL | `190000004b4800000011000000010000,GO-Super Gamepad,a:b1,b:b0,...` | `gamecontrollerdb.txt` do PortMaster |

- **Como liga e desliga:** o `lume-persona` conecta no socket do `lume-input`, pede
  `persona arkos`, espera `persona_on arkos` (até 2 s) e o link `by-path` (até 1 s) e faz `exec`
  do `bash` com a conexão aberta (descritor 250). A persona vale enquanto **qualquer processo do
  port** segura essa conexão; quando o último some (fim do script, `cgroup.kill`, uma queda) o
  `lume-input` volta ao controle do console. Uma queda não deixa a persona ligada. O daemon nunca
  escreve nessa conexão e a suspensão não espera por ela. Sem o `lume-input` (ou numa recusa, como
  na `vm`, que não tem controle) o port roda com o controle do console.
- **O que não muda:** o Fn e os atalhos do Fn, o volume, o brilho, o botão de energia, o menu do
  Lume (captura) e a suspensão funcionam igual; o papel do `gptokeyb` mapeia pelo botão (o rótulo),
  não pelo código que sai, e vale igual com a persona; um toque de tecla (`tap KEY_*`) é recusado
  (o controle do ArkOS não tem teclas).
- **Controles externos** ficam com a identidade deles (o clone de cada um): o ArkOS só dá a
  persona ao controle embutido, e um controle USB nele aparece como ele mesmo.
- Protocolo: `persona arkos` / `persona off` (cliente), `persona_on arkos` / `persona_refused`
  (daemon, só para quem pediu).
- **A pasta de controle acompanha a persona (tarefa 18.7b).** O `gamecontrollerdb.txt` tem só a
  linha do PortMaster para o "GO-Super Gamepad" (a do quadro acima, inteira; um teste confere que
  ela sai dos códigos da persona no `input.c`). O `get_controls` olha o link `by-path` como o
  `control.txt` do PortMaster: com ele presente, `DEVICE=190000004b4800000011000000010000` e
  `param_device="ogs"`; sem ele (fora do `port-run`) usa os argumentos, como o original. O banco do
  próprio usuário (`~/.config/SDL-GameControllerDB/gamecontrollerdb.txt`) vale se existir, no
  `get_controls` e no `port-run`; a pasta de controle é só leitura, então não há a cópia em `/tmp`
  do original. `raloc="/usr/bin"` e `raconf="--config ~/.config/retroarch/retroarch.cfg"` apontam
  o RetroArch e a configuração do Lume. A imagem cria o link `/roms` -> `/storage/roms` (os ports
  do ArkOS escrevem em `/roms/ports/...`) e o RetroArch ganhou o autoconfig
  `GO-Super Gamepad.cfg`, com os índices da linha SDL, para um port que o abra. Sem a persona (sem
  `lume-persona`, `vm`) o SDL não tem linha para o controle do console e usa a própria.
  `CFW_NAME` continua `Lume`.

**Os saves dos ports (tarefa 18.8).** O padrão do PortMaster guarda o save na pasta do port
(`$GAMEDIR/conf`, por `XDG_*` do script ou por `bind_directories`), no cartão, e continua assim.
Um port que grava direto na home (`~/.local/share/<jogo>` ou `~/.config/<jogo>`) supõe uma home que
persiste, como `/home/ark` no ArkOS; no Lume a `/home/game` é RAM. Por isso o conteúdo de
`~/.local/share` e `~/.config` do usuário `game` é espelhado em **`ROMS/system/home/`**
(`/usr/libexec/lume/port-home`, pacote `lume-saves`), com `HOME` e `XDG_*` sem mudança:

- **volta para a RAM** pelo `port-run` antes do **primeiro port depois do boot** (nada novo no
  boot, P-58);
- **vai para o cartão** 2 s depois da última escrita, por um vigia que o `port-run` sobe dentro do
  cgroup do jogo (morre com o port), e **ao fechar o port**, de qualquer jeito (fim normal,
  Fn+Start, "Encerrar jogo"): o `lume-run` roda `/usr/libexec/lume/game-end port` fora do cgroup,
  já vazio; o desligamento da sessão também grava. Cada arquivo vai por temporário + `rename` na
  mesma pasta: um port morto no meio de uma cópia deixa o save anterior inteiro, nunca um pela
  metade (o temporário some na gravação seguinte);
- quem grava é o próprio usuário `game` (o exFAT de `ROMS` é montado com `uid=1000`), sem daemon
  de root;
- **fora do espelho:** os links (os `bind_directories`/`bind_files`, que o script refaz a cada
  abertura; o exFAT não guarda link), o link `PortMaster`, `~/.config/retroarch` (o `lume-persist`
  já guarda), os temporários (`*.tmp.*`) e arquivos acima de 8 MiB (ficam só na RAM, com um aviso
  no log, para não encher a RAM do GA36);
- com o cartão **só leitura** (o console dormindo, D11) a gravação espera, com a marca de sujo
  mantida; **sem cartão** a home fica só na RAM, com uma linha no log;
- **limite conhecido:** o que um port grava na home fora dessas duas pastas (por exemplo
  `~/.jogo`) não persiste; o log diz quantos itens ficaram de fora, sem nomes.

Nenhuma linha de log traz o nome de um jogo ou de um arquivo. Teste: `tests/ports/test_ports.sh`
(bloco "port home") e `game_end_hook_runs_after_a_killed_game` em `lume/lume-run/tests/run.rs`.
A prova no console (o save continua depois de desligar e ligar) está pendente.

**O save na pasta do port vai logo para o cartão (tarefa 18.9).** O `savesync` só cuida de
`saves/` e `states/`; o save de um port fica na pasta dele (`roms/ports/<pasta>/conf/`,
`savedata/`...) e podia ficar no cache de página até o próximo `sync`, perdido num corte de
energia. O `port-run` sobe, dentro do cgroup do jogo (morre com o port), o
`/usr/libexec/lume/port-sync`, que faz `sync -f` em cada arquivo fechado depois de uma escrita (ou
movido para lá) na **pasta do próprio port**, até 3 níveis abaixo. A pasta é a que tem o
`port.json` que cita o script (port instalado pelo app PortMaster) ou, sem ele, a que tem o nome
do script no jeito do PortMaster (`Algum Jogo.sh` → `algumjogo/`, só letras e números, sem
diferença de maiúsculas); sem nenhuma, não há vigia. Nunca a `roms/ports/` inteira (o inotify
precisa de um watch por pasta). Rede de segurança: o `lume-run` faz o `syncfs` de `/storage`
(`sync -f /storage`) depois do fim de qualquer jogo. Sem escrita não há `sync`: o cartão não é
acordado à toa, e nada muda no boot. Sem log (a pasta pode ter o nome do jogo). Teste: bloco
"port-sync" de `tests/ports/test_ports.sh`. A prova no console (o save sobrevive a um corte de
energia logo depois de salvar) está pendente.

**O app PortMaster.** Não vem na imagem: o usuário copia a pasta `PortMaster/` e o
`PortMaster.sh` da release do PortMaster para `ROMS/roms/ports/`, e o `PortMaster.sh` aparece em
**Ports**. Ele acha a pasta de controle do Lume e roda o `utils/pm_launch.txt` dela, que abre o
app com o `python3` e o SDL2 do sistema (`PYSDL2_DLL_PATH=/usr/lib`), as bibliotecas Python que o
próprio PortMaster traz (`pylibs.zip`), a plataforma `default` do PortMaster e as pastas
`HM_TOOLS_DIR`, `HM_PORTS_DIR` e `HM_SCRIPTS_DIR` em `ROMS/roms/ports/`; o log fica em
`ROMS/roms/ports/PortMaster/log.txt`. Limites:

- **quase tudo o que o PortMaster baixa é glibc** e roda pela base glibc do console (acima); sem
  a base, o port instala, mas ao abrir mostra o aviso. O app roda fora do namespace de um port
  glibc, então vê `CFW_GLIBC=0.0.0` e esconde os ports que declaram uma glibc mínima;
- os programas que o PortMaster traz na própria pasta (`gptokeyb`, `portmsg`, `sdl2imgshow`,
  `innoextract`, `xdelta3`...) são glibc e não são usados; a autoinstalação de `.zip` e a
  atualização da lista do frontend não existem no Lume (o launcher relê `roms/ports/` sozinho);
- runtimes `.squashfs`: só os da lista fixa do `lume-glibc` (hoje o Godot `frt_3.5.2`), montados
  pelo `port-run` antes de largar o root; Mono, .NET, Java, Weston e os outros: aviso "runtime".

Um port feito para musl (compilado no Alpine) e os ports LÖVE rodam pelo mesmo caminho.

**O que o indexador mostra em Ports.** O catálogo dá ao `ports` `scan_depth = 0` (ver
`docs/CATALOG.md`): só os `.sh` direto em `roms/ports/` viram jogo, que é como o PortMaster
instala (`roms/ports/<Nome>.sh` + `roms/ports/<nome>/`). Os `.sh` auxiliares dentro da pasta de
um port e tudo em `PortMaster/` ficam de fora, e o `PortMaster.sh` aparece como entrada (é o
jeito de abrir o app). Teste: `ports_scan_only_the_top_folder` em `lume/lume-index/tests/scan.rs`.

**Pacotes na imagem** (`rootfs/packages.txt`, slot `runtime`): `bash`, `python3`, `sdl2_ttf`,
`sdl2_image`, `sdl2_mixer` e `sdl2_gfx` (todos existem no Alpine 3.25). Instalados, somam cerca de
52 MiB sobre o que o `love` já puxa (a maior parte é o `python3`), antes da compressão do
squashfs; o limite da soma dos slots por console continua 448 MiB e é conferido no build.

**O SDL do sistema** (change `sdl3-runtime`, design D2 e D3): o `sdl3` 3.4.20 e o `sdl2-compat`
2.32.74 do Alpine 3.25, os dois listados no `rootfs/packages.txt` e no slot `runtime`. A
`libSDL2-2.0.so.0` que o launcher, o `love`, o PPSSPP e o PySDL2 do PortMaster carregam é a do
`sdl2-compat`, que repassa tudo para a `libSDL3.so.0`; os `sdl2_ttf`, `sdl2_image`, `sdl2_mixer` e
`sdl2_gfx` rodam sobre ele. No Alpine 3.25 o pacote `sdl2` ainda é o SDL2 original (2.32.10), um
outro provedor da `libSDL2-2.0.so.0`: por isso o `sdl2-compat` é nomeado na lista, e o build falha
se o manifesto da imagem trouxer o pacote `sdl2` (`rootfs.check_manifest`, depois da etapa do
rootfs).

## Adicionar um emulador pelo cartão (runner)

Um **runner** diz como abrir um jogo. Um arquivo por runner em `ROMS/system/lume/runners.d/`:

<!-- runner-example -->
```toml
[runner]
id = "meu-emulador"
kind = "native"                     # native, ou libretro (mostra Aspecto e Suavizar)
exec = ["/storage/bios/meu-emulador/run", "--fullscreen", "{rom}"]
quit = "sigterm"                    # sigterm, ou retroarch-cmd (só o RetroArch)
timeout = 3                         # segundos até o encerramento forçado

[runner.env]                        # opcional: variáveis de ambiente de todo jogo deste runner
MEU_EMULADOR_HOME = "/storage/bios/meu-emulador"
```

- `exec` é a lista de argumentos, sem shell. Cada marcador vale um argumento inteiro: `{rom}`,
  `{core}`, `{core_path}`, `{system}`, `{bios_dir}`, `{saves_dir}`, `{states_dir}`. Uma ROM com
  espaço no nome chega como um argumento só.
- O primeiro item é o caminho absoluto de um executável. Um arquivo com erro, ou que cite um
  executável que não existe, é ignorado e o log diz qual foi; os outros runners continuam.
- Com o mesmo `id` de um runner da imagem (`retroarch`, `love`, `sh`, `port`), o do cartão vence.
- `[runner.env]` (opcional) é uma tabela de nome e valor em texto; todo jogo daquele runner (e só
  ele) recebe essas variáveis, aplicadas depois de `LANG`, `LANGUAGE` e `TZ`, na ordem alfabética
  do nome. O nome segue `[A-Za-z_][A-Za-z0-9_]*` e nem o nome nem o valor aceitam o byte NUL; um
  nome inválido (por exemplo com `=`) faz o runner ser ignorado, com uma linha no log. Um valor
  com quebra de linha não abre o jogo (o arquivo de lançamento não o comporta).
- **Ambiente de todo jogo** (qualquer runner): o `lume-run` monta o ambiente antes de abrir o
  jogo, a partir do próprio ambiente sem `LANG`, `LANGUAGE`, `LC_*` e `TZ`, mais `LANG` e
  `LANGUAGE` do idioma do launcher (`en_US.UTF-8`/`en_US:en`, `pt_BR.UTF-8`/`pt_BR:pt`,
  `es_ES.UTF-8`/`es_ES:es`; sem idioma salvo, inglês), lido do `settings.toml` a cada jogo (trocar
  o idioma vale já no jogo seguinte), e `TZ=:/usr/share/zoneinfo/<zona>` com a zona de
  `/etc/timezone`, só se o arquivo da zona existir. As variáveis do runner vêm por último e
  vencem essas. `LC_ALL` nunca é definido: o musl continua em inglês, com ponto decimal, e os
  logs não mudam.
- Os atalhos do Fn chegam ao emulador pela tabela opcional `[runner.actions]`: `pause`,
  `app_menu`, `reset`, `save_state`, `load_state` e `screenshot`, cada uma como
  `retroarch-cmd:<COMANDO>` (comando de rede do RetroArch), `key:<KEY_*>` (uma tecla apertada e
  solta no controle virtual, por exemplo `key:KEY_F2`) ou `signal:<NOME>` (sinal ao programa,
  por exemplo `signal:SIGUSR1`); `pause` aceita também `retroarch-pause`. Sem `pause`, o menu do
  Lume congela o programa enquanto está aberto. Uma ação que o runner não declara só deixa uma
  linha no log. `overlay = "retroarch"` diz que o runner desenha a barra e a lista de atalhos.

```toml
[runner.actions]
save_state = "key:KEY_F2"
load_state = "key:KEY_F4"
screenshot = "signal:SIGUSR1"
```

Depois, cite o runner num console, em `ROMS/system/lume/systems.d/*.toml`:

```toml
[[system]]                 # acrescenta um emulador a um console existente
id = "snes"
emulators = [{ runner = "meu-emulador" }]

[[system]]                 # ou cria um console novo (a pasta roms/pico8/ é criada no scan)
id = "pico8"
name = "PICO-8"
abbr = "P8"
extensions = ["p8"]
emulators = [{ runner = "meu-emulador" }]
```

**Mudar ou criar um console sem compilar nada** (pedido do usuário, 2026-12-27). O launcher não tem console fixo
no código: a lista vem do `systems.json` da imagem e destes arquivos do cartão. Campos de um `[[system]]`:

| Campo | O que é | Num console que já existe |
|---|---|---|
| `id` | a pasta em `ROMS/roms/`, em `[a-z0-9]` | diz qual console mudar |
| `name`, `abbr` | nome e sigla (até 5 letras) | trocam os da imagem |
| `extensions` | tipos de arquivo, sem ponto | somam aos da imagem |
| `emulators` | o primeiro é o padrão | somam, depois dos da imagem |
| `smooth` | suavização de fábrica: `off` ou `soft` | troca |
| `screen_aspect` | formato da tela, como `4:3` | troca |
| `scan_depth` | níveis de subpasta (0 a 8) | troca |
| `needs_clock` | `true`: só abre com a hora certa | troca |
| `turbo_xy` | `true`: Y é o turbo do B e X o do A | troca |
| `border` | nome da arte da borda do portátil; vazio desliga | troca |
| `bios` | `[{ files = ["x.rom"], required = true }]` | troca a lista |

O logo e as cores do console ficam no tema do cartão (`icons/<id>.png`, `icons/<id>.color.png` e `[systems.<id>]`,
em `docs/lume-launcher/formato-de-tema.md`). Um campo errado recusa o arquivo inteiro, com uma linha no log, e a
lista da imagem continua valendo. Só precisam de build um emulador que ainda não está na imagem, a tela de
Controles (`key_map`) e as partidas entre consoles.

Um core do RetroArch que não está no catálogo também entra assim:
`emulators = [{ runner = "retroarch", core = "snes9x2005_plus" }]` (o arquivo
`/usr/lib/libretro/snes9x2005_plus_libretro.so` precisa existir).

Depois de "Atualizar listas", o emulador aparece nas Configurações de cada jogo do console.

## Volume por saída (formato congelado, change `device-fixes`, D9 e D10)

**Arquivo.** Cada saída guarda o próprio nível em `ROMS/system/audio/level-<saída>`, com
`<saída>` = `speaker` ou `headphones`: um inteiro decimal de 0 a 100 e uma quebra de linha
(`70`). É o nível que a borda direita e as Configurações mostram, e o `mixer` o reaplica no
boot. **GA36:** a entrada do fone tem uma chave mecânica e nenhuma detecção, então só existe o
`level-speaker`; o `headphones` fica sem uso. **R36S:** os dois valem (D10): o serviço `jack`
(`lume-audio`) troca o `Playback Mux` (`SPK`/`HP`) a cada encaixe ou retirada do fone, grava a
saída ativa no `/run/lume/audio/state` (a chave `output`: `speaker` ou `headphones`) e aplica o nível da saída
nova pela conversão desta seção (no `Master` digital até a 7.1 medir um ganho analógico). No
GA36 o `jack` não faz nada: chave mecânica, um nível só. Um fone Bluetooth é uma saída a mais,
`bluetooth`, com o próprio `level-bluetooth` nos dois consoles (ver "Fone Bluetooth" abaixo).

**Quem mexe (7.2).** As teclas de volume (`lume-input`) e a linha Volume das Configurações
(`lume-ui`) andam de 5 em 5% na grade (de 87%, sobe para 90% e desce para 85%), na saída ativa
(sem o arquivo de saída, `speaker`), aplicam a posição bruta e gravam `level-<saída>` (arquivo
oculto renomeado por cima). A borda direita sobre o jogo (`LUME_LEVEL`) e as Configurações
mostram esse mesmo número. O `mixer` reaplica o nível no boot e não grava o arquivo. Os dois
leem o controle no perfil do `lume-input` (`/usr/share/lume/input/<placa>.conf`):

| Linha | Uso |
|---|---|
| `mixer <placa> <controle> 5` | o controle do volume e o passo, em % da escala |
| `mixer_scale <lo> <hi> <ref> <mdB por passo> [curva]` | o controle na escala desta seção (sem a linha, o `amixer` em % puro, como na `vm`). Sem a 5ª palavra vale a curva do GA36; no R36S ela é `r36s-speaker` ou `r36s-headphones` |
| `mixer_scale_headphones <lo> <hi> <ref> <mdB por passo> [curva]` | (R36S) a mesma linha, só para a saída fones; sem ela, todas as saídas usam `mixer_scale` |
| `mixer_switch` | 0% desliga a chave do controle (mudo; o DAPM desliga a saída); qualquer outro nível a liga |
| `mixer_keep <controle> <valores>` | reaplicado a cada passo (GA36: `DAC 160 on`, o digital em 0 dB e ligado) |
| `mixer_amp <controle>` | a chave do amplificador (GA36: `Speaker`): 0% a desliga (senão o amplificador chia com o ganho no mínimo), qualquer outro nível a liga; o `mixer` do boot, o `lume-input` e as Configurações a aplicam |
| `mixer_old <controle> <lo> <hi> <ref> <mdB por passo>` | o controle do volume antigo, para a conversão única (GA36: `DAC`) |

No GA36 o controle é o `Headphone` (com a chave); no R36S, o `Master` (sem chave: 0% é o mínimo
do controle).

**Escala perceptiva.** O número é um ganho em dB abaixo do máximo limpo do controle, não uma
fração da posição bruta dele (antes, cada toque tirava 4,5 dB e a barra só caía de 100% para
96%; 50% da barra já era -60 dB). 100% é o máximo limpo (0 dB), 5% fica perto de -39 dB (o fim
útil), e 0% é mudo (o controle no mínimo e a chave da saída desligada). Entre dois pontos da
tabela a curva é linear em dB; de 1% a 4% vale o ganho de 5%.

| % | dB |
|---|---|
| 5 | -39,0 |
| 10 | -36,0 |
| 15 | -33,0 |
| 20 | -30,0 |
| 25 | -28,0 |
| 30 | -26,0 |
| 35 | -24,0 |
| 40 | -22,0 |
| 45 | -20,0 |
| 50 | -18,0 |
| 55 | -16,0 |
| 60 | -14,0 |
| 65 | -12,0 |
| 70 | -10,0 |
| 75 | -8,0 |
| 80 | -6,0 |
| 85 | -4,5 |
| 90 | -3,0 |
| 95 | -1,5 |
| 100 | 0,0 |

**Curvas do R36S (tarefas 13.2 e 13.4, medidas de ouvido em 2026-11-22).** A tabela acima é a
do GA36. O R36S tem uma curva e um `ref` por saída, escolhidos pela saída ativa
(a chave `output` de `/run/lume/audio/state`):

- alto-falante: 100% é -15 dB absolutos (posição 215; -12 dB e acima ficaram altos demais em
  dois jogos) e 5% é -60 dB absolutos (posição 94, 45 dB abaixo do `ref`); abaixo de -64 dB o
  jogo some e só o chiado do amplificador fica;
- fones: 100% é -9 dB absolutos (posição 231; 255, 0 dB, distorce) e 5% é -56 dB absolutos
  (posição 105, 47 dB abaixo do `ref`); some em -65 dB.

Passos de 1,5 dB no topo, crescendo até 3,5 dB embaixo; 0% é mudo, de 1% a 4% vale o ganho
de 5%. O número lido de volta da posição bruta (nível não salvo) usa a curva da saída
ativa. As tabelas estão em `volume.h`, `volume.rs` e `volume.sh`.

| % | alto-falante dB | alto-falante posição | fones dB | fones posição |
|---|---|---|---|---|
| 5 | -45,0 | 94 | -47,0 | 105 |
| 10 | -41,5 | 104 | -43,5 | 114 |
| 15 | -38,5 | 112 | -40,0 | 124 |
| 20 | -35,5 | 120 | -36,5 | 133 |
| 25 | -32,5 | 128 | -33,0 | 143 |
| 30 | -30,0 | 135 | -30,0 | 151 |
| 35 | -27,5 | 141 | -27,5 | 157 |
| 40 | -25,0 | 148 | -25,0 | 164 |
| 45 | -22,5 | 155 | -22,5 | 171 |
| 50 | -20,0 | 161 | -20,0 | 177 |
| 55 | -17,5 | 168 | -17,5 | 184 |
| 60 | -15,0 | 175 | -15,0 | 191 |
| 65 | -13,0 | 180 | -13,0 | 196 |
| 70 | -11,0 | 186 | -11,0 | 202 |
| 75 | -9,0 | 191 | -9,0 | 207 |
| 80 | -7,0 | 196 | -7,0 | 212 |
| 85 | -5,0 | 202 | -5,0 | 218 |
| 90 | -3,0 | 207 | -3,0 | 223 |
| 95 | -1,5 | 211 | -1,5 | 227 |
| 100 | 0,0 | 215 | 0,0 | 231 |

(dB abaixo do `ref` da saída.)

**Controle (dado).** A posição bruta do controle é `ref - round(-dB / dB_por_passo)`, com no
mínimo `lo + 1` fora do mudo:

| Console | Controle | Faixa | 0 dB (`ref`) | dB por passo | Origem |
|---|---|---|---|---|---|
| GA36 | `Headphone` de `GA36MB` (analógico; alimenta também o alto-falante) | 0 a 63 | 54 | 1 | o passo pelo TLV do driver (63 é 0 dB); o 54 (−9 dB) é o mais alto limpo no alto-falante com um jogo em volume cheio, julgado pelo usuário em 2026-11-18 (55 e acima distorcem; o tom de teste da 2.5 era baixo demais para mostrar) |
| R36S | `Master` de `rk817int` (digital), um controle por saída | 0 a 255 | alto-falante 215, fones 231 | ~0,373 | `rk817_codec.c` (-95 dB a 0 dB); medido de ouvido em 2026-11-22 (255, 0 dB, distorce nas duas saídas); curva própria de cada saída; a 7.1 pode trocar o controle |
| antigo | `DAC` de `GA36MB` (digital) | 0 a 192 | 160 | 0,75 | só para a conversão abaixo |

**Conversão única.** Se `level-<saída>` não existe, o nível sai do controle de hoje: o
ganho em dB dele (`(bruto - ref) * dB_por_passo`, no máximo 0 dB) vira a porcentagem mais
próxima da tabela (empate vai para a menor); bruto no mínimo é 0%. Ex.: `DAC` 154 (-4,5 dB)
vira 85%; 160 e 166 viram 100%. Daí em diante o arquivo manda. Sem arquivo e sem leitura do
mixer, o nível inicial é 70%.

Na prática (7.2), sem `level-<saída>`: o `DAC` antigo só é convertido enquanto guarda um nível
do sistema antigo, isto é, fora de 0 dB (por exemplo, um `lume push --hot` que reiniciou os
serviços com o volume antigo aplicado). Com o `DAC` em 0 dB (boot novo), o `mixer` aplica 70%,
e o `lume-input` e as Configurações leem a posição do próprio controle (que é a que o `mixer`
aplicou). No R36S, sem arquivo, o `mixer` e o `jack` aplicam 70%. O primeiro toque grava o
arquivo.

**Onde vive.** A tabela e as funções puras estão em `aports/lume-input/volume.h` (C, usado
pelo `lume-input`), em `lume/lume-ui/src/volume.rs` (Rust, usado pelo launcher) e em
`aports/lume-audio/files/usr/libexec/lume/volume.sh` (shell, usado pelo `mixer` e pelo `jack`);
o teste `tests/unit/test_volume_scale.py` confere que as três tabelas e esta são iguais, e que
o shell dá as mesmas posições e a mesma conversão do C. Quem usa o formato são as tarefas 7.1,
7.2 e 7.4.

## Fone Bluetooth (change `launcher-adjustments`, tarefa 7.2; P-67)

**Pacotes.** `bluez-alsa`, `bluez-alsa-openrc` e `bluez-alsa-utils` (Alpine v3.25, versão
5.0.0), sem PulseAudio nem PipeWire. O 5.0.0 renomeou o daemon `bluealsa` para `bluealsad` e o
`bluealsa-cli` para `bluealsactl` (`distro-upgrade` 4.1); o serviço OpenRC do `-openrc` continua
`bluealsa` (roda `/usr/bin/bluealsad`), e os plugins do ALSA (`type bluealsa`,
`bluealsa:DEV=...`) e os caminhos do D-Bus (`/org/bluealsa/...`) não mudaram de nome. O
`bluealsad` e o serviço `lume-btaudio` (`lume-audio`)
sobem **sob demanda**: o `lume-btd` (7.4, "Pedidos de Bluetooth") os sobe antes de um fone
conectar (pareamento, conexão ou a reconexão do último fone) e os para quando o Bluetooth é
desligado; nenhum dos dois está num runlevel, nada novo no caminho do boot. Um fone por vez: o painel desconecta o anterior, e o
`btaudio` segue sempre o último fone que apareceu.

**Como o som troca de saída sem reiniciar o jogo.** O RetroArch abre sempre o dispositivo
`default` do ALSA. O `btaudio` acompanha o `bluealsactl monitor` (um evento por sinal do
D-Bus, sem laço de espera) e, quando aparece o PCM A2DP de um fone
(`/org/bluealsa/hci0/dev_XX_XX_XX_XX_XX_XX/a2dpsrc/sink`), reescreve por renomeação o arquivo
`/run/lume/audio/asound-route.conf` com um `pcm.!default` = `plug` sobre `bluealsa`
(`device` = o endereço do fone, `profile "a2dp"`); quando o PCM some (o fone caiu, foi
desconectado, ou o `bluealsad` parou), volta o arquivo a só comentários, e o `default` volta a
ser o do console. O script do frontend (`frontends/retroarch`) põe esse arquivo depois do
`alsa.conf` em `ALSA_CONFIG_PATH` quando ele existe. O ALSA relê a configuração no próximo
`snd_pcm_open` quando um arquivo dessa lista muda (dispositivo, inode e mtime; os arquivos
carregados por `@hooks`, como o `/etc/asound.conf`, não contam, por isso o arquivo é de topo).
O patch 0018 do RetroArch fecha a volta: o driver `alsathread` pergunta ao ALSA uma vez por
segundo, tocando, se a configuração mudou (`snd_config_update`, um `stat` por arquivo), e um
erro de escrita (o fone sumiu) não mata mais o som: o fluxo fica "perdido", o buffer continua
sendo esvaziado no ritmo do período (o jogo nunca espera um aparelho morto), e o laço principal
reabre o driver de áudio (`CMD_EVENT_AUDIO_REINIT`) quando a rota mudou, ou depois de 3 s. A
reabertura renegocia a taxa e o formato da saída nova (o SBC do fone pode ser 44,1 kHz e o
alto-falante 48 kHz); uma reabertura depois de pausa (patch 0016) que volte com outra taxa ou
outro formato também passa pela reabertura completa, em vez de tocar na taxa errada.

**Limitação conhecida.** O `ALSA_CONFIG_PATH` só entra num jogo aberto depois de o `btaudio`
rodar pela primeira vez no boot (o arquivo fica em `/run`, que o usuário `game` não cria). Um
jogo aberto antes disso não segue o fone; segue a partir do próximo jogo. Como o Bluetooth se
liga pelas Configurações do launcher, o caso comum (ligar, conectar, abrir o jogo) está coberto.

**Arquivos em `/run/lume/audio`** (o contrato da `lume-integration`, tarefa 3.4; a descrição completa está em
[`SERVICOS.md`](SERVICOS.md), seção 4).

| Arquivo | Conteúdo |
|---|---|
| `asound-route.conf` | a rota do `default` (acima); criado quando o `btaudio` sobe, nunca apagado |
| `state` | `version 1` e as chaves abaixo, uma por linha (`chave valor`), escrito inteiro por `rename`; **ausente = `speaker`** (o GA36 sem fone) |

As chaves do `state`:

| Chave | Conteúdo |
|---|---|
| `bluetooth` | `<endereço> <caminho do PCM>` enquanto um fone é a saída |
| `output` | a saída ativa: `bluetooth` enquanto há fone; senão a com fio |
| `wired` | a saída com fio que o `jack` achou (`speaker` ou `headphones`); o `btaudio` a devolve a `output` quando o fone sai |

Enquanto há fone, o `jack` (R36S) continua trocando o `Playback Mux` e grava a saída com fio em
`wired`, mas não muda `output`. Os dois serviços escrevem o mesmo `state` (processos diferentes): cada um
guarda as suas chaves em `/run/lume/audio-work/` e o `state.sh` publica o estado inteiro a partir delas.

**Volume.** `bluetooth` é uma saída a mais na escala desta página: `level-bluetooth` no cartão,
70% na primeira vez, na mesma grade de 5%. As teclas (`lume-input`) e a linha Volume das
Configurações (`lume-ui`) gravam o nível e chamam `btaudio volume <pct>`, que aplica o ganho da
curva padrão (a tabela do GA36 acima) no controle `A2DP` do fone pelo plugin CTL do `bluealsa`
(`amixer -D bluealsa:DEV=<endereço> -q -- sset A2DP -10.00dB`; o controle vai de 0 a 127 com
escala em dB declarada, TLV). 0% é o fundo do controle (posição 0, -96 dB). Nenhum controle do
console muda enquanto o fone é a saída.

**Registro.** Cada mensagem vai também ao log do kernel com o prefixo `lume-`
(`lume-btaudio: headset AA:BB:CC:DD:EE:FF connected, default output bluetooth`,
`... headset level 70%, volume control -10.00dB`, `... headset disconnected, default output
speaker`, `... bluealsactl monitor ended, stopping`). O RetroArch registra `[ALSA] Output changed:
the audio driver opens again.` e `[Audio] Output changed, reinitializing the audio driver.`

**O que só o aparelho prova (J1).** Os testes do PC usam um `bluealsactl` e um `amixer` falsos
(`tests/audio/test_btaudio.sh`) e conferem o patch contra o fonte do RetroArch 1.22.2. Ficam
para a J1, nos dois consoles:

1. O caminho D-Bus do PCM do `bluealsad` 5.0.0 (`.../a2dpsrc/sink`) e a saída do `monitor`
   (`PCMAdded <caminho>`, depois da linha `ServiceRunning` que o 5.0 imprime primeiro); o
   perfil `a2dp-source` ligado no `bluealsad` do pacote (as opções `-p a2dp-source -p
   a2dp-sink` do `conf.d/bluealsa` do Alpine); o nome do serviço OpenRC (`bluealsa`, que roda o
   `bluealsad`) que o `lume-btaudio` pede.
2. O plugin PCM do `bluealsa` no subpacote `bluez-alsa` (não no `-utils`) e o `ctl.bluealsa`
   com `DEV=` (o `20-bluealsa.conf` em `/etc/alsa/conf.d`, que o `alsa.conf` do Alpine lê).
3. Som do launcher e de um jogo no fone; conectar com o jogo rodando passa o som para o fone
   em até ~1 s; desligar o fone com o jogo rodando volta ao alto-falante em até ~3 s, sem
   travar o jogo (o que o `bluealsad` 5.0.0 devolve ao `snd_pcm_writei` quando o fone cai:
   erro, ou uma escrita que bloqueia; um bloqueio prende o laço do `alsathread` e o jogo, e
   seria o caso de mudar a abordagem). O alto-falante sem Bluetooth tem que continuar igual.
4. As teclas de volume mexem no fone (dB declarado pelo TLV do `A2DP`; o 5.0 usa o volume
   nativo AVRCP por padrão, e a opção `--a2dp-volume` saiu; o volume por software do
   `bluealsad` só quando o fone não tem o nativo), e a barra mostra o nível.
5. **Latência do A2DP.** (a) a reportada: `bluealsactl info <caminho do PCM>` (o atraso do
   codec e do transporte) mais o `audio_latency` do RetroArch (64 ms) e o buffer do `plug`;
   (b) a medida: um teste de sincronia (um clarão na tela junto com um clique, por exemplo o
   teste de atraso do menu de um jogo ou de um homebrew livre), filmado em câmera lenta (240
   fps) com o fone encostado no microfone do celular, contando os quadros entre o clarão e o
   clique; repetir com o alto-falante para tirar o atraso da tela; 5 medidas por saída, a
   mediana no `docs/BRINGUP-GA36.md` e no `docs/BRINGUP-R36S.md`. Se passar de ~200 ms,
   avaliar o `audio_latency` menor com o fone (só com a medida, sem chute).

## Brilho salvo (change `device-fixes`, 9.15 e 9.16)

**Arquivo.** `ROMS/system/display/brightness` (`/storage/system/display/brightness` no
aparelho): um inteiro decimal de 0 a 100 e uma quebra de linha (`65`), na mesma escala da barra
da borda esquerda: 100% é o teto do perfil (`backlight_max`), se houver, ou o máximo do painel
(`max_brightness`). Hoje nenhum perfil tem teto: o GA36 perdeu o dele em 2026-11-18 e usa os
10 níveis. Gravado como o volume, por um arquivo oculto renomeado por cima (`.brightness.tmp`).

**Quem grava.** As teclas Fn + volume (`lume-input`) gravam o nível que acabaram de aplicar, e
a linha Brilho das Configurações (`lume-ui`) grava o nível que o painel passou a ter (lido de
volta, para o `lume-input` chegar ao mesmo nível bruto em painéis grossos como o do GA36). O
escurecimento por inatividade do launcher **não** grava: ele só muda o painel.

**Quem lê.** Primeiro o initramfs (9.16), logo depois de montar a ROMS, nos dois consoles
(`initramfs/lib/brightness.sh`): uma leitura do arquivo e uma escrita no `brightness` da
primeira luz de fundo de `/sys/class/backlight`, com a mesma conta do `lume-input`
(arredondada, nunca abaixo do piso de 5% nem do nível 1). Não espera nada (P-58): sem ROMS,
sem arquivo ou sem luz de fundo, não faz nada. O topo ali é só o `max_brightness`: o
initramfs não tem o perfil do `lume-input`, e como nenhum perfil tem teto hoje a conta é a
mesma; um perfil que voltar a ter teto precisa dele no initramfs também. Depois o
`lume-input`, ao iniciar, aplica de novo o nível salvo, nunca acima do teto do perfil e nunca
abaixo do piso de 5%. Sem o arquivo, o comportamento anterior (um nível acima do nível de
início do perfil, `backlight_boot`, desce a ele). Um arquivo inválido (não é um inteiro de 0
a 100) é ignorado pelos dois, com uma linha no log (`brightness: ignoring the bad file`; a do
initramfs, com o prefixo `lume:`, vai para o log do kernel).

**Antes do initramfs.** O kernel acende a tela no nível do device tree
(`default-brightness-level`): no GA36, 7 de 10 (era o 8 de fábrica; do 7 para cima este GA36
pode mostrar a imagem quebrada, P-95); na árvore nativa do R36S, 80 de 160 (50%, o de fábrica,
sem mudança; as árvores convertidas dos fabricantes trazem o nível de cada uma).

Os campos `volume` e `brightness` do `settings.toml` eram gravados pelas Configurações e lidos
por ninguém; saíram (um arquivo antigo com eles continua carregando, os campos são ignorados).

## Arquivos do launcher no cartão

| Arquivo | Conteúdo |
|---|---|
| `ROMS/system/lume/settings.toml` | idioma, tema e as opções de Tela (o volume e o brilho não ficam aqui: ver "Volume por saída" e "Brilho salvo") |
| `ROMS/system/display/brightness` | o brilho salvo (ver "Brilho salvo") |
| `ROMS/system/network/` | as redes Wi-Fi salvas e o estado do rádio (ver "Pedidos de Wi-Fi") |
| `ROMS/system/bluetooth/` | os pareamentos do Bluetooth, o estado ligado/desligado e o último fone (ver "Pedidos de Bluetooth") |
| `ROMS/system/random/` | do sistema, não do launcher: a semente dos números aleatórios do kernel, trocada a cada boot (ver `docs/LOGS.md`, "Tempos do boot"; apagar é seguro) |
| `ROMS/system/lume/themes/` | seus temas (`<id>/theme.toml`) e logos dos consoles (`<id>/icons/<sistema>.png`); o `LEIA-ME.txt` da pasta explica o formato |
| `ROMS/system/lume/systems/<id>.toml` | opções do console (o controle e o perfil de botões, `pad` e `profile`: [`CATALOG.md`](CATALOG.md), "Controles e perfis de botões") |
| `ROMS/system/lume/games/<id>.toml` | opções de cada jogo (só o que difere) |
| `ROMS/system/lume/states/<id>.toml` | core que gravou cada slot de save state |
| `ROMS/system/lume/cache/` | índice e miniaturas, também as das [Fotos](#fotos) em `cache/shots/` (apagar é seguro: o próximo scan, ou a próxima visita às Fotos, refaz) |
| `ROMS/screenshots/` | as fotos do Fn+Y (ver [Fotos](#fotos)) |
| `ROMS/system/lume/step-times` | quanto cada etapa das telas de carregamento costuma levar neste console, aprendido (ver "Protocolo do progresso"; apagar volta aos tempos de fábrica) |

Apagar `ROMS/system/lume/` volta o launcher ao padrão de fábrica; jogos, saves e states
continuam.

Os canais em RAM entre o launcher e os serviços do sistema (as pastas de pedidos e as FIFOs das seções a seguir, o
estado de energia, o progresso, o `launch` e o `state` do launcher) estão inventariados em
[`SERVICOS.md`](SERVICOS.md).

### Pastas de cada cartão (change `second-card`, D1 e D19; caminhos congelados)

O cartão 1 fica em `/storage` (`LUME_STORAGE`) e o cartão 2 em `/storage2` (`LUME_STORAGE2`; uma variável não move o
outro). A partir da raiz, os caminhos são os mesmos nos dois. No código, `paths::Root::of(Card)` dá os do console e
`Root::at(Card, pasta)` os de outra árvore; nenhum programa monta estes caminhos à mão.

| `Root` | Caminho a partir da raiz | Conteúdo |
|---|---|---|
| `roms()`, `rom(sistema, caminho)` | `roms/` | jogos, capas e `gamelist.xml` |
| `saves()`, `states()`, `bios()` | `saves/`, `states/`, `bios/` | |
| `lume()` | `system/lume/` | |
| `game_options()` | `system/lume/games/` | opções de cada jogo |
| `state_cores()` | `system/lume/states/` | core que gravou cada state |
| `keys()` | `system/lume/keys/` | teclas de cada jogo do MSX e do ColecoVision |
| `power_conf()` | `system/lume/power.conf` | Overclock e Desempenho de cada jogo (no cartão 2 só essas linhas valem) |
| `cache()` | `system/lume/cache/` | índice e miniaturas |
| `journal()` | `system/lume/work-journal` | diário da cópia em andamento, no cartão de destino (D9) |
| | `system/lume/work/`, `system/lume/work-origin` | os arquivos da cópia antes da conferência, e o número do trabalho no cartão de origem; somem no fim ou na recuperação |
| | `system/lume/codes/` | código do disco de cada jogo do PSP e do Saturn (R36S), que dá nome ao save e aos states |
| `retroarch_config()`, `retroarch_remaps()` | `system/retroarch/config/`, `system/retroarch/config/remaps/` | opções dos cores e mapeamentos (no cartão 1 o RetroArch usa a cópia em RAM do `lume-persist`) |
| `mark()` | `.lume-card` | identidade, só no cartão 2 ([`SERVICOS.md`](SERVICOS.md), 9.2) |

Do `system/` do cartão 2, só o que está na tabela é lido ou gravado. O cartão 2 só pode ser usado com `slot2 ready` no
`state` do `lume-card`: a pasta `/storage2` pode existir sem ele, e gravar ali encheria a RAM.

### Referência de jogo com o cartão (change `second-card`, D4; formato congelado)

Um jogo é o cartão, o sistema e o caminho dentro da pasta do sistema (`lume-core` `gameid.rs`, `GameId` e `Card`).
Numa linha só:

```text
snes/Game X (USA).sfc
2:snes/sub/Game X (USA).sfc
```

- **Sem o prefixo vale o cartão 1.** `1:` é aceito na leitura e nunca é escrito.
- **Recusados:** cartão que não é `1` nem `2`; caminho vazio, absoluto, com caractere de controle ou com parte vazia,
  `.` ou `..`.
- **Ordem:** sistema, caminho sem diferença de maiúsculas, cartão. O mesmo jogo nos dois fica lado a lado, SD1 antes.

Nos arquivos `chave=valor`, o cartão é um campo próprio, **omitido no cartão 1**: com um cartão só, os arquivos são
iguais byte a byte aos de antes, e um arquivo antigo continua válido.

| Onde | Campo | Valor desconhecido |
|---|---|---|
| `launch` (o `lume-ui` escreve, o `lume-run` lê) | `card=2`, depois de `states=` | a abertura é recusada, com a linha no log |
| `state` do launcher (volta ao mesmo jogo) | `game_card=2`, depois de `game_path=` | o launcher volta à lista, sem focar um jogo |
| `lume-index --touch SISTEMA CAMINHO` (o `lume-run` chama) | `--card 2` logo depois do caminho | uso inválido, código 2 e nada gravado |

Um valor desconhecido **nunca** vira cartão 1: o jogo de mesmo nome no outro cartão tem outro save. Os Recentes não têm
arquivo próprio: vêm do `lastplayed` do `gamelist.xml` de cada cartão.

### Abrir um jogo do cartão 2 (change `second-card`, D5, D11 e D19)

**O save e os states ficam sempre no cartão do jogo.** O emulador e o core são os do console. A BIOS vem
do cartão 1 ou, quando só o 2 tem a que o jogo pede, do cartão 2, também para um jogo do cartão 1 (D17; `docs/CATALOG.md`).

| Programa | Como recebe as pastas do cartão 2 |
|---|---|
| RetroArch | `--lume-set savefile_directory=/storage2/saves` e `--lume-set savestate_directory=/storage2/states`; as configurações, na seção seguinte |
| PPSSPP e Saturn | `LUME_SAVES=/storage2/saves` |
| BIOS do cartão 2, em jogos dos dois cartões | RetroArch: `--lume-set system_directory=/storage2/bios`; Saturn: `LUME_BIOS=/storage2/bios` |
| LÖVE | `XDG_DATA_HOME=/storage2/saves/love`: os dados ficam em `/storage2/saves/love/love/<identidade do jogo>` |

A pasta do LÖVE fica dentro de `saves/` para o `savesync` a gravar logo e para ela ir junto numa cópia dos saves. No
cartão 1 nada muda, nem um argumento nem uma variável.

- **Antes de gravar ou abrir qualquer coisa**, o `lume-run` pega a trava `game` e confere `slot2 ready`
  ([`SERVICOS.md`](SERVICOS.md), 9.3). Ele também recusa um pedido em que o jogo, o save ou os states não estejam no
  cartão 2, e cria `saves/` e `states/` se o cartão não as tiver: sem a pasta, o RetroArch gravaria na dele.
- **A trava vale até nada do jogo usar o cartão:** os processos que ele deixou são encerrados, o cartão é
  sincronizado e o `lume-index --touch` acaba (até 10 s). Nenhum processo do jogo herda a trava.
- **O cartão saiu com o jogo aberto:** o jogo e tudo o que ele abriu são encerrados na hora, e nada é gravado em outro
  lugar.
- **O `lume-card` parou ou reiniciou com o jogo aberto:** o jogo segue, com um evento no log, e o `lume-run` passa a
  olhar o cartão a cada 3 s, só enquanto o serviço não responde. O cartão está lá se a montagem é a mesma (id e número
  do aparelho no `mountinfo`), o aparelho existe em `/sys/dev/block` e o primeiro bloco do arquivo do jogo é lido com
  `O_DIRECT`. Ler uma pasta provaria pouco: ela sai da memória muito depois de o cartão sair. A leitura roda num
  processo à parte e tem 10 s para responder. Sem um desses, vale o mesmo que o cartão ter saído. O serviço de volta
  com o mesmo `slot2-id` e `ready` encerra essa vigia; qualquer outra resposta encerra o jogo.
- **Ports só abrem do cartão 1** (sistema `ports`, runners `port` e `sh`): recusados no `lume-ui`, no `lume-run` e no
  `port-run` (saída 3), antes de criar qualquer coisa. Aviso: "Ports abrem do cartão 1. Copie este para lá".
- **Fotos (Fn+Y)** continuam no cartão 1, onde a tela Fotos as lê.

O motivo de uma recusa ou do fim do jogo chega ao launcher pelo `link-notice` ([`SERVICOS.md`](SERVICOS.md), 6).

### Configurações de um jogo do cartão 2 (change `second-card`, D19)

**Abrir ou configurar um jogo de um cartão nunca muda um arquivo do outro.** O que é do console (idioma, tela, opções
por sistema, `retroarch.cfg`, Wi-Fi, logs) fica no cartão 1.

| O que | Onde fica no cartão 2 | Como chega ao programa |
|---|---|---|
| emulador, aspecto e suavização do jogo | `system/lume/games/` | `Options::of_card`, no `lume-ui` |
| opções do core e mapeamentos | `system/retroarch/config/` e `remaps/` | `--lume-set rgui_config_directory=` e `input_remapping_directory=` |
| Overclock e Desempenho do jogo | `system/lume/power.conf` | palavras na mensagem `game` ([`LOGS.md`](LOGS.md), "Energia") |
| teclas do MSX e do ColecoVision | `system/lume/keys/` | `LUME_KEYS_DIR` e `LUME_KEYS_CARD_TABLE` |
| PPSSPP e Saturn | dentro de `saves/` | `LUME_SAVES` |

- **Primeira vez de um core no cartão 2** (não há pasta dele em `config/`): o script `frontends/retroarch` copia o que
  vale no cartão 1, as opções e o mapeamento do core e os da pasta do sistema. Os arquivos de um jogo do cartão 1 não
  são copiados. Depois cada cartão segue o seu caminho, e um arquivo do cartão 2 nunca é trocado por um do cartão 1.
- **Padrões de fábrica:** valem uma vez por cartão. O registro do cartão 2 é `config/.lume-applied`, ao lado das
  opções; o `factory-applied` de um cartão Lume no slot 2 não é tocado.
- **Gravação:** o script prepara tudo em RAM e grava no cartão com arquivo temporário e troca de nome. Com o cartão
  cheio ou só para leitura, o jogo abre com o que houver, e nada vai para outro lugar.
- **`retroarch.cfg` nunca guarda um caminho de `/storage2`:** os valores da partida voltam no fim, ou no próximo início
  se ela foi cortada. Uma linha com esse caminho que tenha sobrado é retirada em todo início.
- **PPSSPP e Saturn** começam no cartão 2 com as configurações de fábrica, não com as do cartão 1.
- **Overclock:** o cartão 2 só pode **desligar**. A linha do jogo mostra Padrão e Desligado; para um jogo do cartão 2 ter
  overclock, ele precisa estar ligado no console ou no sistema. Assim um cartão trazido de outro console não sobe um
  clock que o usuário deste não permitiu. Um `on` que já esteja no arquivo aparece como Padrão e fica lá.
- **"Limpar opções dos jogos"** vale para a lista que está na tela: com o cartão 2 em uso, conta e limpa os dois; sem
  ele, só o cartão 1. Overclock e Desempenho não entram, como antes. A pergunta mostra a contagem de cada cartão e diz
  "nos dois cartões"; se o cartão 2 entra ou sai com ela aberta, ela fecha sem limpar. Saves e states não mudam.
- **Emuladores, cores e `runners.d` do cartão 2 não são lidos.** Uma escolha que cite um emulador que o console não tem
  fica no arquivo, e o jogo abre com o padrão.
- **Partida entre consoles:** as opções oferecidas e aplicadas são as do cartão do jogo.

### Índice dos dois cartões (change `second-card`, D3)

Cada cartão tem o seu índice e as suas miniaturas, em `system/lume/cache/` dele, feitos do `gamelist.xml` dele. Com um
cartão só, arquivos, ordem e saída são os mesmos de antes.

| Comando | Efeito |
|---|---|
| `lume-index [--card 1]` | o cartão 1, como sempre |
| `lume-index --card 2` | só o cartão 2 |
| `lume-index --card all` | o cartão 1 e, se estiver pronto, o 2 ("Atualizar as listas de jogos") |
| `lume-index --touch SISTEMA CAMINHO [--card 2] --code CÓDIGO --code-slots N` | o nome que o emulador de fora do RetroArch dá aos arquivos do jogo, em `system/lume/codes/` do cartão do jogo |
| `lume-index --touch SISTEMA CAMINHO [--card 2]`, `--favorite SISTEMA CAMINHO [--card 2] on\|off` | a última vez jogado e o favorito, no `gamelist.xml` do cartão do jogo |

- **Cartão 2 que não está `ready`:** erro, e nada é gravado em lugar nenhum. O estado, o `slot2-id` e o ponto de montagem
  são conferidos de novo antes de cada gravação: se o cartão sai no meio, o scan para, o índice anterior continua valendo
  e o cartão 1 não é tocado. Um erro de leitura num sistema mantém o índice anterior daquele sistema.
- **Quem inicia:** o `lume-card` roda `/usr/libexec/lume/index-card2 scan` depois de publicar `slot2 ready`, e
  `/usr/libexec/lume/index-card2 stop` antes de desmontar. O scan roda em segundo plano, como `game`, na menor
  prioridade, e fora do caminho do boot.
- **Como o launcher fica sabendo:** por `inotify` no `state` do `lume-card` (em RAM) e, com o cartão pronto, no `GEN` do
  índice dele. O cartão não é consultado de tempos em tempos, e o launcher não deixa arquivo dele aberto: o índice é lido
  para a memória e cada miniatura é lida quando aparece.

**A lista única** (`lume_index::merge`): a ordem é a de sempre, pelo nome mostrado.

- **Repetido** é o mesmo nome de arquivo no mesmo sistema, nos dois cartões, sem diferença de maiúsculas. Se as
  subpastas são outras, o nome mostrado também tem de ser igual: um jogo mudado de pasta continua o mesmo, e dois jogos
  diferentes que guardam um `disc.cue` cada um na sua pasta não viram um só.
- A cópia do SD2 fica logo depois da do SD1, mesmo com outro nome no `gamelist.xml`. As duas aparecem.
- Um sistema que só o cartão 2 tem aparece, e some com ele. O menu aberto num jogo que saiu fecha.

**A marca SD1/SD2** (change `second-card`, D6): só num jogo repetido, nas duas cópias. Jogo de um cartão só, ou console
com um cartão só, não tem marca nenhuma. O texto é o mesmo nas três línguas.

| Onde | Como aparece |
|---|---|
| grade (sistema, Favoritos, Recentes e busca) | etiqueta "SD2" no canto da capa e "(SD2)" depois do nome em foco |
| menu do jogo, Configurações do jogo, Save states | "(SD2)" depois do título |
| voltar a uma cópia do save | "(SD2)" depois do nome, no texto da pergunta |
| partidas: convite, procura, fim e escolha do jogo | "(SD2)" depois do nome do jogo **deste** console; o nome que vai ao outro não leva marca |
| tela do jogo abrindo e telas do `lume-menu` | "(SD2)" depois do título, por `mark=` no `loading-game` |
| menu Fn durante o jogo | "(SD2)" depois do título, do `lume-run` ao `lume-menu` no 4º campo da linha do título |

- **O nome é cortado, a marca nunca** (`lume-ui` `src/marked.rs`). A repetição é calculada quando a lista é montada, não
  a cada quadro.
- **A busca não procura na marca:** "sd2" não acha nada por causa dela.
- **Fotos (Fn+Y)** não têm marca: o arquivo não diz de que cartão era o jogo.

**O cursor quando o cartão 2 entra ou sai:** fica no mesmo jogo e, com o cartão 1 em foco, na mesma linha da tela. Se o
jogo saiu, vai para a cópia dele no SD1, senão para o próximo jogo do cartão 1 na lista, senão para o anterior. Num
console que só o cartão 2 tinha, volta ao Dock, no console seguinte. Depois de um jogo do cartão 2, o launcher abre com
as listas do cartão 1 nesse vizinho (`near_system=` e `near_path=` no `state`, só para jogo do cartão 2) e vai ao jogo
quando o cartão 2 é lido.

**O painel Cartão e os avisos do cartão 2** (change `second-card`, D11, D15; `lume-ui` `src/app/slot2.rs`). Tudo vem do
`state` do `lume-card`; o launcher não supõe nada.

| `slot2` | Linha do painel | Ação |
|---|---|---|
| `ready` | "Livre no cartão 2", pelo `statvfs` de `/storage2`; "—" com `check-card2 fail` | Remover cartão 2 com segurança |
| `safe` | Pode tirar | Usar o cartão 2 de novo |
| `refused <motivo>` | o motivo, em vermelho, com a nota do que fazer | Usar de novo só para `busy`, `mounted`, `read`, `gone`, `write` e `other` |
| `failed <motivo>` | Incompleto | nenhuma além de formatar e instalar |
| `mounting`, `checking`, `ejecting`, `installing`, `formatting` | o que está fazendo | nenhuma |
| `absent`, `gone` | sem linha | nenhuma |

- **"Formatar cartão 2"** (D16) fica logo acima de "Instalar no cartão 2" e segue a mesma regra. A pergunta ("Formatar e apagar tudo" em
  cima, Cancelar embaixo com o foco) diz o tamanho, quantos jogos e quantos arquivos de save há nele, contados em até 1,5 s; sem `ready`, ou
  se a contagem não responde, diz que não deu para ler. O pedido é o `format-card2`, e a tela é a da tarefa `format2`. No fim, a linha
  mostra o espaço livre ou o motivo; a nota de que o cartão pode ficar sem leitura só sai com `slot2 failed`.
- **As perguntas que apagam o cartão 2** (formatar e instalar) fecham sozinhas se o cartão ou o estado dele muda: o "Sim" vale
  só para o cartão que estava lá quando a pergunta abriu.
- **"Instalar no cartão 2"** aparece com um cartão no slot, menos enquanto ele é trabalhado e com `samecid`, `system` ou `notsd`.
- **"Já pode tirar o cartão 2"** só com `slot2 safe`. Não há tempo limite nem resposta presumida.
- **Avisos** (4 s): posto (com quantos jogos; sem jogos, espera até 10 s pela primeira varredura), verificando, não lido,
  retirado, pode tirar, remoção ou uso recusado, e o do reparo (10 s). No boot, um cartão que já estava no slot não é
  avisado como posto. O último estado visto fica em `/run/user/1000/lume/card2-seen`, para o que mudou durante um jogo
  ser avisado na volta.
- **Reparo** (`slot2-repair`): quantos arquivos sumiram ou mudaram e a pasta `recovery/...` do cartão 1, ou que não há
  cópia; fica na nota do painel enquanto o serviço o publica.
- **Jogo fechado ou não aberto** (`link-notice`): `card2_out` (com `refused` no `state`, diz que o cartão falhou na
  leitura), `card2_port` e `card2_not_ready`.
- **Último save em risco:** `card2_not_saved` (a gravação final deu erro) avisa na hora que o último save pode não ter sido
  gravado. `card2_closed`, deixado por todo jogo do cartão 2 que fecha, não mostra nada: só se o cartão virar `refused read`
  no minuto seguinte sai o mesmo aviso. Um jogo que caiu com o cartão bom não avisa.
  `slot2-unsaved` novo, que o `lume-run` ainda não disse sobre o jogo: o último save pode não ter sido gravado, e o jogador grava
  de novo (`s2_doubtSave`); com `full`, o cartão está cheio (`s2_fullSave`).
- **Exame:** abrir o item Cartão com `slot2 ready` pede `check-card2`, no máximo uma vez por minuto
  ([`SERVICOS.md`](SERVICOS.md), 9.1).
- **Cartão que volta sozinho** (`gone`, `mounting`, `ready`, como depois de um sono em que outro aparelho gravou nele):
  "retirado" não fica na tela depois que ele volta. O aviso dá lugar ao de posto; o do jogo fechado passa a dizer que o
  slot 2 está em uso de novo e que vale o último save gravado no cartão do jogo. Nenhuma chave diz que houve um sono.
- **Convite de um jogo que está nos dois cartões:** abre a cópia do SD1, e o convite já mostra o nome deste console com
  "(SD1)". Por cima de um jogo aberto (`lume-run`) também, quando o nome é o mesmo da lista: o launcher deixa os nomes repetidos no
  `loading-game` ao abrir um jogo, e nenhum cartão é lido durante o jogo. Só a cópia do SD2 abre quando só ela tem o código do jogo do convite, ou só ela se liga.

## Pedidos de manutenção do cartão (interface congelada)

O launcher pede o trabalho ao serviço `lume-card` com uma linha na FIFO `/run/lume/card/cmd` (o contrato da
`lume-integration`, tarefa 3.4: nunca espera e nunca cria a FIFO; sem o serviço a resposta é "service not running"
na hora) e o serviço responde nas chaves de `/run/lume/card/state`. O módulo `lume-core::cardreq` lê e
escreve tudo isto; nenhum outro programa deve montar esses caminhos à mão. Descrição completa e exemplo do
estado em [`SERVICOS.md`](SERVICOS.md), seção 9.

| Pedido (uma linha) | Efeito | Resultado (chave do `state`) |
|---|---|---|
| `trim` | `fstrim -v /storage`; um pedido com outro em andamento é descartado, com um evento | `trim`, e `ROMS/system/card/last-trim` com o boot |
| `plan-expand` | calcula quanto a `ROMS` pode crescer (só lê; a partição crua só abre para o root) | `plan`: `all <bytes>`, `part <bytes>`, `none 0` ou `fail <motivo>` |
| `build-card2` | formata o cartão do slot 2 e instala nele o Lume (20.2, abaixo), em segundo plano; um pedido com outro em andamento é descartado | `card2`: `running`, `ok <bytes da ROMS nova>` ou `fail <código>` |
| `format-card2` | apaga o cartão do slot 2 e o deixa vazio, só para jogos, já em uso (`second-card` D16); um pedido com outro em andamento é descartado | `format-card2`: `running`, `ok <bytes do cartão>` ou `fail <código>` |

Uma linha com outro verbo (ou com argumento) é recusada e registrada. O `check-next-boot` **não é** pedido do
serviço: o launcher grava o marcador `ROMS/system/card/check-next-boot` direto no cartão, antes do reinício, e o
initramfs o lê (abaixo).

Os pedidos `eject-card2` e `mount-card2`, os estados do cartão 2 e os motivos de recusa estão em
[`SERVICOS.md`](SERVICOS.md), 9.1. O que o `format-card2` faz no cartão também está lá.

As chaves `trim` e `card2` do `state` têm uma linha, em um destes formatos:

| Conteúdo | Significado |
|---|---|
| `running` | o trabalho está em andamento |
| `ok <bytes>` | concluído; `<bytes>` liberados pelo TRIM (decimal), ou os da `ROMS` nova do cartão 2 |
| `fail <motivo>` | falhou; o motivo é texto de uma linha |

Conteúdo fora desses formatos é ignorado (como se não houvesse a chave). O `ok` sem tamanho só aparece nos
resultados do initramfs no cartão (abaixo).

Arquivos no cartão (`ROMS/system/card/`), cada um com o **número do boot em texto decimal**
(sem data, o console não tem relógio):

| Arquivo | Conteúdo |
|---|---|
| `last-trim` | boot do último TRIM concluído |
| `last-check` | boot que consumiu o último pedido de verificação |
| `check-next-boot` | pedido de otimização completa (boot que o fez); o initramfs só testa se o arquivo existe e o apaga ao atendê-lo |
| `last-trim-result` | resultado do último TRIM do boot, no formato do `status` (`ok <bytes>`, `ok` ou `fail <motivo>`) |
| `last-boot-check` | resultado da conferência da `BOOT` feita pela mesma otimização (15.12): `ok <bytes recuperados>` (`ok 0`: nada a reparar) ou `fail <motivo>` |
| `expand-next-boot` | pedido de expansão da `ROMS` (boot que o fez), gravado pelo launcher; o initramfs o apaga ao atendê-lo |
| `last-expand` | boot da última expansão pedida, com ou sem sucesso |
| `last-expand-result` | `ok <bytes ganhos>` ou `fail <motivo>` |

Arquivo ausente ou com conteúdo inválido vale "nunca". Os caminhos seguem `LUME_RUN` (padrão
`/run/lume`) e `LUME_STORAGE` (padrão `/storage`), movíveis nos testes.

**"Otimizar agora" (change `launcher-adjustments`, 15.4, opção (c) do usuário):** o painel
Cartão do `lume-ui` pede confirmação ("Reiniciar e otimizar" em cima, Cancelar embaixo com o
foco), grava ele mesmo o `check-next-boot` na `ROMS` (com o boot atual, de `ROMS/logs/.boot`;
sem passar pelo serviço, para não correr contra o reinício) e reinicia (código 66). No boot
seguinte o initramfs desmonta a `ROMS`, verifica (`fsck.exfat -p`), monta de novo, roda o TRIM
(`fstrim -v`) e grava `last-check`, `last-trim` (só com sucesso) e `last-trim-result`; o painel
mostra esse resultado numa linha própria. Se o pedido não puder ser gravado, o console não
reinicia e avisa ("Não foi possível gravar no cartão"). O painel não tem mais "Verificar no
próximo boot" nem roda TRIM com o sistema no ar; os verbos `trim` e `check-next-boot` do
serviço continuam para uso manual. O painel mostra ainda o espaço sem uso depois da `ROMS`
(sysfs: tamanho do disco menos o fim da partição, acima de 256 MiB).

**A partição do sistema na mesma otimização (change `launcher-adjustments`, 15.12, decisão do
usuário de 2026-12-21: sem linha nova no painel):** com a `BOOT` montada, os slots ficam abertos
por loop e ela não pode ser conferida; um `push` trocado por outro mais antigo ou um corte de
energia deixam clusters perdidos nela (o `df` passa do `du`). Por isso o mesmo pedido
`check-next-boot` confere a `BOOT` (partição 1, FAT) antes da `ROMS`, no início do boot
(`boot_request` em `initramfs/lib/storage.sh`): desmonta a `BOOT` (montada só leitura e ainda sem
nenhum arquivo aberto), roda o `fsck.fat -a` estático do `lume-initramfs-static` (dosfstools do
Alpine estável) e o `fsck.fat -n` para saber se ficou limpa. O `-a` devolve os clusters perdidos em
arquivos `FSCKnnnn.REC` na raiz (no modo automático ele não sabe só liberá-los); a `BOOT` é montada
para leitura e escrita só para apagá-los, e o tamanho deles é o espaço recuperado. Depois volta a
ser montada só leitura e o boot segue. O resultado vai em `last-boot-check`; o pedido continua lá
até o fim do `roms_request`, então um corte de energia no meio termina no boot seguinte (o volume
já limpo, e os `FSCK*.REC` que sobraram apagados e contados). Uma falha (erros que o `fsck.fat` não
corrige, `BOOT` que não desmonta ou não monta para escrita) deixa a `BOOT` como estava ou como o
`fsck.fat` a deixou, e é informada. O painel mostra o resultado, só com o valor, no lugar da linha
"Última verificação" (do mesmo boot da otimização): "Sistema: +298 MB recuperados", "Partição do
sistema sem erros" ou, em vermelho, "Partição do sistema não reparada". Cartões otimizados antes
continuam com "Última verificação". O `lume push` sugere essa otimização quando acha clusters
perdidos na `BOOT`, no lugar do leitor de cartão do PC.

**"Expandir até o fim do cartão" (change `launcher-adjustments`, 15.11):** com espaço sem uso, o
painel pergunta ao serviço (`plan-expand`) quanto a `ROMS` pode crescer **sem mover dados**. O exFAT
só cresce até onde as tabelas dele já têm folga, então o painel mostra um de três casos: cresce tudo,
cresce uma parte (com o valor e o caminho pelo PC para o resto) ou só o caminho pelo PC, sem a ação.
Confirmado, o launcher grava `expand-next-boot` e reinicia. No boot seguinte o initramfs, com a
`ROMS` e a `BOOT` desmontadas:
1. verifica a `ROMS` e recusa um volume com erros;
2. aumenta a partição 2 só até onde o exFAT vai usar (mesmo início e mesmo tipo);
3. cresce o exFAT com o `lume-exfatgrow`, que guarda antes cada setor que muda;
4. verifica de novo. Se algo falhar, devolve os setores e a tabela como estavam, byte a byte.

Um corte de energia no meio deixa o pedido no cartão, e o boot seguinte verifica o volume e termina.
É a única situação em que o console muda uma partição do cartão do sistema. Testes:
`tests/initramfs/test_expand.sh`.

**"Instalar no cartão 2" (change `launcher-adjustments`, 20.2; decisão do usuário de 2026-12-21:
"quero que formate o cartão e construa o cartão com o lumeos e expanda a partição de rom até o
fim"):** a última linha do painel, só com um cartão SD no slot 2 (`mmcblk1` nos dois consoles,
P-119) sem nenhuma partição montada fora de `/storage2`, com o tamanho dele. Confirmado ("Formatar e instalar" em cima,
Cancelar embaixo com o foco; a pergunta avisa que tudo no cartão 2 será apagado), o launcher tira o
resultado anterior do painel e manda a linha `build-card2` à FIFO do serviço, sem reiniciar. O serviço
põe `card2 running` no `state` na hora (o resultado antigo some) e roda o `slot2` como root, desligado do laço que lê
a FIFO: ele confere as recusas, pega as três travas de uso, desmonta o cartão 2, roda o `/usr/libexec/lume/card2` e no fim
monta a `ROMS` nova como cartão 2 (`second-card`, D14). Um de cada vez
(`/run/lume/card2.pid`). A tela de tarefa demorada (tarefa `card2`, 4 etapas) cobre o launcher até o
fim; nesse tempo o `lume-sleep` recusa a suspensão ("card 2 being written"). Quando a tela sai, o
painel lê a chave `card2` do `state`: "✓ 29,7 GB para os jogos" (a `ROMS` nova) ou o motivo em vermelho, e a
nota da linha em foco diz que o cartão 2 já dá boot no slot 1 dos dois consoles, ou que nada mudou no
cartão do sistema.

O que o `card2` faz, sem copiar jogos, saves nem configurações (o cartão é montado do zero):
1. **área de boot:** zera o setor 0 do cartão 2 e copia do cartão do sistema todos os setores antes
   da `BOOT` (as cadeias dos dois consoles, iguais em todo cartão do Lume), menos a imagem de boot do
   GA36 no setor 172032: ela é montada com o `ga36/zImage` e o device tree da própria `BOOT`
   (`ga36img.sh`, `second-card` D24), porque um `push` no R36S deixa ali um kernel antigo. Grava a tabela: o código de boot e a `BOOT` iguais aos do
   sistema (mesmo início e tamanho, ativa), a `ROMS` do MiB seguinte até o fim do cartão (tipo 7,
   até o limite do MBR), partições 3 e 4 vazias, e a **assinatura do disco ainda 0**;
2. **`BOOT`:** `mkfs.vfat -n BOOT` (o do busybox), os setores ocultos iguais ao início da partição
   (no setor de boot e na cópia dele) e os arquivos do `/boot` em uso (montado só leitura): todos,
   menos os `*.new` e `*.old` que um `push` deixa (o `SLOTS.old` fica, é o recuo do boot) e os
   arquivos de slot que nem o `SLOTS` nem o `SLOTS.old` do console citam;
3. **`ROMS`:** `mkfs.exfat -L ROMS`, vazia. As pastas e a configuração de fábrica ficam para o
   primeiro boot do cartão, como num cartão gravado só com a imagem;
4. **conferência**, lendo de volta com os buffers do kernel descartados: a área de boot contra a do
   sistema, a tabela, cada arquivo da `BOOT` contra o sha256 da origem e os slots contra o `SLOTS`
   deles, e o `fsck.exfat -n` da `ROMS`. Só então grava a **assinatura do cartão do sistema**
   (`4c554d32`, a que os kernels procuram em `root=PARTUUID=<assinatura>-01`) e relê o setor 0.

O cartão pronto tem a mesma assinatura do cartão do sistema, porque é ela que faz o initramfs achar o
disco de boot (`find_disk`). No slot 2, com o cartão do sistema no slot 1, ele nunca é escolhido: o
`find_disk` prefere o `mmcblk0` (P-119). Um cartão que parou no meio fica com a assinatura 0 e não é
um cartão do Lume para o initramfs.

Recusa, sem gravar nada: sem cartão no slot 2 (`nocard`), um dispositivo que não é SD (`notsd`, um
eMMC também seria um `mmcblk`), o próprio cartão do sistema (`system`: o disco da `/boot` ou da
`/storage`), um cartão com o mesmo CID do sistema (`samecid`) ou com o CID ilegível (`read`), com partição montada fora
de `/storage2` (`mounted`), em uso (`game`, `copy`, `pc` ou `busy`), trocado entre o pedido e a primeira gravação (`gone`), menor que a área de boot e a `BOOT` do
sistema mais 64 MiB de `ROMS` (`small`), e uma `/boot` que não é a partição 1 do cartão do sistema,
está montada para escrita (um `push` em andamento), não tem o kernel ou o device tree do GA36, ou cujo cartão não tem
tabela válida (`source`).
Uma falha ao gravar (`write`) ou na conferência (`verify`) só mexe no cartão 2. O cartão do sistema
só é lido: toda escrita vai para o cartão do slot 2, que o `s2_identify` (`slot2.sh`) confere pelo que está montado e
pelo CID, nunca só pelo nome. Eventos `card OK|FAIL card2: ...` (`docs/LOGS.md`).
Testes: `tests/card/test_card2.sh` (cartões em arquivo, sem loop) e os do `lume-ui`
(`card2_*` em `lume/lume-ui/tests/ui.rs`).

## Pedido de acerto da hora (interface congelada, change `launcher-adjustments`, 3.2)

O `lume-ui` roda como `game` e não pode mudar a hora. O acerto à mão das Configurações vira um
pedido ao serviço `lume-clock` (root), que depois do `restore` fica lendo a FIFO
`/run/lume/clock/cmd`, parado no kernel (sem laço, sem CPU parado; depois do `frontend`, nada no caminho do
boot). É o contrato da `lume-integration` (tarefa 3.4; ver [`SERVICOS.md`](SERVICOS.md), seção 10). O módulo
`lume-core::clock` lê e escreve tudo isto (`request_clock_set(epoch)`, `read_status(epoch)`,
`clock_was_set()`); nenhum outro programa deve montar esses caminhos à mão.

- **Pasta:** `/run/lume/clock/`, `root` e modo `0755` (todos leem o `state`); a FIFO `cmd` é `root:game`
  `0620`: só o root e o grupo `game` escrevem nela. O serviço cria a pasta ao subir e a apaga ao parar; sem a
  FIFO, o `request_clock_set` falha com `NotFound` na hora (não há quem atenda) e nada é criado.
- **Pedido:** uma linha na FIFO, `set <epoch>`: a hora em segundos desde 1970 (UTC), em decimal. O `lume-ui` não
  espera na FIFO nem a cria.
- **Conferência (pelo serviço):** é recusado se não for só dígitos, se passar de 2100-01-01 (ou de 11 dígitos) ou
  se for anterior à data do build da imagem. Como o pedido não é mais um arquivo, as checagens de arquivo (link,
  dono, tamanho, mais de uma linha) e a pasta `clock-work/` deixaram de existir: o formato do contrato já é uma
  linha só, e só o root e o grupo `game` escrevem na FIFO. Pedido aceito: `lume-clock set <epoch> manual` (hora do
  sistema, RTC, `ROMS/system/clock` e a marca abaixo). O serviço atende um pedido por vez. Outro verbo é recusado
  e registrado.
- **Resposta:** a chave `result` de `/run/lume/clock/state`, que nomeia o pedido que responde:

| Conteúdo | Significado |
|---|---|
| `<epoch> ok` | hora acertada |
| `<epoch> fail <motivo>` | recusado ou não acertado: `not an epoch`, `out of range`, `before the build date`, `could not set the time`; `-` no lugar da época para uma palavra que não era época |

- **Marca "hora acertada por uma fonte real":** `ROMS/system/clock-set`
  (`/storage/system/clock-set`), uma linha `<fonte> <epoch>`: a fonte (`pc` no `lume push` e no
  `lume dev`, `ntp` pela rede, `manual` pelas Configurações) e a hora que ela acertou. Gravada
  pelo `lume-clock` (atômica) a cada acerto por uma fonte real; apagada quando o `restore` só
  tem a data do build (nada real guardado). O `lume-ui` mostra o relógio só com a marca válida
  (`clock_was_set()`); arquivo ausente ou com outro conteúdo vale "nunca acertada".
- **Marca "o console perdeu a hora":** `ROMS/system/clock-lost`, vazia. Gravada pelo `lume-clock restore`
  quando nem o RTC nem o sistema chegam à hora já gravada no cartão (a bateria acabou); apagada por toda
  fonte real. Um sistema com `needs_clock` no catálogo só abre com a `clock-set` e sem esta
  (`clock_is_right_at()`); senão o launcher mostra "O relógio está errado" (`tamagotchi-core` D4).

Os caminhos seguem `LUME_RUN` (padrão `/run/lume`) e `LUME_STORAGE` (padrão `/storage`).
Eventos na categoria `clock` (ver `docs/LOGS.md`).

## Pedidos de Wi-Fi (interface congelada, change `launcher-adjustments`, 6.2)

O NetworkManager aceita ordens do usuário `game` (`auth-polkit=false`), mas a raiz do sistema
tem uma camada em RAM: uma rede salva pelo `nmcli` e o estado do rádio somem no reboot
(conferido no GA36 em 2026-11-30, perfil de teste criado como `game` e ausente depois do
reboot). Por isso o painel Wi-Fi fala com o serviço root `lume-netd`, que guarda as redes e o
rádio no cartão e atende verbos fixos. O módulo `lume-core::wifi` faz tudo isto (`Client`, que
implementa o trait `Wifi`, espelho do `Lume.system.wifi` do protótipo: `status`, `set_on`,
`saved`, `scan`, `connect`, `disconnect`, `forget`; e `Fake`, o backend simulado para os testes
de tela); nenhum outro programa deve montar esses arquivos à mão.

- **Serviço:** `lume-netd` (`/usr/libexec/lume/netd`), depois do `frontend`,
  nada no caminho do boot. Ao subir, recria os perfis a partir do cartão. O NetworkManager não está
  em nenhum runlevel (`emulator-code-tuning` 7.14): o `lume-netd` o inicia, com o `dbus`, quando há um
  adaptador (já posto ao ligar; plugado depois, pelo udev, `93-lume-wifi.rules`; ou visto por um
  pedido), sempre com os perfis e o rádio desligado já no lugar. Depois disso ele fica até desligar,
  mesmo sem o adaptador. O serviço então espera em `read` na FIFO `cmd` (sem laço, sem CPU
  parado). A autoconexão é a do próprio NetworkManager: com os perfis carregados, ele conecta
  sozinho quando o dongle aparece (perfis com `autoconnect=true`).
- **Pasta:** `/run/lume/net/` (a pasta de serviço do contrato, `docs/SERVICOS.md` seções 8 e 19, desde a
  `lume-integration` 3.3), `root:game` e modo `2750`, só com `state` e `cmd`; sem ela (ou sem a FIFO) o cliente
  devolve `NoService`. O serviço a apaga ao parar.
- **Pedido:** uma linha na FIFO `cmd` (`root:game` `0620`, o launcher só escreve nela), até 512 bytes:
  `<verbo> <chave>=<valor>... id=<n> by=<n>` (`id`: o número da resposta, de 1 a 20 dígitos, único por chamada;
  `by`: o segundo do `uptime` até o qual alguém espera, e o pedido pego depois dele não roda, como o arquivo
  retirado de antes):

| Palavra | Quando |
|---|---|
| `<verbo>` | sempre: `status`, `on`, `off`, `scan`, `connect`, `disconnect`, `forget`, `saved`; desde a 6.4, `import`, `wps`, `wps-status`, `wps-cancel`, `forget-all` |
| `ssid=<hex>` | `connect` e `forget`: os bytes do SSID em hexadecimal minúsculo (1 a 32 bytes) |
| `psk=<hex>` | só `connect`, opcional: os bytes da senha em hex (a senha: 8 a 63 caracteres ASCII imprimíveis ou 64 dígitos hex; em hex para um espaço na ponta chegar inteiro) |

- **Conferência (pelo serviço):** a linha é dividida só com comandos internos do shell (a senha nunca chega a
  um processo); é recusada se passar de 512 bytes, se tiver palavra sem `=`, chave desconhecida ou repetida,
  `id` ou `by` que não é número, verbo desconhecido, campo que o verbo não leva, SSID fora do formato ou senha fora
  da regra. O SSID em hexadecimal nunca chega ao shell como texto livre. Como a FIFO só o root lê, não há mais
  arquivo do `game` para conferir (dono, link simbólico) nem senha em disco no caminho de ida.
- **Resposta:** no `state` da pasta (`version 1`), as linhas `reply <id> ok` ou `reply <id> fail <motivo>` e
  `data <id> <linha>`; as seis mais novas ficam. O cliente (`reqstate`) lê o `state` até achá-la. As linhas de
  dados:

| Verbo | Linhas depois do `ok` |
|---|---|
| `status` | `radio on\|off`, `device <interface>` (ou `device -` sem dongle), `state connected\|connecting\|disconnected\|unavailable\|...`, e conectado: `ssid <hex>`, `ip <endereço>` |
| `scan` | `net <sinal 0-100> <cadeado 0\|1> <em uso 0\|1> <hex>`, uma por ponto de acesso (o cliente junta o mesmo SSID e ordena pelo sinal); redes ocultas ficam de fora |
| `saved` | `saved <hex>`, uma por rede salva |
| `import` | `added <hex>` por rede salva do cartão; `bad <password\|name> <nome do arquivo em hex>` por arquivo recusado (fica no cartão); `connected <hex>` (a primeira importada em alcance, mesmo trocando a conectada) ou `failed <hex> <auth\|range\|timeout\|error>` por tentativa (no máximo 2; a rede continua salva) |
| `wps` | nenhuma: responde na hora e o trabalho segue em segundo plano (um segundo `wps` com um rodando também é `ok`) |
| `wps-status` | `wps idle`, `wps running <segundos restantes>`, `wps ok <hex> <conectou 0\|1>` ou `wps fail <timeout\|refused\|cancelled\|error>` |
| `forget-all` | `forgot <n>`: as redes que o cartão tinha |
| `on`, `off`, `connect`, `disconnect`, `forget`, `wps-cancel` | nenhuma |

| Motivo do `fail` | Significado |
|---|---|
| `auth` | senha errada; nada é salvo, e a senha antiga de uma rede já salva volta |
| `range` | rede fora do alcance; nada é salvo |
| `timeout` | o NetworkManager desistiu (30 s) |
| `nodevice` | sem dongle Wi-Fi |
| `not connected` | `disconnect` sem conexão |
| `networkmanager down` | o NetworkManager não respondeu |
| os da conferência | `too large`, `bad line`, `bad id`, `bad by`, `unknown field`, `field twice`, `unknown verb`, `unexpected field`, `bad ssid`, `bad password`; e `expired` (o `by` passou) |

- **A senha:** só dentro do pedido `0600`. O serviço a lê com o `read` do shell e a grava com
  `printf` (embutidos, sem processo) no perfil do NetworkManager
  (`/etc/NetworkManager/system-connections/lume-wifi-<hex>.nmconnection`, root `0600`) e na
  cópia do cartão; o `nmcli` só recebe o nome do perfil. Nunca vai para argumento de processo
  nem para log; o `Secret` do cliente apaga os bytes ao ser descartado e não aparece no `Debug`.
- **No cartão:** `ROMS/system/network/<hex>.wifi`, com `ssid <hex>` e, se houver, `psk <senha>`
  (o mesmo formato do pedido), gravado só depois de a rede conectar; e
  `ROMS/system/network/radio` (`on` ou `off`). O cartão é exFAT: quem tem o cartão lê as senhas,
  como em qualquer portátil que guarda o Wi-Fi no cartão. Decisão do usuário (2026-12-01):
  aceito assim, sem embaralhar a senha nem criar uma partição Linux para ela. No boot o serviço recria cada perfil
  a partir desses campos conferidos, nunca copiando um arquivo do cartão para o `/etc`; arquivo
  fora do formato é ignorado e contado no log.
- **Tempo:** o serviço atende um pedido por vez; um `status` pedido durante um `connect` espera
  por ele. O cliente espera 10 s pelos verbos rápidos, 25 s pelo `scan`, 45 s pelo `connect` e
  80 s pelo `import`, retira o pedido que ainda não foi pego ao desistir, e o `lume-ui` faz as
  chamadas numa thread (`wifi::in_thread`, ou `wifi::wps_run` para o WPS inteiro), nunca no laço
  da tela.
- **Redes escritas no cartão (6.4, revisão da 6.1):** qualquer `*.txt` (até 8 KiB) em
  `ROMS/system/network/`, com linhas `chave = valor` ou `chave: valor`; chaves sem diferença de
  maiúsculas, em en, pt ou es (`name`/`ssid`/`network`/`nome`/`rede`/`nombre`/`red` para o nome;
  `password`/`pass`/`psk`/`key`/`senha`/`contraseña`/`contrasena`/`clave` para a senha); espaços
  nas pontas e um par de aspas tirados; UTF-8 com ou sem BOM; CRLF ou LF; linhas com `#`, sem
  `=`/`:` ou com outra chave ignoradas. Cada linha de nome começa uma rede; a senha vale para a
  rede de cima (a última vale; uma antes do primeiro nome vai para a primeira rede); sem senha =
  rede aberta. Nome de 1 a 32 bytes e senha pela regra do `valid_psk`; uma rede ruim recusa o
  arquivo inteiro, que fica no cartão. Um `.txt` sem linha de nome não é arquivo de rede e fica
  intocado. O arquivo bom vira `<hex>.wifi` e perfil, e é apagado do cartão. A mesma regra em Rust
  está em `wifi::parse_card_file` (o backend falso a usa). O `lume-ui` pede o `import` ao abrir o
  painel, depois de ligar o Wi-Fi e pela ação "Ler o cartão agora". O guia
  `/usr/share/lume/LEIA-ME-rede.txt` (en, pt, es, exemplos comentados com `#`) é copiado para
  `ROMS/system/network/LEIA-ME.txt` pelo serviço ao subir, quando falta.
- **WPS (6.4):** o NetworkManager só faz WPS enquanto pede a senha de uma rede escolhida a um
  agente de segredos, e o `wpa_supplicant` da imagem sobe pelo D-Bus só com `-u` (sem socket para
  o `wpa_cli`). Por isso o serviço fala com a API D-Bus do `wpa_supplicant` pelo `gdbus` (do
  `glib`, que vem com o NetworkManager): desconecta o dispositivo (sem autoconexão no meio),
  chama `WPS.Start` (`Role` `enrollee`, `Type` `pbc`) e lê o sinal `WPS.Credentials` do
  `gdbus monitor` por um FIFO com o `read` do shell (a chave nunca em argumento). `WPS.Event`
  `fail` ou `pbc-overlap` = `refused`; `m2d` só continua esperando; 120 s sem resposta =
  `timeout` (e `WPS.Cancel`). A rede obtida (aberta ou WPA/WPA2 pessoal; WEP e corporativa dão
  `error`) é salva como as outras e conectada pelo NetworkManager; a autoconexão do dispositivo
  volta no fim. **Falta a prova no aparelho** com um roteador que tenha WPS.
- **Esquecer todas (6.4):** `forget-all` apaga todos os perfis Wi-Fi do NetworkManager (os do
  serviço e qualquer outro, como um do menu do RetroArch), os arquivos de perfil e todos os
  `<hex>.wifi` do cartão; o arquivo `radio` fica.

Eventos na categoria `wifi` (ver `docs/LOGS.md`), sem senha e sem nome de rede.

## Pedidos de Bluetooth (interface congelada, change `launcher-adjustments`, 7.4)

O BlueZ guarda os pareamentos em `/var/lib/bluetooth`, na camada em RAM da raiz: eles sumiam no
reboot, como as redes Wi-Fi antes do `lume-netd`. O serviço root `lume-btd` guarda os
pareamentos no cartão, os repõe antes de o `bluetoothd` subir, reconecta o último fone e os
controles pareados, e atende verbos fixos, no mesmo molde do `lume-netd`. O módulo
`lume-core::bluetooth` faz tudo isto (`Client`, que implementa o trait `Bluetooth`: `status`,
`set_on`, `paired`, `scan`, `pair_first`, `pair`, `job`, `cancel`, `cancel_job`, `connect`,
`disconnect`, `forget`, `forget_all`, `reconnect`, `reconnect_status`; `wait_job`, que acompanha
um trabalho numa thread com tempo limite e cancelamento, e só cancela pelo `cancel_job` (o
trabalho que acompanha, nunca um mais novo que o substituiu); e `Fake`, o backend simulado para os testes de
tela da 7.3); nenhum outro programa deve montar esses arquivos à mão.

- **Serviço:** `lume-btd` (`/usr/libexec/lume/btd`), só nos consoles, depois do `frontend` e
  **antes do `bluetooth`**: o `start_pre` repõe os pareamentos do cartão em
  `/var/lib/bluetooth` (cópia de arquivos, sem esperar nada), e o `bluetoothd` sobe depois e os
  lê. Nada no caminho do boot. O `bluetooth` não está em nenhum runlevel (`emulator-code-tuning`
  7.14): havendo adaptador em `/sys/class/bluetooth`, o serviço o inicia, com o `dbus`, e espera
  que responda (sem dongle não inicia nem espera nada; um que não deu evento sobe no primeiro
  pedido). Depois disso ele fica até desligar. Em seguida o serviço aplica a energia guardada no cartão
  (desligado continua desligado) e, ligado, começa a reconexão. Um dongle plugado ou tirado com o
  console ligado chega pelo udev (`92-lume-bluetooth.rules`, `btd hotplug add|remove`, 7.5):
  plugado, faz o mesmo do início; tirado, para a busca, a reconexão e a saída do fone. O
  `bluetoothctl` nunca é chamado com o `--timeout` dele, que segura a resposta até o fim do
  prazo (só o `scan on` usa). Depois o serviço espera em `read` na FIFO `cmd`
  (sem laço, sem CPU parado).
- **Pasta:** `/run/lume/bt/` (a pasta de serviço do contrato, `docs/SERVICOS.md` seções 7 e 19, desde a
  `lume-integration` 3.3), `root:game` e modo `2750`, só com `state` e `cmd`; sem ela (ou sem a FIFO) o cliente
  devolve `NoService`. O serviço a apaga ao parar.
- **Pedido:** uma linha na FIFO `cmd` (`root:game` `0620`, o launcher só escreve nela), até 256 bytes:
  `<verbo> <chave>=<valor>... id=<n> by=<n>` (`id` de 1 a 20 dígitos: o número da resposta; `by`: o segundo do
  `uptime` até o qual alguém espera, e o pedido pego depois dele não roda, como o arquivo retirado de antes);
  conferido como no `lume-netd`:

| Palavra | Quando |
|---|---|
| `<verbo>` | sempre: `status`, `on`, `off`, `paired`, `scan`, `pair-first`, `pair`, `cancel`, `connect`, `disconnect`, `forget`, `forget-all`, `reconnect`, `save` |
| `mac=<endereço>` | `pair`, `connect`, `disconnect` e `forget`: `AA:BB:CC:DD:EE:FF`, hexadecimal maiúsculo |
| `kind=<tipo>` | só `pair-first`: `headset` (fone, headset ou caixa de som, A2DP) ou `controller` (controle ou joystick) |
| `job=<id>` | opcional, só `cancel`: o `id` do trabalho a parar (1 a 20 dígitos); um trabalho mais novo que o substituiu fica rodando |

- **Resposta:** no `state` da pasta (`version 1`), as linhas `reply <id> ok` ou `reply <id> fail <motivo>` e
  `data <id> <linha>`; as seis mais novas ficam. O cliente (`reqstate`) lê o `state` até achá-la.
  Os nomes dos aparelhos vão sempre em hexadecimal (até 64 bytes), nunca como texto livre.

| Verbo | Efeito e linhas depois do `ok` |
|---|---|
| `status` | `power on\|off`, `adapter <endereço>` (ou `adapter -` sem dongle) e, se houver, `headset <endereço>` (o último fone) |
| `on`, `off` | liga ou desliga o adaptador e grava no cartão; `on` começa a reconexão; `off` para o trabalho em andamento, a reconexão e a saída de som do fone (`lume-btaudio`) |
| `paired` | `dev <endereço> <tipo> <conectado 0\|1> <nome hex>`, um por aparelho pareado; `<tipo>` é `headset`, `controller` ou `other` |
| `scan` | começa a busca de 15 s (um trabalho): `job <id>` |
| `pair-first` | começa "parear o primeiro deste tipo" (um trabalho): `job <id>` |
| `pair` | começa parear, confiar e conectar um aparelho escolhido na lista (um trabalho): `job <id>` |
| `cancel` | para o trabalho em andamento e desfaz um pareamento pela metade; sem trabalho, a linha `idle`. Com `job=<id>`, só se o `job.id` do `state` ainda for desse trabalho (conferido e parado no mesmo pedido); senão nada para e vem a linha `other` |
| `connect`, `disconnect` | um aparelho pareado; conectar um fone desconecta o outro (uma saída de som por vez) e o torna o último fone |
| `forget` | tira o aparelho do BlueZ e do cartão |
| `forget-all` | tira todos os aparelhos do BlueZ e todos os pareamentos do cartão (de qualquer adaptador), e esquece o último fone |
| `reconnect` | começa a reconexão de novo |
| `save` | grava no cartão os pareamentos do BlueZ (os verbos acima já gravam sozinhos): `saved <n>` |

| Motivo do `fail` | Significado |
|---|---|
| `off` | o Bluetooth está desligado (`scan`, `pair-first`, `pair`, `reconnect`) |
| `noadapter` | sem dongle Bluetooth |
| `power failed` | o adaptador não mudou de estado |
| `not paired`, `not connected`, `still connected` | `connect` de aparelho não pareado ou que não conectou; `disconnect` que não desconectou |
| `card not written` | `forget` ou `save` sem conseguir gravar no cartão |
| os da conferência | `too large`, `bad line`, `bad id`, `bad by`, `unknown field`, `field twice`, `unknown verb`, `unexpected field`, `bad mac`, `bad kind`, `bad job`; e `expired` (o `by` passou) |

- **Trabalhos** (`scan`, `pair-first`, `pair`): um por vez (um novo cancela o anterior, como
  "Parear fone" para a busca do painel), num grupo de processos próprio, para que o `cancel`
  pare o `bluetoothctl` junto. O progresso fica no `state` (escrito inteiro e renomeado, `0640` do grupo `game`),
  nas linhas com prefixo `job.`:

| Linha | Conteúdo |
|---|---|
| `job.id <id>` | o `id` do pedido que começou o trabalho |
| `job.what <trabalho>` | `scan`, `pair-first headset`, `pair-first controller` ou `pair <endereço>` |
| `job.state <estado>` | `starting`, `searching`, `pairing`, `connecting`, e no fim `done`, `nothing` (15 s sem aparelho daquele tipo), `fail pair`, `fail connect` ou `cancelled` |
| `job.left <s>` | os segundos que faltam da busca, enquanto `searching` |
| `job.device <endereço> <tipo> <nome hex>` | o aparelho sendo pareado |
| `job.found <endereço> <tipo> <nome hex>` | (`scan`) um por aparelho achado e não pareado: fones primeiro, depois controles, depois o resto |

  "Parear o primeiro": descoberta de 15 s; a cada segundo o serviço olha os aparelhos que a
  descoberta viu (com RSSI desta descoberta) e que não estão pareados, e o primeiro **do tipo
  pedido** é escolhido; um do outro tipo é ignorado. O tipo vem do ícone que o BlueZ deriva da
  classe ou da aparência LE (`audio-*` fone, `input-gaming` controle), depois do UUID Audio Sink
  (`0000110b`), depois da própria classe do aparelho (classe maior 4 = áudio; classe maior 5
  com subclasse joystick ou gamepad = controle). Escolhido, a descoberta para (o BlueZ pareia
  melhor sem ela) e vêm `pair` (agente `NoInputNoOutput`), `trust` e `connect`; antes de um fone,
  o serviço sobe o `lume-btaudio` (e com ele o serviço `bluealsa`, o `bluealsad`, sem o qual o BlueZ não tem perfil A2DP
  para conectar). Se o pareamento ou a conexão falhar, ou se vier um `cancel` no meio, o
  aparelho é removido (`remove`): nada fica pareado pela metade.
- **Reconexão:** ao subir (com o Bluetooth ligado), a cada `on` e no `reconnect`: o último fone
  primeiro (um fone por vez), depois os controles pareados; quem já está conectado fica como
  está. O estado fica no `state` do serviço: uma linha `reconnect.device <endereço> <tipo>
  reconnecting|connected|failed` por aparelho (as linhas "Reconectando…" do painel; `failed`
  volta a linha a ficar sem estado) e `reconnect.state running|done`.
- **No cartão:** `ROMS/system/bluetooth/<adaptador>/<aparelho>/info`, o arquivo do BlueZ de cada
  aparelho pareado (com a chave do pareamento), com `_` no lugar de `:` nos nomes das pastas (o
  exFAT não aceita `:`), gravado depois de cada pareamento e esquecimento (só os arquivos que
  mudaram); e `ROMS/system/bluetooth/state`, com `power on|off` (gravado no `on`/`off`) e
  `headset <endereço>` (o último fone, gravado quando um fone conecta). Os pareamentos de outro adaptador (outro dongle) ficam no
  cartão até um "Esquecer todos". O cartão é exFAT: quem tem o cartão lê as chaves, como as
  senhas do Wi-Fi (mesma decisão do usuário de 2026-12-01). A reposição aceita só pastas com
  endereço válido, arquivos comuns (sem link) de até 16 KiB que tenham uma chave, e só as linhas
  na forma do BlueZ (`[Seção]` ou `Chave=valor`), em arquivos root `0600`; o resto é ignorado e
  contado no log.
- **Tempo:** o serviço atende um pedido por vez; os trabalhos e a reconexão correm em segundo
  plano, então o `cancel` é atendido na hora. O cliente espera 10 s pelos verbos rápidos e 30 s
  por `connect` e `forget-all`; o painel acompanha o trabalho lendo o `state` (um arquivo pequeno)
  ou com `wait_job` numa thread, nunca no laço da tela. O painel (7.3) chama `scan` ao abrir e
  depois de `set_on(true)` (a busca começa sozinha, recomendações 2 e 3 da 7.1).

Eventos na categoria `bluetooth` (ver `docs/LOGS.md`), sem chave, sem endereço e sem nome.

**O que só o aparelho prova (J1).** Os testes do PC usam um `bluetoothctl` falso
(`tests/net/test_btd.sh`) e o `Fake` do `lume-core`. Ficam para o aparelho: o `bluetoothctl`
do Alpine em modo de comando com `--timeout` (sai ao terminar `pair`, `connect`, `info`; `scan on`
mantém a descoberta até o tempo acabar ou o processo morrer) e o `--agent NoInputNoOutput`; o
`Icon` e o `RSSI` do `info` de um fone e de um controle reais; e a prova da tarefa: parear um
fone, reiniciar, e o fone voltar sozinho.

## Protocolo do progresso (para quem programa; formato congelado, `launcher-adjustments` 5.2)

As telas de carregamento (boot, jogo abrindo, jogo fechando, desligar e tarefas demoradas;
tarefa 5.1, P-100) leem o andamento de quem trabalha por um protocolo só. O código é o
`lume-core::progress` (Rust: formato, `Publisher`, `Reader`, a leitura do boot) e as funções
`progress`, `progress_end` e `progress_clear` do `lib.sh` (shell).

**Arquivo:** um por tarefa, `/run/lume/progress/<tarefa>` (tmpfs; segue `LUME_RUN`, e no shell
`PROGRESS_DIR`). Quem publica escreve o arquivo inteiro num temporário `.<tarefa>.tmp.<pid>` e o
renomeia por cima (`rename`): quem lê nunca vê meio arquivo. O temporário é criado só se não
existir (`O_EXCL` no Rust, `set -C` no shell), para nunca escrever através de um link deixado ali.
A pasta é criada pela sessão (`session`), do usuário `game`, no mesmo `mkdir` e no mesmo `chown`
que ela já fazia (nenhum processo novo antes do frontend). **Sem a pasta, quem publica não faz
nada** (ninguém lê): o `lume-run` nem pergunta nada ao RetroArch.

**Conteúdo:** linhas `chave=valor`, nesta ordem:

| Chave | Valor |
|---|---|
| `v` | `1` (quem lê ignora outra versão e fica com o último estado bom) |
| `state` | `run`, `done` ou `fail` |
| `bar` | `steps` (por etapas), `bytes` ou `indet` (indeterminada): a barra que a tela desenha |
| `step`, `total` | etapa atual (a partir de 1) e o número de etapas; `0` e `0` quando não há etapas |
| `text` **ou** `unit` | chave de tradução da etapa (`ld_e2`), ou de uma unidade contada (`unit=ld_part`: a tela mostra "Partição 2 de 3") |
| `title` | opcional: chave de tradução do título (`ld_tcard2`, `off1`) |
| `bytes`, `bytes_total` | só com `bar=bytes` |
| `expect` | opcional (tarefa 16.7): quanto a etapa atual costuma levar, em centésimos de segundo; sem ele, o padrão de fábrica da tarefa e da etapa. Um valor inválido vale como ausente |
| `t` | uptime da escrita em centésimos de segundo (`/proc/uptime`, o relógio de quem publica); numa barra por etapas, é quando a etapa atual começou |
| `pid` | quem publica: uma tarefa em `run` cujo processo sumiu morreu sem terminar (`Reader::orphan`) |

Textos são **só chaves de tradução** (`[a-z][a-z0-9_]*`, até 32 caracteres; a tela traduz),
nunca o nome de um jogo nem um caminho: quem publica recusa (Rust) e quem lê descarta o arquivo.
Chaves desconhecidas são ignoradas (campos novos não quebram leitores antigos; por isso o
`expect` entrou sem mudar o `v=1`). `done` é cheia.

**Avanço suave da barra por etapas (tarefa 16.7, decisão do usuário de 2026-12-14; revê a 16.6).**
Durante a etapa k de n a barra anda de (k−1)/n até perto de k/n, no ritmo que essa etapa costuma
levar, e só completa o pedaço dela quando a etapa termina: a barra cheia quer dizer que o que se
espera (o launcher, o jogo) entra na hora. O número continua sendo a etapa atual, `k/n`. A conta
(`Progress::fill_at(tarefa, agora)`, com `agora` = `progress::uptime_cs()`):

- `state=run`, `bar=steps`: ((k−1) + ease(x)) / n, com x = (agora − `t`) / esperado e
  ease(x) = 0,95 · (1 − e^(−2x)): 0,82 do pedaço da etapa no tempo esperado, 0,93 no dobro, nunca
  o pedaço inteiro. O esperado é o `expect`, ou sem ele o padrão de fábrica
  (`steptimes::default_cs(tarefa, etapa)`).
- `state=done`: cheia. `state=fail`: parada no número (k/n). `bar=bytes`: pelos bytes.
  `bar=indet`: sem preenchimento (o trecho que corre).

Todas as telas desenham assim (`loading::lines(p, lang, tarefa, agora)`; o `Progress::fraction`
da 16.6 saiu). Enquanto uma etapa corre, `Lines::moving` diz que a barra anda sozinha, e a tela a
redesenha a cada `loading::SMOOTH_FRAME` (100 ms, no máximo 10 quadros por segundo), mesmo sem o
arquivo mudar; em `done` ou `fail` ela é desenhada uma vez e para. A primeira etapa antes do
arquivo existir (`loading::first(tarefa, desde)`) corre desde o começo da tela. Como cada tela faz
isso está em "As telas de carregamento no sistema", abaixo.

**A tela só sai com a barra cheia (tarefa 16.9, decisão do usuário de 2026-12-14).** Quando a
espera termina, a barra corre do ponto em que está até o fim em `loading::FINISH_MS` (250 ms), em
linha reta (`loading::finish_fill`, `loading::Finish`), um quadro a cada `FINISH_FRAME` (40 ms), e
fica cheia na tela por `FULL_SHOWN` (20 ms, um quadro do painel) antes da tela seguinte. Quem
espera por ela nunca espera mais que `FINISH_WAIT` (300 ms), e não espera nada quando a tela de
antes não está lá (a `vm`, o console do R2, uma falha). Custo: 0,25 s a mais em cada troca,
aceito pelo usuário. Como cada troca faz:

| Troca | Quem segura a tela seguinte | Como |
|---|---|---|
| Boot: splash para o launcher | o `lume-ui`, antes do primeiro quadro | pede `finish` ao splash pelo socket abstrato `lume-splash` e só apresenta o primeiro quadro (onde o KMSDRM do SDL toma a tela) com a resposta `full`, ou com o socket fechado, ou em 300 ms; o quadro é desenhado enquanto isso |
| Abrir jogo | o `lume-menu --loading load` | põe a própria imagem também num plano overlay livre (XRGB8888), por cima do primário; os primeiros quadros do jogo caem no primário, embaixo dela (`Seen::Covered`), e a tela sai depois da barra cheia na tela; o framebuffer dela, removido na saída, leva o overlay junto |
| Fechar jogo | o `lume-ui`, antes do primeiro quadro | termina a tarefa `exit` (`done`) antes de desenhar e apresenta o quadro 270 ms depois (`FINISH_MS` + `FULL_SHOWN`); a tela de fim conta a corrida desde o `t` do `done` |
| Desligar e reiniciar | a `session` | `sleep 0.3` depois do `progress_end power done`, antes do `poweroff` ou do `reboot` |
| Esperas do launcher (tarefas demoradas, listas) | o próprio `lume-ui` | em `done`, a corrida desde o preenchimento desenhado; a tela sai no tique depois do quadro cheio |

Por que um socket no boot, e não o launcher desenhar o fim do splash: o splash é C com as letras
pré-desenhadas e o launcher desenha pelo SDL com outra fonte, então a última imagem mudaria; e o
splash não vê o `/run` da raiz nova (ele vive na raiz do initramfs, só com o `/dev` por um
descritor). O socket abstrato não tem arquivo nem permissão: o splash (root, initramfs) e o
launcher (usuário `game`, raiz nova) chegam nele. Sem ninguém escutando, o `connect` falha na hora.

**Tempos aprendidos (`ROMS/system/lume/step-times`, `lume-core::steptimes`).** Uma linha por
`<tarefa> <variante> <etapa> <centésimos>`; linhas com `#` e linhas ruins são puladas, e arquivo
ausente ou estragado quer dizer os tempos de fábrica. A variante é o que faz a mesma tarefa levar
outro tempo: em `load` e `exit`, os ids do runner e do core (`retroarch/snes9x`, `ppsspp/-`); em
`power`, a ação (`poweroff` ou `reboot`); `-` no resto. **Só ids, nunca o nome de um jogo nem um
caminho** (`steptimes::is_variant` recusa espaço, barra a mais e ponto no começo). O valor é uma
média móvel: a primeira medida vale inteira, depois novo = 0,7 · antigo + 0,3 · medido, limitado a
5..60000 (50 ms a 10 min). O arquivo é gravado inteiro e atômico, **uma vez por fim de tarefa** e
só quando ela termina `done` (gravar no cartão custa): quem publica mede cada etapa na memória e
grava no `end(Done)`; `fail`, ou um início de jogo abandonado depois do limite (`forget`), não
grava nada.

| Tarefa | Quem aprende | Quando grava |
|---|---|---|
| `load` | `lume-run`, variante `<runner>/<core>` | no primeiro quadro do jogo |
| `exit` | `lume-run` mede as etapas 1 e 2 e passa as medidas no `.exit.learn` (tmpfs, ao lado do arquivo); o `lume-ui` termina a tarefa no primeiro quadro dele (`Publisher::adopt`) e mede a 3 | no primeiro quadro do launcher |
| `power` | `session` (`progress_learn power poweroff` ou `reboot`) | no começo da etapa 3, com as etapas 1 e 2: a 3 deixa a `ROMS` só leitura, então ela nunca é medida e a tela usa o padrão |
| `boot` | o `lume-ui` (16.7, parte 3), pelos tempos das marcas no log do kernel e o primeiro quadro dele (`steptimes::learn_boot`) | uma vez por boot, no primeiro quadro do launcher, numa thread (fora do caminho do boot); só num boot limpo que o splash mostrou até o launcher (ver "A barra do boot") |

**Padrões de fábrica** (`steptimes::DEFAULTS`, em centésimos; uma etapa além da lista usa o último
valor, e uma tarefa sem lista usa 200):

| Tarefa | Etapas | De onde vem |
|---|---|---|
| `boot` | 250, 420, 1270, 400 | boot do GA36 de 2026-12-12 (tarefa 16.5): splash em ~1,5 s, `root:` em 4,0 s, `ROMS mounted at` em 8,2 s, `frontend started:` em 20,9 s, launcher uns 4 s depois |
| `load` | 230, 5, 320 | jogo no RetroArch aberto no GA36 em 2026-12-14 (log do frontend): `step 2 after 2307 ms`, `step 3 after 2357 ms`, `first frame after 5583 ms` |
| `exit` | 120, 30, 90 | o mesmo log: a tela de fim `ended after 2407 ms`; a divisão entre as etapas é estimada |
| `power` | 50, 150, 100 | estimativa (ainda sem medida); o console corrige no primeiro desligar |
| `index` | 50 (por unidade) | estimativa (a tela das listas, desenhada pelo próprio launcher) |

**Tarefas e quem publica:**

| Tarefa | Quem | Etapas |
|---|---|---|
| `boot` | ninguém escreve: ver abaixo | `ld_b1` sistema, `ld_b2` cartão, `ld_b3` serviços, `ld_b4` launcher |
| `load` | `lume-run`, a cada jogo | `ld_l1` no spawn. As etapas 2 e 3 vêm dos processos do runner no `/proc` (tarefa 16.4; o cgroup do jogo, ou o filho e os filhos dele): com core (RetroArch), `ld_l2` quando o `.so` do core (o argumento depois de `-L`) aparece no `/proc/<pid>/maps` e `ld_l3` quando o arquivo do jogo está aberto (`/proc/<pid>/fd`, ou mapeado); sem core (PPSSPP, ports, LÖVE), `ld_l2` com o arquivo do jogo aberto e `ld_l3` quando o processo abre a tela (`/dev/dri/card*`). Uma marca vista tarde conta pelas anteriores. `done` no primeiro quadro (`GET_STATUS` com `frames>=1`, patch 0004; `CONTENTLESS` e `frames=0` ainda contam como 2 e 3). Olha o `/proc` e pergunta a cada 50 ms, só enquanto o jogo abre e só o que falta; desiste em 60 s (`done`, linha `loading: no first frame within 60 s` no log do frontend). RetroArch sem o contador: `done` com o conteúdo. Runner sem porta de rede: `done` quando abre a tela, ou em 15 s; sem nada a olhar, logo no spawn. O log do frontend guarda só os tempos (`loading: step N after X ms`, `first frame after X ms`), nunca o caminho. Jogo que acaba antes do primeiro quadro: `fail`. **Quarta etapa** (`ld_away`, "Passando o tempo fora"; `tamagotchi-core` D4), só com um sistema de `needs_clock`, que então conta 4 desde o spawn: o core vive o tempo em que o jogo ficou fechado antes do primeiro quadro e escreve, no arquivo da variável `LUME_LOAD_AWAY` (`.load.away`, na mesma pasta), quantos centésimos de segundo isso leva; ele vira o `expect` da etapa, que não é aprendida. Sem nada a viver, a barra vai da terceira ao fim |
| `exit` | `lume-run` | `ld_e1` ao pedir o fim (ou ao ver o jogo acabar), `ld_e2` antes do gancho de fim e do `syncfs`, `ld_e3` antes de abrir o launcher; quem termina é o launcher, logo antes do primeiro quadro dele, que espera a barra cheia (5.3, 16.9). O `lume-run` apaga `load` e `exit` antigos a cada jogo |
| `power` | `session` (desligar e reiniciar) | `ld_p1` ao fechar o frontend, `ld_e2` antes do `persist flush`, `ld_p3` antes de remontar a `ROMS` (se o cartão 2 leva mais de 3 s para gravar o que falta, a barra fica indeterminada com `ld_p2`, "Gravando no cartão 2…", e a linha de baixo diz para não segurar o botão de energia), `done` depois de soltá-la (a barra cheia, a última imagem), e 0,3 s para a barra correr até o fim antes do `poweroff` (16.9); título `off1` ou `reboot1` |
| `trim` | `card-event` (`lume-card`) | indeterminada, `text=ld_wait`, título `ld_ttrim`; `done` ou `fail` no fim. Exemplo para as outras tarefas demoradas |
| `card2` | `card2` (`lume-card`, pedido `build-card2`, 20.2) | por etapas, título `ld_tcard2`: `ld_c1` área de boot, `ld_c2` cópia do sistema, `ld_c3` partição de jogos, `ld_c4` conferência; a chave `card2` do `state` é gravada antes do `done` ou `fail` |
| `format2` | `card2` e `slot2` (`lume-card`, pedido `format-card2`, `second-card` D16) | por etapas, título `ld_tformat2`: `ld_f1` partição, `ld_f2` conferência, `ld_f3` pastas (esta no `slot2`); a chave `format-card2` do `state` é gravada antes do `done` ou `fail` |
| `fsck`, `push`, `migrate` | **saíram** (`lume-integration` 3.4, decisão 5): nenhum código as escrevia; a verificação roda no initramfs (tela do splash, 11.2), sem `/run`, o `push` é feito pelo PC por ssh e não há migração no aparelho. O formato continua aceitando uma barra por bytes (`bar=bytes`) e uma unidade contada (`unit=ld_part`, `unit=ld_step`), para a próxima tarefa que precisar | |
| `index` | sem arquivo: o `lume-ui` lê o `lume-index --progress` que ele mesmo inicia e desenha a mesma tela | `unit=ld_folder`, uma etapa por pasta de console |

**O boot não tem arquivo.** No initramfs ainda não existe `/run`, e o OpenRC monta um tmpfs novo
sobre o `/run` da raiz, que esconderia o que fosse escrito antes. Por isso o boot não escreve
nada a mais (P-58): as etapas são as linhas que ele **já** grava no log do kernel, e o splash
(11.2) lê o `/dev/kmsg` e as converte (`progress::boot_mark` e `BootTracker`):

| Linha do log do kernel | Etapa |
|---|---|
| `lume: console: ...` (initramfs) | 1 |
| `lume: root: ...` (initramfs, `slots.sh`) | 2 |
| `lume: ROMS mounted at ...` (initramfs) | 3 |
| `lume: frontend started: ...` (sessão) | 4 |
| `lume: ERROR: ...` | erro (o boot segue; o splash decide, 11.2) |
| `lume: opening emergency shell ...`, `lume: frontend stopped after ...` | `fail` |

O teste `tests/unit/test_progress_boot.py` confere que essas linhas continuam sendo gravadas pelo
boot, na ordem, e que nem o initramfs nem os serviços do boot chamam o progresso.

**A barra do boot (tarefa 16.7, parte 3).** O splash (`lume-splash`, C estático) faz a mesma conta
do `fill_at`: na etapa k de 4, ((k−1) + ease(x)) / 4, com x = (agora − início da etapa) / esperado.
O início de cada etapa é o carimbo de tempo do registro da marca no `/dev/kmsg` (microssegundos
desde o boot, o relógio do `CLOCK_MONOTONIC`); a etapa 1 conta da marca `console:` (antes dela, da
partida do splash). Na marca seguinte a barra pula para o pedaço da etapa nova; ela nunca anda
para trás e, sozinha, nunca fica cheia (o máximo é 3,95/4). Desde a 16.9 ela enche quando o
launcher está pronto: o `lume-ui` pede `finish` no socket abstrato `lume-splash` (com `--root`,
o nome leva a raiz junto, para os testes), o splash corre a barra até o fim em 250 ms
(`FINISH_MS`, `FINISH_FRAME_MS`, `FULL_SHOWN_MS`, iguais aos do `lume-core`; o teste
`test_the_hand_over_constants_are_lume_cores` confere) e responde `full`; só então o launcher
apresenta o primeiro quadro. Com o console na tela (R2, erro) a resposta é `none`, na hora. O
tempo aprendido da etapa 4 vai até o launcher ficar pronto, sem essa corrida.

- **Esperado:** os padrões de fábrica do `boot` (`boot_default_cs` no C, iguais a
  `steptimes::DEFAULTS`; o teste `test_the_boot_times_are_the_ones_of_steptimes_rs` confere), até
  o splash ler as linhas `boot - <k> <cs>` do `ROMS/system/lume/step-times`. Ele lê o arquivo uma
  vez, junto com o idioma, enquanto o initramfs tem a `ROMS` em `/roms`: a partir de
  `boot disk at` até o `root:` (etapa 2). Na marca `ROMS mounted at` o cartão já passou para a raiz
  nova e o splash não o alcança mais. O tempo lido vale para a etapa atual e as seguintes.
- **Custo no caminho do boot:** enquanto o splash está na tela, o `poll` dele acorda a cada 100 ms
  (`BAR_MS`, um timeout, sem laço ocupado); a cada acordada, um `clock_gettime`, uma `exp` e, só se
  a ponta da barra andou pelo menos um pixel, o redesenho das colunas entre a ponta antiga e a nova
  (alguns pixels de 12 de altura). Nenhum processo novo, nenhuma linha no log do kernel.
- **Aprendizado:** o `lume-ui`, no primeiro quadro, guarda o `CLOCK_MONOTONIC` e chama
  `steptimes::learn_boot` numa thread. Uma vez por boot (marca `$XDG_RUNTIME_DIR/lume/boot-steps-learned`,
  no tmpfs), ele lê o `/dev/kmsg` e grava as quatro durações (da marca k até a k+1; a 4 até o
  primeiro quadro) com `record_boot` (uma escrita no cartão). Não aprende quando: o `tty1` não está
  mais em modo gráfico (`KDGETMODE`; o splash volta o `tty1` para texto quando mostra o console,
  por R2, erro, lista de device trees ou falta de framebuffer, e sem splash, como na `vm`, ele é
  texto); há uma linha `lume: ERROR:`, o shell de emergência ou `frontend stopped after`; o
  `frontend started:` aparece mais de uma vez; o `lume-bootsel` mostrou a lista ou a pergunta;
  falta alguma das quatro marcas (sem `ROMS`); ou o primeiro quadro vem mais de 120 s depois do
  `frontend started:`. A linha `boot steps learned: ...` ou `boot steps not learned: <motivo>` vai
  para o log do frontend.

**Shell:**

```sh
. /usr/libexec/lume/lib.sh
progress card2 steps 2 4 ld_c2 ld_tcard2        # <tarefa> <steps|bytes|indet> <etapa> <total> <texto|unit:chave> [título] [bytes total]
progress_end card2 done                          # a última escrita de novo, com done ou fail
progress_clear card2                             # apaga o arquivo
progress_learn power reboot                      # as próximas etapas de power levam expect= e são medidas
progress_save power                              # grava as etapas medidas (uma escrita no cartão)
step_times_get boot - 3                          # STEP_CS = o tempo aprendido, ou vazio
step_times_record boot - "1:240 2:410"           # média móvel no arquivo, atômico
```

Nunca falham nem param a tarefa. O shell só escreve `expect=` quando há um tempo aprendido (sem ele,
a tela usa o padrão de fábrica, que mora só no Rust). **Rust:** `Publisher::new(&progress::dir(),
"load")` (None sem a pasta), `step`, `end`, `clear`; `.learning(&steptimes::path(), &variante)`
liga o aprendizado, `.adopt(&steptimes::path())` assume uma tarefa publicada por outro processo
para terminá-la, `forget()` descarta as medidas. Toda escrita de uma barra por etapas em `run` leva
`expect=` (aprendido, ou o padrão). `Reader::new(&dir, "load").poll()` devolve `Changed` só quando
o estado mudou (ler o arquivo de algumas centenas de bytes no tmpfs a cada quadro, ou algumas
vezes por segundo, é o custo inteiro). Para o boot: `StepTimes::load(&steptimes::path())
.boot_expected(k)`, `steptimes::record_boot(&path, &[cs1, cs2, cs3, cs4])`,
`steptimes::boot_durations(registros, primeiro_quadro_us)` e `steptimes::learn_boot(primeiro_quadro_us)`.

## As telas de carregamento no sistema (para quem programa; `launcher-adjustments` 5.3)

O desenho aprovado na 5.1 (`docs/lume-launcher/design-das-telas.md`, "Telas de carregamento") é
feito por dois pintores com as mesmas medidas, tiradas de um módulo só:

- **`lume-core::loading`** (sem fonte e sem tela): os textos `ld_*` (e `off1`, `reboot1`) em en,
  pt e es; `lines(&Progress, lang, tarefa, agora)` (o preenchimento da barra no instante `agora`,
  em centésimos de uptime, com o avanço suave da 16.7; se ela anda sozinha, `moving`; o texto da
  etapa, o número e a linha dos bytes); `SMOOTH_FRAME` (100 ms entre quadros da barra suave); `layout(kind, w, h)` (os retângulos de cada tela, do CSS do protótipo, 1 em =
  16 px a 640x480, o bloco centrado); `indet_segment` e `indet_phase` (o trecho da barra
  indeterminada, 1,6 s); `power_mask` (o símbolo de energia); `Colors` (as cores da tela, que o
  `lume-ui` grava em `ROMS/system/lume/screen-colors` ao trocar de tema) e `GameInfo` (nome,
  console, capa e, só num jogo que está nos dois cartões, o cartão, `mark=1` ou `mark=2`, que o `lume-ui` grava em `$XDG_RUNTIME_DIR/lume/loading-game` e
  `loading-cover` ao abrir um jogo).
- **`lume-ui`** (`src/loading.rs`, pelo Canvas): as tarefas demoradas enquanto rodam (vigia por
  inotify `trim`, `card2` e `format2` na pasta do progresso; a tela cobre o
  launcher e ele não aceita botão até a tarefa acabar ou o processo dela sumir), a atualização das
  listas (uma etapa por pasta de console) e o último quadro antes de sair (o jogo abrindo; desligar
  ou reiniciar). Antes do primeiro quadro o `lume-ui` termina a tarefa `exit` (`done`) e pede o
  fim ao splash; o primeiro quadro só vai para a tela depois da barra cheia de quem estava antes
  (`loading::Handover`, 16.9). Barra suave
  (16.7): enquanto a etapa corre, o laço acorda a cada 100 ms e só pede um quadro quando o
  preenchimento andou um milésimo; cada pasta das listas é uma etapa que começa quando chega. Tarefa
  que termina `done` (e as listas prontas) corre a barra até o fim em 250 ms, a 40 ms por quadro, e
  sai no tique depois do quadro cheio (16.9); `fail`, ou o processo que sumiu, sai na hora.
- **`lume-menu --loading load|exit|power [--over PID] [--reboot]`** (`src/loading.rs` pinta em
  software; `src/holder.rs` segura a tela): as telas entre dois programas, onde o `lume-ui` não
  roda. O `lume-ui` o inicia sobre si mesmo antes de sair para um jogo (`load`) ou para desligar
  (`power`) e espera o `loading ok` (até 1,5 s); o `lume-run` o inicia sobre o jogo quando pede o
  fim dele ou o vê acabar (`exit`). Ele põe o próprio framebuffer na tela inteira pelo arquivo
  mestre de quem tem a tela (`pidfd_getfd`, como o menu do Lume) ou, com a tela apagada, como o
  mestre, largando o mestre em seguida; o framebuffer é dele, então fica na tela depois que o
  programa anterior sai, e ele sai quando outro programa põe a própria imagem (o primeiro quadro
  do jogo, o do launcher). Uma etapa nova é desenhada no mesmo buffer, só a faixa da barra e das
  linhas dela; entre uma e outra o processo dorme no inotify da pasta do progresso e olha a tela a
  cada 100 ms (um ioctl). Barra suave (16.7): a cada volta (100 ms, no máximo 10 quadros por
  segundo) ele redesenha **só as linhas de pixel da barra** (`paint_fill`), e só quando o
  preenchimento andou um quarto de pixel ou mais; os textos não mudam. A tela de desligar copia o
  mesmo pedaço para o fbdev (`mirror_fbdev` com as linhas da barra), então o fbdev guarda sempre a
  última imagem; a `session` escreve `progress_end power done` depois de soltar a `ROMS`, e a
  última imagem do desligar é a barra cheia. Em `done` a barra corre até o fim em 250 ms, contados
  do `t` do `done` (16.9), e depois nada mais anda. Na tela `load` a imagem fica também num plano
  overlay: o primeiro quadro do jogo cai embaixo dela, e ela sai só depois da barra cheia na tela
  (sem plano livre, sai na hora, como antes; a linha `loading over plane N` ou `loading without an
  overlay` no log diz qual). Limites: 75 s (`load`), 45 s (`exit`), nenhum (`power`).

A tela 1 (início do sistema) é o splash da tarefa 11.2: ela usa os mesmos `layout(Kind::Boot)`,
`lines` e `BootTracker`, e o pintor `lume_menu::loading::paint` com `Screen::Boot` (ou o do
`lume-ui`, se o splash for dele).
