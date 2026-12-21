# lume-link: consoles ligados entre si

Change `openspec/changes/lume-link` (2026-12-20). Em construção: por enquanto existem o proxy de desenvolvimento, a opção USB (sem a tela) e os formatos da sessão.

## Opção USB

Chave `usb_ssh` em `ROMS/system/lume/settings.toml`. Quem obedece é o `usb-gadget`, na hora, sem reiniciar.

| | `usb_ssh = true` (de fábrica) | `usb_ssh = false` |
|---|---|---|
| SSH, `scp`, `sftp`, `rsync` | sim | não; as sessões abertas caem |
| Arquivos por MTP | sim | não |
| Rede do cabo (`.1` e `.2`) | sim | sim |
| SSH pelo Wi-Fi | conforme a `ssh_wifi` | conforme a `ssh_wifi` |

- **Na dúvida, ligada.** Só um arquivo bem formado, com uma única linha `usb_ssh = false` fora de qualquer tabela, desliga. Chave ausente, arquivo ausente, cortado, inválido ou com erro de leitura valem ligado. O launcher e o `usb-gadget` leem do mesmo jeito: os casos estão em `tests/usb/usb_ssh_cases.txt`, usados pelos testes dos dois.
- **A troca refaz o gadget:** o PC vê o cabo sair e voltar. Uma cópia por MTP em andamento é cortada.
- **Para religar sem a tela:** ponha o cartão num leitor do PC, mude a linha para `usb_ssh = true` (ou apague-a) e ligue o console.
- **Uma sessão que cai não mata tudo:** um programa que ela deixou rodando pode continuar no console, sem conexão com o PC.
- No `events.log`: `usb OK usb option: turned off in the settings (no SSH, no file copy, no MTP)` e `usb OK usb option: turned on in the settings`.

## Mensagens da sessão

Formato congelado em `lume/lume-core/src/link.rs` (`VERSION` = 1). Mudar uma linha dos exemplos exige uma versão nova; acrescentar um campo, um tipo ou um motivo, não.

- **Transporte:** TCP, um objeto JSON em UTF-8 por linha, terminada em `\n`, com até 64 KiB.
- **Campos de toda mensagem:** `v` (versão do protocolo), `from` (número do membro que fala) e `type`.
- **Membros:** o centro é o 1 e numera os outros a partir do 2; 0 é quem ainda não tem número. O formato não supõe dois consoles: o limite de uma partida é o `max` do modo de ligação.
- **Estrela:** cada membro fala só com o centro, que repassa aos outros com o `from` de quem falou.

| `type` | Quem manda | Campos | Para quê |
|---|---|---|---|
| `hello` | os dois lados, sempre a primeira linha | `name`, `model`, `build` | apresentação |
| `welcome` | centro | `you`, `session` | o número dado ao console e o identificador da sessão |
| `members` | centro, a cada mudança | `members`: lista de `n`, `name`, `model`, `build` | quem está na sessão |
| `invite` | qualquer membro | `invite` e a oferta | convite |
| `accept` | cada convidado | `invite` e a oferta dele | aceite, com o jogo que ele escolheu |
| `refuse` | convidado ou centro | `invite`, `reason` | recusa |
| `ready` | cada jogador | `invite` | o save está copiado e o jogo pode abrir |
| `start` | centro | `invite`, `mode`, `players`, `port` | o servidor da partida está de pé: abrir o jogo |
| `end` | qualquer membro | `invite`, `reason` | o convite ou a partida acabou; a sessão continua |
| `ping` | qualquer membro | | ainda aqui; não tem resposta |

**Oferta:** `system`, `core`, `core_version`, `modes` (lista de `id` e `max`, o preferido primeiro), `game` (código do cabeçalho da ROM) e `title` (para a tela do outro; nunca vai a um log). O centro escolhe o primeiro modo do convite que todos os jogadores têm. É assim que um jogo só com cabo força o modo de cabo nos dois.

**Motivos (`reason`):** `refused`, `timeout`, `busy`, `cancelled`, `full`, `core_version`, `no_mode`, `save_copy`, `start_failed`, `quit`, `sleep`, `link_lost`, `other`. Um motivo desconhecido é lido como `other`.

**Servidor da partida:** fica no endereço que a conexão da sessão já usa, na porta do `start`. Assim a partida também passa pelo `lume link-proxy`.

**Exemplo:** o membro 2 convida, com três consoles na sessão, e o jogo é para dois.

```
{"v":1,"from":2,"type":"invite","invite":7,"system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":2}],"game":"ABCD","title":"Exemplo"}
{"v":1,"from":3,"type":"accept","invite":7,"system":"gba", ...}
{"v":1,"from":1,"type":"refuse","invite":7,"reason":"full"}
{"v":1,"from":3,"type":"ready","invite":7}
{"v":1,"from":1,"type":"start","invite":7,"mode":"wireless","players":[2,3],"port":55435}
{"v":1,"from":3,"type":"end","invite":7,"reason":"quit"}
```

**Leitura:**

- **Versão diferente:** não há sessão. O `hello` mantém `v`, `name`, `model` e `build` em toda versão futura, então cada console sabe quem é o outro; o de `v` menor é o que precisa ser atualizado.
- **Campo desconhecido:** ignorado. **Tipo desconhecido:** a mensagem é pulada e a conexão continua.
- **Mensagem cortada, longa demais ou inválida:** recusada, com o campo errado na mensagem de erro, sem repetir o texto recebido.

## Arquivo de estado (`/run/lume/link/state`)

Escrito pelo `lume-link` e lido pelo launcher e pelo `lume-run`. É um objeto JSON com fim de linha, trocado inteiro, e só existe enquanto o `lume-link` roda. Tem a versão própria (`STATE_VERSION` = 1), porque não sai do console.

| `phase` | Significado | Campos garantidos |
|---|---|---|
| `search` | procurando outro console | |
| `no_power` | papel host sem 5 V | |
| `version` | o outro console usa outra versão do protocolo | `other` |
| `session` | em sessão, sem convite | `me`, `session`, `members` |
| `invite` | um convite espera resposta | os da sessão e `play` |
| `starting` | aceito: copiando os saves e abrindo | os da sessão e `play` |
| `match` | em partida | os da sessão, `play` e `play.start` |
| `lost` | a ligação caiu durante a partida; o jogo continua | |

- `pid`: o processo do `lume-link`. `me`: o número deste console (0 fora de sessão).
- `members`: todos da sessão, este console incluído.
- `play`: `invite`, `from` (quem convidou), a oferta dele e, a partir do início, `start` com `mode`, `players` e `server` (endereço e porta; o centro escuta nele, os outros conectam).
- `reason`: por que o último convite ou partida acabou.
- `other`: `v` e, se ele se apresentou, `console`.

Um arquivo de outra versão, cortado ou sem o que a fase garante é lido como se não existisse. O `title` do jogo fica neste arquivo, que está em RAM; nenhum log o copia.

## Proxy no PC (`lume link-proxy`)

Liga dois ou mais consoles através do PC, sem cabo entre eles. Serve só para desenvolvimento. É um projeto à parte, em `tools/link-proxy/` (ver o `README.md` dele), e vai para outro repositório no futuro.

**Teste automático de uma partida** (abre o jogo nos dois, confere a ligação e devolve saves e configuração):

```
uv run python tests/device/link_match.py --game <texto do nome do arquivo> --cut
```

Com `--keep-open --record <pasta>`, ele deixa a partida para uma pessoa e guarda os botões dos dois consoles e os saves de antes e depois.

```
 R36S (.1) --cabo-- (.2) PC (.2) --cabo-- (.1) GA36
 centro                 proxy                  membro
```

1. Ligue os consoles no PC pela porta **OTG**, sem adaptador.
2. Rode no PC, com o console que vai hospedar como centro:

   ```
   uv run lume link-proxy --center r36s
   ```

3. Abra a partida no centro como servidor. No outro console, conecte ao endereço que o comando mostra: é o `.2` da rede dele, ou seja, o PC.

| Opção | Efeito |
|---|---|
| `--center` | `ga36`, `r36s` ou o endereço do console (necessário com dois do mesmo modelo) |
| `--port N` | porta TCP a repassar, repetível; sem ela, 55435 (netplay do RetroArch) e 56400 (cabo link do GB) |
| `--delay MS` | atraso a mais em cada sentido |
| `--loss P` | porcentagem dos dados que espera mais 200 ms, como depois de um pacote perdido |
| `--cut-after S` | corta cada conexão depois de S segundos |

Cada conexão aparece na tela, com a duração, os bytes nos dois sentidos e como terminou.

**O que ele não prova:** o papel da porta, a energia, o driver do lado host e o atraso do cabo direto. O proxy soma dois trechos de USB, então a velocidade medida por ele não vale como resultado. O `--cut-after` encerra a conexão com erro; um cabo arrancado é silêncio até o tempo esgotar, e isso só o cabo mostra.

## Cabo link do GBA no `gpsp` (estudo D12)

O `gpsp` do Lume (`gpsp_lume`) emula o cabo link comum do GBA, o modo multijogador do registrador serial, pelo netpacket do RetroArch. É o patch `aports/_lume_patches/libretro-gpsp/0001-*.patch`, aplicado só nos builds `_lume` do core (o gerador `lume cores-lume` o copia); o aport do Alpine fica intacto. O modo serial automático (o padrão) já liga o cabo quando há uma partida do RetroArch; jogando sozinho, nada muda. Há também o valor `link` na opção "Link Cable Connectivity".

**Papéis:** quem hospeda a partida é o GBA 1 (pai); quem conecta é o 2, 3 ou 4 (filho), pelo número de cliente do RetroArch.

**Como funciona: o filho segue o relógio do pai.** Cada console roda um GBA. O filho nunca passa do relógio do pai (ciclos emulados), e assim cada transferência acontece no mesmo instante emulado nos dois, como no hardware:

| Mensagem (`LNK2`, palavras de 32 bits) | De, para | Conteúdo |
|---|---|---|
| `TIME` | pai, todos | o relógio do pai, a cada 4096 ciclos enquanto o cabo está no modo multijogador |
| `XFER` | pai, todos | sequência, o relógio do início, a duração e a palavra do pai |
| `REPLY` | filho, pai | sequência e a palavra do filho naquele instante |
| `DONE` | pai, todos | sequência e as quatro palavras |

O filho responde ao chegar no relógio do início, ou na hora se o jogo dele já escreveu a palavra desde a transferência anterior (os jogos escrevem uma vez por transferência). O pai espera as respostas (até 50 ms) e completa depois da duração; o filho completa no mesmo ciclo, com as mesmas palavras. Um filho que não responde não é esperado: a vaga dele vale `FFFF`.

**Por que assim:** dois desenhos anteriores falharam. Com o pai sem esperar e as respostas alinhadas a um quadro antes, o jogo de corrida ligava, mas jogos que trocam blocos de dados (16 palavras por quadro, cada uma dependendo da anterior) davam "erro de comunicação". Com o pai esperando, mas o filho livre no próprio ritmo, o filho chegava a ~34.000 ciclos fora do lugar quando o intervalo entre transferências mudava, e o handshake de um jogo de aventura de quatro nunca fechava. Seguindo o relógio, os dois casos fecham.

**O custo:** cada transferência espera uma ida e volta pela rede. Num trecho com 16 por quadro (~960 por segundo), pelo proxy do PC (~3,5 ms por ida e volta), o jogo cai para ~14 quadros/s; com 1 por quadro, nada muda. O cabo direto entre os consoles deve ter uma ida e volta menor, e o log mostra quanto (abaixo).

**Medido em 2026-12-20**, no banco de testes do PC (`tools/gba-link-harness`) e, nos consoles, pelo proxy (sem nome de jogo):

| Jogo (2 jogadores) | Resultado |
|---|---|
| corrida | reconhece o cabo, menus, personagens, pista e corrida, nos consoles e no PC |
| aventura cooperativa (rosa) | reconhece o cabo, troca os dados do arquivo e chega à fase, nos consoles (~14 quadros/s no trecho de 16 transferências por quadro) e no PC |
| aventura de quatro | reconhece o cabo e chega à escolha da fase, no PC; nos consoles, ainda a provar com o core novo |

**O log da ligação** (no log do frontend, `ROMS/logs/frontend/boot-<n>.log`, linhas `[gpSP] link: ...`): início e fim da sessão, quem entrou e saiu, entrada e saída do modo multijogador, e uma linha por segundo enquanto o cabo está em uso. No pai: transferências, palavras dos filhos a tempo, tempo esperando, **ida e volta média e máxima** (a velocidade da ligação) e esperas esgotadas. No filho: transferências, respostas antecipadas, **escritas tardias** (o jogo mudou a palavra depois de uma resposta antecipada: esse jogo quebra a regra de uma escrita por transferência e precisa de olhar), tempo esperando, esperas esgotadas, ressincronizações e se está seguindo o pai.

A saída B (dois GBAs em cada console) foi medida com o `mgba_splitscreen` no GA36: 54 a 56 de 59,73 quadros/s ainda nos menus, com um núcleo cheio. Ficou de fora.

**Para testar (GBA):** `tests/device/link_match.py --core <pasta>` monta em RAM um core em teste (`<pasta>/<arch>/gpsp_libretro.so`) por cima dos dois cores de GBA do console. Os consoles suspendem por falta de uso: durante uma prova longa, `idle after=0` no `power.conf` do cartão e `reload` em `/run/lume/power`, desfeitos no fim.

## Cabo link do GB e do GBC no `gambatte`

O GB e o GBC usam o cabo link por rede do próprio `gambatte` (tarefa 8.1), não o netplay do RetroArch. O core da imagem nos dois sistemas é o `gambatte_lume`, o único de GB e GBC desde a 8.1: o build `_lume` empatou com o do Alpine no GA36 (mesmo clock, mesmos quadros, 2026-11-20) e é o que leva o patch `aports/_lume_patches/libretro-gambatte/0001-*.patch`. O pacote do Alpine (`libretro-gambatte`) saiu da imagem. As opções do core ficam na mesma pasta de antes (`config/Gambatte/`), porque o nome que o core informa ao RetroArch não muda.

**Como o cabo do core funciona** (commit `cd1e180` do upstream, `libgambatte/libretro/net_serial.cpp`): uma conexão TCP entre dois consoles, com as opções do core `gambatte_gb_link_mode` (`Network Server` ou `Network Client`), `gambatte_gb_link_network_port` (56400 a 56420) e o endereço do servidor em 12 opções de um dígito (`gambatte_gb_link_network_server_ip_1` a `_12`, quatro octetos de 3 dígitos). Ser servidor ou cliente só decide quem escuta; o resto é igual nos dois lados. Cada transferência é um quadro de 2 bytes:

- o jogo que manda o relógio (escreve o registrador serial com o relógio interno) envia o byte dele e **espera a resposta**: a emulação desse console fica parada até ela chegar;
- o outro console confere a conexão a cada evento da emulação enquanto o jogo dele espera com o relógio externo; quando o byte chega, responde com o seu (segundo byte 128) e completa a transferência ali.

Os dois **não precisam rodar na mesma velocidade** nem no mesmo quadro: só o lado do relógio espera, e só durante cada transferência. O custo é que a resposta chega quando a emulação do outro roda, ou seja, até um quadro (16,7 ms) mais a ida e volta pelo cabo. Uma troca com centenas de bytes fica mais lenta que no hardware, como no upstream; a prova no aparelho mede quanto.

**O que o patch muda**, sem mudar os quadros (um PC com o core do upstream ainda liga):

| Upstream | Com o patch |
|---|---|
| a resposta é esperada para sempre: um cabo tirado no meio trava o jogo | sem resposta em 100 ms, a transferência lê `FF`, como no hardware sem ninguém no cabo; enquanto essa resposta não chega, as próximas leem `FF` na hora, sem enviar nada, e a resposta atrasada é descartada |
| o cliente conecta com `connect` bloqueante: um endereço que não responde trava o jogo por minutos | a conexão é feita em segundo plano, com nova tentativa a cada segundo |
| novas tentativas a cada 5 s de tempo de CPU (`clock()`) | a cada segundo de relógio (o centro e o membro abrem o jogo quase juntos) |
| o servidor escuta em todas as interfaces | escuta só no endereço das opções quando há um (D11: só a interface da ligação, nada pelo Wi-Fi); `0.0.0.0`, o padrão, continua sendo todas |
| qualquer opção do core mudada no menu derruba a conexão | a mesma função, porta e endereço mantêm a conexão |
| leitura de 2 bytes sem conferir se vieram os dois; `write` pode matar o RetroArch com `SIGPIPE` | quadros lidos inteiros, `MSG_NOSIGNAL`, `TCP_NODELAY`, *keepalive* que acha uma ligação morta em poucos segundos, e uma conexão nova do cliente substitui a antiga |

**No catálogo:** o modo `cable` do `gambatte_lume` (`how = "core_options"`, 2 consoles, `same = ["core_version"]`), com as opções do core de cada papel (formato em `docs/CATALOG.md`). O centro é o servidor e escuta no endereço dele na ligação; o membro é o cliente e conecta no endereço pelo qual alcança o centro (o `.1` do centro pelo cabo direto, ou o `.2` do PC com o `lume link-proxy`). A porta é a 56400, que o proxy já repassa. O jogo não precisa ser o mesmo: a troca entre versões diferentes de uma família, e entre um jogo de GB e um de GBC no mesmo core, é o uso central. A partida (6.1) grava essas opções num arquivo de opções só da sessão, junto das opções do usuário para o core, e o apaga no fim; o arquivo do usuário fica intacto.

**O log da ligação** (no log do frontend, linhas `[Gambatte] link: ...`): início e fim, com o papel, o endereço e a porta, e os totais; escuta e conexões (`listening on`, `connected to the client <endereço>`, `connected to the server`, `disconnected: <motivo>`, `a new connection ... replaces the old one`); um erro de conexão uma vez até mudar; e, uma vez por segundo enquanto o cabo está em uso: transferências enviadas e respondidas, **tempo de resposta médio e máximo**, esperas esgotadas, transferências sem ninguém no cabo, recebidas e respostas atrasadas descartadas.

**Provado no PC** (2026-12-20, só o código do cabo, `net_serial.cpp` com o patch, compilado para x86 e ligado a um programa de teste com dois processos pelo *loopback*): 200 transferências em ordem; cliente aberto antes do servidor; outro lado morto e outro lado sem ouvir (`FF` em 100 ms, depois na hora, e o fluxo em ordem quando ele volta); servidor num endereço não aceita no outro; 2000 transferências contra um endereço que não responde em 2,1 s sem travar; cliente que reabre o jogo; e a mesma opção de novo sem derrubar a conexão. O core inteiro compila no PC com o patch (`-std=c++98`, sem aviso). Falta o aparelho (8.2).

**Para testar:** `uv run python tests/device/link_match.py --system gb --game <texto> --member-game <texto> --keep-open`, com os consoles no PC: o teste grava as opções de cada papel na cópia em RAM das opções do core (e as devolve no fim), o proxy repassa a 56400, e ele confere a conexão nos dois pelo log do core. Como o jogo só usa o cabo na sala de ligação, os dados nos dois sentidos só são conferidos com `--keep-open`, com uma pessoa jogando. Antes da imagem nova, o core em teste vai por `--core <pasta>` (`<pasta>/<arch>/gambatte_libretro.so` cobre o `gambatte_lume_libretro.so` do console).

## Multijogador por netplay (sistemas de dois controles)

Estes sistemas não têm cabo link: o multijogador deles é com dois controles no mesmo console. Entre dois consoles, é o netplay comum do RetroArch 1.22.2, por **sincronização de entrada** (`NETPLAY_MODUS_INPUT_FRAME_SYNC` em `network/netplay/netplay_frontend.c`): os dois consoles rodam o mesmo jogo, e cada um manda só os botões do seu jogador a cada quadro. Quando a entrada do outro ainda não chegou, o RetroArch segue com a anterior e, ao recebê-la diferente, volta ao estado guardado daquele quadro e refaz os quadros até o atual (*rollback*). No catálogo é o modo `pads` (`how = "input"`, 2 consoles) do core padrão de cada sistema de dois controles (nos tabuleiros de arcade, do FinalBurn Neo, uma das alternativas); a tabela abaixo diz quais sistemas, com que core e por quê. Formato em `docs/CATALOG.md`.

### Sistemas (2026-12-21)

Valores lidos nas fontes, não medidos: o `savestate_features` do `.info` do `libretro-core-info` 1.22.2 (os builds `_lume` copiam o do upstream), os avisos de estado (`RETRO_SERIALIZATION_QUIRK_*`) e o código de save state de cada core no commit fixado no `aports/`. O atraso é o ponto de partida (`netplay_input_latency_frames_min` e `_range` do modo); a prova no aparelho (11.6) confirma ou ajusta.

| Sistema | Core | `.info` | Avisos do core | Entre GA36 e R36S | Atraso (mín. + faixa) | Situação |
|---|---|---|---|---|---|---|
| NES | `fceumm`, `nestopia` | deterministic | nenhum | sim | 1 + 2 | modo `pads` (11.1) |
| SNES | `snes9x2005_plus_lume` | deterministic | nenhum | sim | 1 + 2 | modo `pads` (11.1) |
| Master System, Mega Drive, SG-1000, Sega CD | `genesis_plus_gx_lume` | deterministic | `PLATFORM_DEPENDENT` | **não** (`same` com `arch`) | 1 + 2 | modo `pads`; só entre consoles da mesma arquitetura até o patch da 11.7 |
| 32X | `picodrive_lume` | deterministic | nenhum | a provar (`same` com `arch`) | 1 + 2 | modo `pads`; só entre consoles da mesma arquitetura até a prova da 11.6 |
| TurboGrafx-16 e -CD | `mednafen_pce_fast` | deterministic | nenhum | sim | 1 + 2 | modo `pads` |
| Atari 2600 | `stella_lume` | deterministic | nenhum | sim | 1 + 2 | modo `pads` |
| PlayStation | `pcsx_rearmed_lume` | deterministic | nenhum | sim | 2 + 2 | modo `pads`, com o patch 0002 do core |
| Arcade, CPS-1, CPS-2, CPS-3, Neo Geo | `fbneo`, `fbneo_pgo_lume` | deterministic | `ENDIAN_DEPENDENT` (os dois são little-endian) | sim | 2 + 2 | modo `pads`; o jogo abre no FinalBurn Neo |
| Arcade, CPS-1, CPS-2, Neo Geo | `fbalpha2012` (o padrão) | serialized | nenhum | — | — | **fora**: o RetroArch recusa |
| Arcade | `mame2003_plus`, `mame2003_plus_pgo_lume` | basic | nenhum | — | — | **fora**: o RetroArch recusa |
| Game Gear | `genesis_plus_gx_lume` | — | — | — | — | **fora**: um controle só (o cabo Gear-to-Gear não é emulado pelo core) |
| Doom | `prboom_lto_lume` | basic | — | — | — | **fora**: o core tem um jogador; o multijogador do Doom é o jogo em rede dele mesmo, não dois controles |
| GB, GBC, GBA | — | — | — | — | — | cabo link (seções acima, 7.x e 8.x) |
| N64, PSP | — | — | — | — | — | outro estudo |

**Genesis Plus GX entre 32 e 64 bits.** O core avisa `RETRO_SERIALIZATION_QUIRK_PLATFORM_DEPENDENT` em `retro_init` (`libretro/libretro.c`), e com razão: o save state copia estruturas inteiras com ponteiros dentro, `Z80_Regs` (`daisy`, `irq_callback`, `core/z80/z80.h`) e o `YM2612` (`FM_SLOT.DT`, `FM_CH.connect1` a `connect4` e `mem_connect`, `core/sound/ym2612.c`). Num ARM de 32 bits o ponteiro tem 4 bytes e no de 64, 8 com alinhamento de 8, então o estado do GA36 e o do R36S têm tamanhos e posições diferentes. O RetroArch recusa a conexão entre os dois ("This core does not support netplay between different platforms"), e por isso o modo leva `arch` em `same`: o par GA36 e R36S do usuário não joga Master System, Mega Drive, SG-1000 nem Sega CD por netplay; dois GA36 ou dois R36S jogam. A correção possível (11.7) é um patch dos builds `_lume` que grava essas estruturas no formato de 64 bits nos dois consoles (o ponteiro num campo de 8 bytes, zerado, e refeito na leitura como o core já faz), sem mudar nada no R36S; no GA36 os save states antigos desses sistemas deixariam de abrir, ou precisariam de um leitor do formato antigo. Essa troca é decisão do usuário, por isso o patch não foi escrito nesta tarefa. Os valores das tabelas de som (`sin`, `pow` na inicialização) podem diferir no último bit entre as duas arquiteturas; só mudam o som e o CRC do estado, não o jogo.

**PicoDrive entre 32 e 64 bits.** O core não avisa nada, e o estado tem formato próprio que um core de 68000 lê do outro. Mas o build de armv7 usa os núcleos em assembly ARM (Cyclone no 68000, DrZ80 no Z80, o YM2612 em assembly) e o de aarch64 os em C (FAME, CZ80): dois emuladores de CPU diferentes, cuja contagem de ciclos não tem garantia de ser igual. Por isso o modo do 32X leva `arch` até a prova no par misto (11.6) mostrar o contrário.

**PlayStation: o patch 0002.** O `pcsx_rearmed` liga, no padrão `auto` de uma CPU de vários núcleos, uma thread que compila os blocos do dynarec; enquanto ela compila, o bloco roda no interpretador (`ari64_execute_threaded_slow`), que conta ciclos de outro jeito. Os ciclos de um quadro passam a depender do tempo da thread: os dois consoles se afastam e um quadro refeito sai diferente do original. O patch `aports/libretro-pcsx-rearmed/0002-netplay-dynarec-thread-off.patch` (os builds `_lume` o copiam) desliga a thread quando o RetroArch diz que a sessão é de netplay (`RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT` = `ROLLBACK_NETPLAY`, perguntado em cada `retro_serialize`), como a opção "disabled", até o fim da sessão; fora do netplay nada muda. O resto do estado é portátil: a estrutura `psxRegisters` é gravada só até antes dos ponteiros (`offsetof(psxRegisters, gteBusyCycle)`). O GTE do armv7 usa rotinas NEON e ARM e o do aarch64 as suas: as duas seguem o GTE em C bit a bit (o dynarec as confere com `DRC_DBG`), a confirmar na prova.

**Arcade no FinalBurn Neo.** O padrão dos tabuleiros, o FB Alpha 2012, tem `savestate_features = "serialized"` no `.info`, abaixo do `deterministic` que o netplay pede: o RetroArch recusa ("Core does not support netplay.") e o modo não existe nele. O MAME 2003-Plus tem `basic`, mesma recusa. O FinalBurn Neo, já no catálogo como alternativa de todos os tabuleiros e padrão do CPS-3, é `deterministic`, só avisa `ENDIAN_DEPENDENT` (os dois consoles são little-endian) e foi escrito para o netplay: grava o contexto do 68000 sem os ponteiros (`m68k_context_size_no_pointers`), não usa o Cyclone no ARM justamente para o estado valer entre plataformas (`retro_common.cpp`) e desliga as pontuações salvas (`hiscore`) quando o contexto é de netplay (`retro_memory.cpp`). Na partida o jogo abre no FinalBurn Neo nos dois consoles; o romset tem de ser o do FinalBurn Neo, não o do FB Alpha 0.2.97.29. O `fbneo_pgo_lume` só existe no armv7: com o R36S no `fbneo`, os dois são a mesma fonte e a mesma versão (o PGO não muda o resultado de nenhuma conta), mas a sessão (6.1) precisa aceitar os dois como o mesmo core.

**Por que o atraso maior no PlayStation e no arcade.** No netplay o RetroArch grava um save state a cada quadro e, quando a entrada do outro chega diferente, carrega um e refaz os quadros. No PlayStation o estado tem 4,25 MB (`retro_serialize_size` = 0x440000): só copiá-lo a cada quadro já é cerca de 255 MB/s, uma parte grande da memória do Cortex-A7 do GA36, que já roda o PlayStation perto do limite. No arcade, o CPS-2 e o Neo Geo são os sistemas mais pesados do GA36. Começar com 2 quadros (33 ms) de atraso faz o outro console quase sempre chegar a tempo, e a faixa de 2 deixa subir até 4 quadros (67 ms) quando refazer não cabe. O NES, o SNES, os Sega, o PC Engine e o Atari, mais leves, começam em 1 quadro, como no 11.1. Se a prova mostrar o GA36 abaixo da velocidade, o próximo passo é o mínimo 3; se sobrar folga, o mínimo 1.

**Jogadores:** quem hospeda (o centro) é o jogador 1. Quem conecta recebe a primeira porta livre do host, a 2. O controle do próprio console dirige a porta recebida: o RetroArch lê, para cada porta que o console recebeu, o primeiro controle local do mesmo tipo (`get_self_input_state`), e com `netplay_client_swap_input = "true"` (padrão) o cliente usa os botões configurados do jogador 1. Nada é remapeado, e `netplay_request_device_pN` fica desligado: um pedido de porta fixa só atrapalharia com três consoles.

**O que o core precisa:**

- **Save state determinístico.** O RetroArch recusa o netplay de entrada ("Core does not support netplay.") quando o `.info` do core declara `savestate_features` abaixo de `deterministic`, ou quando o core avisa que o estado é incompleto ou de uma sessão só (`RETRO_SERIALIZATION_QUIRK_INCOMPLETE`, `_SINGLE_SESSION`). Sem `.info`, vale determinístico (`core_info.c`). Os builds `_lume` copiam o `.info` do upstream, só com outro `corename` (`lume cores-lume`). Os valores de cada core estão na tabela acima; a prova no aparelho (11.2, 11.6) confere a mensagem no log.
- **Entre 32 e 64 bits.** O GA36 é ARM de 32 bits e o R36S de 64. Um core que avisa estado dependente da plataforma (`RETRO_SERIALIZATION_QUIRK_PLATFORM_DEPENDENT`) é recusado na conexão ("This core does not support netplay between different platforms"). O `link_match.py` trata essas mensagens como falha. No catálogo, `arch` em `same` marca o modo que só vale entre consoles da mesma arquitetura (hoje o Genesis Plus GX, que avisa, e o PicoDrive do 32X, que troca de núcleo de CPU entre as duas).
- **Mesmo jogo e mesma versão do core** nos dois (`same = ["core_version", "game"]`): ao contrário do GBA, a troca entre jogos diferentes não existe aqui. As opções do core que mudam a emulação (região, *overclock*, limite de sprites) também têm de ser iguais; o netplay não as sincroniza.
- **O estado do host vence.** Na conexão o host manda o save state inteiro, e o cliente começa dele. Um core que guarda a SRAM no estado leva a do host para o cliente; ao fechar, o cliente pode gravar no próprio save o progresso da partida do host. A cópia do save antes da partida (D7, 6.2) cobre isso, e a prova confere o save do membro.

**Configurações só da partida** (as duas primeiras valem para toda partida, GBA incluído; as outras vêm da chave `retroarch` do modo no catálogo):

| Chave | Valor | Por quê |
|---|---|---|
| `netplay_public_announce` | `false` | o padrão anuncia a partida no lobby público da internet |
| `netplay_nat_traversal` | `false` | o padrão pede ao roteador uma porta aberta |
| `netplay_input_latency_frames_min` | `1` (`2` no PlayStation e no arcade) | atraso local mínimo, em quadros, para a entrada do outro chegar antes de ser preciso refazer quadros |
| `netplay_input_latency_frames_range` | `2` | deixa o RetroArch subir o atraso até 3 quadros (50 ms; 4 quadros, 67 ms, no PlayStation e no arcade) quando refazer não cabe no quadro |
| `netplay_check_frames` | `600` | a cada 600 quadros o host manda o CRC do estado; diferente, o cliente pede o estado inteiro |
| `netplay_client_swap_input` | `true` | o controle do cliente como o jogador dele, com os botões do jogador 1 |
| `run_ahead_enabled` | `false` | ligado, o RetroArch tira os quadros do *run ahead* do atraso mínimo do netplay (conta sem sinal) |
| `preemptive_frames_enable` | `false` | outro mecanismo de save state por quadro, que soma ao *rollback* |

**Por que o atraso pode subir:** o RetroArch mede quanto custa rodar um quadro e calcula quantos quadros caberiam num tempo de quadro, menos 2. Quando há mais quadros sem a entrada do outro do que isso, ele sobe o atraso, até o mínimo mais a faixa. Com mínimo 0 e faixa 0 (os padrões) ele nunca sobe, e cada entrada atrasada vira quadros refeitos. No Cortex-A7 do GA36 um quadro do SNES ou do Mega Drive já gasta boa parte dos 16,7 ms, então refazer mesmo um quadro derruba a velocidade. O host manda o seu mínimo e o seu máximo ao cliente, então valem os do host. Pelo cabo a ida e volta é de ~1 ms, e o atraso que sobra vem da fase entre os quadros dos dois consoles; 1 a 3 quadros é o ponto de partida, a medir na prova.

**Ainda a ver no aparelho:** o netplay mantém os dois consoles no mesmo quadro, então uma diferença pequena de taxa de quadros entre os dois painéis vira uma espera curta de vez em quando no mais rápido. Entre 32 e 64 bits, o estado pode ter bytes diferentes com a mesma emulação: aí o primeiro CRC já difere e o RetroArch desliga as conferências sem aviso, e só a tela dos dois mostra uma dessincronia. A pausa (D8) é `netplay_allow_pausing`, desligado por padrão e regra da 6.1 para todos os modos.

**Para testar:** `uv run python tests/device/link_match.py --system <sistema> --game <texto do nome do arquivo>`, o mesmo jogo nos dois, com os consoles no PC e o proxy aberto pelo próprio teste. Ele soma as configurações do modo às da sessão e falha se o log do netplay disser que o core não aceita netplay ou que houve dessincronia. Nos tabuleiros de arcade, `--use-core fbneo` põe em RAM o FinalBurn Neo do console (biblioteca e `.info`) por cima do FB Alpha 2012 só até o fim do teste, e usa as configurações do modo dele.

## Partida no `lume-run` (6.1)

**Entrada.** O `lume-run` abre um jogo como parte de uma partida quando o arquivo de lançamento tem a linha `link=`:

```text
link=<papel> <ip:porta> <modo>        link=member 10.55.8.214:55435 pads
```

É o `MatchInput` de `lume/lume-core/src/linkmatch.rs`: papel (`center` ou `member`), servidor da partida (para o centro, o endereço em que ele escuta; para o membro, o endereço pelo qual alcança o centro, o `.2` do PC com o proxy), porta, modo do catálogo; sistema, core e jogo são os do próprio arquivo (`system=`, `core=`, `path=`), porque cada console abre o seu jogo. Quem escreve a linha é o launcher (5.2): `MatchInput::from_state(estado, sistema, core, jogo)` lê o arquivo de estado do `lume-link` (fase `match`, `play.start`, este console entre os `players`; o papel é centro quando `me` é 1) e `launch_value()` dá o texto. O core tem de ser o da oferta; o sistema pode diferir (GB com GBC no mesmo core). Linha inválida, modo que o core da imagem não tem ou falha ao gravar as opções: o jogo abre sozinho, com o motivo no log.

**O que muda no jogo**, por `how` do modo (`lume/lume-run/src/linkrun.rs`):

| `how` | Argumentos do RetroArch | Opções só da partida (D6) |
|---|---|---|
| `input` (dois controles) | centro `--host --port P`; membro `--connect IP --port P` | atalhos fora + netplay + chave `retroarch` do modo |
| `netpacket` (GBA, `gpsp`) | os mesmos | atalhos fora + netplay + chave `retroarch` do modo |
| `core_options` (GB e GBC, `gambatte`) | nenhum (cabo do próprio core) | atalhos fora + arquivo de opções do core da sessão |

- **Opções do RetroArch:** vão como `--lume-set CHAVE=VALOR` antes de tudo no argv do script do frontend, que guarda os valores do usuário no cartão antes de abrir o RetroArch e os devolve quando ele fecha (ou no próximo início, depois de um `kill`). A `retroarch.cfg` do usuário fica byte a byte igual à de um jogo sozinho (`test_match_keys_leave_the_users_config_byte_identical`). Os argumentos do netplay vêm depois dos pares `--lume-*` do launcher.
- **Atalhos fora (D8):** `input_load_state`, `input_reset`, `input_toggle_fast_forward` e `input_hold_fast_forward`, com os `_btn` e `_axis`, em `nul`. O Lume não liga nenhum deles ao controle; um teclado no console ligaria.
- **Netplay:** `netplay_public_announce`, `netplay_nat_traversal`, `netplay_use_mitm_server` e `netplay_allow_pausing` em `false`.
- **Opções do core (`core_options`):** um arquivo da sessão em RAM (`$XDG_RUNTIME_DIR/lume/link-core-options.opt`) feito do arquivo do usuário que o RetroArch usaria (o do jogo, senão o da pasta, senão o do core, na pasta do `corename` do `.info`) com as opções do papel por cima; o RetroArch o lê e grava só ele (`global_core_options = true`, `core_options_path`, `game_specific_options = false`), e ele some com o jogo. Os arquivos do usuário não são tocados.

**Durante a partida (D8):**

- **Menu do Lume sem pausa:** nada de `PAUSE_TOGGLE` nem `SIGSTOP`. O `lume-menu` só desenha por cima de um jogo parado (ele toma o plano do jogo), então numa partida o menu vai pelo widget do RetroArch (`LUME_MENU`, patch 0012), no jogo correndo; os botões ficam com o menu. O menu da partida não tem Reiniciar nem Carregar estado (e, por ser o widget, nem os itens de estado; Fn+R1 grava).
- **Fora da partida:** Fn+L1 (carregar estado) e Fn+B (menu do RetroArch, cujo Quick Menu carrega estado e reinicia) não chegam ao jogo; o aviso "Não vale na partida" mostra o nome da ação. Avanço rápido não tem atalho do Lume; os do RetroArch ficam fora pelas opções acima.
- **Sem suspensão por falta de uso:** só o launcher suspende sozinho, e nunca com um jogo aberto (`docs/LAUNCHER.md`). O launcher esperando um convite ou a abertura (fases `invite` e `starting`) é coisa da 5.2.
- **Botão de ligar:** antes de responder `suspend_ok`, o `lume-run` pede ao `lume-link` o fim da partida (`sleep`), que avisa os outros.
- **Fim e queda:** ao fim do jogo, por qualquer caminho, o pedido de fim (`quit`), uma vez por jogo; uma partida já encerrada pela suspensão não manda outro. O pedido é uma linha JSON no FIFO `/run/lume/link/cmd` (D15), aberto sem esperar: `{"cmd":"end","reason":"quit"}`. **O formato dos pedidos é congelado com a 3.2; este tem de seguir o que ela congelar.** Com a partida aberta, o `lume-run` lê o arquivo de estado a cada segundo: fase `lost`, volta à busca ou `lume-link` ausente dão "O GA36 desconectou / O jogo continua só aqui"; fase `session` com motivo `quit` ou `sleep` dá "O GA36 saiu do jogo". Um aviso por jogo, e o jogo continua.

**Cópia do save antes da partida (D7, 6.2).** `lume/lume-core/src/savecopy.rs`, para o launcher (5.2, ao aceitar) e para o `lume-run` (5.3, antes da primeira chamada com o jogo aberto):

```text
/storage/saves/<pasta do conteúdo>/<nome>.srm (e .rtc)     o save do RetroArch
/storage/saves/.link-copies/<pasta>/<nome>/000007-20261220-164000/   uma cópia
/storage/saves/.link-copies/<pasta>/<nome>/000008-....part/          cópia cortada: nunca listada
```

- `backup` lê o save, grava cada arquivo numa pasta `.part` com `fsync`, **lê de volta e compara** (o leitor USB da bancada já escreveu lixo em gravações pequenas), só então renomeia e apaga as mais antigas que as 5 últimas. Cartão cheio dá `NoSpace` (a tela "Cartão cheio" e a partida não abre); outra falha, `Io`; leitura diferente, `Mismatch`. Em qualquer falha a pasta `.part` some e as cópias de antes ficam. Jogo sem save: `NoSave`, a partida pode abrir.
- O número ordena as cópias mesmo com o relógio errado; a data e a hora (`date()`, `time()`) são o que a tela mostra.
- `restore` (o usuário no launcher, sem jogo aberto): lê a cópia escolhida, guarda o save atual como uma cópia nova (a restauração se desfaz) e troca cada arquivo inteiro (gravação atômica) conferindo a leitura. A mais antiga das cinco também volta, mesmo saindo da lista pela cópia nova.

**Testes (2026-12-21, sem aparelho):** `lume-core` (`linkmatch`, `savecopy`: cartão cheio, cópia interrompida, sexta cópia, leitura errada, restauração da mais antiga), `lume-run` (`linkrun` e `tests/run.rs`: partida de dois controles sem pausa e sem SIGSTOP, menu sem Reiniciar, Fn+L1 e Fn+B com o aviso, `sleep` antes do `suspend_ok`, aviso de queda, fim uma vez por jogo, o jogo seguinte sozinho sem nada da partida, cabo do GB com o arquivo de opções da sessão e o do usuário byte a byte igual, modo que a imagem não tem) e `tests/unit/test_retroarch_cfg.py` (as opções da partida pelo script do frontend, com a configuração do usuário byte a byte igual, também depois de um `kill`).

**Pendente no aparelho e na integração:**

- O widget do RetroArch como menu da partida foi escolhido sem tela: conferir no aparelho que ele aparece por cima do jogo correndo e some a 3 s sem renovação (9.4, "menu do Lume aberto por 30 s"). Desenhar o menu do `lume-menu` sobre um jogo correndo pede outro plano no `lume-menu`.
- **D11 no netplay do RetroArch:** o host do netplay escuta em todas as interfaces (`init_tcp_socket` com `AI_PASSIVE` e sem endereço, `network/netplay/netplay_frontend.c`), e o build tem a descoberta na rede local. Com o Wi-Fi ligado, a porta da partida aceita conexão por ele: a prova 9.4 ("nenhuma porta aceita conexão pelo Wi-Fi") falha assim. Saída: um patch numerado do RetroArch que faça o host escutar só num endereço dado (por exemplo `LUME_NETPLAY_BIND`, passado pelo `lume-run` com o endereço do centro) e não responda à descoberta; não escrito nesta tarefa.
- **Membro antes do host:** o `--connect` do RetroArch tenta uma vez; se o membro abrir antes do servidor do centro estar de pé, ele fica sozinho. O `lume-link` só manda o `start` com o servidor pronto (D4), mas o RetroArch do centro leva alguns segundos para abrir; a ordem (o membro abre depois do `ready` do centro, ou o `lume-run` refaz a conexão) fica para a 3.2 e a 5.2.
- `fbneo_pgo_lume` (GA36) e `fbneo` (R36S) são o mesmo core para a partida, mas `MatchInput::from_state` exige o mesmo nome da oferta: a sessão (3.2) tem de tratar os dois como iguais, e o `lume-run` de cada lado abre o seu.
- As opções de fábrica de um core ainda não aplicadas no cartão (`seed_defaults` do frontend) entram no arquivo do usuário só no início do RetroArch, depois de o `lume-run` montar o arquivo da sessão: na primeira partida depois de uma imagem nova, uma opção nova de fábrica pode faltar só nessa partida.

### Chamar o outro console com o jogo aberto (preparação da 5.3)

Lido no RetroArch 1.22.2 (`retroarch.c`, `runloop.c`, `command.h`, `tasks/task_netplay_find_content.c`, `network/netplay/netplay_frontend.c`):

- **Comando:** `NETPLAY_HOST_TOGGLE` pela porta de comandos de rede (a mesma do `QUIT`), que vira o atalho `RARCH_NETPLAY_HOST_TOGGLE` e o evento `CMD_EVENT_NETPLAY_HOST_TOGGLE`. Não há `NETPLAY_ENABLE_HOST` separado na interface de comandos. É uma alternância: mandado com o netplay ligado (hospedando ou conectado), ele desconecta.
- **O que ele faz depende do core** (`CMD_EVENT_NETPLAY_ENABLE_HOST`):
  - core com a interface de pacotes (`netpacket`, o `gpsp` do GBA): liga o servidor **no jogo aberto** (`RARCH_NETPLAY_CTL_ENABLE_SERVER` e `CMD_EVENT_NETPLAY_INIT`), sem recarregar; o core é avisado de que a partida começou e segue de onde está;
  - core de sincronização de entrada (`input`, os de dois controles): `task_push_netplay_content_reload` **descarrega o core e reabre o conteúdo do começo** como host. O ponto do jogo se perde (a SRAM é gravada ao descarregar);
  - `core_options` (GB e GBC): o comando não serve; as opções do cabo só valem quando o core abre (não há comando de rede que mude opções do core).
- **Quem entra no meio recebe o estado:** quando um cliente conecta, o host marca `force_send_savestate` e manda o save state inteiro (`NETPLAY_CMD_LOAD_SAVESTATE`); o cliente começa dele. Então, uma vez hospedando, o outro console entra no ponto do jogo do centro.
- **As configurações do netplay são as do início:** a interface de comandos só tem `GET_CONFIG_PARAM`, sem escrita. Um jogo aberto sozinho que depois vira centro usaria o anúncio no lobby público e o pedido de porta ao roteador do padrão. Por isso o `lume-run` dá a um jogo RetroArch aberto sozinho, quando o `lume-link` está numa sessão e o core tem um modo `netpacket`, as configurações do netplay da partida e a porta 55435 só para aquela execução (`standby_keys`). O `lume-link` tem de usar essa porta numa partida começada assim.
- **No `lume-run`** (`linkrun.rs`): `HOST_COMMAND`, `ask_host(porta)` (manda o comando; teste com o texto que chega à porta) e `host_way(how)`: `InPlace` para `netpacket`, `Reopen` para `input` e `core_options`. Para `Reopen`, a 5.3 faz o que a tarefa já prevê: grava um save state, fecha o RetroArch e reabre o mesmo jogo como partida (`link=` com o papel de centro) a partir desse estado, com aviso. Num patch do RetroArch, o caminho do `netpacket` (iniciar o netplay no jogo aberto) poderia valer também para o `input` (o cliente recebe o estado na conexão de qualquer jeito), mas isso muda o ponto em que o netplay começa a guardar estados e não foi provado; fica descrito, sem patch.
