# Logs de diagnóstico

Todos os logs do Lume Retro OS ficam numa única pasta da partição de jogos:
**`ROMS/logs/`** (no console, `/storage/logs/`). Eles registram o comportamento real do
sistema e do hardware, como clock, temperatura, memória, bateria e falhas. São a base
para decisões futuras, como otimizações, governor, zram e calibração da bateria.

**Idioma:** os logs são sempre em inglês: conteúdo, nomes de arquivos e pastas,
categorias, colunas e mensagens do kernel, do initramfs e dos serviços. Só as mensagens
para o usuário seguem o idioma escolhido no menu do RetroArch (`user_language`); ver
[FRONTEND.md](FRONTEND.md).

**Para limpar**, apague a pasta `ROMS/logs/` inteira pelo PC. É seguro: jogos, saves,
estados e configurações não são tocados, a pasta é recriada no próximo boot e a
numeração dos boots recomeça do 1.

**Canais em `/run/lume/`:** os arquivos, FIFOs e pastas de pedidos pelos quais os serviços falam entre si
(inclusive `logs/events.pending`, `power.state` e `powerctl.state`, descritos abaixo) estão inventariados em
[`SERVICOS.md`](SERVICOS.md): quem escreve, quem lê, formato, versão e quando existe.

## Estrutura

```
ROMS/logs/
  events.log              eventos de todos os boots (gira: events.1.log … events.3.log)
  boot/boot-<n>.log       kernel, serviços e resumo de hardware de cada boot
  hw/boot-<n>.txt         retrato do hardware de cada boot
  metrics/boot-<n>.csv    uma amostra a cada 5 s durante o uso
  trace/boot-<n>.log      rastreio do RetroArch: estado do processo, kernel e congelamentos
  frontend/boot-<n>.log   log do frontend: lume-run, lume-ui e o RetroArch aberto por eles
                          (também o log mostrado quando ele falha)
  .boot                   contador de boots (não apague só ele)
  .clean                  marcador de desligamento limpo
  .suspended-<console>    marca da suspensão: o número do boot que dorme nesse console
                          (<console> é a placa e, se houver, o número de série: ga36,
                          r36s-<série>); apagada ao acordar com o mesmo cartão
  .lowbattery-<console>   marca do desligamento por bateria crítica: o número do boot que o
                          lume-power desligou; lida e apagada pelo boot seguinte desse console
```

`<n>` é o número do boot e é o mesmo em todas as pastas: `boot/boot-12.log`,
`hw/boot-12.txt`, `metrics/boot-12.csv`, `trace/boot-12.log` e `frontend/boot-12.log`
são do mesmo boot.

**Cartão único (GA36 e R36S):** o mesmo cartão inicia nos dois consoles, e os dois
gravam na mesma `ROMS/logs/`. A numeração dos boots é uma só: se o cartão iniciou no
GA36 (boot 12), depois no R36S (13) e de novo no GA36 (14), os três logs ficam lado a
lado, sem um sobrescrever o outro. Para saber de qual console é cada boot:

- `boot/boot-<n>.log`: a segunda linha do cabeçalho, `== console: ga36` ou
  `== console: r36s`;
- `hw/boot-<n>.txt`: o campo `board`;
- `events.log`: o evento `boot OK started: <console> kernel <versão> ...`, gravado no
  início de cada boot. Para ver só os boots de um console:
  `grep "boot OK started: r36s" events.log`.

A arquitetura também diferencia: o campo `kernel` do `hw/boot-<n>.txt` traz a versão e
a máquina (`armv7l` no GA36, `aarch64` no R36S).

No `frontend/boot-<n>.log`, cada início do `lume-ui` grava o driver de vídeo e o renderer
do SDL, por exemplo `lume-ui: video KMSDRM, renderer opengles2, 640x480`. Um renderer
`software` indica que a GPU não foi usada.

O cabo link do GBA (core `gpsp_lume`, change `lume-link`) também escreve nele, em linhas
`[gpSP] link: ...`: início e fim da sessão, jogador que entrou ou saiu, entrada e saída do
modo multijogador e do modo normal, o início sem cartucho (`no cartridge, the BIOS waits for a
program over the cable`), o pedido de cabo do jogo (`the game wants the cable ... wrote <arquivo>` e
`the game no longer wants the cable, removed <arquivo>`, o arquivo `link-want` que o `lume-run`
lê) e, enquanto o cabo está em uso, uma linha por segundo com as transferências, as esperas, a
ida e volta pela rede (no pai), as escritas tardias e os alinhamentos de quadro (no filho). O formato e o
que cada número quer dizer estão em [`docs/LUME-LINK.md`](LUME-LINK.md), seção "Cabo link do GBA".

**Sem a partição de jogos** (por exemplo, quando a partição 2 não é exFAT), os logs
ficam só na RAM, e o log de boot vai para `BOOT/logs/boot-<n>.log` (os 10 mais recentes),
porque é justamente o caso que precisa de diagnóstico. O log do frontend que falhou vai
para `BOOT/logs/frontend-error.log`.

## Como é gravado

- Os coletores escrevem na RAM (`/run/lume/logs/`). O serviço `lume-logd` grava no
  cartão a cada 60 s e no desligamento, em lote, para poupar o cartão e a CPU. Um corte
  de energia perde no máximo o último intervalo.
- O desligamento limpo grava o marcador `.clean`. Se o boot seguinte não o encontra,
  registra em `events.log` que o desligamento anterior foi abrupto.
- No console serial de debug: `/usr/libexec/lume/logd flush` grava na hora.

## Serial de debug: quieta por padrão, verbosa com `BOOT/verbose`

A serial (GA36 `ttyS1` a 115200, R36S `ttyS2` a 1500000) é lenta, e quem escreve nela espera.
Por isso, desde a change `fast-boot` (D4), ela só mostra **avisos e erros**. O log no cartão
não muda: ele sai do buffer do kernel e do `rc.log`, que guardam todas as linhas.

**Para ver tudo na serial**, crie um arquivo vazio chamado `verbose` (sem extensão) na raiz da
partição `BOOT`, pelo PC ou no console:

```
mount -o remount,rw /boot ; touch /boot/verbose ; sync ; mount -o remount,ro /boot
```

Vale a partir do boot seguinte, nos dois consoles que usarem o cartão, e deixa o boot mais
lento. Apagar o arquivo volta ao padrão. O `lume push` não mexe nele; o `lume flash` regrava a
`BOOT` inteira e o apaga.

| | Sem o arquivo | Com `BOOT/verbose` |
|---|---|---|
| Kernel e initramfs na serial | níveis 0 a 4 (`loglevel=5`: o kernel mostra o que fica abaixo do valor) | todos (nível 8), a partir da montagem da `BOOT` |
| Serviços na serial (`rc-tee`) | só linhas de aviso, erro ou falha (`[ !! ]`) | todas |
| Tela (R2 no splash, ou uma falha) | tudo até "notice" (5) e todos os serviços | igual |
| Log no cartão | completo | completo, mais a linha `lume: verbose mode: ...` |
| Shell de emergência e o motivo da falha | na tela e na serial | igual |

As mensagens do kernel anteriores à montagem da `BOOT` ficam só no log, mesmo no modo verboso.
As linhas `lume:` levam a prioridade no `/dev/kmsg`: `ERROR: ...` é erro (3), as de aviso são 4
e as demais são "notice" (5). O texto no `dmesg` é o mesmo de antes. A `vm` não tem o modo
quieto.

## Configuração: `ROMS/system/etc/logs.conf`

Criado com os padrões no primeiro boot (comentários em inglês) e editável no PC:

| Chave | Padrão | Significado |
|---|---|---|
| `enable` | `1` | `0` desliga o retrato do hardware, as métricas e o rastreio. O log de boot, os eventos e o log do frontend continuam |
| `interval` | `5` | segundos entre amostras de métricas (mínimo 1) |
| `flush` | `60` | segundos entre gravações no cartão (mínimo 5) |
| `keep_boots` | `30` | quantos boots manter em `boot/`, `hw/`, `metrics/`, `trace/` e `frontend/` |
| `max_mb` | `64` | teto de `ROMS/logs/` em MiB (mínimo 8) |

Valores fora da faixa são ignorados e o padrão vale.

## Rotação

- `boot/`, `hw/`, `metrics/`, `trace/` e `frontend/`: os `keep_boots` boots mais recentes.
- `metrics/boot-<n>.csv` para de crescer em 4 MiB (cerca de 30 h a 5 s).
- `trace/boot-<n>.log` para de crescer em 2 MiB (cerca de 12 h de uso). O buffer na RAM
  entre duas gravações tem o mesmo teto, inclusive sem a ROMS.
- `frontend/boot-<n>.log`: os últimos 4 MiB do log do RetroArch. Na RAM, onde o RetroArch
  escreve, o log também é aparado: passando de 8 MiB, ficam só os últimos 1 MiB.
- `events.log` vira `events.1.log` em 1 MiB, e são mantidos 3 antigos.
- Acima de `max_mb`, apaga primeiro as métricas mais antigas, depois o rastreio, os logs do
  frontend, os retratos, os logs de boot e os eventos antigos. Os arquivos do boot atual
  nunca são apagados por esse teto.
- No pior caso, os arquivos do boot atual somam cerca de 10 MiB (métricas 4 + rastreio 2 +
  frontend 4), bem abaixo do teto padrão de 64 MiB.

## `events.log`

Uma linha por evento:

```
<time> <boot> <category> <OK|FAIL> <detail>
2026-11-09T21:14:03 12 game OK opened: core=FCEUmm content=Super Game
```

| Categoria | Quando |
|---|---|
| `boot` | boot iniciado (placa, kernel, `boot_id`); concluído com o tempo até o frontend e até o primeiro quadro do launcher ("Tempos do boot"); erros do initramfs |
| `service` | serviço do OpenRC que não iniciou (`FAIL`) |
| `frontend` | iniciado; encerrado pelo usuário (`closed by user: shutting down`), pelo botão de energia segurado (`closed by the power button: shutting down`, device-fixes D11) ou pelo serviço; terminou com erro; parado após 3 falhas; vivo mas sem responder por 15 s (`FAIL`) e de volta a responder (`OK`); travado, sem CPU e sem vblank por 10 s (`FAIL`) e recuperado pelo `logd` (`OK`) |
| `game` | com o lume-launcher (frontend padrão), gravadas pelo `lume-run`, sem nome nem caminho do jogo: início (`OK <sistema> <runner> <core> start`, ou `menu` para o menu do RetroArch sem jogo) e fim (`<sistema> <runner> <core> exit=<código ou sigN> end=<normal, quit-combo, killed, session, card-out ou refused> secs=<duração>`; `card-out`: o cartão 2, onde o jogo está, saiu; `refused`: jogo do cartão 2 que não abriu, com `exit=-` e sem a linha de início, o motivo no log do frontend; `OK` com saída 0 ou fim por Fn+Start, `FAIL` nos outros casos; `-` no lugar do core de um runner nativo). Com o RetroArch como frontend: aberto (core e conteúdo) e fechado (core, conteúdo e duração), pelo `logd`. Nos dois: lento, duas amostras seguidas abaixo de 95% do FPS nominal do core (`FAIL slow`); de volta à velocidade cheia (`OK full speed again`) |
| `index` | fim de um scan das listas de jogos do launcher (`lume-index`): `scan systems=<n> games=<n> added=<n> failed=<n> ms=<n>` e a contagem por sistema com jogos (`nes=40 snes=12`), nunca um nome. O do cartão 2 começa com `card2 scan`; `card2 scan stopped: <motivo>` quando ele saiu no meio; `waited <n> s for a game to end` quando o scan dormiu 60 s ou mais por causa de um jogo aberto (o `ms` do scan não conta esse tempo); `FAIL list <sistema>: unreadable, the version before is back; the bad one is gamelist.xml.bad` quando uma lista estragada voltou à versão anterior (no cartão 2, `card2 list …`) |
| `audio` | o dispositivo de som parou de consumir e o jogo segue sem som (`FAIL`, linha `[ALSA] Playback stalled` do RetroArch, patch 0003); o som voltou (`OK`) |
| `roms` | partição de jogos criada (`OK ROMS partition created`) e, em todo boot, o resultado das marcas do exFAT (`VolumeFlags`, deslocamento 106 do setor de boot; device-fixes D1, D3), com o valor delas: volume limpo, sem verificação (`OK clean: check skipped (flags 0x0000)`); volume sujo (corte de energia, travamento) ou com falha de mídia, verificado pelo `fsck.exfat -p` antes de montar (`OK dirty: checked: <resultado> (flags 0x0002 VolumeDirty)`, `0x0004 MediaFailure` ou as duas); pedido "Verificar no próximo boot" (`ROMS/system/card/check-next-boot`) consumido: desmonta, verifica, monta de novo, apaga o pedido e grava o boot em `ROMS/system/card/last-check` (`OK requested: checked: <resultado>`; num boot que já verificou o volume sujo, `OK requested: checked: by the dirty volume check of this boot`), e em seguida o TRIM da "otimização completa" (launcher-adjustments 15.4: `OK requested: trimmed: <bytes> bytes` ou `OK requested: trim failed: <motivo>`, com `last-trim` e `last-trim-result` gravados). O mesmo pedido confere antes a `BOOT` (launcher-adjustments 15.12, `fsck.fat -a` antes de montá-la, `last-boot-check` gravado): `OK requested: BOOT checked: clean`, `OK requested: BOOT checked: errors corrected, <bytes> bytes of lost clusters into FSCK files` seguido de `OK requested: BOOT recovered: <bytes> bytes` (os `FSCK*.REC` apagados), ou as falhas `OK requested: BOOT checked: uncorrected errors (code <n>)`, `OK requested: BOOT not checked: BOOT is in use` e `OK requested: BOOT recovered: nothing, ...`. `<resultado>` é `clean`, `errors corrected` ou `uncorrected errors (code <n>)`. Num boot que reinicia o kernel para trocar o DTB (kexec no R36S, reinício na imagem nova no GA36), as linhas do primeiro início voltam no segundo com o sufixo `(before kexec)` ou `(before reboot)`: são elas que dizem como o desligamento anterior deixou o cartão; a linha sem sufixo é do segundo início, que sempre acha o volume limpo. Marcas ilegíveis viram `boot FAIL ERROR: ROMS volume flags unreadable; checking the partition`, e a verificação roda |
| `kernel` | mensagens de erro do kernel no boot (quantidade e as 3 primeiras), sem as linhas `lume...:` do próprio projeto |
| `temperature` | zona acima do limite passivo (`FAIL`); de volta 5 °C abaixo (`OK`) |
| `battery` | abaixo de 10% (`FAIL`) |
| `display` | o usuário trocou o brilho, pelo Fn + volume ou pelas Configurações do launcher (`lume-input`, P-95): `OK brightness <antes> -> <depois> of <máximo> cpu=<°C> battery=<V> current=<mA> charger=<on\|off> up=<min>min`, em níveis crus da luz de fundo. Uma linha por gesto, 3 s depois do último passo; a temperatura, a bateria e os minutos desde o início são os do **primeiro** passo. `low=` e `high=` aparecem quando o gesto passou de um dos extremos (baixou e voltou). `?` no que não deu para ler; o sinal da corrente é o do driver. Escurecer a tela parada não é troca do usuário e não gera linha |
| `energy` | gasto de bateria de cada partida, no fim dela, pelo `logd` (`battery-tracking` D2), sem nome do jogo: `OK game: core=<core> duration=<s>s mah=<queda do contador de carga do medidor, vazio sem contador> mwh=<soma de tensão × corrente × intervalo das amostras> avg_ma=<corrente média> avg_mw=<potência média>`, e `charger` no fim quando o console esteve no carregador em alguma amostra (o número então não é só do jogo) |
| `shutdown` | limpo; anterior limpo ou abrupto (detectado no boot seguinte: `FAIL previous abrupt (boot <n>): power loss or crash`, ou `: it was suspended` quando o boot anterior ficou suspenso e não acordou, pela marca da suspensão: bateria acabou dormindo, ou o cartão foi tirado do console suspenso); desligado pelo `lume-power` na bateria crítica, pela marca `.lowbattery-<console>` (game-experience-tuning 14.2, P-122): `OK previous: low battery (boot <n>)` quando o desligamento terminou limpo (no lugar do `previous clean`), ou `FAIL previous abrupt (boot <n>): low battery, the power off did not finish` sem o `.clean` (a bateria morreu no meio do desligamento); a marca é apagada nesse boot, e uma marca de um boot mais antigo (o cartão foi para outro console no meio) só é apagada; com a `ROMS` só leitura (console suspenso) a marca não é gravada e vale a linha da suspensão; no desligamento pelo menu, a sessão remonta a `/storage` só leitura (ou a desmonta) depois da última gravação, para o volume ficar limpo (device-fixes D2), e só a falha das duas vira evento (`FAIL storage: remount read-only and unmount failed; ROMS stays marked dirty and is checked at the next boot`); o sucesso fica só no log do kernel (`lume: storage: remounted read-only`, ou `unmounted (remount read-only failed)`) |
| `clock` | `lume-clock` (device-fixes D15, hora que só anda para a frente): depois do `frontend`, o serviço `lume-clock` restaura a hora como a maior entre a gravada em `ROMS/system/clock`, a data do build (`/boot/VERSION`), o RTC válido (depois da data do build) e a hora do sistema (`OK restored <fonte>`, fonte `saved`, `build`, `rtc` ou `system`; antes dela, `OK the time was lost` quando a bateria acabou e o RTC recomeçou); uma fonte real corrigiu a hora, o RTC e o arquivo do cartão (`OK set by <fonte>`, fonte `pc` no `lume push` e no `lume dev`, `ntp` quando o Wi-Fi conecta e a imagem tem `ntpd`, `manual` pelo acerto das Configurações do launcher); `FAIL ...: could not set the system time`; `FAIL set by <fonte>: could not write the mark` (a marca `ROMS/system/clock-set` não foi gravada; a hora foi acertada). Pedidos do launcher em `/run/lume/clock/` (launcher-adjustments 3.2, interface em [`docs/LAUNCHER.md`](LAUNCHER.md#pedido-de-acerto-da-hora-interface-congelada-change-launcher-adjustments-32)): `FAIL request refused: <motivo>` (motivos iguais aos do `status`, por exemplo `not an epoch`, `before the build date`, `not owned by game`), `FAIL refused request: <nome>` (outro nome na pasta, só letras, dígitos, `.`, `_` e `-`, até 32 caracteres); o pedido aceito gera o `OK set by manual`. O `save` (no desligamento da sessão, antes de a `ROMS` ficar só leitura, e na suspensão) não gera evento |
| `logs` | logs só na RAM, sem a partição de jogos |
| `link` | `lume-link` (lume-link 3.2; lista completa em [`docs/LUME-LINK.md`](LUME-LINK.md#contrato-do-lume-link)), **nunca com título de jogo nem nome de console**: início (`OK center: listening on <ip> port <p> (<modelo> build <build> <arch>)`, `OK member: looking for the center at <ip>:<p> for <s> s (...)`); membros (`OK member <n> joined: <modelo> build <build> <arch>`, `member <n> left: <motivo>`, `OK` com a conexão fechada e `FAIL` com `no answer in <ms> ms`; `OK joined the session as member <n>`); convite e partida (`OK invite <n> from ...: <sistema> <core> <versão> modes <modo>/<máx>,...`, `OK invite <n>: accepted by member <n> ...`, `OK invite <n>: refused by member <n>: <motivo>`, `OK invite <n>: match <modo> for members <lista>, member <n> hosts`, `OK match <n> started: <modo>, members <lista>, port <p>`, `<invite\|match> <n> ended: <motivo>`, `FAIL` com `link_lost`, `start_failed`, `save_copy`); `FAIL version: ... speaks protocol <v>, this one <v>; no session`; `FAIL center lost ...`; `FAIL search: no center at <ip>:<p> in <s> s; stopping` e `FAIL search: no console joined in <s> s; stopping`; `FAIL cannot listen on ...`; `OK stopped` |
| `push` | `lume push --hot`: fragmento extraído na camada em RAM até o reboot (`OK hot <fragmento> <versão>`); reinício de serviço que falhou (`FAIL hot <fragmento> <versão> restart <serviços>`) |
| `usb` | a porta OTG mudou de estado (`OK otg: <estado>`, com os campos da linha `usb:` do `trace/`); um PC configurou o gadget "Lume" (`OK device: connected`, `udc` em `configured`) e foi desligado (`OK device: disconnected`); a rede `usb0` segue o estado do UDC, não o VBUS: sobe quando o UDC fica `configured` (também ao voltar a `configured`) e cai quando ele sai (`OK network: up on usb0 ...`, `OK network: down on usb0`); VBUS 0 com o UDC ainda `configured` é leitura falsa do PMIC e não derruba a rede (`OK vbus glitch: <fonte>:0 while the UDC is configured, network kept`, e `OK vbus glitch over: ...` quando volta); na VM, sem porta OTG, não há evento |
| `wifi` | `lume-netd` (launcher-adjustments 6.2, pedidos em [`docs/LAUNCHER.md`](LAUNCHER.md#pedidos-de-wi-fi-interface-congelada-change-launcher-adjustments-62)), **nunca com senha nem nome de rede**: perfis repostos do cartão no início (`OK restored networks=<n> radio=<on\|off>`, com `, no adapter` no fim quando não há adaptador), adaptador que chega depois (`OK adapter plugged: networkmanager started`, `FAIL adapter: networkmanager does not answer`), arquivos do cartão fora do formato (`FAIL restore: <n> saved network(s) refused`), NetworkManager sem responder no início (`FAIL restore: networkmanager does not answer`); rádio (`OK radio on`, `OK radio off`, e `FAIL radio <on\|off>: state not saved on the card`); `OK connected`, `OK disconnected`, `OK forgot a network`; desde a 6.4, `OK forgot all networks (<n>)`, a leitura do cartão (`OK import: networks=<n>`, `OK import: connected`, `FAIL import: a card file refused (<password|name>)`, `FAIL import: a card file not saved (<motivo>)`) e o WPS (`OK wps started`, `OK wps: network saved`, `FAIL wps: <timeout|refused|cancelled|error>`); falha de um verbo (`FAIL <verbo>: <motivo>`, por exemplo `FAIL connect: auth`), rede conectada mas não gravada (`FAIL connect: not saved on the card`); pedido recusado (`FAIL request refused: <motivo>`); outro nome na pasta (`FAIL refused request: <nome>`, só letras, dígitos, `.`, `_` e `-`, até 32 caracteres) |

| `bluetooth` | `lume-btd` (launcher-adjustments 7.4, pedidos em [`docs/LAUNCHER.md`](LAUNCHER.md#pedidos-de-bluetooth-interface-congelada-change-launcher-adjustments-74)), **nunca com chave, endereço nem nome de aparelho**: pareamentos repostos do cartão antes do `bluetoothd` (`OK restored pairings=<n>`), arquivos do cartão fora do formato (`FAIL restore: <n> saved pairing(s) refused`); sem adaptador no início (`OK no adapter`), adaptador que não deu evento, visto por um pedido (`OK adapter found by a request`), `bluetoothd` sem responder (`FAIL bluetoothd does not answer`); energia (`OK power on`, `OK power off`, `OK power off (card)` no início, `FAIL power <on\|off>: state not saved on the card`); `OK paired a <headset\|controller\|other>`, `FAIL pair-first <tipo>: nothing found`, `FAIL pair-first <tipo>: <pair\|connect> failed`, `FAIL pair: <pair\|connect> failed`, `OK job cancelled: <trabalho>`; `OK connected`, `OK disconnected`, `OK forgot a device`, `OK forgot all devices (<n>)`; reconexão (`OK reconnect: <conectados>/<n> connected`); pareamento feito mas não gravado (`FAIL pairings not saved on the card`); falha de um verbo (`FAIL <verbo>: <motivo>`); pedido recusado (`FAIL request refused: <motivo>`); outro nome na pasta (`FAIL refused request: <nome>`) |
| `power` | `lume-power` (game-governor, ver "Energia" abaixo): troca de perfil (`OK profile: <cenário> -> <perfil>`, sem nome de jogo; antes dela, `OK service started again: scenario <cenário>` quando o serviço reinicia no mesmo boot; no jogo com a origem do modo overclock no fim, `(overclock game on|off)` pela linha `overclock_game` do jogo ou `(overclock global on|off)` pela global, e depois a do modo desempenho, `(performance game|system|global on|off)`); perfil cortado no teto mainline sem o modo overclock, uma linha a cada aplicação, antes da troca (`OK profile <perfil>: <chave>=<valor> needs overclock mode, capped at <valor>`, chave `min`, `max` ou `gpu_max`) e piso de GPU num ponto de overclock, cortado com ou sem o modo (`OK profile <perfil>: gpu_min=<Hz> is an overclock point, never a floor: capped at <Hz>`); perfis desligados (`OK disabled: enabled 0`); linha ou perfil recusado (`FAIL <origem>: rejected <tipo> <nome>: <motivo>`, origem `image` ou `card`); arquivo da imagem recusado inteiro (`FAIL image: whole file refused, game_min <khz> is not an OPP (floor <khz>)`); `FAIL image profiles file unreadable`; console sem arquivo de perfis ou sem cpufreq, como a VM (`OK no profiles file for <console>: kernel default`, `OK no cpufreq: kernel default`); escrita no sysfs recusada pelo kernel (`FAIL write <caminho> <valor> failed`); modo manual da medição (`OK manual: <perfil>`, `OK auto`; as trocas nele saem como `profile: <cenário> -> <perfil> (manual)`); aviso de bateria fraca, uma vez por descarga (`OK warning: battery <n>%`); desligamento por bateria crítica, com a carga, a tensão lida e a estimada em repouso da última leitura (`OK shutdown: battery critical (<n>%, <mV> mV, est <mV> mV)`, `?` no valor que não deu para ler) e, se a marca da causa não pôde ser gravada no cartão, `FAIL low battery mark not written: .lowbattery-<console>`; controlador pela carga ao parar (`OK controller: <khz>=<s>s ... up=<n> down=<n> end=<motivo>`, o tempo em cada degrau; no modo por gargalo, `OK controller: cpu: ... gpu: ... up=<n> down=<n> bottleneck cpu=<n> gpu=<n> pacing=<n> thermal=<n> memory=<n> sync=<n> mem_min=<kB>k end=<motivo>`) ou ao cair/recusar (`FAIL controller: exit <código>: <última linha>`), seguido de `OK profile: game -> <perfil> (without controller)`; tempo em cada degrau no fim de cada jogo, com ou sem controlador (`OK game steps: cpu: <khz>=<s>s ... gpu: <Hz>=<s>s ... oc=on|off`, ver "Tempo por degrau no jogo"); chaves de escalonamento do perfil do jogo (`OK sched: ...` ao aplicar, `OK sched: restored <n> settings, <n> gone` ao desfazer, `FAIL sched: ...` numa falha; ver "Escalonamento no jogo") |
| `sleep` | `lume-sleep` (device-fixes D11, protocolo em [`docs/LAUNCHER.md`](LAUNCHER.md#protocolo-do-sono-para-quem-programa); formato em `lume/lume-core/src/sleep.rs`): suspensão, logo antes de gravar em `/sys/power/state` (`OK suspend <modo>`, modo `freeze` ou `mem`); volta (`OK resume after <s>`, segundos inteiros suspenso pela `/proc/uptime`, que conta o tempo suspenso); modo de teste pelo RTC com `/run/lume/sleep.test-wake` (`OK test wake armed <s>`, ou `FAIL test wake: <motivo>` se dono/modo/duração forem inválidos ou o `wakealarm` falhar); o kernel recusou e tudo voltou com a tela acesa (`FAIL suspend <modo>: <motivo>`, por exemplo `write /sys/power/state failed (Device or resource busy)`; sem linha de `resume`); um passo falhou e a sequência seguiu (`FAIL <passo>: <motivo>`, passo `clients`, `audio`, `clock`, `sync`, `backlight`, `wifi`, `governor` ou `usb`; os clientes que não responderam em 2 s saem como `FAIL clients: <a>/<n> answered within 2s`, e o `lume-input` mudo como `FAIL clients: lume-input did not answer within 3s`); desligamento pelo botão segurado (`OK poweroff: power button held`); nome desconhecido na pasta dos pedidos (`FAIL refused request: <nome>`, só letras, dígitos, `.`, `_` e `-`, até 32 caracteres). O pedido em dobro e o toque que acordou o console não geram evento, só uma linha no log do kernel. **Cartão trocado durante o sono** (game-experience-tuning D11): os passos `persist` (o `persist flush` antes do `sync`) e `card` (`FAIL card: suspend mark not written (<motivo>)`; `FAIL card: /storage not read-only (<motivo>); checked at the wake all the same`, um arquivo aberto para escrita depois de 5 tentativas; `FAIL card: no fingerprint (<motivo>); not checked at the wake`; `FAIL card: /storage not writable again (<motivo>)`). O cartão que mudou não gera evento no boot em que mudou (o console reinicia sem gravar nada): o boot seguinte registra, pela marca da suspensão, `FAIL card changed during suspend: boot <n> slept here while the card started elsewhere (boots <a> to <b>)` no console que dormia, e `FAIL card left a suspended console: <console>, boot <n>` no primeiro boot do outro console com o cartão tirado de um console suspenso. **Cartão 2** (second-card D12): `FAIL card2: a job on it does not end; not protected during the sleep` (o mesmo trabalho no caminho há 30 min) e `FAIL card2: a job on it is running; not protected during the sleep` (o cartão entrou no meio da sequência); o que acontece com o cartão sai na categoria `card` |

| `card` | `lume-card` (device-fixes D4, pedidos em [`docs/LAUNCHER.md`](LAUNCHER.md#pedidos-de-manutenção-do-cartão-interface-congelada)): TRIM iniciado (`OK trim: started`); concluído (`OK trim: <bytes> bytes trimmed`); falhou (`FAIL trim: <motivo>`, a última linha do `fstrim`, ou `no games partition`, ou `last-trim not written`); pedido com outro em andamento, apagado sem rodar (`FAIL trim: busy, request dropped`); verificação pedida para o próximo boot (`OK check-next-boot: requested for the next boot`) ou não gravada (`FAIL check-next-boot: <motivo>`); o Lume instalado no cartão 2 (launcher-adjustments 20.2): começou (`OK card2: started: <MiB> MiB card, ROMS <MiB> MiB`), terminou (`OK card2: built: BOOT <n> files, ROMS <bytes> bytes`), recusado sem gravar nada (`FAIL card2: refused: <motivo>`), falhou no meio (`FAIL card2: <motivo>`, o cartão 2 fica sem a assinatura do Lume) ou pedido com outro em andamento (`FAIL card2: busy, request dropped`); o cartão 2 em uso (`second-card`, `slot2`), sempre com `card2:` na frente: em uso (`OK ready: <exfat|vfat>, <MiB> MiB, mount <contador>`), continua em uso num serviço que recomeçou (`OK still in use: mount <contador>`), saiu (`OK no card: taken out`), pode ser tirado (`OK safe to take out`), continua liberado num serviço que recomeçou (`OK still safe to take out`), não foi liberado (`FAIL not released (<motivo>): <texto>`), recusado (`FAIL refused (<motivo>): <texto>`), tirado sem aviso (`FAIL it left while in use`, `FAIL it left while the service was stopped`), erro com ele em uso (`FAIL errors while in use: the file system went read-only`), exFAT sujo (`OK dirty (flags <n>): <n> problem(s) to repair`, `OK dirty: checked: <clean|errors corrected>`), FAT32 sujo (`OK FAT32 not unmounted the last time: used without a check`), saves ou states mudados pelo reparo, só a contagem (`FAIL repair: <saves|states>: <n> file(s) gone, <n> changed`, ou `<n> with another size` sem a cópia), a cópia de antes do reparo (`OK repair: saves and states copied first to recovery/<pasta>`, `OK repair: the copy stays in recovery/<pasta>`, `FAIL repair: no copy of saves and states: <motivo>`), pasta que não pôde ser criada (`FAIL a folder of the library could not be made`), outro trabalho em andamento (`FAIL <pedido> refused: another job is running on card 2`) e o fim do console (`OK unmounted: the console ends`, `OK left read-only at the end (<texto>)`, `FAIL not unmounted at the end: checked the next time (<texto>)`, `FAIL not unmounted at the end: a game still has it`); a suspensão com ele em uso (second-card D12): antes, `FAIL sleep: not read-only: checked at the wake all the same` (um arquivo aberto para escrita), `FAIL sleep: no fingerprint: the card counts as changed at the wake` e `FAIL sleep: a command on the card does not return: it counts as changed at the wake`; depois, só se algo mudou, `FAIL it left while the console slept`, `FAIL another card took its place while the console slept`, `FAIL it was changed elsewhere while the console slept`, `FAIL it had no fingerprint before the sleep`, `FAIL it cannot be read after the sleep`, `FAIL the console slept without protecting it: it counts as another card` e `FAIL not writable again after the sleep`; a chave de teste do cartão falso ([`docs/SERVICOS.md`](SERVICOS.md), 9.6), uma vez a cada mudança (`FAIL test switch: loop<n>`, `FAIL test switch: no card: <motivo>`, `FAIL test switch: off`): fora de um teste, nunca aparece; "Formatar cartão 2" (`second-card` D16): começou (`OK card2: format: started: <MiB> MiB card`), terminou (`OK card2: format: done: <bytes> bytes`), recusado sem gravar nada (`FAIL card2: format: refused: <motivo>`) ou falhou no meio (`FAIL card2: format: <motivo>`, o cartão fica recusado até ser formatado de novo); nome desconhecido na pasta dos pedidos, apagado (`FAIL refused request: <nome>`, só letras, dígitos, `.`, `_` e `-`, até 32 caracteres, o resto vira `?`); gravado pelo `lume-run`, uma vez por jogo: o serviço parou com um jogo do cartão 2 aberto e o cartão está no lugar (`FAIL service stopped with a game of card 2 open: card still there, the game goes on`) |

Exemplo de um `push --hot` (o `<time>` e o `<boot>` são os do console; a linha vem do `event` do
próprio console e é descarregada no cartão na hora):

```
2026-11-17T10:22:41 47 push OK hot lume-audio 0.3.1-r4
2026-11-17T10:22:44 47 push FAIL hot lume-audio 0.3.1-r4 restart lume-mixer
```

O `dev watch` grava uma linha dessas a cada ciclo bem-sucedido; o build dele fica no PC, em
`out/dev-watch/<fragmento>.log`, não nos logs do console. O `lume dev log` mostra essas linhas
junto com as do boot atual.

### O que o `lume push` e o `lume dev` leem

Estas linhas e arquivos são contrato: mudar o formato quebra a verificação.

- `/run/lume/logs/boot-n` (RAM): o número do boot atual. O `push` o lê antes do reboot e
  depois dele; o boot novo precisa ter outro número (o relógio do console não é confiável).
- `events.log`, a linha `<time> <n> boot OK completed: ...` do boot `<n>` (o segundo campo
  é o número do boot): o `push` espera por ela até 120 s e mostra o detalhe
  (`frontend in <s>s from kernel`, e depois o primeiro quadro, ver "Tempos do boot") no
  `ok: boot N completed with build X (...)`. O autoteste
  (`boot-completed`) e o `lume dev log` leem a mesma linha; o `dev log` imprime todas as
  linhas do boot atual do `events.log` depois do `boot-<n>.log`.
- `/boot/VERSION` (linha `build: <carimbo>`): comparada com o build enviado.
- `boot/boot-<n>.log` (RAM, senão `ROMS/logs/boot/`): o que o `dev log` imprime primeiro; o
  autoteste confere que existe (`bootlog-written`).
- `lume-index: scan ... failed=<n>` do syslog do boot: o autoteste (`lume-index-scan`) passa
  com `failed=0`, ou se o scan ainda roda.

## Tempos do boot

Formato congelado na change `fast-boot` (tarefa 1.1, D1); teste em `tests/logs/test_bootlog.sh`.
Todos os tempos são segundos contados do início do kernel, com ponto decimal. Num boot que
reinicia o kernel para trocar o device tree, contam do segundo início.

**No `events.log`**, o evento de fim de boot tem uma destas formas:

```
<time> <n> boot OK completed: frontend in 14.130005s from kernel, first frame in 16.874312s
<time> <n> boot OK completed: frontend in 14.130005s from kernel, no first frame
<time> <n> boot OK completed: frontend in 14.130005s from kernel
<time> <n> boot FAIL completed without frontend starting
```

- `no first frame`: o frontend é o launcher (`lume`) e ele não mostrou nenhum quadro em 20 s
  contados do fim do runlevel, ou a sessão desistiu dele depois de 3 falhas. O resultado continua
  `OK` porque o boot terminou e o `push` espera por essa linha; as falhas do frontend têm os seus
  próprios eventos.
- Sem nada depois de `from kernel`: outro frontend (o RetroArch, por exemplo), que não informa
  quando desenha, ou um log de antes desta mudança. Não quer dizer falha. A VM usa o launcher e
  segue as duas primeiras formas.

**No `boot/boot-<n>.log`**, a seção `== boot steps`, antes do log do kernel, tem sempre as seis
linhas, nesta ordem, `<etapa> <segundos>`:

```
== boot steps (seconds from the kernel start)
initramfs 1.240001
root 3.030002
roms 8.160003
services 8.900004
frontend 14.130005
first-frame 16.874312
```

| Etapa | Linha do log do kernel que a marca (vale a primeira) |
| :--- | :--- |
| `initramfs` | `Run /init as init process`, do próprio kernel |
| `root` | `lume: root: ...`: raiz montada. Sai depois das listas de pacotes dos slots, que entram neste tempo; os módulos (`lume: modules: ...`) vêm logo a seguir |
| `roms` | `lume: ROMS mounted at /storage`: a partição já no lugar final e as pastas dos sistemas criadas (a montagem em si é antes da raiz) |
| `services` | `lume: services starting (OpenRC)`: escrita pelo `rc-tee` antes do runlevel `sysinit` |
| `frontend` | `lume: frontend started: <nome>`, da sessão |
| `first-frame` | nenhuma: vem de `/run/user/1000/lume/boot-first-frame` |

`-` é etapa sem marca (sem `ROMS`, sem frontend, ou `first-frame` de outro frontend); `none`, só em
`first-frame`, é o launcher que não desenhou.

**Semente dos números aleatórios** (`fast-boot` 2.2). Com a `ROMS` montada, o initramfs deixa uma
linha `lume: random seed: ...` no log do kernel, sem segurar o boot (pode sair depois de
`services starting`), e nunca com `ERROR`:

| Linha, depois de `lume: random seed: ` | Significado |
| :--- | :--- |
| `256 bits credited, new one saved` | o normal: o gerador do kernel ficou pronto com a semente do cartão, e a do próximo boot já está gravada. O `random: crng init done` sai logo antes, ou mais cedo se o kernel ficou pronto sozinho |
| `none on this card, the new one does not count yet` | primeiro boot do cartão, cartão copiado, semente vazia ou perdida num corte de energia: o boot segue sem ela |
| `<n> bits credited, the new one does not count yet` | semente truncada: menos de 256 bits não deixam o gerador pronto |
| `failed (code <n>): <motivo>` | cartão só leitura ou pasta que não pode ser gravada; `<motivo>` é a mensagem do `seedrng` |
| `not used: <motivo>` | sem o `seedrng` na raiz, ou parado depois de 10 s |
| `first one of this card saved for the next boot` (ou `not saved`) | do `bootlog`, depois do primeiro quadro, só quando o cartão está sem uma semente que valha |

A semente fica em `ROMS/system/random/<id do cartão>/` (`seed.credit`, 32 bytes). Apagar a pasta é
seguro. Quem lê o cartão lê a semente, como já é com as senhas do Wi-Fi.

**De onde vem o primeiro quadro.** O `lume-ui` roda como `game`, que não escreve no `/dev/kmsg`.
Ele lê o `CLOCK_MONOTONIC` logo depois da segunda apresentação do primeiro quadro (a mesma imagem é
apresentada duas vezes, porque no GA36 a primeira troca pode não aparecer) e uma thread grava o
valor na RAM. Só o primeiro início do launcher que desenha no boot grava; a volta de um jogo não
muda nada. O `bootlog` roda depois do runlevel `default`, fora do caminho do launcher, e espera
esse arquivo, olhando uma vez por segundo. Por isso o log e o evento de um boot em que o launcher
não desenha chegam ao cartão até 20 s mais tarde.

**Relógios.** O log do kernel usa o `sched_clock` e o arquivo usa o `CLOCK_MONOTONIC`. Nos dois
consoles eles vêm do mesmo contador de 24 MHz e começam juntos. O monotônico conta por ticks até a
linha `clocksource: Switched to clocksource arch_sys_counter` (0,05 s no GA36 e 0,29 s no R36S), e
só o que se perder ali os separa: a diferença é menor que esses valores e não cresce no boot.

**Tempos de referência** (build normal `20261224-115124`, mediana de 5 boots, 2026-12-24). Metas da
spec: 8 s no GA36 e 10 s no R36S até o primeiro quadro.

| Console | `initramfs` | `root` | `roms` | `services` | `frontend` | `first-frame` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| GA36 | 1,28 | 2,05 | 2,23 | 2,31 | 6,51 | 7,58 |
| R36S | 2,17 | 3,20 | 3,40 | 3,54 | 8,72 | 9,79 |

**A ordem do boot** (`fast-boot` D5 e D7): antes do launcher roda só o que ele ou o primeiro jogo
usa. Um serviço novo que o launcher não usa entra depois do `lume-first-frame`.

| Quando | O que roda |
| :--- | :--- |
| Antes do launcher | `lume-coldplug` (só os dispositivos que o launcher usa) e, em segundo plano, a leitura antecipada das bibliotecas dele (`readahead`); `seatd`, `lume-input`, configuração persistida, saves e som |
| Ao lado dele, sem segurá-lo | a rede USB (`lume-usb`): o PC entra por SSH mesmo com o launcher falhando |
| Depois do primeiro quadro (`lume-first-frame`, espera de no máximo 15 s) | os outros dispositivos (`lume-coldplug-late`: dongles USB, decodificador de vídeo), rede, Bluetooth, listas do RetroArch, índice de jogos, resumo de hardware |

Com um PC no cabo, um boot pode registrar `link FAIL search: no center at <endereço> in 30 s`: é o
console procurando outro console Lume no cabo, e não uma falha.

**Medir vários boots.** `tests/device/boot_timing.py` lê essa seção de vários boots de um console
no cabo e mostra, por etapa e por build, a mediana, o menor e o maior do tempo desde o kernel e da
duração da etapa:

```
uv run python tests/device/boot_timing.py run --host <endereço> --boots 5 --out cache/tmp/boot/a.json
uv run python tests/device/boot_timing.py read --host <endereço> --last 5 --out cache/tmp/boot/a.json
uv run python tests/device/boot_timing.py compare cache/tmp/boot/a.json cache/tmp/boot/b.json
```

`run` reinicia o console com o mesmo reboot limpo do `lume push` e para na primeira vez que ele não
volta; `read` usa os boots que já estão no cartão. Ficam fora das contas (e são listados) os boots
com verificação do cartão, troca de DTB, etapa sem marca, `ERROR` do init, número de boot que pulou
(no `run`) ou evento `FAIL`; `--allow-fail <categoria>` aceita uma categoria de `FAIL`. No
`compare`, a diferença das medianas só conta quando é maior que a variação, que é o maior intervalo
(máximo menos mínimo) das duas séries; com menos de 3 boots de um lado não há veredito. O arquivo
guarda só tempos, número e `boot_id`, build, console e os nomes das marcas de exclusão.

## Energia: FIFO, perfis e `power.state` (game-governor)

Protocolo congelado na change `game-governor` (nó 1.1). Código: `lume/lume-core/src/power.rs`
(escritor), `powerstate.rs` (leitor), `powerconf.rs` (editor) e
`aports/lume-power/files/usr/libexec/lume/power-profiles.sh` (validador em shell, `source` pelo
`lume-power`).

### FIFO `/run/lume/power/cmd`

O `cmd` do contrato dos canais desde a `lume-integration` (tarefa 3.2, [`SERVICOS.md`](SERVICOS.md), seção 1):
antes a FIFO era `/run/lume/power` e hoje esse caminho é a pasta do serviço. Uma mensagem por linha, escrita
pelo `lume-ui` e pelo `lume-run` (grupo `game`):

| Mensagem | Quem | Efeito |
|---|---|---|
| `menu` | `lume-ui` | cenário menu |
| `idle` | `lume-ui` | cenário launcher parado |
| `game <sistema> <core> [<chave>]` | `lume-run`, antes do `exec` | cenário jogo (perfil pela `<chave>` do jogo, depois pelo `core`, depois pela classe do sistema, depois `game`); a chave é `lume_core::power::game_key` da ROM (FNV-1a 64 do caminho relativo a `ROMS/roms/`, `<sistema>/<arquivo>`, 16 dígitos hex; `game_key_of(sistema, caminho do gamelist)` dá a mesma), nunca o nome; uma linha de 3 palavras continua valendo |
| `game <sistema> <core> [overclock=off] [performance=on\|off]` | `lume-run`, num jogo do cartão 2 | o mesmo cenário, sem chave: as escolhas do jogo estão no `power.conf` do cartão dele, que o serviço (root) nunca abre. O `lume-run`, como `game`, lê só as linhas `overclock_game` e `performance_game` daquele jogo. O serviço aceita só essas palavras, no lugar das linhas do jogo; qualquer outra é ignorada, também `overclock=on`: um cartão não sobe o que o console não permite |
| `end` | `lume-run`, depois de o cgroup esvaziar | volta ao menu |
| `reload` | quem mudou o `power.conf` | relê os arquivos e reaplica o perfil do cenário (no jogo, só na próxima fronteira) |
| `suspend` | `lume-sleep` (8.3), depois do `sync` e antes de gravar em `/sys/power/state` | cenário `suspend` (device-fixes D11): guarda o cenário exato (sistema, core, chave), para o controlador e aplica o mais baixo do console: `scaling_min_freq` = `scaling_max_freq` = `cpuinfo_min_freq`, só o `cpu0`, GPU no menor degrau (`min_freq` = `max_freq`); o governor fica o do cenário anterior; sem piso de jogo. Já suspenso, é ignorada |
| `resume` | `lume-sleep` (8.3), logo depois de acordar | volta ao cenário guardado (o perfil de antes, o controlador do jogo religado); sem `suspend` antes, é ignorada |
| `controller <chave>` | o próprio serviço (o subshell do controlador) | o controlador saiu sozinho: o perfil do jogo de novo, sem ele (chave errada é ignorada) |
| `manual` | `lume-power set`/`auto` (root, pelo cabo) | relê `/run/lume/power.manual` (só o root grava): com um nome, aplica esse perfil já e em todo cenário (medição, D5); sem o arquivo, volta ao perfil do cenário |

O escritor abre o FIFO com `O_NONBLOCK`, sem criá-lo: sem o serviço (sem FIFO, sem leitor, pipe
cheio) a mensagem é descartada e o chamador segue. Espaço ou caractere de controle em
`<sistema>` e `<core>` vira `_`, vazio vira `-`. API: `lume_core::power::notify(&Message)`.

### Serviço `lume-power`

`/usr/bin/lume-power` (pacote `lume-power`), serviço do OpenRC no runlevel `boot` sob o
`supervise-daemon`. Ao subir guarda o padrão do kernel em `/run/lume/power.default`
(governor, `cpuinfo_min_freq`, `cpuinfo_max_freq`, `max_freq` do devfreq; um respawn o reusa),
cria o FIFO (grupo `game`, `0620`), mantém o FIFO aberto para leitura e escrita (o `read -t 60`
dorme até chegar mensagem e nunca vê fim de arquivo) e aplica o perfil `boot`. Cada perfil é
aplicado por cima do padrão do kernel (chave ausente = valor do kernel), na ordem do D4:
núcleos que faltam, `scaling_min_freq`/`scaling_max_freq` (descendo, o mínimo primeiro;
subindo, o máximo primeiro), governor, parâmetros do governor, núcleos a mais (nunca o `cpu0`),
`max_freq` da GPU; só escreve o que muda. Cenário sem perfil, perfil recusado e `enabled 0`
ficam no padrão do kernel; no jogo, sempre com `scaling_min_freq` no `game_min`. A bateria (a
fonte `power_supply` do tipo `Battery`) é lida a cada mensagem e a cada 60 s, sem processo novo.

O perfil `boot` (`governor=performance`, nunca os pontos de overclock; `fast-boot`, usuário,
2026-12-24) vale até o launcher avisar `menu`, logo depois do primeiro quadro na tela, e no
máximo 30 s (`PW_BOOT_MAX`): sem esse aviso o cenário `boot` volta ao padrão do kernel (evento
`profile: boot -> default`), e o clock nunca fica preso no máximo.

As telas de carregamento seguem a mesma regra (`fast-boot` D12, usuário, 2026-12-24): `loading on`
vem do launcher ao escolher um jogo e do `lume-run` ao abrir e ao fechar o jogo; `loading off`, do
`lume-run` no primeiro quadro do jogo. Num jogo vale o modo desempenho (evento
`profile: game -> game (performance loading on)`), fora dele o perfil `boot` (`profile: menu -> boot`).
O `menu` do launcher na tela encerra, e 30 s encerram sempre (`PW_LOAD_MAX`). O overclock só entra se já
estiver ligado para aquele jogo.

**Na imagem até a calibração (decisões do usuário, 2026-11-22, P-127 e P-129):** o
desligamento por bateria crítica do `lume-power` fica desligado (`PW_BAT_SHUTDOWN=0`), porque sem
a calibração do medidor e da estimativa em repouso ele não é confiável; vale o **aviso** de
bateria fraca (`warn`, 10%). A trava do boot fica só na versão **de emergência**, para um console
com a bateria vazia não ficar tentando ligar: só a tensão estimada, **abaixo de 3,30 V**, com ou
sem carregador, sem a regra da porcentagem (`BAT_GUARD=1`, `BOOT_MIN_PCT=0`,
`BOOT_MIN_UV=3300000` em `initramfs/lib/battery.sh`; meia bateria estimou 3,59 V no boot 253).
A linha do log do kernel fica `below the boot minimum (3300 mV est)`. O que segue descreve as
proteções calibradas (5% ou 3,45 V no `lume-power`, 7% ou 3,50 V no boot), que os testes cobrem
e que voltam com a P-127.

**Bateria (D7; game-experience-tuning 14.2, P-122):** lê `status`, `capacity`, a tensão
(`voltage_now`, ou `voltage_avg` no RK817 do R36S, que não tem `voltage_now`; abaixo de 2,5 V
não é leitura) e a corrente (`current_now`, ou `current_avg` no RK817). A tensão comparada é
uma **estimativa da tensão em repouso**, porque sob carga ela cai muito (80 a 165 mΩ medidos na
14.1: 3,53 V a 1,30 A contra 3,61 V a 0,37 A) e o medidor de carga do RK817 erra feio (53% a
3,42 V no início de um boot, 29% a 2,86 V no corte):
`est = tensão - corrente × ir_mohm` (padrão 110 mΩ). Os dois drivers usam o sinal do
`power_supply`: corrente positiva carregando, negativa descarregando (`rk817_charger`:
`current_avg` do ADC com sinal; `axp20x_battery`: `current_now` = corrente de carga, ou menos
a de descarga). Assim a descarga sobe a estimativa e a carga a baixa. Sem leitura de corrente,
ou com `ir_mohm=0`, não há compensação. Conta com `Discharging` e com `Not charging` sem
nenhuma outra fonte com `online` 1 (o RK817 diz `Not charging` quando a corrente média lê 0,
como a trava do boot decide). `Not charging` **com** carregador: só a tensão estimada conta
(um carregador fraco que não segura a bateria, como a USB do PC na 14.1, ainda leva ao
desligamento de proteção; a porcentagem, que fica perto de 0 depois de uma descarga funda, não
desliga um console carregando, e não há aviso). `Charging` e `Full` zeram o aviso e a contagem,
qualquer outro estado (`Unknown`) só zera a contagem. Aviso uma vez por descarga em `warn`
(10%). Leitura **crítica** = carga <= `critical` (5%) **ou** tensão estimada <= `critical_mv`
(3450 mV), o que vier primeiro. Duas leituras críticas seguidas desligam (um pico de carga não
basta); depois da primeira, a segunda vem em 10 s (`PW_CRIT_TICK`), não nos 60 s de sempre,
porque perto do fim a tensão cai depressa e o PMIC poderia cortar antes. Ao desligar: o evento
`power OK shutdown: battery critical (<n>%, <mV> mV, est <mV> mV)` (a tensão lida e a
estimada), a marca `ROMS/logs/.lowbattery-<console>` com o número do boot (como a da suspensão;
só com a `ROMS` montada para escrita) e o `poweroff`. O boot seguinte troca o `previous clean`
por `shutdown OK previous: low battery (boot <n>)` e apaga a marca. Com o desligamento
desligado (`shutdown=off` na linha `battery`, a opção do usuário, ou o padrão da imagem), a
primeira leitura crítica de cada descarga dá `power OK battery: critical, automatic shutdown off
(<n>%, <mV> mV, est <mV> mV)`, e o console segue até o corte do PMIC.

**Proteção de carga (`battery-tracking` D6 a D10, P-125), ligada de fábrica:** a cada leitura da
bateria, o serviço:
- põe o **teto** de tensão de carga do carregador em 4,10 V, em vez de 4,20 V. O teto fica no
  PMIC e vale também com o console desligado no carregador. O controle é o
  `constant_charge_voltage_max` do `rk817-battery` (patch de kernel do R36S) ou o `voltage_max`
  do `axp20x-battery`;
- **pausa** a carga com um carregador `online` quando ela chega a `limit` (80%) carregando, e a
  retoma abaixo de `limit` − 5 ou quando o carregador sai. O controle é o `charge_behaviour`
  (`inhibit-charge`/`auto`) do RK817 ou o `status` (`Not charging`/`Charging`) do AXP. O nível é
  a carga contada sobre a capacidade aprendida (`charge_now`/`charge_full`), ou a `capacity` sem
  contador;
- faz uma **carga completa de recalibração**, sem teto nem pausa, a cada 14 dias ou 15 ciclos de
  carga desde a última. O cartão guarda em `ROMS/system/lume/charge.state` a hora da última
  carga completa (`full <epoch>`) e a carga posta desde ela (`in_uah <µAh>`), gravada a cada
  décimo de ciclo. Um `Full` na tensão completa (na recalibração, ou com `cap=off`) zera a conta.

Eventos `power`:
- `OK battery: charge cap <mV> mV`, a cada mudança do teto;
- `OK battery: charge paused at <n>%` e `OK battery: charge resumed at <n>%`;
- `OK battery: full charge for calibration (<dias> days, <n> cycles)` e `OK battery: full charge
  for calibration done`;
- `FAIL battery: charge cap not supported (<arquivo>)` ou `FAIL battery: charge pause not
  supported (<arquivo>)`, uma vez, quando o driver recusa a escrita. A camada fica desligada até
  o próximo início do serviço.

Sem os controles (a `vm`), nada é escrito.

**Trava no boot (initramfs, `initramfs/lib/battery.sh`):** logo depois de montar `/proc`, `/sys`
e `/dev`, antes de procurar o cartão, criar ou montar qualquer partição, o `init` lê a fonte
`Battery` (`status`, `capacity`, `voltage_now` ou `voltage_avg`, `current_now` ou `current_avg`,
com o `read` do shell, sem processo novo nem espera) e estima a tensão em repouso como o
`lume-power` (`BAT_IR_MOHM=110`). Desliga na hora (`poweroff -f` do busybox), sem gravar nada no
cartão, com uma linha no log do kernel
(`lume: battery: <n>% <mV> mV est <mV> mV <charging|discharging>, below the boot minimum (7% or 3500 mV est); powering off`):
- **descarregando** (`Discharging`, ou `Not charging` sem nenhuma outra fonte com `online` 1):
  abaixo de **7% ou 3,50 V estimados**;
- **carregando** (`Charging`, `Full`, ou `Not charging` com carregador): abaixo de **3,50 V
  estimados**; a porcentagem não conta aqui, porque logo depois de uma descarga funda o medidor
  lê perto de 0% e bloquearia todo boot enquanto carrega. Com o console desligado o PMIC segue
  carregando. Era o laço da 14.1: num carregador fraco (VBUS de 4,5 V com quedas) o console
  subia a 0% e 3,07 V "Charging", o `lume-power` desligava em 2% e o RK817 religava 40 s
  depois.

O boot que não passou da trava não conta no `.boot`. Sem fonte de bateria (VM), estado
desconhecido ou valores ilegíveis, segue normal. Os limites ficam acima do crítico do
`lume-power` (5% e 3,45 V) de propósito: a bateria se recupera um pouco em repouso depois do
desligamento, e sem essa folga o console ligaria de novo para ser desligado um minuto depois (o
laço de boots do P-122). **Risco conhecido:** se o RK817 religar sozinho logo depois do
`poweroff` com o VBUS presente, a trava vira um laço curto só no initramfs (alguns segundos por
volta, nenhuma gravação no cartão, nada no `events.log`; só a linha no log do kernel) até a
bateria passar de 3,50 V estimados; é aceito, e se aparecer na prova a linha da trava se repete
no console serial.
**Suspensão (D11):** de `suspend` a `resume` as mensagens `menu`, `idle`, `game`, `end` e
`controller` esperam (são descartadas); `reload` e `manual` valem, sobre o perfil `suspend`, que
vence até o modo manual. Mensagem desconhecida é ignorada. Eventos: `power OK profile: <cenário
anterior> -> suspend` ao entrar e `power OK profile: suspend -> <perfil>` ao voltar (o perfil
restaurado, ex. `gba`, `menu`). Ao entrar e ao sair a bateria é lida na hora (duas leituras
seguidas no crítico desligam, como sempre: `power OK shutdown: battery critical (<n>%, <mV> mV, est <mV> mV)`;
com a `ROMS` só leitura a marca `.lowbattery-<console>` não é gravada). Com a
suspensão em `freeze` o processo também congela, então a leitura a cada 60 s só ocorre se algo
acordar o console; o que vale é a leitura da entrada e da saída (a conferir no aparelho, J2 e J3).
**`resume` perdido (2026-12-29):** quem abre a FIFO para ler leva a linha embora, e sem o `resume` o
console ficava no perfil `suspend` (120 MHz no GA36) até reiniciar. Enquanto suspenso, o serviço
confere `/run/lume/sleep/state` antes de cada mensagem e a cada 10 s acordado (`PW_WAKE_TICK`): com
`phase awake`, volta sozinho ao cenário anterior e registra `power FAIL resume message lost:
lume-sleep is awake`. Para ver o estado, ler só `/run/lume/power/state`, nunca `/run/lume/power/*`.
Eventos gravados antes de o `lume-logd` numerar o boot esperam em `/run/lume/power.early` e
entram no `events.log` com o número certo.

**Controlador pela carga (D12):** num perfil de jogo com `controller=load`, o serviço aplica o
perfil e liga o `/usr/bin/lume-powerctl` (pacote `lume-powerctl`, C, por arquitetura) num
subshell que espera por ele. O controlador põe o governor em `userspace`, começa no maior
degrau permitido e, a cada 250 ms, lê `utime`+`stime` de todas as threads dos processos do
cgroup de jogo mais novo (`/sys/fs/cgroup/lume/game-*`, pelo `mtime`) e toma a thread mais
ocupada (o "processo principal" é o dono dela: o runner que o `lume-run` executa no cgroup).
Sobe um degrau de `scaling_available_frequencies` depois de 1 s acima de 85% de um núcleo,
desce um depois de 3 s abaixo de 50%, sempre entre o `min` do perfil (o `scaling_min_freq` já
com o piso de jogo) e o `max`, e nunca acima do `scaling_max_freq` atual (o teto térmico, lido a
cada amostra). Roda com `nice -10`. Termina no SIGTERM (`end=stop`, o serviço o para antes do
perfil seguinte), quando o cgroup do jogo esvazia ou some (`end=game`), sem jogo em 10 s
(`end=no-game`), com o serviço morto (`end=owner`) ou com outro governor posto por fora
(`end=governor`, código 4). Sem `userspace` em `scaling_available_governors` ele recusa (código
3, nada muda). Ao sair, imprime o tempo em cada degrau, que o subshell grava como
`power OK controller: ...` (ou `FAIL controller: exit <código>: ...`); se ele saiu sozinho, o
subshell manda `controller <chave>` ao FIFO do próprio serviço, que reaplica o mesmo perfil sem
o controlador (`profile: game -> <perfil> (without controller)`), sem laço de espera. A saída do
controlador fica em `/run/lume/powerctl.out`.

**Controlador por gargalo (D17):** com `controller=auto`, o mesmo binário roda com `--mode auto`,
a faixa da GPU do perfil (`--gpu-min`, `--gpu-max`, o diretório do devfreq em `--gpu`) e
`--state /run/lume/powerctl/state`; no R36S o serviço liga antes o `profiling` do `panfrost`.
Uma decisão por segundo, com três sinais de fora do jogo: a thread mais ocupada da CPU (como
acima), a ocupação da GPU (o maior `drm-engine-*` do `fdinfo` dos arquivos do DRM que o jogo
tem abertos, `/proc/<pid>/fd` -> `/dev/dri/*`, achados a cada 2 s, um cliente por
`drm-client-id`) e os quadros entregues (`drm-page-flips` do mesmo `fdinfo`, patch 0036; alvo =
maior ritmo dos últimos 30 s, queda = abaixo de 90% dele). Regras: recurso acima de 85% sobe
um degrau; queda de quadros em duas janelas seguidas sem recurso saturado sobe o mais ocupado se ele passa de 50%
(`pacing`), senão é `sync` (vsync, áudio, painel: não sobe nada); recurso abaixo de 50% por 3 s,
sem queda por clock e sem subida nos últimos 5 s, desce um; nunca acima do teto térmico.
Falha de som (`sound`, 2026-12-30; hoje só no GA36, porque o R36S não usa o controlador): com o RetroArch aberto, uma pergunta `GET_STATUS` por janela lê o contador
`audio_short` (patch 0017). Se ele sobe, a CPU sobe dois degraus na hora e o degrau que falhou fica abaixo de um piso
por 2 minutos; uma falha até 1 minuto depois do fim do piso dobra o prazo seguinte, até 16 minutos. Não contam os
5 s seguintes ao começo do jogo, a uma pausa, a um menu ou ao sono, o avanço rápido, e a janela com a CPU abaixo de
50% (cartão, troca de fone). No teto nada sobe nem fica preso: só conta em `sound_top`. A resposta traz o nome do
jogo, que nunca é guardado.
A CPU vai pelo `scaling_setspeed`; a GPU pelo `min_freq` do devfreq (o `simple_ondemand` segue
livre acima dele), devolvido ao parar. Faixa de um degrau = recurso travado, não controlado (a
CPU fica no governor do perfil). Sem `drm-page-flips` ele vira o controlador pela carga nos dois
recursos. A linha ao parar:

```
power OK controller: cpu: 1008000=12.0s 912000=3.0s gpu: 384000000=4.0s 240000000=11.0s up=2 down=3 bottleneck cpu=1 gpu=2 pacing=0 thermal=0 memory=0 sync=0 sound=0 sound_top=0 mem_min=412000k end=stop
```

`/run/lume/powerctl/state` (reescrito a cada segundo enquanto o controlador vive, apagado ao
parar; para a barra de status e a tela futura). É um `state` do contrato desde a `lume-integration` (tarefa 3.2,
[`SERVICOS.md`](SERVICOS.md) seção 1), com `version 1` e o `pid` do controlador no topo; o caminho antigo
`/run/lume/powerctl.state` é uma ligação simbólica para ele:

```
version 1
pid 4321
mode auto
cpu_khz 912000          # degrau atual (ou o clock atual, com a CPU travada)
cpu_load 63             # % de um núcleo da thread mais ocupada, -1 sem amostra
gpu_hz 240000000        # piso atual da GPU (ou o clock atual, travada), -1 sem devfreq
gpu_busy 41             # %, -1 sem drm-engine-*
fps 59.9                # -1.0 sem drm-page-flips
fps_target 60.0
bottleneck gpu          # none, cpu, gpu, pacing, thermal, memory, sync ou sound
mem_avail_kb 412000     # MemAvailable; memory = abaixo de 32 MiB (só diagnóstico, D19)
```

**Tempo por degrau no jogo (overclock-and-factory-settings 2.10):** em todo jogo, com qualquer
perfil e com ou sem controlador, o serviço guarda no começo do cenário `game` (mensagem `game`,
ou `resume` de volta a um jogo) o tempo acumulado pelo kernel em cada degrau e, no fim (`end`,
`menu`, `idle`, `suspend` ou um novo `game` sem `end`), grava uma linha com a diferença, antes do
evento do perfil seguinte:

```
power OK game steps: cpu: 816000=4.0s 1008000=12.3s gpu: 480000000=40.1s 520000000=55.0s oc=on
```

- `cpu:` vem do `cpu0/cpufreq/stats/time_in_state` (`<kHz> <tempo>` por linha; o tempo em
  unidades de USER_HZ, 10 ms no arm e no arm64: `nsec_to_clock_t` em `cpufreq_stats.c`; precisa
  de `CONFIG_CPU_FREQ_STAT`, ligado nos dois consoles); `gpu:` vem do `trans_stat` do devfreq da
  GPU (a última coluna de cada linha de degrau, em ms: `jiffies64_to_msecs` em `devfreq.c`).
- Segundos com uma casa (arredondados), na ordem da tabela do kernel, só os degraus com pelo menos
  0,1 s no jogo; `oc=` é o modo overclock com que o jogo começou. É aqui que aparece o tempo no
  ponto da fábrica (GPU em 520 MHz no R36S, CPU em 1344 MHz no GA36).
- Sem um dos arquivos (kernel sem as estatísticas, console sem devfreq), aquela metade sai da
  linha; sem nenhum, ou sem tempo em degrau algum, não há linha. Nada no menu, no launcher, no
  ocioso nem na suspensão; uma troca de perfil dentro do jogo (modo manual) não corta a conta. A
  suspensão fecha a conta do jogo e a volta abre outra. Parar o serviço no meio do jogo não grava
  a linha.
- Custo: um laço de `read` por arquivo no começo e outro no fim, com a aritmética do shell, sem
  processo novo por degrau.

**Escalonamento no jogo (lume-gpu D11 item 5):** com as chaves de escalonamento no perfil do jogo
(ver "Arquivo de perfis"), o serviço, depois de aplicar o perfil (e de ligar o controlador),
move as IRQs e os serviços de fundo na hora; a afinidade da thread do emulador e o `uclamp` vão
na hora e de novo em cada rodada da prioridade do jogo (as threads só existem depois do `exec`),
cada thread uma vez por jogo. Antes do perfil seguinte (fim do jogo, menu, suspensão, modo
manual) tudo é desfeito: cada valor é guardado antes de mudar em `/run/lume/powersched.saved`
(`irq <n> <cpus>`, `task <tid> <máscara>`, `uclamp <tid> <min> <max>`, `rt min <valor>`) e escrito de volta na
ordem inversa; thread que já acabou é pulada (conta como `gone`). O arquivo sobrevive a uma
queda do serviço, e a próxima partida o desfaz. Na volta da suspensão as chaves são aplicadas
de novo. Afinidade pelo `taskset -p` (busybox), IRQ pela escrita em
`/proc/irq/<n>/smp_affinity_list`, `uclamp` pelo `lume-powerctl uclamp <tid> [<min|-> <max|->]`
(imprime o `<min> <max>` anterior; sai com 5 sem `CONFIG_UCLAMP_TASK`). Nenhum processo novo
fica rodando, nada muda no boot, e um perfil sem as chaves não executa nada disso. Eventos
(`power`, em inglês):

```
power OK sched: rt_min 1024 -> 0
power OK sched: irq 25 (mmc0) cpus 0-3 -> 0-2
power OK sched: background logd: 2 threads -> cpus 0-2
power OK sched: game thread 812 affinity f -> 8 (cpus 3)
power OK sched: uclamp min=256 max=- on 9 threads
power OK sched: restored 13 settings, 9 gone
```

Falhas, uma linha cada, e o jogo segue: `FAIL sched: irq <nome> not found`,
`FAIL sched: irq <n> (<nome>): no smp_affinity_list`, `FAIL write <caminho> <cpus> failed`,
`FAIL sched: background <nomes>: <n> threads refused the affinity`,
`FAIL sched: game thread <tid> affinity failed`, `FAIL sched: uclamp not supported by the kernel`
(uma por jogo), `FAIL sched: rt_min not supported by the kernel`, `FAIL sched: uclamp of thread <tid> failed`,
`FAIL sched: restoring the affinity|uclamp of thread <tid> failed`.

Linha de comando (root, pelo cabo): `lume-power set <perfil|default>` (modo manual da
medição: aplica já e mantém até `auto` ou reboot), `lume-power auto`, `lume-power reload`,
`lume-power status` (imprime o `power.state`).

### Arquivo de perfis

Duas camadas: `/usr/share/lume/power/<console>.conf` (imagem) e, por cima, o
`ROMS/system/lume/power.conf` (cartão, escrito à mão ou pela interface; é de um console só: se o cartão vai
para o outro, o `lume-power` o guarda em `power-<console>.conf` e usa o deste, `second-card` D27). Uma entrada por linha;
linhas em branco e `#` (inclusive no fim da linha) são ignorados.

```
profile <nome> chave=valor...   governor min max cores gpu_min gpu_max up_threshold
                                sampling_down_factor rate_limit_us controller=load|auto
                                max_oc gpu_max_oc (tetos do jogo com o modo overclock)
                                e as chaves de escalonamento, opcionais (só no jogo):
                                game_cpus uclamp_min uclamp_max rt_min irq (repetível) background
                                background_cpus
class <sistema> <perfil>        perfil da classe do sistema
core <core> <perfil>            exceção por core
game <chave> <perfil>           perfil de um jogo (só no cartão; chave de 16 dígitos hex)
battery warn=<%> critical=<%> [critical_mv=<mV>] [ir_mohm=<mΩ>] [shutdown=on|off]
                                critical <= warn <= 100; critical_mv 0 (desliga o limite de
                                tensão) ou 3000..4000, padrão 3450; ir_mohm 0..500 (0: sem
                                compensação pela corrente), padrão 110; shutdown: o
                                desligamento automático, opção do usuário (battery-tracking
                                6.10), padrão o da imagem (hoje off, P-127)
charge [limit=<%>] [cap=on|off] proteção de carga (battery-tracking, P-125): limit 50..100,
                                padrão 80 (100: sem pausa); cap on (padrão) ou off
overclock on|off                modo overclock (overclock-and-factory-settings D2): on libera os
                                pontos de clock acima do teto de hoje; padrão off (imagem)
overclock_system <sistema> on|off   overclock de um sistema (D10): vale acima da global; a imagem
                                liga no `psp`, no `n64` e no `saturn`
overclock_game <chave> on|off   overclock de um jogo (overclock-and-factory-settings D7): vale no
                                jogo acima do sistema e da linha `overclock`; <chave> é a
                                `game_key` de 16 dígitos hex; sem a linha o jogo segue o sistema
                                e depois a global
performance on|off              modo desempenho (overclock-and-factory-settings D9): on, o jogo
                                roda no governor performance no topo permitido; padrão off
performance_system <sistema> on|off   modo desempenho de um sistema: vale acima da global
performance_game <chave> on|off modo desempenho de um jogo: vale acima do sistema e da global
enabled 0|1
idle after=<segundos>           0 desliga
limit game_min=<khz>            piso de jogo; só no arquivo da imagem
```

- `min` e `max` em kHz na tabela de `scaling_available_frequencies` (ou entre
  `cpuinfo_min_freq` e `cpuinfo_max_freq` sem tabela), `gpu_min` e `gpu_max` em Hz na tabela
  do devfreq, `governor` em `scaling_available_governors`, `cores` de 1 ao número de núcleos,
  `min` <= `max`, `gpu_min` <= `gpu_max`. Ajuste manual por recurso (D18): `min=max` trava a
  CPU, `gpu_min=gpu_max` trava a GPU; com `controller=auto`, o controlador escolhe dentro da
  faixa de cada recurso que tenha mais de um degrau.
- `game <chave> <perfil>` só vale no `power.conf` (na imagem é recusado), com a chave de 16
  dígitos hex; precedência no jogo: `game`, `core`, `class`, perfil `game`.
- Um perfil inválido é recusado inteiro. A linha do cartão recusada deixa a da imagem valer;
  `class`/`core` que apontam para perfil recusado ou desconhecido são recusadas (a classe usa o
  perfil `game`). Linha desconhecida é registrada e ignorada. O cartão vale por chave: `profile
  <nome>`, `class <sistema>`, `core <core>`, `game <chave>`, `battery`, `charge`, `overclock`,
  `overclock_system <sistema>`, `overclock_game <chave>`, `performance`,
  `performance_system <sistema>`, `performance_game <chave>`, `idle`, `enabled`.
- `overclock_system <sistema> on|off` (overclock-and-factory-settings D10, tarefa 9.1) vale nas duas
  camadas e por sistema, com as regras do `performance_system`. A imagem dos dois consoles traz
  `overclock off` e `overclock_system n64 on`; `psp` e `saturn` ficam `on` só no R36S. No jogo, a ordem é a
  linha do jogo, a do sistema e a global, e o evento do perfil diz `(overclock game|system|global on|off)`.
- `overclock` vale nas duas camadas, com a mesma gramática do `charge` (linha da imagem, a do
  cartão por cima, por chave). Só `on` ou `off`, exatamente: `overclock yes`, `overclock` sem
  valor ou com palavra a mais é recusada, e a linha da imagem continua valendo. A recusa sai no
  `event power` como `FAIL <origem>: rejected overclock -: overclock needs on|off`, por
  exemplo `card: rejected overclock -: overclock needs on|off`.
- `overclock_game <chave> on|off` (overclock-and-factory-settings D7, tarefa 6.2) vale nas duas
  camadas e por chave (`overclock_game <chave>`): a linha do cartão cobre a da imagem para o
  mesmo jogo, e dentro de um arquivo vale a primeira linha válida da chave (como no `game`; o
  editor nunca deixa duas). A `<chave>` são exatamente 16 dígitos hex minúsculos
  (`lume_core::power::game_key`, nunca o nome) e o valor só `on` ou `off`. A recusa sai como
  `FAIL <origem>: rejected overclock_game <chave|->: overclock_game needs <key> on|off` (palavra
  a mais, a menos ou valor fora de `on|off`) ou `... overclock_game key <chave> is not 16 hex
  digits`; a linha válida do outro arquivo continua valendo. A linha aceita sai no
  `pp_load` como `overclock_game <origem> <chave> on|off`, que o serviço lê com
  `pw_rec overclock_game <chave>`. A linha é por jogo: no jogo ela vale acima da global
  (tarefa 6.3); sem a linha, ou sem chave no evento `game`, vale a global; fora do jogo nada
  muda. A escolha é fixada na fronteira do jogo, como a global: um `reload` no meio do jogo
  vale a partir do próximo. A troca de perfil de um jogo diz de onde veio a escolha:
  `OK profile: <cenário> -> <perfil> (overclock game on|off)` com a linha do jogo,
  `... (overclock global on|off)` sem ela (depois do `(manual)` quando houver). "Padrão" na tela é a ausência da linha: o editor
  (`Setting::GameOverclock { key, on: None }`) apaga as linhas do jogo e deixa o resto do
  arquivo byte a byte; a leitura é `PowerConf::game_overclock(chave)`.
- **Modo desempenho (overclock-and-factory-settings D9, tarefas 8.2 e 8.3):**
  - **Formato.** São três linhas, nas duas camadas e no molde do `overclock`: `performance on|off` (global, a imagem traz `off`), `performance_system <sistema> on|off` e `performance_game <chave> on|off`. Cada linha vale por item (`performance_system <sistema>`, `performance_game <chave>`): a do cartão cobre a da imagem, e dentro de um arquivo vale a primeira linha válida.
  - **Valores aceitos.** O valor é só `on` ou `off`. O sistema é uma palavra sem `=`, e a chave são os 16 dígitos hex da `game_key`.
  - **Recusas.** Saem como `FAIL <origem>: rejected <tipo> <item|->: performance needs on|off`, `... performance_system needs <system> on|off`, `... performance_system <x> is not a system name`, `... performance_game needs <key> on|off` ou `... performance_game key <chave> is not 16 hex digits`. Com a recusa, a linha válida do outro arquivo continua valendo.
  - **`power.state`.** Publica a global como `performance <origem> on|off`, ou `performance default off` sem a linha, e as linhas de item como o `pp_load` as dá.
  - **Precedência.** Só no jogo, e fixada na fronteira dele: um `reload` vale a partir do próximo jogo. A ordem é a linha do jogo, depois a do sistema (o `<sistema>` do evento `game`), depois a global. O modo manual da medição e os perfis desligados (`enabled 0`) não usam o modo.
  - **Ligado.** O perfil do jogo passa a usar o governor `performance`, com `min` e `max` no topo da tabela. O topo é cortado ao teto mainline, a menos que o modo overclock valha para o jogo (então vai ao ponto de overclock). O controlador não sobe, os parâmetros do governor do perfil saem e a GPU fica sem piso (`min_freq` no degrau mais baixo), com o teto do perfil. As chaves de escalonamento do perfil continuam valendo.
  - **Log.** A troca de perfil do jogo termina com `(performance game|system|global on|off)`, depois do `(overclock ...)`.
  - **Editor.** O `PowerConf` tem `Setting::Performance`, `Setting::SystemPerformance { system, on }` e `Setting::GamePerformance { key, on }`; nos dois últimos, `on: None` ("Padrão") apaga as linhas do item. A leitura é por `performance()`, `system_performance(sistema)` e `game_performance(chave)`, e o `PowerState::performance` dá a global.
- **Teto mainline e modo overclock (overclock-and-factory-settings D1, D2):** os pontos de
  fábrica (`pp_oc_points` no `power-profiles.sh`, a fonte única: R36S GPU 520 MHz, GA36 CPU
  1344 MHz) estão no device tree. Todo degrau da tabela no ponto ou acima dele é de overclock;
  o teto mainline é o maior degrau abaixo (R36S GPU 480 MHz, GA36 CPU 1200 MHz).
  - A primeira coisa que o serviço faz, antes de ler os perfis, é baixar o `scaling_max_freq`
    (GA36) e o `max_freq` do devfreq da GPU (R36S) ao teto mainline, se estiverem acima: a
    janela do boot em que o governor do kernel poderia usar o ponto fecha aí.
  - Em todo perfil, `min`, `max` e `gpu_max` acima do teto são cortados para ele; quando o
    valor veio do perfil (e não do padrão do kernel), sai a linha `OK profile <perfil>:
    <chave>=<valor> needs overclock mode, capped at <teto>`.
  - Só um jogo com `overclock on` passa do teto: o `max_oc` (kHz) e o `gpu_max_oc` (Hz) do
    perfil viram o `max` e o `gpu_max` dele (um `max`/`gpu_max`/`min` explícito acima do teto
    também vale). Launcher, menu, idle e suspensão ficam sempre no teto mainline. Sem o modo,
    `max_oc` e `gpu_max_oc` não fazem nada, sem linha no log.
  - `max_oc` e `gpu_max_oc` são validados como `max` e `gpu_max` (ponto da tabela; `min` <=
    `max_oc`, `gpu_min` <= `gpu_max_oc`), então só valem com o device tree que tem os pontos.
  - Piso de GPU nunca num ponto de overclock, com ou sem o modo (um piso de GPU travou o R36S
    nos boots 311 e 312): `gpu_min` acima do teto é cortado com `OK profile <perfil>:
    gpu_min=<Hz> is an overclock point, never a floor: capped at <Hz>`, e o `--gpu-max` do
    controlador (que mexe no piso) para no teto mainline; o `simple_ondemand` sobe ao ponto
    sozinho. O `--max` do controlador é o teto escrito (`max_oc` no modo, o mainline sem ele).
  - O modo é lido a cada carga e `reload`, mas vale na fronteira de cenário seguinte, como um
    perfil: ligado durante um jogo, vale no próximo; desligado, o teto mainline volta no fim
    do jogo (o menu) e no próximo jogo. As proteções térmicas do kernel não mudam.
  - Perfis da imagem: GA36 `game` e `heavy` com `max_oc=1344000`; R36S `game` (só com essa
    chave: sem o modo é o padrão do kernel) e `heavy` com `gpu_max_oc=520000000`.
- **Piso:** todo perfil usado em jogo (`game` e os alvos de `class`/`core`/`game`, de qualquer camada)
  sem `min` recebe `min=<game_min>`; `min` ou `max` abaixo do piso recusa o perfil. Perfis só de
  boot, menu e idle não têm piso. `limit` no `power.conf` é registrado e ignorado. Se o
  `game_min` não é um OPP, o arquivo da imagem é recusado inteiro e o piso vira o maior OPP
  <= 600 MHz. Sem `limit` não há piso (R36S). O serviço mantém `scaling_min_freq` no piso
  efetivo também para um perfil de jogo recusado e com `enabled 0`.
- **Escalonamento (lume-gpu D11 item 5):** chaves opcionais, que só valem num jogo e nunca mexem
  em clock (o clock continua do perfil e do controlador). `<cpus>` é uma lista de núcleos
  (`3`, `0-2`, `0,2-3`), cada um abaixo do número de núcleos e, se o perfil tem `cores=`,
  abaixo dele.
  - `game_cpus=<cpus>`: afinidade da thread do emulador, a thread principal do processo raiz
    do cgroup do jogo (o que tem o pai fora dele: o runner que o `lume-run` executou; no
    RetroArch é a thread que roda o core). Num runner que é um script (ports), a raiz é o
    script, e a chave não serve.
  - `uclamp_min=<0..1024>`, `uclamp_max=<0..1024>` (`min` <= `max`): o `uclamp` de todas as
    threads do cgroup do jogo, pelo `lume-powerctl uclamp` (`sched_setattr`). Precisa de
    `CONFIG_UCLAMP_TASK` no kernel, que os dois consoles **ainda não têm** (nó 5.5): sem ele
    sai uma linha `FAIL sched: uclamp not supported by the kernel` por jogo e o resto segue.
  - `rt_min=<0..1024>`: quanto do clock o `schedutil` dá enquanto uma thread de tempo real está
    pronta para rodar (`kernel.sched_util_clamp_min_rt_default`; 1024, o máximo, no kernel). Só faz
    diferença num perfil com `schedutil`. É um valor do kernel inteiro: entra ao abrir o jogo e
    volta no fim, na suspensão e depois de uma queda do serviço (`emulator-code-tuning` 7.17). No modo
    desempenho (escolha do usuário, partida ou tela de carregamento) ele não é aplicado. O R36S usa:
    512 no perfil `game`, 0 no `light` (GBA e SNES) e nada no `full` (Saturn) e no `heavy`.
  - `irq=<nome>@<cpus>`, repetível: `smp_affinity_list` de cada IRQ cuja linha em
    `/proc/interrupts` tem esse nome de ação (ex. `mmc0`, `1c40000.gpu`).
  - `background=<comm>[,<comm>...]` com `background_cpus=<cpus>` (as duas juntas): todas as
    threads dos processos com esses nomes (`/proc/<pid>/comm`) vão para esses núcleos, fora
    do núcleo do jogo.
  - O ajuste do `schedutil` é o `rate_limit_us` (o único parâmetro dele no kernel 7.3), que já
    é uma chave de perfil e vale em todo cenário.

  Fora o `rt_min` do R36S, os perfis da imagem **não** usam essas chaves: os valores saem das medições (nó 5.10). Exemplo
  para o GA36 (4 núcleos), num `power.conf` de teste:

  ```
  profile snes controller=auto rate_limit_us=2000 game_cpus=3 irq=mmc0@0-2 background=logd background_cpus=0-2 uclamp_min=256
  class snes snes
  ```

  O jogo do SNES roda com a thread do RetroArch no `cpu3`, a IRQ do cartão e o `logd` nos
  `cpu0-2` e, com um kernel com `uclamp`, as threads do jogo com o piso de utilização em 25%.

Validador (`power-profiles.sh`): `pp_load <imagem> [cartão]` imprime os registros aceitos e os
`refused`, e sai com 0 (tudo aceito), 1 (algo recusado) ou 2 (imagem ilegível ou recusada
inteira); `pp_floor <imagem>` imprime o piso efetivo em kHz; `pp_state <console> <imagem>
[cartão]` imprime o `power.state`. Cada recusa vai também para `pp_log FAIL`, que o serviço liga
ao `event power`. `PP_SYS` troca a raiz do sysfs nos testes (`tests/unit/test_power_profiles.py`).

### `/run/lume/power/state`

Gravado pelo serviço a cada carga e troca de perfil (legível pelo grupo `game`), uma chave por
linha, `<chave> <valor...>`; leitores ignoram chaves desconhecidas. Desde a `lume-integration` (tarefa 3.2) é o
`state` do contrato ([`SERVICOS.md`](SERVICOS.md), seções 1 e 19): começa com `version 1` e `pid <serviço>`, e o
caminho antigo `/run/lume/power.state` é uma ligação simbólica para ele:

```
version 1
pid 812
console ga36
enabled default 1                       # enabled <origem> 0|1; origem image, card ou default
cpu_freqs 120000 240000 ...             # kHz
cpu_governors performance schedutil ...
cpu_cores 4
gpu_freqs 144000000 ...                 # Hz, vazio sem devfreq
game_min 600000                         # piso efetivo; ausente sem piso
limit image game_min=600000
profile <origem> <nome> chave=valor...  # perfis em vigor, com o piso já em min=
class <origem> <sistema> <perfil>
core <origem> <core> <perfil>
game card <chave> <perfil>              # perfis por jogo, só a chave
battery <origem> warn=10 critical=5 critical_mv=3450 ir_mohm=110   # default sem linha battery
shutdown off                            # desligamento por bateria crítica em vigor (on|off)
charge <origem> limit=80 cap=on         # default sem linha charge
charge_pause on                         # on: o console pausa a carga no limit (GA36); off: só o teto (R36S)
overclock default off                   # overclock <origem> on|off; default sem linha overclock
overclock_points gpu=520000000          # pontos que o modo libera neste console: R36S gpu=<Hz>, GA36
                                        # cpu=<kHz> (cpu=1344000); ausente em console sem ponto
performance image off                   # performance <origem> on|off; default sem linha performance
performance_system card psp on          # modo desempenho por sistema, quando houver a linha
performance_game card <chave> off       # modo desempenho por jogo, só a chave
idle default after=120                  # idle <origem> after=<s>
scenario game                           # boot, menu, idle ou game
current heavy                           # perfil em vigor, - se nenhum
manual heavy                            # só no modo manual (lume-power set)
refused <origem> <tipo> <nome|-> <motivo...>
```

Leitor: `lume_core::powerstate::PowerState::read`. Editor do `power.conf`
(`lume_core::powerconf`): troca ou acrescenta uma linha (`profile`, `class`, `core`, `game`,
`battery`, `charge`, `overclock`, `overclock_game`, `performance`, `performance_system`,
`performance_game`, `idle`, `enabled`) depois de validar contra o `power.state` (valores do console, piso), mantém
comentários, ordem e linhas desconhecidas byte a byte e grava de forma atômica (temporário na
mesma pasta, `fsync`, `rename`); depois a interface manda `reload`.

## Coletor: `lume-logd` e `lume-logd`

O serviço `lume-logd` (shell, `lume-core`) abre o boot, grava o retrato do hardware, confirma o
device tree e então passa o laço de amostras ao `lume-logd` (C, APK `lume-logd`,
`/usr/bin/lume-logd run`), que a cada `interval` grava a linha de métricas, as linhas `fe=` e
`usb:` do rastreio e os eventos da amostra, e rastreia as mensagens do kernel (`k [...]`) direto
do `/dev/kmsg`, durante a espera. O formato é o mesmo das seções abaixo. Para o trabalho raro
ele chama o shell de volta: `logd flush` (a descarga a cada `flush` s, numa troca de estado do
frontend e enquanto ele não responde), `logd snapshot <pid> <estado>` (o retrato detalhado de um
RetroArch travado) e `logd kick` (reabilitar a interrupção da tela mascarada; saída 0 = a tela
voltou, 1 = gravou sem efeito, 2 = nada gravado).

A descarga não segura as amostras nem a recuperação da tela (`emulator-code-tuning` 7.12). A de
cada `flush` s roda como filho, em `nice` 19 e com o cartão na classe ociosa, e é recolhida numa
amostra seguinte; a de falha e a última são esperadas por até 4 s. Só uma roda por vez: enquanto
isso as linhas ficam na RAM. Passando de 60 s, sai uma vez `logs FAIL the write to the card is
taking over 60 s: the lines wait in RAM`, e no fim `logs OK the write to the card ended after <n> s`.
Ao desligar, o `logd stop` espera até 5 s pela que ficou para trás (`flush.lock`), para as linhas
das duas não se misturarem. Sem o binário (imagem antiga), o laço em shell
roda como antes. Custo medido no GA36 (game-governor 1.2): 0,8% de um núcleo no launcher parado
e 0,9% num jogo.

## `metrics/boot-<n>.csv`

CSV com cabeçalho, uma linha a cada `interval` segundos. As colunas que dependem do
hardware são descobertas a cada boot, e o cabeçalho de cada arquivo diz quais existem.

| Coluna | Conteúdo |
|---|---|
| `time` | data e hora local (`AAAA-MM-DDTHH:MM:SS`); o fuso é o de `ROMS/system/etc/timezone`, que o `lume-persist` aplica no boot e o coletor relê a cada amostra (as primeiras linhas do boot, antes disso, saem em UTC) |
| `uptime_s` | segundos desde o boot |
| `temp_<zona>_c` | uma por zona térmica: temperatura em °C (ex.: `temp_cpu_thermal_c`) |
| `freq_<política>_mhz` | uma por política de cpufreq: frequência atual em MHz (ex.: `freq_policy0_mhz`) |
| `cpu<N>_pct` | uma por núcleo: ocupação em % desde a amostra anterior |
| `mem_avail_mb` | memória disponível (MemAvailable) em MiB |
| `swap_used_mb` | swap em uso em MiB |
| `bat_pct` | carga da bateria em % (vazio sem bateria) |
| `bat_mv` | tensão da bateria em mV |
| `bat_ma` | corrente da bateria em mA |
| `bat_status` | `Charging`, `Discharging`, `Full`… |
| `frontend` | `launcher` (a interface do lume-launcher na tela), `menu`, `game`, `paused`, `no_answer` (RetroArch sem resposta), `other` (outro frontend) ou `stopped` |
| `core` | no RetroArch, o sistema que o core informa no `GET_STATUS` (`nes` com o fceumm, não o nome do core; o core exato está no evento `game` do `events.log`); vazio fora de jogo; num runner nativo do launcher, o nome do runner (`love`, `sh`) |
| `content` | nome do jogo em execução (vazio fora de jogo); sempre vazio com o lume-launcher |
| `fps` | quadros por segundo do jogo desde a amostra anterior: diferença do contador de quadros do `GET_STATUS` (patch 0004 do RetroArch) dividida pelo tempo. Num jogo nativo do launcher (PPSSPP, ports, LÖVE), sem RetroArch, é o `fps` da última janela do controlador de gargalo (`/run/lume/powerctl/state`, trocas de quadro do DRM). Vazio no menu, na pausa, na primeira amostra de um jogo do RetroArch, quando o contador recomeça e, no jogo nativo, sem o controlador, com o estado parado há mais de 10 s ou sem trocas de quadro registradas |
| `fps_nominal` | FPS nominal do core (linha `Geometry: ... FPS:` do log do RetroArch), para comparar com `fps`; vazio fora de jogo e nos jogos nativos |
| `lume_ui_rss_kb` | memória residente da interface do launcher (`lume-ui`) em KiB; vazio quando ela não está rodando (durante um jogo) |
| `lume_ui_cpu_pct` | CPU do `lume-ui` em % de um núcleo desde a amostra anterior; vazio na primeira amostra |
| `lume_run_rss_kb` | memória residente do supervisor (`lume-run`) em KiB |
| `lume_run_cpu_pct` | CPU do `lume-run` em % de um núcleo |
| `input_rss_kb` | memória residente do daemon de entrada (`lume-input`) em KiB |
| `input_cpu_pct` | CPU do `lume-input` em % de um núcleo |
| `bat_mah` | carga contada pelo medidor da bateria em mAh (`charge_now`; `battery-tracking` D1), mais precisa que a % (1% são ~31 mAh no R36S); vazio quando o medidor não tem contador |
| `bat_full_mah` | capacidade aprendida pelo medidor em mAh (`charge_full`), para ver a calibração e o desgaste; vazio sem ela |

Na VM não há cpufreq, zonas térmicas nem bateria, e essas colunas não aparecem.

## `trace/boot-<n>.log`

Serve para descobrir **onde** o RetroArch parou quando o aparelho congela. Cada linha
começa com a hora (`HH:MM:SS`). Uma linha por amostra (a cada `interval` segundos):

```
10:46:08 fe=no_answer pid=312 st=S utime=412 stime=96 threads=5 dri_fds=1 gpu_mhz=384 vblank=2842 pcm=RUNNING/48000/46.12/2211840 tasks= 312:S:do_poll 318:S:futex_wait_queue
```

| Campo | Conteúdo |
|---|---|
| `fe` | o mesmo estado da coluna `frontend` das métricas |
| `pid` | processo do RetroArch (`-` se não há) |
| `st` | estado do processo: `R` rodando, `S` dormindo, `D` preso no kernel, `Z` zumbi |
| `utime`, `stime` | tempo de CPU do processo em ticks (100 por segundo), em modo usuário e kernel |
| `threads` | número de threads |
| `dri_fds` | descritores abertos em `/dev/dri/` (mais de um pode indicar o dispositivo herdado do processo anterior) |
| `gpu_mhz` | frequência da GPU (devfreq) em MHz; vazio sem devfreq. Mostra se o clock da GPU mudou quando o jogo abriu |
| `vblank` | soma das interrupções do controlador de vídeo (`lcd-controller`, o vblank); vazio sem ele (VM). Com o display vivo, sobe ~55 por segundo; **parada, a tela congelou** |
| `pcm` | primeira reprodução de áudio aberta, como `estado/taxa/uptime/hw_ptr` (`-` sem nenhuma). O `uptime` é o de `/proc/uptime`, lido logo antes do `hw_ptr`, que conta os quadros que o hardware já consumiu; entre duas linhas com o mesmo stream em `RUNNING`, `Δhw_ptr / Δuptime` é a taxa real de saída, que deve bater com a `taxa` |
| `tasks` | por thread: `tid:estado:wchan`. O `wchan` é a função do kernel em que a thread está dormindo |

Além disso:

- `k <mensagem>`: mensagens novas do kernel surgidas depois do início do `logd` (erros do
  driver de vídeo, de áudio ou do cartão aparecem aqui, com a hora do kernel, no formato do
  `dmesg`). Desde a change `game-governor` (D8) elas vêm do `/dev/kmsg`, lido por um leitor
  que roda ao lado do `logd` o boot inteiro, e a hora no começo da linha é a da chegada da
  mensagem, não a da amostra seguinte.

Custo da coleta (change `game-governor`, D8, P-60): a amostra não dispara processos. Os
arquivos são lidos com o `read` do shell, as contas são do shell, a hora vem de um `date` por
minuto mais o `uptime`, e o `pid` de cada processo é guardado entre amostras. Sobram: o
`pidof` quando um processo vigiado mudou (ou o RetroArch é procurado e não está, fora do
launcher), o `nc` do `GET_STATUS` enquanto o RetroArch roda, um `stat` quando o log do
frontend mudou e a descarga em lote (`flush`).
- `usb: <estado>`: a porta OTG vista pelo kernel, uma linha por amostra (change
  `usb-device-access`, D1). Serve para saber como cada console distingue um PC, um
  carregador e um adaptador OTG. Cada campo só aparece quando o console o tem; sem nenhum
  (a VM), a linha é `usb: none`:

  ```
  10:46:08 usb: extcon=1c19400.phy:USB=1,USB-HOST=0 musb=b_peripheral udc=musb-hdrc.1.auto:configured vbus=axp20x-usb:1 host_devs=0
  ```

  | Campo | Conteúdo |
  |---|---|
  | `extcon` | o PHY da porta (`/sys/class/extcon/*`, só os que têm cabos USB): `USB=1` é VBUS visto pelo PHY, `USB-HOST=1` é o pino ID em nível baixo (adaptador OTG) |
  | `musb` | modo do controlador MUSB (GA36): `b_idle`, `b_peripheral`, `a_host`… |
  | `role` | papel de um `usb-role-switch` (`none`, `host`, `device`) |
  | `udc` | lado gadget do controlador (`/sys/class/udc/*/state`), com `_` no lugar de espaço: `not_attached`, `configured`… |
  | `vbus` | `online` de cada fonte de energia do tipo USB (a entrada de carga do PMIC) |
  | `host_devs` | dispositivos USB atrás das portas host (sem contar os hubs raiz nem as interfaces) |

  Quando o estado muda, o `events.log` ganha `usb OK otg: <estado>`.
- **Instantâneo** (`=== snapshot of retroarch pid ...` até `=== end of snapshot`): gravado
  quando o RetroArch fica 3 amostras seguidas (15 s) vivo e sem responder ao `GET_STATUS`,
  e de novo a cada 6 amostras, no máximo 6 por boot. Traz o `status` do processo, cada
  thread com a pilha no kernel (`stack`, quando o kernel expõe), os descritores de
  dispositivos abertos (`fd`), a carga (`loadavg`) e as interrupções (`irq`, a tabela de
  `/proc/interrupts`). Comparando duas tabelas, as contagens que param de subir (vídeo,
  GPU, áudio) mostram o que travou.
- **Travamento (hung) e recuperação.** O `logd` declara o frontend travado quando o mesmo
  processo do RetroArch passa 2 amostras seguidas (10 s) **sem usar CPU** (no máximo 2
  ticks) e com o `vblank` parado (ou sem `vblank`, na VM). Quem só está carregando um jogo
  grande usa CPU e nunca é declarado travado, e um processo bloqueado com o `vblank`
  subindo também não, nem um processo parado de propósito (estado `T`: o menu do Lume segura o
  jogo com `SIGSTOP` enquanto está aberto). Ao declarar, o `events.log` ganha `frontend FAIL retroarch pid <pid>
  hung: blocked with no CPU and no display vblank for 10s`, o instantâneo é gravado e
  descarregado no cartão, e só então o processo é morto (`kill -9`) para a sessão reiniciar o
  frontend no menu (`frontend OK recovery <n> of 3: killed the hung retroarch`). São no
  máximo 3 recuperações por boot (`RECOVER_MAX`; com 0 só registra). A sessão conta a morte
  como uma falha do frontend (`terminated with error (code 137)`), e 3 falhas em 60 s
  param o reinício.
- **Reabilitar o vblank antes de matar (só no GA36).** No primeiro sinal de bloqueio (5 a 8 s),
  se o console tem controlador de vídeo, o `logd` grava o instantâneo e lê o registrador
  `TCON_GINT0` (base do `lcd-controller` + 4) com o `lume-devmem`. Um console saudável tem
  `0xc8000200` ali. Nos congelamentos vistos, o valor era `0x00000a00`: as três habilitações
  de interrupção (bits 31, 30 e 27) zeradas, com a flag `TRI_FINISH` pendente, então o page
  flip que o RetroArch espera nunca é entregue. Se as habilitações estiverem zeradas, o `logd`
  liga os três bits (`0xc8000000`) e espera até 3 s o contador `vblank` voltar a subir. Se
  subir, o RetroArch continua **sem ser morto** (`frontend OK recovery: re-enabled the masked
  display vblank interrupt`). Se as habilitações já estiverem ligadas, ou a escrita não
  resolver, segue o caminho de antes: travamento declarado em 10 s e processo morto. No
  máximo 5 reabilitações por boot (`KICK_MAX`). No `trace/` ficam as linhas `tcon GINT0 ...`
  com o valor lido e o escrito.
- O instantâneo também grava o estado do vídeo: `sysfs` do conector (`status`, `enabled`,
  `dpms`) e da luz de fundo, `debugfs` do DRM (`state`, o estado atômico, e `clients`, quem
  é o master), os registradores do controlador de vídeo, do DSI e do DE (frontend e backend)
  (`regs`, do regmap) e os clocks de TCON, DSI, PLLs de vídeo e GPU (`clk`). O instantâneo é
  montado num arquivo na RAM e gravado de uma vez (antes levava 11 s na A33).
- Ao declarar o congelamento, o `events.log` ganha `frontend FAIL retroarch pid <pid>
  alive but no answer for 15s`, e a descarga no cartão é imediata. Enquanto o estado muda
  ou não há resposta, a descarga acontece a cada amostra, porque um aparelho congelado
  costuma ser desligado na marra e o intervalo normal de `flush` perderia a evidência.

Como ler: `st=S` com o mesmo `wchan` e `utime` parado entre amostras é um processo
bloqueado (esperando o kernel). `st=R` com `utime` subindo é um processo em laço, ocupado.
Junto com o `frontend/boot-<n>.log` (que mostra até onde o RetroArch chegou), isso separa
um travamento de vídeo/GPU de um de áudio, de memória ou do disco.

## Entrada (`lume-input`) no `boot/boot-<n>.log`

O daemon de entrada grava no log do kernel (e por isso no `boot/boot-<n>.log` e nas linhas
`k` do `trace/`) uma linha ao subir e uma por problema:

```
lume-input: "GA36-MB Gamepad" from 2 of 2 source(s), socket /run/lume/input.sock, volume DAC
lume-input: no input device named "1c21800.lradc" (optional)
lume-input: source device "gpio-keys" gone
```

`from 1 of 2` com uma origem `(optional)` faltando quer dizer que aquele dispositivo (os
botões de volume, ou os analógicos do R36S) não foi achado pelo nome do perfil: o controle
funciona sem ele. Uma origem obrigatória faltando faz o serviço tentar de novo
(`supervise-daemon`, até 5 vezes).

O sono (device-fixes D11) deixa no log do kernel só o que não vira evento do `events.log`:

```
lume-input: no sleep service (/run/lume/sleep missing): power button request dropped
lume-input: suspend request already pending
lume-input: suspend 4: 1 of 2 client(s) answered within 2 s
lume-input: resume 4: 37 queued event(s) dropped, 1 key(s) released
lume-input: power tap within 1 s of the resume dropped: the press that woke the console
lume-input: no resume within 60 s of suspend 4: input back
lume-input: bad phase "hibernate 2"
lume-sleep: suspend request dropped: busy (suspending 4)
lume-sleep: suspend request dropped: the press that woke the console
lume-sleep: suspend request dropped: a job on card 2 is running
lume-sleep: suspend cancelled: power off requested
lume-sleep: poweroff request dropped: busy (poweroff)
lume-sleep: power button held: the session powers off
lume-sleep: power button held: no session, powering off
lume-sleep: the session did not power off within 30s: powering off
lume-sleep: cannot give /run/lume/sleep to the group game
lume-sleep: card changed during suspend (fingerprint changed): restarting without writing to it
lume-sleep: card changed during suspend (card unreadable: <motivo>): restarting without writing to it
lume-sleep: reboot -n -f returned: sysrq b
```

As linhas `card changed during suspend` só aparecem no console serial (o reinício vem logo em
seguida, sem gravar no cartão); o motivo fica no `events.log` pelo boot seguinte (ver a
categoria `sleep`).

O pedido de suspensão feito durante uma sequência (um segundo toque, o item Suspender) é
apagado no fim dela com a linha `busy (suspending <seq>)`. Com o botão segurado durante a
espera dos clientes, a suspensão é cancelada (tudo volta, sem evento `sleep OK suspend`) e o
desligamento roda em seguida.

A linha `resume <seq>` sai a cada volta e conta o que o `lume-input` descartou ao acordar
(achado da J1: a entrada acumulada). `no resume within 60 s` quer dizer que o `lume-sleep`
avisou `suspend` e não avisou `resume` em 60 s de tempo acordado: o controle volta sozinho e
os clientes recebem `resume <seq>`, para o console não ficar sem controle.

Os controles externos com botão central (P-120, `game-experience-tuning` 15.1) deixam uma
linha ao entrar e outra ao sair (o nome é o do controle, nunca o de um jogo):

```
lume-input: external pad "Xbox 360 Controller" taken: its central button is its Fn, force feedback passed on
lume-input: external pad "Xbox 360 Controller" gone
lume-input: external pad "Xbox 360 Controller" let go (lume-input ends)
lume-input: external pad "Xbox 360 Controller" not taken: cannot grab it (Device or resource busy)
lume-input: external pad "Xbox 360 Controller" not taken: no clone (No such file or directory)
lume-input: external pad "Xbox 360 Controller" not taken: 8 pads already
lume-input: no watch on /dev/input: external pads are not taken (<motivo>)
```

Um `not taken` deixa o controle sem jogo: a regra do udev já o escondeu dos jogos (ver
`docs/LAUNCHER.md`, "Controle externo"), então tirar e pôr o controle de novo é o caminho. Um
controle sem botão central não deixa linha: fica com os jogos como sempre.

## Escolha do device tree no `boot/boot-<n>.log`

O `lume-bootsel` do initramfs escolhe o DTB entre os de `BOOT/dtbs/<soc>/` (ver
`docs/BRINGUP-GA36.md` e `docs/BRINGUP-R36S.md`) e registra cada passo no log do kernel,
com o prefixo `lume-bootsel:`:

| Linha | Significado |
| :--- | :--- |
| `soc <soc> (<compatible>), running device tree <id>` | SoC e DTB com que o bootloader iniciou o kernel |
| `candidate <id> (<arquivo>) priority <p>, <n> rule(s)\|no rules[, default]` | DTB da pasta aceito como candidato |
| `ignored <arquivo>: <motivo>` | DTB recusado: inválido, de outro SoC, sem o nó `lume-select` ou com `lume,id` repetido |
| `vendor device tree <id> loaded on demand` | um DTB convertido de `dtbs/<soc>/vendor/` (D17) foi nomeado pelo `force`, pela lista, pela escolha salva, pelo aprendido ou pelo estado e lido agora; segue a linha `candidate <id> (vendor/<id>.dtb) ...`. Num boot normal a pasta não é lida |
| `probe adc\|gpio\|i2c <endereço> ...: <leitura> (rule ...) match\|no match` | leitura feita por uma regra |
| `signature: panel id <hex> (<dispositivo DSI>)` | assinatura do aparelho: o ID que o painel respondeu ao driver (D15) |
| `no signature: the panel did not answer its driver` / `no signature: no panel driver shows panel_id` | painel mudo com o DTB em uso (dispara a busca) / kernel sem a leitura do ID (nada é testado sozinho) |
| `panel id of <dispositivo>: unsupported` | o host DSI não faz a leitura do ID: nada se conclui sobre o painel, e a busca não roda |
| `panel id <hex> (<dispositivo>): the panel answered, but the ID is blank: no signature` | o painel respondeu (o DTB serve), mas o ID é `000000` ou `ffffff` (nunca gravado, como no JD9366 do GA36): nada é aprendido por ele |
| `panel <dispositivo>: no driver bound, the panel did not answer its probe` | o driver do painel recusou o probe (o `jd9366` sem resposta), depois de esperar 2 s por um probe adiado: conta como painel mudo |
| `probe panel id <regra>: <lido> match\|no match` | regra `lume,panel-id` |
| `learned before: <id> for panel:<hex>` / `learned: <id> for panel:<hex>` / `forgotten: ...` | o que já foi aprendido para essa assinatura / aprendizado novo / um DTB descartado sai do aprendido |
| `search: <id> does not work (...); discarded on this device` / `search: <id> works, the panel answered` / `search: no device tree left; ...` | busca sozinha (D15): DTB descartado, achado, ou candidatos esgotados |
| `probe ...: failed (<motivo>)` | leitura que não pôde ser feita; a regra conta como não batida |
| `rules of <id>: match\|no match`, `no rule matched` | resultado das regras |
| `device: SoC serial number <serial>, choice in dtb-<soc>-<serial>.conf` | o aparelho, pelo número de série do SoC (`/sys/devices/soc0`) |
| `device: bootloader serial number <serial>, choice in dtb-<soc>-<serial>.conf` | sem `soc0`, o número que o bootloader grava no DTB (`/serial-number`; o U-Boot de fábrica do R36S) |
| `no serial number: the choice in dtb-<soc>.conf applies to every <soc> device` | sem número de série: a escolha vale para todo aparelho do SoC |
| `force: BOOT/dtbs/force selects <id>` / `force ignored: '<nome>' ...` | escolha pelo PC aceita ou recusada (nome inválido) |
| `force ignored: <id> was discarded on this device (bad); ...` | `force` de um DTB descartado neste aparelho |
| `fallback: <id> was not confirmed in the previous boot; discarded` | volta ao último DTB confirmado |
| `list shown (<n> candidate(s)[, <m> converted])`, `list: <id> chosen and saved`, `list: automatic chosen, ...` | lista aberta pela tecla de seleção; `converted`: quantos DTBs de `vendor/` ela mostrou |
| `selected <id> (reason: default\|rule\|manual\|forced\|fallback\|reverted\|learned\|auto\|search)` | **o DTB escolhido e o motivo** (`rule`: as regras de um DTB bateram, inclusive as do padrão, como o ID do painel do R36S V5; `learned`: aprendido antes para a assinatura; `auto`: o painel respondeu ao DTB em uso, que é aprendido; `search`: o painel não respondeu e o próximo candidato é testado) |
| `keeping the running device tree, no kexec` | boot segue sem troca |
| `switching to <id> by kexec (...)` | troca: o kernel reinicia com o DTB escolhido |
| `switching to <id> by the boot image (...) and a reboot` / `boot image with <id> written at sector <n> of <disco> (... read back)` | troca no GA36 (D16): a imagem de boot do setor 172032 é regravada com o DTB escolhido, conferida, e o console reinicia |
| `device tree from the boot image: <id> (reason: <motivo>)` | no GA36, o início depois desse reinício (o DTB em uso é o `pending`): segue como o segundo início do kexec |
| `rebooting into the boot image with <id>` e `before reboot: <linha>` | o início que regrava a imagem guarda as suas linhas em `ROMS/system/etc/dtb-<soc>-before-reboot.log` (ele reinicia antes de qualquer log chegar ao cartão); o início seguinte as repete com esse prefixo e apaga o arquivo |
| `kexec: <linha>` | o que o `kexec -l` imprimiu (antes só ia para a tela) |
| `kexec -l failed (status <n>); details follow`, `iomem: <linha>` | a carga falhou: segue a saída do `kexec -d` e a RAM do `/proc/iomem` |
| `watchdog armed: 60 s ...` / `watchdog stopped` / `no /dev/watchdog: ...` | watchdog armado antes da troca para um DTB novo e parado no início seguinte |
| `before kexec: <linha>` e `device tree from kexec: <id> (reason: <motivo>)` | no segundo início, as linhas do primeiro (que se perderiam com o kexec) e a origem do DTB; depois de uma volta, as do primeiro vêm com o prefixo duas vezes |
| `question shown: keep <id>? (15 s)` | pergunta na tela do primeiro boot com um DTB novo |
| `confirmed on screen: <id> kept` | o usuário apertou A: o DTB fica confirmado neste aparelho |
| `not confirmed within 15 s: <id> discarded on this device, going back to <id>` | sem resposta: o DTB vai para `bad` e o kernel volta (`reverted`) |
| `no question on the screen (...): <id> stays pending until the frontend starts` | sem tecla de confirmar: o `lume-logd` confirma quando o frontend sobe |
| `back from a device tree that was not confirmed: no question, no switch` | terceiro início, depois da volta |
| `kexec -e failed: <id> is no longer pending` | o `kexec -e` falhou e o boot segue com o DTB em uso |
| `no device tree` | sem device tree (a VM): nada a escolher |

O estado fica em `ROMS/system/etc/dtb-<soc>-<serial>.conf` (`manual=`, `good=`,
`pending=`, `bad=`), um arquivo por aparelho, identificado pelo número de série do SoC
(`/sys/devices/soc0/serial_number`) ou, sem ele, pelo `/serial-number` que o bootloader grava
no DTB (levado adiante no kexec); sem nenhum dos dois, `dtb-<soc>.conf`, um por SoC. Um DTB que não
é o padrão e ainda não foi confirmado no aparelho fica `pending` e é confirmado na tela; se
a pergunta não pôde aparecer, o `lume-logd` o confirma quando o frontend sobe (`good=` e
sem `pending=`). Um DTB que continua `pending` no boot seguinte não foi confirmado e é
descartado (`fallback`). No `events.log`, a escolha vira `boot OK device tree selected …`,
a confirmação na tela `boot OK device tree confirmed on screen: …`, a do frontend
`boot OK device tree <id> confirmed: the frontend started (no question on the screen)`, e o
fallback, a falta de resposta e os erros do `lume-bootsel` viram `boot FAIL device tree …`.
O `hw/boot-<n>.txt` traz o DTB em uso e o arquivo de estado no campo `dt in use`.

O aprendido (D15) fica em `ROMS/system/etc/dtb-<soc>-learned.conf`, uma linha
`panel:<hex>=<id>` por assinatura, comum a todos os aparelhos do SoC que usam o cartão: vale
para qualquer aparelho cujo painel responda o mesmo ID.

## Raiz do sistema (slots) no `boot/boot-<n>.log`

Nos consoles, o sistema é um conjunto de slots squashfs em `BOOT/<console>/slot/`, descrito
pelo manifesto `BOOT/<console>/SLOTS` (change `build-speed`, D9). O initramfs monta `lume`,
`runtime` e `base` como `lowerdir` do overlay (o de cima prevalece), embaixo da camada de 32 MiB
na RAM, e o slot `modules` em `/lib/modules`. As linhas `core-<nome>` do manifesto são
ignoradas no boot (P-80), e também a do slot `glibc` (abaixo). A ordem de tentativa é:

1. `<console>/SLOTS`;
2. `<console>/SLOTS.old` (o conjunto anterior), quando o `SLOTS` falta, está truncado, cita um
   arquivo ausente ou algum slot dele não monta;
3. o `<console>/SYSTEM` antigo (ou o `SYSTEM.old`), como antes dos slots;
4. o modo de resgate, com a mesma mensagem de antes (`BOOT has no <console>/SYSTEM, …`).

Um conjunto que falha no meio é desmontado inteiro (do último ao primeiro) antes do passo
seguinte: nunca sobra um overlay pela metade. O cartão antigo, sem `SLOTS` nem `SLOTS.old`, não
ganha linha nova: monta o `SYSTEM` exatamente como antes. Linhas, com o prefixo `lume:`:

| Linha | Significado |
| :--- | :--- |
| `slots: <manifest> (build <id>)` | conjunto montado: `<manifest>` é `<console>/SLOTS` ou `<console>/SLOTS.old`, `<id>` o build dele |
| `slot <name>: <file> (packages: <n>)` | um slot do conjunto (`base`, `runtime`, `lume`, `modules`), o arquivo na `BOOT` (`<console>/slot/<name>-<sha12>`) e quantos pacotes ele traz |
| `slot <name> packages: <package>-<version> …` | os pacotes do slot com a versão, em linhas de até ~400 caracteres (cabem num registro do `dmesg`) |
| `root: <manifest> (lume, runtime, base; read-only) + 32 MiB RAM layer` | raiz montada pelos slots |
| `root: <file> (read-only) + 32 MiB RAM layer` | raiz montada pelo `SYSTEM` antigo (cartão antigo ou depois das falhas abaixo) |
| `ERROR: <console>/SLOTS <reason>; using <console>/SLOTS.old from the previous build` | o `SLOTS` falta (`push` cortado entre os dois `mv`), está truncado ou cita um slot ausente; `<reason>` diz qual |
| `ERROR: <console>/SLOTS <reason> and <console>/SLOTS.old <reason>; no slot set to mount` | nenhum dos dois manifestos serve |
| `ERROR: no slot set of <console> to mount; trying the old <console>/SYSTEM` | segue para o `SYSTEM` antigo depois da linha acima |
| `ERROR: failed to mount slot <name> (<file>) of <manifest>` | um slot não montou (squashfs corrompido, sem dispositivo loop, arquivo ruim); o que já estava montado do conjunto é desmontado |
| `ERROR: failed to mount slot modules (<file>) of <manifest>` | o slot `modules` não montou; o conjunto inteiro é desmontado |
| `ERROR: failed to mount the RAM layer for <manifest>` | o `tmpfs` da camada de escrita não montou |
| `ERROR: failed to mount the overlay of <manifest>` | o overlay dos slots não montou |
| `ERROR: <manifest> gives the overlay lowerdir "<lowerdir>"` | o manifesto não deu os três slots do overlay na ordem esperada |
| `ERROR: failed to unmount <path>` | um ponto de montagem do conjunto que falhou não desmontou nem com `umount -l` |
| `ERROR: <console>/SLOTS could not be mounted; using <console>/SLOTS.old from the previous build` | o `SLOTS` estava bom mas não montou: tenta o conjunto anterior |
| `ERROR: <console>/SLOTS could not be mounted and <console>/SLOTS.old <reason>; trying the old <console>/SYSTEM` | o `SLOTS` não montou e o `SLOTS.old` não serve |
| `ERROR: <console>/SLOTS.old could not be mounted either; trying the old <console>/SYSTEM` | nenhum dos dois conjuntos montou |
| `ERROR: <console>/SLOTS.old could not be mounted; trying the old <console>/SYSTEM` | só havia o `SLOTS.old` e ele não montou |

### Formato do `SLOTS` e o slot opcional `glibc`

O manifesto é texto, um campo por espaço, lido igual pelo `lume_tool` (`manifests.py`) e pelo
initramfs (`initramfs/lib/slots.sh`):

```
lume-slots 1
build <build id>
console <console>
slot <nome> slot/<nome>-<sha12> <sha256> <bytes> <lower|->
pkg <slot> <pacote> <versão>          (zero ou mais, logo depois da linha do slot)
end <número de linhas slot> <número de linhas pkg>
```

Ordem fixa: `base`, `runtime`, `lume`, `modules`, depois `core-*` e `glibc` pelo nome. Todo
arquivo citado precisa estar na `BOOT`: um arquivo ausente, de qualquer slot, faz o initramfs
passar para o `SLOTS.old`.

O slot `glibc` (change `psp-n64-portmaster`, D5) é a base de bibliotecas glibc dos ports do
PortMaster: `slot glibc slot/glibc-<sha12> <sha256> <bytes> -`, sem slots de baixo e sem
linhas `pkg`. O build copia a base da arquitetura do console
(`.cache/glibc/armhf/glibc-armhf.squashfs` no GA36, `.cache/glibc/arm64/glibc-arm64.squashfs`
no R36S; a `vm` não tem) para `<console>/slot/glibc-<sha12>`; sem a base construída, o build
segue sem o slot e avisa `<console>: glibc slot skipped: the glibc base is not built yet`. O
teto dele é de 128 MiB, fora dos 448 MiB dos slots do sistema (o build falha com o tamanho e o
teto), mas ele conta na regra dos 64 MiB livres da `BOOT` (duas vezes, como os outros, pelo
`SLOTS.old`). O `lume push` o envia como os outros slots e o `SLOTS.old` guarda o anterior. O
init nunca o monta nem o registra no log; quem o monta, só enquanto um port glibc roda, é o
`lume-glibc`, em `/opt/lume-glibc`, a partir de `/boot/<console>/slot/glibc-<sha12>` (o nome
vem da linha `slot glibc` do `/boot/<console>/SLOTS`).

Com os slots, a linha de módulos (seção abaixo) traz o slot: `modules:
<console>/slot/modules-<sha12> (<release>)`, com a mesma conferência de versão. Na VM não há
slots: ela monta o `BOOT/SYSTEM` como antes.

## Módulos do kernel no `boot/boot-<n>.log`

Nos consoles, os módulos do kernel ficam fora do `SYSTEM`, num squashfs por console
(`BOOT/ga36/modules`, `BOOT/r36s/modules`). O initramfs o monta em `/lib/modules` antes do
`switch_root`, só se a pasta de versão da imagem for igual à do kernel em execução
(`uname -r`), e registra uma destas linhas com o prefixo `lume:`:

| Linha | Significado |
| :--- | :--- |
| `modules: <file> (<release>)` | imagem montada em `/lib/modules`, com a versão do kernel |
| `ERROR: BOOT has no <file>; starting without kernel modules` | o arquivo não está na `BOOT`, nem o `<file>.old` |
| `ERROR: BOOT has no <file>; using <file>.old from the previous build` | um `push` foi cortado entre os dois `mv` da troca (change `push-boot-swap`): monta o `.old`, que ainda passa pela conferência de versão abaixo. A mesma linha vale para o `SYSTEM` (`<console>/SYSTEM`); sem ele nem o `.old`, o boot vai para o modo de resgate |
| `ERROR: failed to mount <file>; starting without kernel modules` | o arquivo existe mas não montou (imagem corrompida) |
| `ERROR: <file> holds modules for <found>, the running kernel is <release>; starting without kernel modules` | a versão da imagem é outra (por exemplo, um `push` interrompido entre o kernel e os módulos); `<found>` lista as pastas da imagem, ou `no kernel` se ela está vazia |
| `ERROR: failed to move <file> to /lib/modules; starting without kernel modules` | a imagem montou mas não foi para a raiz nova |

Sem módulos o console sobe e abre o frontend (os drivers de boot estão embutidos no kernel),
mas fica sem `zram`, USB host e dongles. Cada linha `ERROR` vira `boot FAIL …` no
`events.log`. Na VM não há linha: os módulos dela ficam no `SYSTEM`.

## Diagnóstico de hardware no `boot/boot-<n>.log`

Alguns drivers gravam no log do kernel o que leram do próprio hardware. Elas aparecem no
`boot/boot-<n>.log` com a hora do kernel:

- `panel state <before-init|after-init> <reg>: <bytes>`: o painel lido pelo DSI antes e
  depois da sequência de inicialização (ID, energia, formato, autodiagnóstico e os
  registradores do fabricante), mais uma linha `power:` decodificada e
  `panel init sequence: <erro> (sent in command mode|in video mode)`. Hoje no painel do
  R36S.
- `SoC revision: PX30/RK3326` ou `PX30S/RK3326S` e `lane rate … Hz …`: a revisão do SoC do
  R36S e a taxa do link de vídeo do D-PHY.
- `dropped N stale read payload words`: o controlador DSI descartou uma resposta atrasada.

Como ler cada linha: `docs/BRINGUP-R36S.md`, seção 5. Reunir essas leituras num relatório
único de hardware é o P-40.

## `hw/boot-<n>.txt`

Mapa completo do hardware, gerado uma vez por boot pelo `hwinfo`, depois que o frontend
sobe (por isso inclui o tempo até ele). Só lê `/proc`, `/sys` e o debugfs. Seções:

- `== system`: versão, placa, modelo e `compatible` do device tree, o DTB em uso
  (`dt in use: <id> (<motivo>)`, com `after kexec` quando houve troca), número de série,
  SoC, kernel e linha de comando.
- `== fragments`: a versão de cada fragmento do projeto instalado no console (pacotes
  `lume-*` e `lume-*` do banco do apk, lidos de `/lib/apk/db/installed`), uma linha
  `   <pacote>:   <versão>` por fragmento, em ordem alfabética (por exemplo
  `   lume-core:   1.0-r5`). Mostra qual versão de cada fragmento rodou naquele boot; o
  `lume push` confere essas mesmas versões depois do reboot e falha quando diferem das
  que enviou (`the console runs lume-core 1.0-r4, the push sent 1.0-r5`).
- `== component check`: para cada componente esperado (LEDs, USB OTG, USB host, PHY,
  entrada de energia USB/DC, bateria e carregador, PMIC, vídeo, painel, backlight, GPU,
  decodificador de vídeo, áudio, DMA, botões, gamepad, cartão, RTC, watchdog, sensor
  térmico, UART, I2C/RSB, Wi-Fi/Bluetooth), diz se o hardware está no device tree, se o
  kernel criou o dispositivo e **qual driver o ativa** (`NO DRIVER` quando não há),
  ou se o nó existe mas está desativado (`disabled in DT`). Traz também o modo do USB OTG,
  o estado da entrada de energia e os LEDs com driver, brilho e gatilho.
- `== memory` traz, só no GA36 (com o `lume-devmem` instalado), o bloco
  `-- DRAM clock (A33 registers, read only)`: os registradores crus `PLL_DDR1_CTRL_REG`
  (0x01c2004c), `PLL_DDR1_PAT_CTRL_REG0/1` (0x01c202ac/b0), `DRAM_CFG_REG` (0x01c200f4) e
  `PLL_DDR_CFG_REG` (0x01c200f8) e a linha `dram effective: memory <MHz> MHz, controller
  <MHz> MHz (pll-ddr1 24 MHz x N=<n> = <MHz> MHz, M+1=<m>; ...)` (P-23). A conta é a parte
  inteira do PLL (24 x N), memória = PLL / 2 e controlador = PLL / (M+1); a fração do
  sigma-delta não entra (o registrador cru está na linha acima, com `sigma-delta on/off`).
- `== CPU`, `== memory` (com o mapa físico do `/proc/iomem`), `== thermal`,
  `== regulators` (com a árvore de quem usa cada alimentação), `== battery and power`
  (com os domínios de energia).
- `== storage`: partições, montagens e, para o cartão, CID/CSD, fabricante, data e o
  `ios` do controlador (clock, largura do barramento, modo).
- `== USB` (controladores, modo, cada dispositivo com interfaces e drivers, `lsusb` e
  `lsusb -t`), `== PCI` (`lspci -nnk`; não há PCI nos consoles), `== network`.
- `== video`, `== audio` (com o mixer do `amixer` e os componentes ASoC), `== input`,
  `== serial ports`, `== other devices` (RTC, watchdog, PWM, IIO, extcon).
- `== buses and drivers`: **todo dispositivo que o kernel conhece**, por barramento, com
  o driver ligado e o `compatible` do device tree; os *probes* adiados e os módulos.
- `== device tree aliases`, `== GPIO and pins` (GPIOs em uso e pinos reservados por
  driver), `== clocks` (`clk_summary` inteiro), `== DMA` (canais e quem os usa),
  `== interrupts` e o resumo de hardware, feito logo depois do frontend.
