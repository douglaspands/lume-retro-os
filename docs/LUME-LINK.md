# lume-link: consoles ligados entre si

Change `openspec/changes/lume-link` (2026-12-20). Em construção: por enquanto existem o proxy de desenvolvimento, a opção USB (sem a tela), os formatos da sessão e o programa `lume-link` (provado só no PC; ver "Contrato do `lume-link`").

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
| `hello` | os dois lados, sempre a primeira linha | `name`, `model`, `build` e, desde a 3.2, `arch` | apresentação |
| `welcome` | centro | `you`, `session` | o número dado ao console e o identificador da sessão |
| `members` | centro, a cada mudança | `members`: lista de `n`, `name`, `model`, `build` | quem está na sessão |
| `invite` | qualquer membro | `invite`, a oferta e, se quem convida já joga, `port` | convite |
| `accept` | cada convidado | `invite` e a oferta dele | aceite, com o jogo que ele escolheu |
| `refuse` | convidado ou centro | `invite`, `reason` | recusa |
| `ready` | cada jogador | `invite` | o save está copiado e o jogo pode abrir |
| `start` | centro | `invite`, `mode`, `players`, `port` | o servidor da partida está de pé: abrir o jogo |
| `end` | qualquer membro | `invite`, `reason` | o convite ou a partida acabou; a sessão continua |
| `ping` | qualquer membro | | ainda aqui; não tem resposta |

**Oferta:** `system`, `core`, `core_version`, `modes` (lista de `id` e `max`, o preferido primeiro), `game` (código do cabeçalho da ROM) e `title` (para a tela do outro; nunca vai a um log). O centro escolhe o primeiro modo do convite que todos os jogadores têm. É assim que um jogo só com cabo força o modo de cabo nos dois.

**Motivos (`reason`):** `refused`, `timeout`, `busy`, `cancelled`, `full`, `core_version`, `no_mode`, `save_copy`, `start_failed`, `quit`, `sleep`, `link_lost`, `other`. Um motivo desconhecido é lido como `other`.

**Servidor da partida:** fica no endereço que a conexão da sessão já usa, na porta do `start`. Assim a partida também passa pelo `lume link-proxy`. O primeiro de `players` hospeda: o centro, ou o membro que convidou com `port` (ver "Contrato do `lume-link`").

**Acréscimos da 3.2** (campos opcionais, as linhas acima não mudam): `arch` no `hello` (a arquitetura como o catálogo a chama, para os modos com `arch` em `same`) e `port` no `invite`. A sessão escuta na porta TCP **55430** (`link::PORT`).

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

## Contrato do `lume-link`

Programa `/usr/bin/lume-link` (crate `lume/lume-link`, pacote `lume-launcher`; tarefa 3.2). Liga a sessão entre consoles: descoberta, membros, convite, resposta, conferência de versão e de modo, e queda. Não abre jogo nenhum: quem abre é o `lume-run` (6.1), lendo o arquivo de estado.

### Início e fim (para o `lume-usb`, tarefa 3.1)

Roda como root, só enquanto a rede do cabo existe; nunca no boot. Um processo por console.

| Papel da porta | Comando |
|---|---|
| host (centro) | `lume-link center --listen <ip do console nessa interface> [--listen <outro ip>]... --model <ga36\|r36s>` |
| device (membro) | `lume-link member --center <ip .2 da rede dele> --model <ga36\|r36s>` |
| device, modo de desenvolvimento do proxy (D14) | `lume-link center --listen <ip .1 do console> --model ...` |

- **Parar:** `SIGTERM` (ou `SIGINT`, `SIGHUP`) quando a rede do cabo cai. Ele fecha as conexões, apaga `/run/lume/link/state` e `/run/lume/link/cmd` e grava `link OK stopped`. Sai com 0.
- **Termina sozinho:** o membro que não acha o centro em 30 s, e o centro que fica 60 s sem nenhum membro (o cabo foi a um PC). Saída 0, com o evento `search: ...`. Não é para reiniciar: o próximo início é a próxima subida da rede do cabo.
- **Saída 1:** não escutou no endereço pedido, ou não criou o FIFO (evento `FAIL`). **Saída 2:** opções erradas.
- **Escuta:** só o centro, só nos endereços de `--listen`, na porta 55430 (`--port`). O membro não abre porta nenhuma (D4); o teste confere pelos sockets do processo.
- **Identidade:** `--model` (o `board` do `lib.sh`), `--name` (padrão `Lume <MODELO>`), `--build` (padrão: o `build:` de `/boot/VERSION`); a arquitetura vem do próprio binário.
- **Tempos** (opções em milissegundos, curtas só nos testes): procura `--search-ms` (30000 no membro, 60000 no centro), nova tentativa `--retry-ms` 1000, resposta ao convite `--answer-ms` 60000, do aceite ao início `--start-ms` 30000, `--ping-ms` 1000 e `--drop-ms` 4000 (um console calado por 4 s caiu: o aviso sai antes dos 5 s da spec).
- **Custo:** parado, dorme em chamadas bloqueantes (uma thread por conexão, uma no FIFO, uma nos sinais); o teste mede zero de CPU no centro esperando. Em sessão, acorda uma vez por segundo para o `ping`.
- **Ambiente:** `LUME_RUN` (padrão `/run/lume`), `LUME_CATALOG` (o `same` de cada modo), `LUME_ARCH`.

### Pedidos (FIFO `/run/lume/link/cmd`, D15)

Uma linha JSON por pedido, com `v` (`REQUEST_VERSION` = 1) e `req`, escrita sem bloquear por `lume_core::link::send_to` (até 4096 bytes, então linhas de dois escritores nunca se misturam). O FIFO é criado pelo `lume-link` com modo `0620` e grupo `game`: só o root e o usuário `game` escrevem. Não há resposta: o resultado é o próximo arquivo de estado. Um pedido fora de hora é ignorado (linha no stderr).

| `req` | Quem manda | Campos | Quando vale |
|---|---|---|---|
| `invite` | launcher (5.2), `lume-menu` (5.3) | a oferta e, se este console já joga e serve a partida, `port` | fase `session` |
| `accept` | launcher | `invite` e a oferta do jogo escolhido aqui | `invite` de outro console |
| `refuse` | launcher | `invite` | `invite` de outro console |
| `cancel` | launcher, `lume-menu` | `invite` | o próprio convite, antes do início |
| `ready` | `lume-run` | `invite` | `starting`: o save foi copiado (6.2) |
| `serving` | `lume-run` de quem hospeda | `invite`, `port` | `starting`, com `play.start` de porta 0 |
| `end` | `lume-run` | `invite`, `reason` (`quit`, `sleep`, `save_copy`, `start_failed`) | `starting` ou `match`; depois de `lost`, avisa que o jogo fechou |
| `busy` | `lume-run` | `on` | um jogo aberto fora de partida (`true`) e fechado (`false`) |

```
{"v":1,"req":"invite","system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4}],"game":"ABCD","title":"Exemplo"}
{"v":1,"req":"accept","invite":33554433,"system":"gba", ...}
{"v":1,"req":"serving","invite":33554433,"port":55435}
{"v":1,"req":"busy","on":true}
```

A oferta é a do jogo deste console (`LinkMode::offer()` dá os modos do catálogo). O número do convite é escolhido por quem convida: o número do membro nos 8 bits altos e um contador nos 24 baixos, então dois consoles nunca repetem.

### O que o launcher e o `lume-run` leem no arquivo de estado

| Fase | Mostrar / fazer |
|---|---|
| sem arquivo | nenhum outro console: a linha "Jogar com outro console" some |
| `search` | procurando; a linha some |
| `version` | o outro usa outra versão: `other.is_older()` diz qual atualizar (3.3) |
| `session` | `members` (nome e modelo de cada um), linha disponível; `reason` diz como acabou o último convite ou partida |
| `invite`, `play.from == me` | esperando a resposta, com Cancelar |
| `invite`, `play.from != me` | convite recebido: quem (`member(play.from)`), o jogo (`play.title`, `play.system`), Aceitar e Recusar (5.1: foco em Recusar) |
| `starting` | aceito: o `lume-run` copia o save e manda `ready`. Quem hospeda e ainda não serve tem `play.start` com `mode`, `players` e porta 0: abre o jogo como servidor nesse modo e manda `serving` |
| `match` | `play.start`: `mode`, `players` (o primeiro hospeda) e `server`. Se `players[0] == me`, este console é o servidor (o papel `center` das opções do core, `LinkRole::Center`) e escuta em `server`; senão conecta em `server` (`LinkRole::Member`) |
| `lost` | a ligação deste console caiu na partida: o jogo segue, aviso na tela; ao fechar o jogo, `end` |
| `match` vira `session` ou `search` | a partida acabou para todos; `reason` diz por quê (`quit`, `link_lost`, `sleep` ...): aviso na tela, o jogo segue sozinho |

O `lume-ui` não precisa acordar para isso: o arquivo é trocado inteiro (rename), e um `inotify` na pasta `/run/lume/link/` basta.

### Regras da sessão

- **Estrela:** cada membro fala só com o centro. O centro joga em toda partida: um convite do centro vai a todos os membros; o de um membro vai só ao centro, porque os membros não se alcançam (sem encaminhamento, spec `usb-otg`). Uma partida entre dois membros precisa de um repasse no centro, que não existe (pendência aberta, só com hub).
- **Quem hospeda:** o centro, ou quem convidou com `port` (5.3: o jogo já está aberto e serve a partida; o centro conecta nele pelo endereço da conexão da sessão).
- **Um convite por vez:** outro convite durante um convite ou uma partida recebe `refuse` com `busy`. Um console com `busy` ligado recusa sozinho, sem mostrar nada, e quem convidou vê `busy`.
- **Formação:** o centro confere cada aceite (mesmo core e mesma versão; o primeiro modo do convite que todos têm, para esse número de jogadores, com o `same` do catálogo: `game` e `arch`; sem catálogo, tudo igual). Aceite que não serve recebe `refuse` com `core_version` ou `no_mode`; com todos respondidos e nenhum aceite, o convite acaba com o motivo da última recusa. A partida forma quando o modo enche ou todos responderam (ou no fim dos 60 s, com quem aceitou); quem sobrou recebe `refuse` com `full`, e quem convidou recebe o `accept` de cada jogador.
- **Início:** o centro manda `start` quando todos mandaram `ready` e quem hospeda serve (`serving`, ou o `port` do convite). Sem isso em 30 s, `end` com `start_failed`.
- **Queda:** um console calado por 4 s, ou com a conexão fechada, saiu. No centro: a lista muda, e o convite ou a partida dele acaba com `link_lost` para os outros. No membro: na partida, fase `lost`; fora dela, volta a procurar o centro por 30 s.
- **Versão diferente:** o centro responde com o próprio `hello` e fecha; os dois ficam na fase `version` até o cabo sair, sem tentar de novo.

### Log

Linhas `lume-link: ...` no stderr (o `lume-usb` as manda ao log do boot) e eventos da categoria `link` no `events.log` (ver `docs/LOGS.md`), em inglês, nunca com o título do jogo nem o nome dos consoles (vêm do outro console): início (`center: listening on ...`, `member: looking for the center at ...`), `member <n> joined: <modelo> build <build> <arch>`, `member <n> left: <motivo>`, `joined the session as member <n>`, `invite <n> from ...: <sistema> <core> <versão> modes ...`, `invite <n>: accepted by member <n>`, `refused by member <n>: <motivo>`, `invite <n>: match <modo> for members ..., member <n> hosts`, `match <n> started: <modo>, members ..., port <p>`, `<invite|match> <n> ended: <motivo>`, `version: ...` (`FAIL`), `search: ...` (`FAIL`), `center lost ...` (`FAIL`), `stopped`.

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
