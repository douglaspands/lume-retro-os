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

## Multijogador no N64

Estudo de 2026-12-21 (tarefas do grupo 12). Pergunta do usuário: dois jogadores (ou mais) de N64 entre dois consoles, e um patch no core, que ele vê como limitado para isso. Fontes conferidas: `parallel-n64` no commit fixado do aport (`cb83dd0`), `mupen64plus-libretro-nx` (`8623e49`), `libretro-core-info` 1.22.2 e o RetroArch 1.22.2.

**Veredito:** o netplay do RetroArch não roda o N64 nestes consoles, em nenhum dos dois cores; um *lockstep* de entrada dentro do core, pelo netpacket, roda, e foi feito como patch (`aports/_lume_patches/libretro-parallel-n64/0001-*.patch`). Provado no PC, quadro a quadro; falta o pacote e a prova nos consoles (12.3 a 12.7). Entre GA36 e R36S, só o `parallel_n64_lume` com Glide64 serve: é o único N64 dos dois (o `mupen64plus_next` com GLideN64 só existe no R36S).

### Por que o netplay do RetroArch não serve

| Limite | Evidência |
|---|---|
| Recusado de cara | os dois `.info` (1.22.2) declaram `savestate_features = "serialized"`; o netplay de entrada exige `deterministic` (`core_info_current_supports_netplay`, `core_info.c`) e para com "Core does not support netplay" (`netplay_frontend.c`, `netplay_init`) |
| O estado é enorme | 16,8 MB nos dois cores (`retro_serialize_size`): 8 MB de RDRAM e 8 MB das tabelas de TLB (`LUT_r`, `LUT_w`), mais os registradores |
| Um estado por quadro | o netplay de entrada serializa **todo quadro** (`netplay_sync_pre_frame`), mesmo sem *rollback*, num anel de 62 quadros no cliente e 124 no host (`NETPLAY_MAX_STALL_FRAMES` + 2, dobrado no host): ~1 GB e ~2 GB, acima da RAM dos dois consoles (512 MB no GA36, 1 GB no R36S) |
| Copiar 16,8 MB custa um quadro | só a cópia passa de vários ms no Cortex-A7 do GA36 (estimativa pela banda de memória, a medir na 12.3), num console que mal chega à velocidade cheia com um quadro só; o *rollback* ainda refaz quadros |

Forçar com `core_info_savestate_bypass` só troca a recusa pela falta de memória. O "limite do core" é isso: o estado grande e sem garantia de determinismo, não um bloqueio de propósito.

**O que ajuda:** o formato do estado é portátil entre 32 e 64 bits (campos de tamanho fixo, em *little-endian*, sem ponteiros, `savestates.c`), e o `parallel_n64` só avisa `RETRO_SERIALIZATION_QUIRK_MUST_INITIALIZE` (o `mupen64plus_next` não avisa nada), então o netplay não recusaria a mistura GA36 e R36S por plataforma. Um `retro_run` é um VI: o quadro termina sempre no mesmo ponto da emulação (`retro_return` chamado em `new_vi`). O recompilador (`new_dynarec`, ari64) tem o mesmo *frontend* no ARM e no ARM64 (contagem de ciclos e interrupções em `new_dynarec.c`); os *backends* mudam a alocação de registradores e as ligações entre blocos. O Glide64 com a precisão `low` (a de fábrica do Lume) desliga a leitura do *framebuffer* da GPU de volta para a RDRAM (`smart_read` e `read_always` zerados em `Glide64_Ini.c`): a GPU, diferente nos dois consoles, fica fora do estado do jogo.

**O que quebra o determinismo** (achado no código e na prova do PC):

| Fonte | Tratamento no patch |
|---|---|
| relógio do cartucho (`time()` em `libretro_clock.c`) | o relógio do host no início da sessão, mais o tempo emulado |
| memória de save fora do estado (EEPROM, SRAM, Flash, Controller Pak) | o host manda a dele junto com o estado |
| controles presentes, da configuração de cada console | os do host |
| contador de VIs dos *hacks* da base de ROMs (`g_gs_vi_counter`), fora do estado | o host manda o dele; **achado pela prova do PC**: sem isso, 8 bytes de código na RDRAM ficavam diferentes por 7 quadros depois da sessão começar cedo |
| estado das listas de áudio do RSP HLE (envelopes, ganhos, tabelas ADPCM, laço: `alist_*` em `hle_internal.h`), fora do estado | o host manda o dele (campos de 8, 16 e 32 bits, os mesmos bytes em armv7, aarch64 e x86_64); **achado pela prova do PC**: sem isso, quadros soltos com a RDRAM diferente (o áudio que o RSP escreve) depois de entrar em jogo |
| carga de *save state* num console só | recusada durante a sessão |
| opções do core que mudam a emulação | hash das opções trocado na entrada; diferente, o log avisa |
| a semente do ID do Controller Pak (`time()` em `main.c`) e o `srand(time)` | só valem ao formatar um pak novo, coberto pela memória do host; o sorteio de interrupções está desligado (`randomize_interrupt = 0`) |

**Também achado:** com um core que usa o netpacket e avisa `MUST_INITIALIZE`, o RetroArch 1.22.2 tenta serializar a cada quadro num buffer de 128 KB (`netplay_try_init_serialization` no modo netpacket), e o `savestates_save_m64p` escreve os 16,8 MB sem olhar o tamanho: estouro de memória. O patch faz o `retro_serialize` recusar um buffer menor que o estado.

### Opções comparadas

| Opção | Esforço | Risco | Velocidade esperada |
|---|---|---|---|
| A. Netplay do RetroArch com *rollback* (forçado) | baixo (opção) | memória acima da RAM, cópia de 16,8 MB por quadro | inviável nos dois |
| B. Netplay do RetroArch só com atraso, sem *rollback* | patch no RetroArch (ele serializa todo quadro mesmo assim) | alto: mexer no netplay de todos os sistemas | GA36 abaixo da velocidade cheia pela cópia |
| C. Estado barato (sem as tabelas de TLB, só a RDRAM que mudou) | grande, dentro do core e do RetroArch | alto: estado incompleto vira dessincronia | ainda ~8 MB por quadro no pior caso |
| **D. *Lockstep* de entrada no core, pelo netpacket** (escolhida) | médio, só no core (`lume_link.c`, ~1.000 linhas com os comentários) | médio: depende de a emulação ser determinística entre ARM e ARM64, o que a 12.3 prova | sem cópia por quadro: o custo é o atraso de 2 quadros e o console mais lento ditando o ritmo |

Um *lockstep* com troca de entrada pelo netpacket é o mesmo caminho do cabo do GBA (`gpsp`), e o RetroArch, no modo netpacket, não pede estado nem `.info` determinístico.

### O patch: *lockstep* de entrada pelo netpacket

`aports/_lume_patches/libretro-parallel-n64/0001-lume-link-input-lockstep-over-netpacket.patch`, aplicado só nos builds `_lume` do core (`lume cores-lume` o leva aos aports `libretro-parallel-n64-*-lume`); o aport upstream fica intacto. Arquivo novo `libretro/lume_link.c`, ganchos em `libretro.c`, `libretro_clock.c` e `hle_plugin.c`. O perfil de PGO do `_lume` foi treinado sem o patch: as funções mudadas do `libretro.c` perdem o perfil (`-Wno-error=coverage-mismatch` já está nas flags), o resto não. Sem sessão netpacket nada muda: jogando sozinho, o custo é um teste por quadro.

**Papéis:** quem hospeda é o jogador 1; o cliente `k` do RetroArch é o jogador `k + 1`, até 4 (os quatro controles do N64). O controle do próprio console vira a porta do seu jogador.

| Mensagem (`N64L`, *little-endian*) | De, para | Conteúdo |
|---|---|---|
| `HELLO` | cliente, host | o hash das opções; repetido a cada 3 s até chegar um `SYNC` |
| `SYNC` | host, todos | a época nova da sessão, os tamanhos, os controles presentes, o relógio, o atraso e o contador de VIs |
| `CHUNK` | host, todos | o estado (16,8 MB, as sequências de zeros compactadas: 1,7 MB nos menus, 2,5 a 3,2 MB em jogo), a memória de save (290 KB) e o estado do áudio HLE, em pedaços de 60 KB |
| `INPUT` | cliente, host | o controle dele para o quadro `f + 2` |
| `FRAME` | host, todos | os controles de todos os jogadores de um quadro, mandados assim que o host conhece todos |
| `HASH` | cliente, host | o hash da RDRAM numa janela de 64 quadros |

**Como funciona:** cada entrada de jogador refaz a sessão de todos: o host serializa a própria máquina, manda o estado e a memória de save, e **carrega ele mesmo os mesmos bytes**, então todos começam iguais, inclusive o que fica fora do estado. Em cada quadro `f`, cada console lê o próprio controle para o quadro `f + 2` (33 ms); o host junta os de todos e manda o `FRAME` assim que fecha, então os clientes o recebem uns 2 quadros antes de precisar. Um console só roda o quadro `f` com o `FRAME` de `f`; enquanto não chega, mostra a imagem anterior de novo (até 12 ms de espera por chamada). Um jogador mudo por 5 s deixa de ser esperado. Sem *save state* por quadro, sem *rollback*.

**Dessincronia:** a cada quadro entra no hash 1/64 da RDRAM (128 KB, a RDRAM inteira a cada 64 quadros); o cliente manda o dele, o host compara, registra a dessincronia e refaz a sessão (no máximo uma vez a cada 10 s). Uma diferença que some antes de a parte dela entrar no hash passa sem ser vista; uma dessincronia de verdade cresce e é vista na janela seguinte.

**O custo:** sem sessão, um teste por quadro e uma chamada a mais por leitura de controle. Na sessão, por quadro: um pacote pequeno em cada sentido e o hash de 128 KB. Na entrada de um jogador, o host serializa, compacta e manda o estado e todos o carregam: no PC, 20 a 200 ms no host e 3 a 11 ms no cliente; no GA36, a medir na 12.4 (uma parada curta, uma vez).

**O save do cliente:** durante a sessão o jogo do cliente usa a memória de save do host; ao fechar, o RetroArch do cliente pode gravá-la no save dele. A cópia do save antes da partida (D7, 6.2) cobre isso, como no netplay dos outros sistemas.

**O log** (no log do frontend, linhas `[parallel-n64] link: ...`): início e fim da sessão, quem entrou e saiu, cada `SYNC` com o tamanho do estado, o compactado, a memória de save, os jogadores e o tempo gasto, as dessincronias com a janela de quadros, e uma linha por segundo por jogador: quadros, quadros mostrados duas vezes, tempo esperando e a espera mais longa.

### Prova no PC (2026-12-21)

Banco de testes em `tools/n64-link-harness` (README lá): um host e até três clientes, cada um num processo com a sua cópia do core compilada para o PC, ligados por sockets no lugar do netpacket, cada um apertando os próprios botões por um roteiro diferente; o core grava um hash por quadro e o `compare.py` compara. Interpretador com cache (o recompilador do x86_64 pede `nasm`), renderizador por software, um jogo de corrida de quatro jogadores (sem nome aqui).

| Prova | Resultado |
|---|---|
| 2 jogadores, o cliente entra depois de rodar sozinho e com outra memória de save | 783 quadros com a RDRAM inteira igual nos dois |
| 3 jogadores entrando em momentos diferentes (cada entrada refaz a sessão) | sem o contador de VIs, 8 bytes diferentes por 7 quadros depois de uma sessão que começa cedo; com ele, todos os quadros iguais |
| 2 jogadores, entrada já em jogo (quadro 1.500) | sem o estado do áudio HLE, 3 quadros soltos diferentes em ~2.900; com ele, nenhum |
| 4 jogadores, entradas nos quadros 20, 700 e 1.400 (3 sessões, as duas últimas em jogo), hash do *save state* inteiro (CPU, TLB, RDRAM, registradores dos chips) por quadro | 1.579 a 2.938 quadros por cliente, todos iguais aos do host; nenhuma dessincronia no log |
| 2 jogadores num segundo jogo (de tiro, que usa a TLB), entrada no quadro 900, hash do *save state* inteiro | 2.087 quadros iguais |
| um byte da RDRAM trocado de propósito no cliente, no quadro 2.000 | o log acusa a dessincronia na janela 1.984-2.047, o host refaz a sessão e daí em diante todos os quadros são iguais |

Numa rodada anterior, com o envio do estado preso 23 s porque o banco mandava também a clientes que ainda não tinham entrado (defeito do banco, corrigido: o RetroArch só manda a quem está jogando), o quadro 0 da primeira sessão saiu diferente em dois clientes no hash do estado inteiro e o 1 em diante igual; não se repetiu.

**O que o PC não prova:** o recompilador do ARM e do ARM64 (o PC roda o interpretador), o Glide64 nas duas GPUs, a velocidade do GA36 e o atraso do cabo.

### Prova nos consoles (a fazer, tarefas 12.3 a 12.7)

1. **12.3 Pacote** (CPU, `ARCH`): `lume pkg` do `libretro-parallel-n64-lume` nos dois consoles, e um jogo sozinho na mesma velocidade de antes.
2. **12.4 Determinismo entre GA36 e R36S** (GA36, R36S, sem o usuário): o `.so` do pacote nos dois pelo `link_match.py --core`, a mesma partida de 2 jogadores com o recompilador por 10 minutos; o log sem `desync`, o tempo do `SYNC` e os quadros mostrados duas vezes. Se divergir, repetir com `parallel-n64-cpucore = cached_interpreter` nos dois (mais lento) para separar o recompilador do resto.
3. **12.5 O usuário joga** (GA36, R36S, USUARIO): 5 minutos em cada sentido; a velocidade da dupla igual à do GA36 sozinho, que é o mais lento e dita o ritmo dos dois; o atraso de 2 quadros aceito.
4. **12.6 Catálogo:** o modo `pads` com `how = "netpacket"` e até 4 consoles no `parallel_n64_lume`, e o `link_match.py` lendo o log do *lockstep*.
5. **12.7 Três e quatro consoles** (J3).
