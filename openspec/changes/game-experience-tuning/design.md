# Design

## Context

Motivação em `proposal.md`. Estado de hoje, conferido no código e no GA36 (2026-11-19):

- **Camadas do RetroArch:** `retroarch-lume.cfg` (fixo, todos), `retroarch-<board>.cfg` (fixo por
  console, `video_threaded=true` e o refresh real do painel), `factory/retroarch/retroarch.cfg`
  (padrões do usuário, copiado para o cartão só no primeiro boot) e `retroarch-core.keys`
  (`<core> chave=valor` e `*`, valem só na execução do core, o valor do usuário volta no fim; hoje
  só `pcsx_rearmed video_threaded=false`). Quem aplica é `frontends/retroarch` (`merge_fixed`,
  `LUME_RESTORE`), e o self-test usa `/run/lume/retroarch-extra.cfg` para chaves de uma execução.
- **Opções de core:** nenhuma de fábrica; cada core roda com o padrão do upstream. A pasta de
  configuração do RetroArch (`~/.config/retroarch/`) vive na RAM e é espelhada no cartão
  (`ROMS/system/retroarch/`) pelo `lume-persist`.
- **Ambiente dos jogos:** o `lume-run` lança o jogo por `clone3` + `exec`, herdando o próprio
  ambiente. Há `TZ=:/usr/share/zoneinfo/<zona>` no ambiente do launcher e nenhuma variável de
  idioma. O idioma do launcher está em `ROMS/system/lume/settings.toml` (`en`, `pt`, `es`), lido
  por `lume_core::gametext::language`, e o `lume-ui` grava o `user_language` correspondente no
  RetroArch.
- **Rede USB:** servidor `dropbear`, sem `scp` nem `sftp-server` no console.
- **Medição:** o `lume-logd` já registra quadros mostrados (fdinfo do DRM), FPS do core
  (`GET_STATUS`), CPU por núcleo, clock e temperatura; o `lume dev run` executa roteiros
  (`tests/device/scripts/*.toml`) que abrem o jogo N de um sistema sem nomeá-lo.
- **Catálogo:** `aports/lume-games/files/usr/share/lume/systems.json` (esquema 3), validado no
  build; arcade não pode ter `core_by_arch`.
- **Jogos de exemplo:** `var/roms_default/` (fora do git) é reservado à distribuição final: só
  jogos livres, um exemplo por sistema. Os testes desta change usam outro conjunto (D10).

## Goals / Non-Goals

**Goals:**
- Cada core e o LÖVE no melhor ponto que a configuração alcança em cada console, provado por
  medição A/B contra uma linha de base gravada.
- Padrões novos chegando a cartões existentes sem tocar no que o usuário escolheu.
- Medições repetíveis: mesma carga (mesmo jogo do conjunto de teste) em datas diferentes.

**Non-Goals:**
- Flags de compilação, PGO ou troca de core por desempenho (P-10, P-24); o `mednafen_pce_fast`
  entra com o build padrão do upstream.
- Run-ahead, shaders e filtros (custam CPU/GPU, contra a regra de bateria primeiro; shaders são a
  P-89).
- Completar o `var/roms_default/` com jogos livres de todos os sistemas: é trabalho da
  distribuição; esta change só lista o que falta para os sistemas novos (tarefa 9.2).
- Um painel de configurações no launcher para essas opções (P-91).

## Decisions

### D1. Três destinos para um ajuste, pelo tipo
| Tipo | Destino | Quem muda |
|---|---|---|
| Chave do RetroArch de desempenho ou estabilidade (ex.: `video_threaded`, `video_max_swapchain_images`, `audio_latency`) | `retroarch-core.keys`, por core e por console | só a distro; vale na execução e o valor do usuário volta |
| Opção do core (ex.: síntese do YM2612, dynarec, taxa do som) | `.opt` de fábrica por core | o usuário, no Quick Menu > Opções do core |
| Preferência global do RetroArch (analógico como direcional) | `factory/retroarch/retroarch.cfg` | o usuário, no menu |

*Alternativas:* overrides de core do RetroArch (`config/<core>/<core>.cfg`) para as chaves de
desempenho, recusados porque o usuário poderia salvá-los por cima e porque o `game-runners` já
manda o launcher vencer overrides; tudo como chave fixa, recusado porque as opções do core são
preferência do usuário (paleta, aspecto, som) além de desempenho.

### D2. Dimensão do console no `retroarch-core.keys`
O primeiro campo passa a aceitar `<core>`, `*`, `<board>:<core>` e `<board>:*`. Ordem de
aplicação (a última vence): `*`, `<core>`, `<board>:*`, `<board>:<core>`. O `<board>` é o de
`/etc/lume/board` (`ga36`, `r36s`, `vm`). A leitura continua no `frontends/retroarch`, com as
mesmas regras de nome de chave; uma linha com console desconhecido é ignorada. O formato é
congelado por teste antes dos consumidores (tarefa 1.1).

### D3. Opções de core de fábrica e semeadura
Arquivos em `/usr/share/lume/factory/retroarch/config/<Nome do core>/<Nome do core>.opt` (o nome
da pasta é o `corename` do `.info` do core, conferido por teste contra os `.info` instalados). O
`frontends/retroarch`, a cada início, copia para `~/.config/retroarch/config/...` cada opção de
fábrica que falte no arquivo do usuário (linha a linha, por chave), sem mudar as que existem. O
mesmo `merge` de chaves faltantes vale para o `retroarch.cfg` do usuário com o
`factory/retroarch/retroarch.cfg` (D4). As opções de core são iguais nos dois consoles; se a
medição pedir um valor diferente por console para uma opção, ele vai como chave do core no D2
quando o RetroArch tiver chave equivalente, e senão fica registrado como pendência (o `.opt` é
um arquivo só no cartão compartilhado).

**Revisão (J1, 2026-11-19):** "copiar só o que falta" não funciona num cartão real. O RetroArch
grava todas as chaves no `retroarch.cfg` ao sair (e todas as opções no `.opt` do core), então o
cartão do GA36 já tinha `input_player1_analog_dpad_mode = "0"` e o padrão de fábrica `"1"` nunca
entrou (o analógico só andou no FBNeo, que lê o analógico por conta própria). Decisão do usuário:
**aplicar cada padrão uma única vez por cartão** (tarefa 1.4). Um registro no cartão
(`ROMS/system/lume/factory-applied`, uma linha `<arquivo> <chave>=<valor>` por padrão aplicado)
diz o que já foi aplicado; uma linha de fábrica fora do registro vence uma vez o valor do
arquivo do cartão, e depois nunca mais. Um padrão que muda de valor numa imagem seguinte tem
outra linha, então é aplicado de novo uma vez. Um cartão novo, que recebe a cópia da fábrica,
registra todos os padrões como aplicados.

Na primeira vez (o registro sem nenhuma linha daquele arquivo: cartão de antes do registro, ou
`.opt` que o usuário já tinha), **só os padrões novos listados mudam o cartão** (decisão do
usuário, 2026-11-19, depois do relatório da 1.4): todas as linhas de fábrica são registradas
como aplicadas sem tocar no cartão, menos as de `/usr/share/lume/factory/new-defaults` (uma
`<arquivo> <chave>` por linha, hoje só o `input_player1..4_analog_dpad_mode` do D4), aplicadas
uma vez. Nada mais que o usuário escolheu no menu (driver e escala do menu, teclas) muda. O
gatilho é por arquivo, não pela falta do registro inteiro: o registro nasce no
`retroarch.cfg`, e o primeiro jogo de um core com `.opt` de fábrica num cartão antigo não pode
trocar as opções que o usuário já tinha. O `user_language` nunca é aplicado por cima (só entra
quando falta), para o idioma do build não trocar o escolhido. As chaves fixas entram depois dos
padrões, para uma chave da placa que também é padrão de fábrica (`video_threaded`) ficar com o
valor da placa.

*Alternativa:* semear no `lume-persist` no boot. Recusada: o frontend já faz o merge das chaves
fixas a cada início e conhece o caminho do usuário; o boot não ganha trabalho novo (prioridade do
boot rápido).

### D4. Analógico como direcional
`input_player1_analog_dpad_mode` até `input_player4_analog_dpad_mode` = `"1"` (analógico
esquerdo) no `factory/retroarch/retroarch.cfg`, chegando a cartões existentes pela semeadura do
D3. O PS1 com DualShock: o `pcsx_rearmed` declara o analógico pelo tipo de controle; a chave
`pcsx_rearmed input_player1_analog_dpad_mode=0` não serve, porque desligaria também no controle
padrão. A tarefa 1.3 confere no aparelho o comportamento com DualShock e, se o analógico
duplicar o direcional, usa o remap de core do RetroArch (`input_libretro_device_p1` analógico
desliga o modo) em vez de mexer na chave global.

### D5. Idioma, fuso e ambiente do runner no `lume-run`
Antes do `clone3`, o `lume-run` monta o vetor de ambiente do jogo: o ambiente herdado, menos
`LANG`, `LANGUAGE`, `LC_*` e `TZ`, mais
- `LANG` e `LANGUAGE` do `settings.toml` (`en` → `en_US.UTF-8` e `en_US:en`, `pt` →
  `pt_BR.UTF-8` e `pt_BR:pt`, `es` → `es_ES.UTF-8` e `es_ES:es`), lidos a cada jogo;
- `TZ=:<zoneinfo>/<zona de /etc/timezone>`, como o `lume-logd` faz, só se o arquivo de zona
  existir;
- as variáveis do runner (`[runner.env]` no TOML), por último.
O filho usa `execve` com esse vetor (montado antes do fork, nada é alocado no filho). Fonte do
idioma: o `settings.toml` do launcher, porque é o idioma que o usuário escolhe na interface e que
o `lume-ui` copia para o RetroArch; o `ui_lang` do `lib.sh` (que lê o RetroArch) continua para as
mensagens dos scripts. Sem `LC_ALL` e sem o pacote `musl-locales`: o musl continua com mensagens
em inglês e ponto decimal `.`, então os logs e os scripts que leem saída de comandos não mudam.

### D6. Medição A/B
Por core e por console: um roteiro `lume dev run` abre o jogo N do sistema (conjunto de teste,
D10), espera 30 s e mede 120 s com o perfil normal do governor. Variantes:
- chaves do RetroArch pelo `/run/lume/retroarch-extra.cfg` (já lido pelo frontend, última camada);
- opções do core escrevendo o `.opt` do usuário antes do jogo e devolvendo o original depois.
Ordem A, B, A para cada variante (a diferença entre os dois A é o ruído). Métricas: quadros
mostrados por segundo (fdinfo do DRM), velocidade do core (`GET_STATUS`), falhas de áudio
(contagem de underruns do ALSA; a tarefa 5.1 fixa a fonte entre o `status` do
`/proc/asound/card*/pcm*p/sub0` e o log do RetroArch), clock médio, CPU por núcleo e temperatura,
tiradas do `lume-logd`. Um script em `tests/device/` agrega em `docs/tuning/<console>.md` uma
linha por core e variante, sem jogo nem caminho.

### D7. Candidatos por core (nomes de chave conferidos no commit fixado de cada core antes da medição)
| Core | Candidatos |
|---|---|
| todos (RetroArch) | `video_threaded`, `video_max_swapchain_images` 2/3, `video_frame_delay_auto`, `audio_latency`, `audio_resampler_quality`, `input_poll_type_behavior` |
| fceumm / nestopia | qualidade do som, overscan |
| snes9x2005_plus | frameskip, overclock do Super FX, filtro de áudio |
| genesis_plus_gx | YM2612 (MAME contra Nuked), filtro NTSC, filtro de áudio |
| picodrive | dynarec, taxa do som, renderer |
| gambatte | `mix_frames` |
| gpsp | dynarec, BIOS, frameskip |
| fbneo / fbalpha2012_* | `allow-depth-32`, taxa do som, interpolações, frameskip |
| pcsx_rearmed | dynarec, `gpu_thread_rendering` (com `video_threaded=false`), enhancement, SPU (reverb, interpolação), frameskip |
| mednafen_pce_fast | taxa do som, CD com cache em RAM |
| love (runner) | `mesa_glthread`, variáveis do SDL do KMSDRM, classe de energia do sistema `love` |

### D8. TurboGrafx e CPS-3 no catálogo
- `pcengine` ("TurboGrafx-16", sigla `TG16`) e `pcenginecd` ("TurboGrafx-CD", `TGCD`), core
  `mednafen_pce_fast`, extensões tiradas do `.info` do core e conferidas por teste; a BIOS
  `syscard3.pce` obrigatória no CD. Ids iguais aos usados por EmulationStation/ArkOS, para quem
  já tem as pastas.
- `cps3` ("CPS-3", `CPS3`), core `fbneo`, `romset` "FBNeo (a versão do core da imagem)", sem
  `core_by_arch` (regra do arcade).
- Aport `libretro-mednafen-pce-fast` como os outros locais: commit fixo, `make` padrão do
  upstream, os três arches; nenhuma flag de CPU (a P-10 continua adiada).

### D9. `openssh-sftp-server` e `rsync`
Pacotes do Alpine em `rootfs/packages.txt`. O `dropbear` procura o `sftp-server` em
`/usr/lib/ssh/sftp-server` (o caminho que ele tentou no GA36) e o `scp` moderno do PC usa sftp;
o `rsync` roda pela sessão SSH. Nenhum serviço nem script no boot.

### D10. Conjunto de teste padrão em `var/roms_test/`
`var/roms_test/` (fora do git, como `var/`) tem `roms/<sistema>/` com `gamelist.xml` e `images/`, e
`bios/` com as BIOS que esses jogos pedem. Montado nesta sessão a partir dos backups do usuário;
prioriza arcade, CPS-1, CPS-2 e Neo Geo. Comando novo `lume dev roms push` (console no cabo):
`rsync` pela rede USB quando o console tem `rsync` (D9), senão `tar` pelo SSH; confere SHA256
dos arquivos copiados; nunca apaga nem sobrescreve; funde o `gamelist.xml` só com as entradas
que faltam, pela mesma regra do índice de jogos. A saída só traz contagens por sistema.

### D11. Listas corrompidas de 2026-11-19
Seis `gamelist.xml` do GA36 apareceram com bytes aleatórios do tamanho de um XML (gravados entre
13:39 e 15:40, cópias `.bak`/`.pre-merge` íntegras). Duas hipóteses: o leitor USB do PC (já
conhecido por corromper escritas pequenas), se o cartão passou por ele nesse horário; ou a
gravação do índice ou do launcher (escrita atômica que não chegou ao cartão antes de um corte).
A tarefa 9.1 decide pela resposta do usuário e pelo `events.log` desse boot; se for do sistema,
a correção entra nesta change.

**Causa (9.1, 2026-11-19):** nenhuma das duas. O GA36 suspendeu no boot 204 (04:41 UTC) e só
acordou às 19:39; nesse meio o mesmo cartão iniciou no R36S (boots 205 a 214, 14:28 a 16:04
-03), que gravou as listas. Ao acordar, o kernel do GA36 seguiu com a tabela de alocação do
exFAT guardada na RAM antes da troca e gravou (logs, listas) em clusters que o R36S tinha dado a
outros arquivos: as listas ficaram com o tamanho certo e conteúdo alheio, e o `events.log` perdeu
os boots 207 a 214 e o começo do 205 sob as linhas do 204. O kernel não percebe a troca: é o
mesmo cartão (mesmo CID). Com um cartão para dois consoles, isso se repete.

**Correção (escolha do usuário, tarefa 9.3):** antes de suspender, o `lume-sleep` guarda o
contador `.boot` da `ROMS`; ao acordar, antes de liberar qualquer gravação, relê o contador do
cartão sem o cache de página; se mudou, reinicia na hora sem gravar nada (sem `sync`, que
gravaria a tabela velha), e o boot seguinte registra o motivo. Ponto a resolver na 9.3: o
`freeze` descongela os processos antes do `lume-sleep` rodar, então quem grava na `ROMS` (o
`lume-logd`, o `lume-persist`, o launcher) precisa esperar o "acordou e o cartão confere" do
`lume-sleep` pelo protocolo de clientes do sono, ou a conferência precisa vir antes do
descongelamento.

**Como ficou (9.3):**
- *Ninguém grava antes da conferência:* a `ROMS` é remontada só leitura antes de suspender
  (depois do `persist flush` e do `sync`). O exFAT do kernel 6.18 não tem `freeze_fs`
  (`fs/exfat/super.c`), então o `FIFREEZE`/`fsfreeze` dá `EOPNOTSUPP` (`fs/ioctl.c:393`), e o
  `/sys/power/freeze_filesystems` pula o exFAT e descongela antes de o `lume-sleep` voltar
  (`fs/super.c:1198`, `kernel/power/suspend.c:378`). A remontagem não mexe nos processos nem
  nos arquivos abertos, e limpa o `VolumeDirty` (`exfat_reconfigure`). O `lume-logd`
  (`logs_on_disk`) e o `lume-persist` (`storage_rw`) tratam a `ROMS` só leitura como ausente e
  guardam o pendente na RAM. Se a remontagem falhar (arquivo aberto para escrita), a
  suspensão segue com a conferência, sem essa garantia, e a falha vai ao `events.log`.
- *Sinal:* reler o `.boot` pelo sistema de arquivos não basta: o outro console grava o
  contador por arquivo temporário e `rename`, e o dentry e o inode guardados no GA36 apontam
  para o cluster antigo, que o exFAT libera sem apagar (ainda diz o número antigo). O
  `lume-cardid` (pacote novo, C) lê o dispositivo de bloco com `O_DIRECT`: setor de boot,
  diretório raiz, `logs/`, a entrada e o conteúdo do `.boot` e um hash do bitmap de alocação
  (pega também um PC que copiou arquivos). A linha de antes (com a `ROMS` já só leitura, ela é
  final) e a de depois são comparadas inteiras.
- *Reinício sem gravar:* `lume-cardid --shutdown` (`EXFAT_IOC_SHUTDOWN` sem `sync`,
  `fs/exfat/file.c:550`: toda gravação do exFAT falha dali em diante) e `reboot -n -f` (sem
  `sync` e sem o runlevel, então nem o `logd stop` nem o `persist flush` rodam); `sysrq b` se o
  `reboot` voltar.
- *Motivo no boot seguinte:* a marca `ROMS/logs/.suspended-<placa>[-<série>]` com o número do
  boot, gravada antes da remontagem. O `logd start` compara com o contador anterior do cartão:
  a marca própria com o contador à frente vira `sleep FAIL card changed during suspend`; a de
  outro console cujo boot é o anterior do cartão vira, uma vez, `sleep FAIL card left a
  suspended console` (a marca fica para o console dono); o desligamento anterior suspenso sai
  como `previous abrupt (boot <n>): it was suspended`.

### D12. Clocks de 1104 e 1200 MHz a 1,32 V no GA36 (P-11)
O `sun8i-a33.dtsi` do Linux mainline para em `1008 MHz` (`1,20 V`) apenas porque nem toda placa
A33 declara `cpu-supply`, e o patch upstream registra que `1104` e `1200 MHz` pedem `1,32 V` e
devem ser habilitados por placa (`docs/referencia/a33-cpu-tensao.md`). No GA36:

- `board/ga36/dts/sun8i-a33-ga36-mb-v1.2.dtsi` já liga `cpu-supply = <&reg_dcdc3>` com
  `regulator-max-microvolt = <1320000>`, dentro da faixa recomendada do datasheet do A33 (até
  `1,40 V`), e o firmware de fábrica opera até `1200 MHz`.
- Adicionam-se apenas `opp-1104000000` e `opp-1200000000` com `opp-microvolt = <1320000>` em
  `&cpu0_opp_table` no `sun8i-a33-ga36-mb-v1.2.dtsi`; `thermal-zones`, `trips` e `&ths` do
  mainline permanecem intocados. Os níveis de overclock real (`1344` e `1536 MHz`) ficam fora de
  escopo.
- Como o `lume-powerctl` (`controller=auto`) lê `scaling_available_frequencies` dinamicamente e só
  sobe o clock da CPU sob gargalo real, jogos leves mantêm clocks baixos (bateria primeiro) e só
  cores limitados por CPU alcançam `1104`/`1200 MHz`.
- A permanência na imagem depende de: (1) leitura confirmando `1,32 V` reais no DCDC3 em
  `1104`/`1200 MHz`; (2) ganho medido em A/B (`1008` vs `1200 MHz`) nos jogos pesados limitados
  por CPU; e (3) estabilidade sob carga contínua (≥15 min) com temperatura dentro do limite.

### D18. Ports e PortMaster (musl) no Lume

Estudo da tarefa 18.2 (2026-11-23), sem código. Escopo das decisões do usuário: o console
**Ports** roda ports de Linux ARM e ports no padrão do **PortMaster**, **só compatíveis com
musl** (o ambiente glibc é o P-56, futuro); sem opção de reiniciar; o Fn+Start e o "Encerrar
jogo" saem como em qualquer console.

**Legenda.** **[V]** conferido nas fontes (repositórios `PortsMaster/PortMaster-GUI`,
`PortsMaster/gptokeyb`, `PortsMaster/gptokeyb2`, o `ports.json` da última release do
`PortsMaster/PortMaster-New`, as páginas `portmaster.games/contribute/porting/packaging/` e
`.../script-templates/`, `pkgs.alpinelinux.org`, e o código deste repositório) em 2026-11-23.
**[S]** suposição, a conferir na 18.3 ou com o port do usuário.

#### Como um port do PortMaster acha o sistema [V]

O script de um port (modelo oficial, `#!/bin/bash`) faz, nesta ordem:

1. Procura a pasta de controle (`controlfolder`): `/opt/system/Tools/PortMaster`,
   `/opt/tools/PortMaster`, `$XDG_DATA_HOME/PortMaster` (com `XDG_DATA_HOME` padrão
   `$HOME/.local/share`) e, por último, `/roms/ports/PortMaster`.
2. `source $controlfolder/control.txt`. O `control.txt` (MIT) define `directory` (`roms` ou
   `roms2`), `ESUDO`/`ESUDOKILL` (vazio e `-1` sem `sudo`), `CUR_TTY=/dev/tty0`, a função
   `get_controls`, e no fim faz `source` do `device_info.txt` e do `funcs.txt` e exporta
   `GPTOKEYB="$ESUDO $controlfolder/gptokeyb $ESUDOKILL"` e `GPTOKEYB2` (com
   `LD_PRELOAD=$controlfolder/libinterpose.${DEVICE_ARCH}.so`). Com `$ESUDO` não vazio ele faz
   `chmod 666` em `/dev/tty0`, `/dev/tty1` e `/dev/uinput`.
3. O `device_info.txt` (escrito para rodar também no `sh` do busybox) descobre `DEVICE_NAME`,
   `CFW_NAME` (por arquivos marcadores de cada sistema; sem nenhum, usa `OS_NAME`/`NAME`/`ID`
   do `/etc/os-release`), `DEVICE_ARCH` (`uname -m` vira `aarch64`, `armhf` ou `x86_64`),
   `DISPLAY_WIDTH`/`HEIGHT` (`/sys/class/drm/card*-*/modes`; sem nada, 640x480),
   `ANALOG_STICKS`, `DEVICE_RAM` etc.
4. `source $controlfolder/mod_${CFW_NAME}.txt` se existir (ganchos por sistema:
   `pm_platform_helper`, `GODOT_OPTS`, caminhos de bibliotecas). O `mod_.txt` é o vazio.
5. `get_controls`: escolhe a linha do `gamecontrollerdb.txt` pelo nó em
   `/dev/input/by-path/` de cada aparelho conhecido; sem aparelho conhecido copia o banco
   inteiro para `/tmp/gamecontrollerdb.txt` e põe o conteúdo em `sdl_controllerconfig`; o
   script exporta `SDL_GAMECONTROLLERCONFIG="$sdl_controllerconfig"`.
6. `GAMEDIR=/$directory/ports/<pasta>`, `cd`, log em `log.txt` com `exec > >(tee ...)`
   (bash), saves no próprio `GAMEDIR` (`XDG_DATA_HOME=$CONFDIR` ou `bind_directories`, que
   sem montagem vira `ln -s`), `LD_LIBRARY_PATH=$GAMEDIR/libs.${DEVICE_ARCH}`, `source` do
   `libgl_${CFW_NAME}.txt` ou `libgl_default.txt` (gl4es), `$GPTOKEYB "<binário>" -c
   "<port>.gptk" &`, `pm_platform_helper "<binário>"`, o binário, e `pm_finish` (mata o
   `gptokeyb` com `pkill -9 -f`, fecha mensagens e limpa o tty).

Os ports com *runtime* (Godot/`frt`, Mono, .NET, Java, Weston/`westonpack`, Ren'Py, Pyxel,
GameMaker) montam um `.squashfs` de `$controlfolder/libs/` com `$ESUDO mount` (precisa de
root) e todos esses runtimes são binários glibc. O LÖVE é a exceção: `runtimes/love_11.5/
love.txt` define `LOVE_BINARY`/`LOVE_RUN` apontando para um `love.$DEVICE_ARCH` próprio (glibc)
na pasta de controle, sem montagem.

**Números do catálogo** (`ports.json`, 1515 ports) [V]: 1053 declaram `aarch64` (mais 258 sem
`arch`, quase todos de runtime); **243 declaram `armhf`** (203 só `armhf`); 358 usam algum
runtime `.squashfs` (o `weston_pkg` em 88, `frt` em ~150, `dotnet`/`mono` em ~80);
`min_glibc` aparece em só 43. Todos os binários publicados são glibc; **nenhum port do catálogo
roda no Lume sem mudança**, exceto os que são só dados (LÖVE, ver abaixo) e o que o usuário
trouxer compilado para musl.

#### (1) Como os ports rodam no Lume

- **Runner novo `port`** (`runners.d/port.toml`, `kind = "native"`,
  `exec = ["/usr/libexec/lume/port-run", "{rom}"]`, `quit = "sigterm"`, `timeout = 3`, sem
  `[runner.actions]`: o menu do Lume congela o cgroup enquanto está aberto). O sistema `ports`
  passa a usar `port`; o runner `sh` fica na imagem para quem o citar no cartão.
- **`port-run`** (POSIX `sh`, inglês, no `lume-games`): `cd` para a pasta do script; exporta
  `PORT_RUNNER=lume` (marca só nossa, informativa), `SDL_GAMECONTROLLERCONFIG_FILE` e
  `SDL_GAMECONTROLLERCONFIG` com a linha do controle virtual do Lume (para um port que não
  chama `get_controls`); `XDG_DATA_HOME`/`HOME` ficam os do usuário `game`; e faz
  `exec /bin/bash "$rom"`. Um `.sh` de Linux ARM que não é do PortMaster roda igual (o bash
  aceita POSIX `sh`); o shebang do script não é seguido, para o caminho do shell não depender
  do `#!/bin/bash`/`#!/usr/bin/env bash` de cada um.
- **Pasta de controle do Lume** (imagem, só leitura): `/usr/share/lume/ports/control/`, com
  arquivos **escritos pelo Lume** no formato do PortMaster (MIT, com crédito no cabeçalho e em
  `licenses/`): `control.txt`, `device_info.txt`, `funcs.txt`, `mod_Lume.txt`,
  `libgl_Lume.txt` (vazio: GLES nativo do Mesa, sem gl4es), `gamecontrollerdb.txt` (só as
  linhas do controle virtual de cada placa) e `runtimes/love_11.5/love.txt`. Os ports acham a
  pasta pelo caminho genérico do passo 1: a imagem cria o link
  `/home/game/.local/share/PortMaster -> /usr/share/lume/ports/control` (raiz com links, não o
  exFAT). Esse caminho vem antes de `/roms/ports/PortMaster`, então uma pasta do PortMaster
  original copiada para o cartão não muda nada nos ports. **Não usamos** `/opt/system/Tools`
  nem `/opt/tools` (caminhos de outros sistemas).
- **Perfil do Lume, sem se passar por outro sistema:** o `device_info.txt` do Lume diz
  `CFW_NAME=Lume`, `CFW_VERSION` da imagem, `DEVICE_NAME` (`GA36` ou `R36S`, do
  `lume-bootsel`/modelo do DTB), `DEVICE_ARCH` (`armhf` no GA36, `aarch64` no R36S),
  `DISPLAY_WIDTH=640`, `DISPLAY_HEIGHT=480`, `ANALOG_STICKS` pela placa (R36S 2; GA36 conforme
  o perfil do `lume-input`), `DEVICE_RAM` (1 no R36S, o GA36 com 512 MiB arredonda para 1) e
  `DEVICE_CPU`. O `/etc/os-release` já diz Lume; nada imita ArkOS, ROCKNIX ou muOS. O
  `mod_Lume.txt` define `GODOT_OPTS` e um `pm_platform_helper` vazio.
- **`control.txt` do Lume:** `directory="storage/roms"` (então `GAMEDIR=/storage/roms/ports/
  <pasta>`, o caminho real do cartão, sem link na raiz) [S: um port que escreva `/roms`
  fixo pede o link `/roms -> /storage/roms`, decisão D18-f]; `ESUDO=""`,
  `ESUDOKILL="-1"`, `ESUDOKILL2="-1"`; `CUR_TTY=/dev/null` (o Lume desenha por KMS, nada de
  limpar o tty); `GPTOKEYB="/usr/bin/gptokeyb -1"` e `GPTOKEYB2="/usr/bin/gptokeyb2 -1"` (os
  do sistema, musl); `get_controls` que põe em `sdl_controllerconfig` a linha do controle
  virtual da placa (gerada no build a partir do perfil do `lume-input`, mesmo GUID que o SDL
  calcula: barramento virtual, fabricante, produto, versão 1, nome) mais as dos controles
  externos conhecidos do banco; `PM_CAN_MOUNT=N`.
- **`funcs.txt` do Lume:** `pm_message` só escreve no log (sem `portmsg`, que é glibc);
  `pm_finish` mata o `gptokeyb` do próprio grupo (`pkill -f`, sem `systemctl`);
  `bind_directories`/`bind_files` como o original sem montagem (link simbólico; no exFAT o
  link falha, então o destino tem que ficar fora do cartão: é o que os ports fazem, `~/...`
  apontando para `GAMEDIR`).
- **LÖVE:** o `runtimes/love_11.5/love.txt` do Lume aponta `LOVE_BINARY`/`LOVE_RUN` para o
  `/usr/bin/love` (LÖVE 11.5 do Alpine, já na imagem). Como o `.love` independe de
  arquitetura e de libc, **os ports LÖVE do catálogo passam a rodar nos dois consoles** sem
  ambiente glibc [S: quantos são e se algum depende de `.so` nativa via FFI; conferir com 2
  ou 3 ports LÖVE gratuitos].
- **Saves e configurações:** ficam onde o port põe (padrão do PortMaster: `GAMEDIR/conf`,
  no cartão); o Lume não move. O que um port escrever no `$HOME` fica na raiz em RAM/overlay e
  se perde no desligamento [S: conferir se `/home/game` é persistente; se um port precisar,
  o `port-run` aponta `XDG_CONFIG_HOME`/`XDG_DATA_HOME` do jogo para
  `/storage/saves/ports/<pasta>/`].
- **Gamelist e capas:** a pasta `roms/ports/` com `gamelist.xml` e `images/` vem da 18.1. O
  `lume-index` hoje varre a pasta do sistema **recursivamente** (até 8 níveis, só pula
  `images/` etc.) [V: `lume/lume-index/src/lib.rs`, `scan`]: os `.sh` auxiliares de dentro das
  pastas dos ports e da `PortMaster/` virariam jogos. É preciso um campo no catálogo
  (`"scan_depth": 0` no `ports`) para olhar só o nível de cima.

#### (2) `gptokeyb`: aport do código aberto ou papel do `lume-input`

O `gptokeyb` [V] lê o controle pelo SDL2 (`SDL_INIT_GAMECONTROLLER`, mapeamento do
`SDL_GAMECONTROLLERCONFIG_FILE`) e cria um teclado/mouse virtual pelo `uinput`
(`src/output_uinput.cpp`); arquivo `.gptk` por port; `-1`/`-k <app>` ativa o "matar o app com
Select+Start" (`HOTKEY` muda a tecla); dependência só SDL2; CMake; licença **GPL-2.0**. O
`gptokeyb2` [V] é a reescrita (máquina de estados, compatível com o 1), GPL-2.0 (mais o `inih`
com licença própria), SDL2 + `libevdev`, com uma `libinterpose` carregada por `LD_PRELOAD`
[S: o que ela intercepta não foi conferido].

| | A: aport `gptokeyb` (e `gptokeyb2`) para musl | B: o `lume-input` faz o papel |
|---|---|---|
| Compatibilidade com os `.gptk` | total (é o mesmo programa) | reimplementar o formato e os modos (mouse pelo analógico, texto, xbox360) |
| Risco | um processo do jogo, dentro do cgroup; morre com o jogo | código novo no daemon de entrada de todo o sistema (Fn, sono, energia) |
| Permissão | o usuário `game` precisa escrever em `/dev/uinput` | o `lume-input` já tem o `uinput` como root |
| Trabalho | APKBUILD com commit fixado, sem patch esperado [S] | protocolo novo no socket, parser `.gptk`, testes |
| Projeto autônomo | código copiado e compilado por nós, com crédito | idem, sem código de fora |

**Recomendação: A.** O `gptokeyb` vira o aport `gptokeyb` (commit fixado, tarball no
cache, GPL-2.0, `x86_64`/`armv7`/`aarch64`), em `/usr/bin/gptokeyb`; o `gptokeyb2` só se o
port do usuário pedir (D18-g). A permissão: regra do udev dando `/dev/uinput` ao grupo
`input` com `0660` [S: hoje o eudev deixa `root:root 0600`; o usuário `game` já está em
`input`]. O custo: qualquer programa do usuário `game` pode criar um dispositivo de entrada;
o `lume-input` ignora dispositivos do barramento virtual que não são dele (só pega USB e
Bluetooth, [V] LAUNCHER.md), então o Fn e o botão de energia continuam só do console. O
teclado virtual do `gptokeyb` some quando o processo morre (o kernel solta as teclas ao
destruir o dispositivo), e o congelamento do menu do Lume para ele junto com o jogo.

O `-1` (Select+Start mata o app) continua valendo como no PortMaster; é um atalho do port,
não do Lume, e o Fn+Start continua sendo o caminho do sistema.

#### (3) Pacotes da imagem

| Pacote | Por quê | Tamanho (Alpine v3.22 aarch64, referência) [V] | Boot |
|---|---|---|---|
| `bash` (+ `readline`) | todo script do PortMaster é bash (`[[ ]]`, `source`, `>(tee)`) | 488 KiB apk, 3,1 MiB instalado | nenhum (sem serviço) |
| `gptokeyb` (aport) | controle virando teclado | [S] ~100–200 KiB | nenhum |
| `gptokeyb2` (aport, opcional) | ports novos que usam `$GPTOKEYB2` | [S] ~200 KiB + `libevdev` | nenhum |
| `xdelta3`, `7zip`, `innoextract` (opcionais) | instaladores de alguns ports (`$controlfolder/xdelta3`, `7zzs`, `innoextract`); o Lume põe links na pasta de controle para os do Alpine | [S] alguns MiB | nenhum |
| `python3` | **só** para o app PortMaster (abaixo) | 7,7 MiB apk, 25,5 MiB instalado | nenhum, mas 25 MiB no slot |

**Recomendação:** `bash` e `gptokeyb` na imagem; os opcionais só quando um port do usuário
pedir; `python3` fora. Nada entra no caminho do boot (P-58): nenhum serviço, a pasta de
controle é arquivo estático, a linha do controle virtual é gerada no build.

#### (4) Fn+Start e "Encerrar jogo"

Nada muda no mecanismo [V: `lume-run`, `proc.rs`/`main.rs`]: o `lume-run` põe o `port-run`
no cgroup do jogo (`/sys/fs/cgroup/lume/...`) e numa sessão própria (`setsid`); o `bash`, o
`gptokeyb &`, o binário e qualquer filho herdam o cgroup. Ao encerrar: SIGTERM ao grupo de
processos (o bash não interativo deixa os `&` no mesmo grupo), e depois de `timeout`
segundos `cgroup.kill`, que pega também quem fez `setsid`/`daemon`. Nenhum port precisa de
root (`ESUDO=""`), então nada escapa do cgroup por `sudo`. A prova da 18.4 confere que nada
sobra (`cgroup.procs` vazio, nenhum `gptokeyb` vivo) e que o controle virtual volta ao
launcher sem tecla presa.

#### (5) GA36 contra R36S

- **R36S** (RK3326, `aarch64`, Mali-G31 `panfrost`, GLES 3.x [S: versão exata do Mesa da
  imagem], 1 GiB): o alvo principal; `DEVICE_ARCH=aarch64` é o que ~70% do catálogo pede.
- **GA36** (A33, userland `armv7`, Mali-400 `lima`, **só GLES2**, 512 MiB):
  `DEVICE_ARCH=armhf`; o port precisa de um build musl armv7 e de GLES2; ports com
  `reqs` `power`/`2gb`/`opengl` (≥ 60 no catálogo) ficam fora. LÖVE roda nos dois.
- O mesmo cartão serve aos dois: o port leva `bin.armhf` e `bin.aarch64` (padrão
  `${DEVICE_ARCH}` do PortMaster) e o `device_info.txt` escolhe na hora.

#### (6) O app PortMaster (instalador) no musl

[V] `PortMaster.sh` acha a pasta e faz `source utils/pm_launch.txt`, que roda
`$ESUDO ./pugwash` (`#!/usr/bin/env python3`, sem conferir a versão), com
`PYSDL2_DLL_PATH=/usr/lib` (PySDL2 por `ctypes`, sobre o SDL2 do sistema) e as bibliotecas
Python (`requests`, `urllib3`, `certifi`, `loguru`, `pypng`, `pyqrcode`, `PySDL2`...) num
`pylibs.zip` próprio; o `harbourmaster` escolhe a plataforma por `CFW_NAME` com
`'default': PlatformBase` para sistema desconhecido; MIT.

- **Funcionaria no musl** [S]: o Python puro (com `python3` do Alpine), o PySDL2 sobre o SDL2
  do Alpine (falta conferir `SDL2_ttf`/`SDL2_image`/`SDL2_gfx` na imagem), o download pela
  rede (Wi-Fi do Lume), a plataforma `default`.
- **Não funciona no musl:** os binários que ele traz (`gptokeyb`, `gptokeyb2`,
  `libinterpose`, `sdl2imgshow`, `portmsg`, `sdl_resolution`, `innoextract`, `xdelta3`,
  `oga_controls`, `love.*`) são glibc [S: só o `7zzs` é estático]; os runtimes `.squashfs`
  pedem `mount` como root e são glibc; e **o que ele baixa é glibc** quase sempre.
- **Recomendação:** o app fica **fora da 18.3**. Instalar um port que já roda no Lume é
  copiar a pasta e o `.sh` para `roms/ports/`; uma ferramenta do PC (`lume ports add
  <zip>`) faz isso e junta o `gameinfo.xml` do port no `gamelist.xml` e a captura em
  `images/`. O app volta junto com o P-56 (com o ambiente glibc ele passa a valer a pena) e
  o `python3` (25 MiB) só entra aí.

#### (7) Riscos e o que só o port do usuário responde

- O port usa bash de verdade, só POSIX, ou outro interpretador? [S]
- Chama binários da pasta de controle que o Lume não tem (`sdl2imgshow`, `portmsg`,
  `gptokeyb2`, `oga_controls`)? Cada um ausente vira um aviso no `log.txt`, não um erro fatal
  [S].
- Traz `libs.aarch64/` com `.so` glibc? Num port musl isso quebra; tem que trazer só `.so`
  musl ou nenhuma.
- Usa runtime `.squashfs`? Fora (glibc e `mount`).
- O SDL2 do port (o do Alpine ou embutido) acha a linha do controle virtual? O GUID do SDL
  para dispositivos do `uinput` precisa bater com a linha gerada; conferir com
  `SDL_GAMECONTROLLERCONFIG` e o `log.txt`.
- Vídeo: KMSDRM direto (como o LÖVE) ou pede Wayland/X11 (`westonpack`, fora)? GLES2 no GA36.
- Áudio: ALSA direto ou PulseAudio/PipeWire (o Lume é ALSA puro) [S].
- O `pkill -f gptokeyb` do `pm_finish` roda como `game` e só mata os do mesmo usuário; com um
  jogo por vez isso é o que se quer.
- O `lume-ui` não lê o teclado virtual do `gptokeyb` enquanto o port roda [S: ele lê pelo
  socket do `lume-input`; conferir].
- Licença do port e dos dados (muitos ports pedem os arquivos do jogo comercial): nada disso
  vai na imagem nem no `var/roms_default/`.
- Privacidade: nome do port fora de logs e artefatos (regra dos ROMs de teste).

#### (8) Tarefas para a 18.3 (grafo a aprovar)

| Nó | O quê | Depende de | Recursos | Modelo sugerido |
|---|---|---|---|---|
| 18.3a | Aport `gptokeyb` (commit fixado, GPL-2.0, crédito, 3 arquiteturas); `gptokeyb2` só se D18-g | — | ARCH:armv7, ARCH:aarch64 | sonnet |
| 18.3b | `/dev/uinput` para o grupo `input` (regra do udev) e teste no selftest | — | — | opus (entrada e segurança) |
| 18.3c | Pasta de controle do Lume (`control.txt`, `device_info.txt`, `funcs.txt`, `mod_Lume.txt`, `libgl_Lume.txt`, `love.txt`, `licenses/`) e a linha do controle virtual gerada do perfil do `lume-input` por placa; link em `/home/game/.local/share/PortMaster` | — | — | opus (mapeamento do controle) |
| 18.3d | Runner `port` + `/usr/libexec/lume/port-run`; `ports` no `systems.json` passa a `port`; `docs/LAUNCHER.md` | 18.3c | — | opus (caminho do Fn+Start) |
| 18.3e | `scan_depth` no catálogo e no `lume-index` (Ports só no nível de cima) | — | — | sonnet |
| 18.3f | `bash` e `gptokeyb` no `rootfs/packages.txt`; tamanho do slot antes e depois | 18.3a | — | sonnet |
| 18.3g | Testes: `bash` fonteando a pasta de controle numa árvore falsa (CFW_NAME, DEVICE_ARCH, GPTOKEYB, `get_controls`) e um port sintético no modelo do PortMaster rodando num container Alpine (armv7 e aarch64 pelo qemu) sem erro | 18.3c, 18.3d | — | sonnet |
| 18.3h | (opcional, D18-e) `lume ports add <zip>`: pasta, `.sh`, `gameinfo.xml` no `gamelist.xml`, captura em `images/` | 18.1 | — | sonnet |
| 18.3i | Build e push (fila única) | 18.3a–g | CPU, ARCH:* | — |

Depois disso a 18.4 (prova com o port do usuário, R36S primeiro). Pelas regras, um teste sem o
console no cabo pergunta antes pela `vm`.

#### Decisões para o usuário aprovar

- **D18-a** `gptokeyb` como aport do código aberto (recomendado) ou o `lume-input` fazendo o
  papel.
- **D18-b** `/dev/uinput` liberado ao grupo `input` (necessário para o `gptokeyb`).
- **D18-c** `bash` na imagem (~3 MiB instalado, sem custo no boot).
- **D18-d** App PortMaster e `python3` fora agora, voltando com o P-56 (recomendado).
- **D18-e** Ferramenta do PC `lume ports add` no lugar do instalador (opcional).
- **D18-f** `directory="storage/roms"` (recomendado) ou um link `/roms` na raiz.
- **D18-g** `gptokeyb2` agora ou só se o port do usuário pedir (recomendado: só se pedir).
- **D18-h** Ports LÖVE do catálogo pelo `love` do sistema (recomendado: sim, testando 2 ou 3
  gratuitos).

**Licenças e crédito.** Os arquivos da pasta de controle do Lume seguem o formato e partes
do `control.txt`/`funcs.txt`/`device_info.txt` do PortMaster-GUI (MIT, cabeçalho SPDX
mantido e crédito ao PortMaster e aos autores citados nele); `gptokeyb`/`gptokeyb2` são GPL-2.0
como pacotes à parte com o fonte fixado; nenhum arquivo do PortMaster é baixado em tempo de
execução, e nada do Lume depende de o PortMaster existir (regra do projeto autônomo). O nome
"PortMaster" aparece só como "compatível com os scripts do PortMaster", nunca como marca do
Lume.

## Risks / Trade-offs

- [Instabilidade ou calor extra a 1104/1200 MHz no GA36 (D12)] → só entra após confirmar `1,32 V`
  reais no DCDC3, carga contínua de ≥15 min sem travamento e medição A/B de temperatura/bateria;
  volta atrás imediata pelo DTB anterior sem tocar no restante da imagem.

- [Medição com ruído maior que o ganho] → ordem A, B, A e o critério do spec (melhora acima da
  variação entre os dois A); sem ganho claro, nada muda.
- [Chave boa num console, ruim no outro] → toda chave aceita tem dimensão de console (D2); o
  R36S só herda um valor do GA36 depois de medido.
- [Opção de core que precisa ser diferente por console] → só via chave do RetroArch (D3); senão
  fica o valor bom para os dois ou pendência.
- [Semeadura de padrões apagando escolha do usuário] → merge só de chaves ausentes, com teste de
  unidade (chave existente nunca muda).
- [LANG mudando saída que algum script lê] → só no ambiente dos jogos, não no do sistema; musl sem
  `musl-locales` não traduz nada.
- [`mednafen_pce_fast` pesado no A33] → medido na linha de base; se não tiver velocidade cheia no
  GA36, fica registrado e a troca de core vai para a P-24.
- [Romsets de arcade da versão errada] → o conjunto de teste só leva romsets que abriram no core
  padrão da pasta (tarefa 4.2).

## Migration Plan

Imagem nova por `lume push` (boot conferido) em cada console. Cartões existentes recebem os
padrões novos pela semeadura (D3), as pastas novas pelo boot e as opções de core no primeiro jogo
de cada core. Volta atrás: a imagem anterior; as chaves semeadas ficam no cartão e são inofensivas
para a imagem antiga (são chaves e opções que o RetroArch já conhece).

## Open Questions

- Ganhos reais de cada candidato do D7: saem das medições; o spec já diz como decidir.
- ~~Se o cartão passou pelo leitor USB do PC na tarde de 2026-11-19 (D11)~~: resolvido pelos
  logs (troca do cartão com o GA36 suspenso).
