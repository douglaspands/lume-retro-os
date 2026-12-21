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

## Multijogador por netplay (NES, Master System, Mega Drive, SNES)

Estes sistemas não têm cabo link: o multijogador deles é com dois controles no mesmo console. Entre dois consoles, é o netplay comum do RetroArch 1.22.2, por **sincronização de entrada** (`NETPLAY_MODUS_INPUT_FRAME_SYNC` em `network/netplay/netplay_frontend.c`): os dois consoles rodam o mesmo jogo, e cada um manda só os botões do seu jogador a cada quadro. Quando a entrada do outro ainda não chegou, o RetroArch segue com a anterior e, ao recebê-la diferente, volta ao estado guardado daquele quadro e refaz os quadros até o atual (*rollback*). No catálogo é o modo `pads` (`how = "input"`, 2 consoles) dos cores `fceumm`, `nestopia`, `snes9x2005_plus_lume`, `genesis_plus_gx_lume` e `picodrive`, só nesses quatro sistemas (o Game Gear, no mesmo core, fica de fora: não tem segundo controle). Formato em `docs/CATALOG.md`.

**Jogadores:** quem hospeda (o centro) é o jogador 1. Quem conecta recebe a primeira porta livre do host, a 2. O controle do próprio console dirige a porta recebida: o RetroArch lê, para cada porta que o console recebeu, o primeiro controle local do mesmo tipo (`get_self_input_state`), e com `netplay_client_swap_input = "true"` (padrão) o cliente usa os botões configurados do jogador 1. Nada é remapeado, e `netplay_request_device_pN` fica desligado: um pedido de porta fixa só atrapalharia com três consoles.

**O que o core precisa:**

- **Save state determinístico.** O RetroArch recusa o netplay de entrada ("Core does not support netplay.") quando o `.info` do core declara `savestate_features` abaixo de `deterministic`, ou quando o core avisa que o estado é incompleto ou de uma sessão só (`RETRO_SERIALIZATION_QUIRK_INCOMPLETE`, `_SINGLE_SESSION`). Sem `.info`, vale determinístico (`core_info.c`). Os builds `_lume` copiam o `.info` do upstream, só com outro `corename` (`lume cores-lume`). Os cinco cores do modo são os de uso comum no netplay; a prova no aparelho (11.2) confere a mensagem no log.
- **Entre 32 e 64 bits.** O GA36 é ARM de 32 bits e o R36S de 64. Um core que avisa estado dependente da plataforma (`RETRO_SERIALIZATION_QUIRK_PLATFORM_DEPENDENT`) é recusado na conexão ("This core does not support netplay between different platforms"). O `link_match.py` trata essas mensagens como falha.
- **Mesmo jogo e mesma versão do core** nos dois (`same = ["core_version", "game"]`): ao contrário do GBA, a troca entre jogos diferentes não existe aqui. As opções do core que mudam a emulação (região, *overclock*, limite de sprites) também têm de ser iguais; o netplay não as sincroniza.
- **O estado do host vence.** Na conexão o host manda o save state inteiro, e o cliente começa dele. Um core que guarda a SRAM no estado leva a do host para o cliente; ao fechar, o cliente pode gravar no próprio save o progresso da partida do host. A cópia do save antes da partida (D7, 6.2) cobre isso, e a prova confere o save do membro.

**Configurações só da partida** (as duas primeiras valem para toda partida, GBA incluído; as outras vêm da chave `retroarch` do modo no catálogo):

| Chave | Valor | Por quê |
|---|---|---|
| `netplay_public_announce` | `false` | o padrão anuncia a partida no lobby público da internet |
| `netplay_nat_traversal` | `false` | o padrão pede ao roteador uma porta aberta |
| `netplay_input_latency_frames_min` | `1` | atraso local mínimo, em quadros, para a entrada do outro chegar antes de ser preciso refazer quadros |
| `netplay_input_latency_frames_range` | `2` | deixa o RetroArch subir o atraso até 3 quadros (50 ms) quando refazer não cabe no quadro |
| `netplay_check_frames` | `600` | a cada 600 quadros o host manda o CRC do estado; diferente, o cliente pede o estado inteiro |
| `netplay_client_swap_input` | `true` | o controle do cliente como o jogador dele, com os botões do jogador 1 |
| `run_ahead_enabled` | `false` | ligado, o RetroArch tira os quadros do *run ahead* do atraso mínimo do netplay (conta sem sinal) |
| `preemptive_frames_enable` | `false` | outro mecanismo de save state por quadro, que soma ao *rollback* |

**Por que o atraso pode subir:** o RetroArch mede quanto custa rodar um quadro e calcula quantos quadros caberiam num tempo de quadro, menos 2. Quando há mais quadros sem a entrada do outro do que isso, ele sobe o atraso, até o mínimo mais a faixa. Com mínimo 0 e faixa 0 (os padrões) ele nunca sobe, e cada entrada atrasada vira quadros refeitos. No Cortex-A7 do GA36 um quadro do SNES ou do Mega Drive já gasta boa parte dos 16,7 ms, então refazer mesmo um quadro derruba a velocidade. O host manda o seu mínimo e o seu máximo ao cliente, então valem os do host. Pelo cabo a ida e volta é de ~1 ms, e o atraso que sobra vem da fase entre os quadros dos dois consoles; 1 a 3 quadros é o ponto de partida, a medir na prova.

**Ainda a ver no aparelho:** o netplay mantém os dois consoles no mesmo quadro, então uma diferença pequena de taxa de quadros entre os dois painéis vira uma espera curta de vez em quando no mais rápido. Entre 32 e 64 bits, o estado pode ter bytes diferentes com a mesma emulação: aí o primeiro CRC já difere e o RetroArch desliga as conferências sem aviso, e só a tela dos dois mostra uma dessincronia. A pausa (D8) é `netplay_allow_pausing`, desligado por padrão e regra da 6.1 para todos os modos.

**Para testar:** `uv run python tests/device/link_match.py --system <sistema> --game <texto do nome do arquivo>`, o mesmo jogo nos dois, com os consoles no PC e o proxy aberto pelo próprio teste. Ele soma as configurações do modo às da sessão e falha se o log do netplay disser que o core não aceita netplay ou que houve dessincronia.
