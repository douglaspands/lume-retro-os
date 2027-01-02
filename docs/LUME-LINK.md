# lume-link: consoles ligados entre si

Change `openspec/changes/lume-link` (2026-12-20). Em construção: por enquanto existem o proxy de desenvolvimento, a opção USB (sem a tela), os formatos da sessão e o programa `lume-link` (provado só no PC; ver "Contrato do `lume-link`").

Os arquivos e FIFOs desta change (`/run/lume/link/`, `/run/lume/usb/`, os sinais `link-*` de `/run/user/1000/lume/`) estão
inventariados, com quem escreve, quem lê, formato e versão, em [`SERVICOS.md`](SERVICOS.md).

## Dois jeitos de ligar, um jeito de jogar (usuário, 2026-12-21)

Por baixo há duas ligações diferentes; para quem joga o procedimento é um só.

| | Cabo link (GB, GBC, GBA) | Netplay (os demais: NES, SNES, Mega Drive, PC Engine, PS1, arcade, N64...) |
|---|---|---|
| O que liga | o cabo link do próprio console emulado, como o cabo físico de antigamente (`gpsp` pelo netpacket, `gambatte` pelo cabo de rede do core) | os controles: cada console manda os botões do seu jogador (netplay do RetroArch; no N64, o *lockstep* do core) |
| Jogo | cada console roda o **seu** jogo e o **seu** save; podem ser jogos diferentes que conversam (troca entre versões de uma família, GB com GBC) | o **mesmo** jogo nos dois; o segundo console mostra o jogo do primeiro, com o jogador 2 |
| Quando liga | quando o jogo entra no modo de link dele (menu de link, sala de troca): o jogo decide | quando a partida começa: o jogo nem sabe que há outro console |
| Save do segundo console | o dele, que muda com a troca | intocado (o jogo é o do primeiro) |
| No catálogo | modo `netpacket` (GBA) ou `core_options` (GB, GBC) | modo `input` (o N64 é `netpacket`, com o mesmo jogo exigido) |

**O procedimento de jogar é o mesmo nos dois:**

1. Ligar os dois consoles pelo cabo USB-C para USB-C (o R36S alimenta o cabo; com dois R36S, o primeiro que procurar).
2. Abrir o jogo e chamar o outro console: pelo menu do jogo no launcher ("Jogar com outro console", 5.2) ou, com o jogo aberto, pelo menu do Fn ("Chamar outro console", 5.3). No cabo link do GBA, e desde a 8.3 no do GB e do GBC, isso também acontece sozinho, quando o jogo entra no menu (ou na sala) de link (5.5, 5.7, 8.3); a linha do Fn força a procura na hora.
3. O outro console recebe o convite e aceita (nas partidas automáticas do cabo link, sem tela).
4. Os dois fazem a cópia do save, ligam o modo desempenho (5.7) e a partida começa; o que entra conecta sem reiniciar o jogo quando o RetroArch permite (5.8), senão reabre no mesmo ponto.
5. Ao tirar o cabo ou fechar o jogo, cada um segue sozinho com o aviso.

As telas e os textos não dizem "netplay" nem "cabo link": dizem só "jogar com outro console".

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
- **Na tela (4.2):** Configurações > USB, depois de Cartão: "Acesso do PC pelo cabo" Ligado/Desligado, troca na hora com ◀▶ ou A, sem confirmação (protótipo aprovado na 5.1, `?tela=usbssh*`); ligada, a linha "Endereço" mostra o `.1` do console no cabo, que o `usb-gadget` grava em `/run/lume/usb/address` ao subir ("—" antes disso); embaixo, a nota do que o cabo faz em cada estado. Em espanhol o rótulo é "Acceso por cable" (o do protótipo, "Acceso del PC por cable", era cortado junto de "Desactivado" a 640x480).

### `lume push` e `lume dev` com o SSH desligado (tarefa 4.3)

Com `usb_ssh = false` a rede do cabo fica de pé e o `dropbear` não, então a porta 22 do console **recusa** a conexão (o TCP dele responde). Um console que não está ligado (sem cabo, desligado, ainda subindo) não responde nada: o `ssh` dá "timed out", "No route to host" ou "Network is unreachable". A recusa é o sinal barato de que o console está lá.

- **Mensagem:** `SSH is off on the console: it answers on the USB cable but refuses port 22; turn SSH on in Settings > USB on the console (if it is on already, the console is still starting)`. O "ainda subindo" cobre os segundos do boot em que a rede já subiu e o `dropbear` ainda não. Sem a recusa, a mensagem de sempre: `ssh to the console failed: <erro do ssh> (is the console on, with the cable on its OTG port?)`.
- **Como detecta:** o erro do próprio `ssh` (`Connection refused`, saída 255), sem sonda extra (`lume_tool.push.ssh_failure_message`, usada por `lume push`, `lume dev sh|keys|shot|check|play...` e `lume dev roms push`). Quando não há texto de erro, e em `lume dev wait` depois de esgotar o tempo, uma conexão TCP à porta 22 (`tcp_state`, 2 s): recusada = SSH desligado; sem resposta = não ligado.
- **Fora do escopo:** um endereço com porta (`HOST:PORT`, o `vm` por `lume vm --ssh`) não tem a opção USB: uma recusa ali é a vm parada, nunca "SSH desligado".
- Testes: `tests/unit/test_ssh_off.py` (sondas simuladas: recusa, tempo esgotado, sem rota, rede inalcançável, a vm). A prova com o aparelho de verdade é a 9.2.

## Quem inicia o `lume-link` (tarefa 3.1)

O `usb-gadget` (serviço `lume-usb`) inicia e encerra o `lume-link`; nada roda no boot nem sem cabo. A chamada fica isolada em `link_start` e `link_stop` no `usb-gadget`: `/usr/bin/lume-link center --listen <endereço próprio>` ou `/usr/bin/lume-link member --center <endereço do centro>`, com `--model` da placa, em segundo plano, um por interface do cabo (pid em `/run/lume/usb/link.<if>.pid`, saída em `link.<if>.log`), encerrado por SIGTERM. Sem o programa instalado, nada acontece.

| Papel da porta | Quando inicia | Como | Quando encerra |
|---|---|---|---|
| device (o console é o gadget) | a rede do cabo sobe (UDC `configured`) | `member --center <.2>` | a rede cai (cabo tirado, PC solta), o serviço para |
| host (outro console no cabo) | o udev vê uma interface do `cdc_ncm` cujo aparelho USB diz `Lume Retro OS` | `center --listen <.2 da rede do outro>` | a interface some, o serviço para |

- **Endereços:** no papel host o console pega o `.2` do `/30` do outro, calculado pelo número de série que o outro publica no USB (a mesma conta do `net_addrs`), sem cliente DHCP: é o mesmo endereço que o `udhcpd` do outro daria. O outro fica com o `.1`.
- **Cabo no PC:** no papel device o console não sabe se a outra ponta é um PC. O `lume-link` membro procura o centro no `.2` por 30 segundos e desiste sozinho (D4); o `usb-gadget` não o inicia de novo enquanto a rede continuar de pé. O MTP e o SSH seguem como antes. No papel host, uma interface `cdc_ncm` que não é de um console Lume (um adaptador de rede USB) fica de fora, com um evento.
- **NetworkManager:** não gerencia nenhuma das duas interfaces (`unmanaged-devices=*,except:type:wifi` e `NM_UNMANAGED` na regra do udev `90-lume-usb-link.rules`).
- **Concessão do DHCP:** o `udhcpd` do papel device dá um único endereço; o arquivo de concessões é zerado e o `udhcpd` reiniciado a cada vez que a rede sobe, então um console ligado depois do PC recebe o endereço.

### Cabo USB-C para USB-C: o papel host (`console-host`)

Num cabo C-C entre dois consoles nenhum pino ID muda e nenhum lado dá VBUS, então nada acontece sozinho. O R36S (único com *role switch*; o GA36 não fornece VBUS, P-54) vira host quando a procura do menu do jogo pede (`link-search`, 5.4) e nas sondagens da ligação automática (`link-auto`, 5.5). O comando `usb-gadget console-host on|off` e o arquivo de resposta `/run/lume/usb/console-host` saíram na `lume-integration` 3.1 (nenhum programa os chamava; `docs/SERVICOS.md`, seção 20, decisão 3).

- **Ligar:** recusa sem *role switch*, com o UDC fora de `not attached` (um PC no cabo: duas fontes de VBUS) ou com adaptador OTG. Senão: papel host, confere o regulador `otg_switch` ligado (até 2 s), `modprobe cdc_ncm` e espera até 20 s (`CONSOLE_HOST_WAIT`) um console Lume; ao achar, o `lume-link` centro começa como acima. Enquanto está ligado, o pino ID não decide o papel.
- **Sozinho com um jogo de GBA aberto:** ver "Ligação automática pelo cabo C-C (5.5)" (a sondagem usa este mesmo caminho, sem log por sondagem).
- **Desligar** (ninguém em 20 s, o outro console saiu, a sondagem parou ou o serviço parou): `lume-link` encerrado, papel device, `otg_switch` desligado, a rede do gadget volta com um PC.
- **Estado:** a linha `host` do `/run/lume/usb/state` (o contrato da `lume-integration`, `docs/SERVICOS.md` seção 5.2): `waiting`, `on <if> <endereço próprio> <endereço do outro>`, `off <motivo>` ou `refused <motivo>`; uma sondagem que não achou ninguém não a muda. Cada passo vai ao log do kernel (`lume-usb: console-host: ...`) e ao `events.log` (`usb OK|FAIL console-host: ...`).
- **À mão, por SSH** (um teste do cabo): qualquer pid vivo no arquivo da procura faz o mesmo que o menu do jogo: `sh -c 'echo $$ > /run/user/1000/lume/link-search; sleep 25'`; o estado sai na linha `host` de `/run/lume/usb/state`.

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
| `host` | centro | `invite`, `mode`, `players` | (P-150) o membro que convidou sem `port` hospeda: abre o servidor da partida nesse modo |
| `serving` | o membro de um `host` | `invite`, `port` | (P-150) o servidor dele está de pé nessa porta |
| `takes_pad` | membro, uma vez, depois do `welcome` | | (controller-profiles 3.3) este console abre a partida com o controle do `start` |

**Oferta:** `system`, `core`, `core_version`, `modes` (lista de `id` e `max`, o preferido primeiro), `game` (código do cabeçalho da ROM) e `title` (para a tela do outro; nunca vai a um log). O centro escolhe o primeiro modo do convite que todos os jogadores têm. É assim que um jogo só com cabo força o modo de cabo nos dois.

**Motivos (`reason`):** `refused`, `timeout`, `busy`, `cancelled`, `full`, `core_version`, `no_mode`, `bios`, `options`, `save_copy`, `start_failed`, `quit`, `sleep`, `link_lost`, `other`. Um motivo desconhecido é lido como `other`.

**Servidor da partida:** fica no endereço que a conexão da sessão já usa, na porta do `start`. Assim a partida também passa pelo `lume link-proxy`. O primeiro de `players` hospeda: o centro, ou o membro que convidou com `port` (ver "Contrato do `lume-link`").

**Acréscimos da 3.2** (campos opcionais, as linhas acima não mudam): `arch` no `hello` (a arquitetura como o catálogo a chama, para os modos com `arch` em `same`) e `port` no `invite`. A sessão escuta na porta TCP **55430** (`link::PORT`).

**Acréscimos da 5.5** (opcionais, ausentes quando desligados; nenhuma linha congelada muda): `auto: true` no `invite` (o chamado de um jogo que se liga sozinho pelo cabo direto), o mesmo `auto` no `play` do arquivo de estado, e `auto` (a oferta do jogo aberto) no pedido `busy`. Ver "Ligação automática pelo cabo C-C (5.5)".

**Acréscimos da P-150** (tarefa 10.6; nenhuma linha congelada muda): `no_game: true` na oferta de um `accept` (ausente quando falso) de um console sem cópia do jogo, que só entra num modo em que só quem hospeda tem o jogo (`content = "host"` no catálogo); o `game` e o `title` dela repetem os do convite, e os `modes` são só esses modos. E os tipos novos `host` e `serving` (acima): uma versão sem eles os pula. Ver "Entrar sem o jogo (P-150)".

```
{"v":1,"from":1,"type":"accept","invite":33554433,"system":"gba","core":"gpsp_lume","core_version":"0.91","modes":[{"id":"single-pak","max":4}],"game":"ABCD","title":"Exemplo","no_game":true}
{"v":1,"from":1,"type":"host","invite":33554433,"mode":"single-pak","players":[2,1]}
{"v":1,"from":2,"type":"serving","invite":33554433,"port":55435}
```

**Acréscimos da `neogeo-pocket-core` 4.4** (nenhuma linha congelada muda): `bios` e `options` na oferta, um resumo de 16 letras cada, só quando um modo dela os pede (`bios_same` e `options_same` no catálogo), e os motivos `bios` e `options`. Nenhum nome ou conteúdo de arquivo vai no convite. Ver "O convite de MSX e ColecoVision (4.4)".

**Acréscimos da `controller-profiles` 3.3** (nenhuma linha congelada muda): o tipo `takes_pad` (acima; uma versão sem ele o pula) e `pad` no `start`, o id no catálogo do controle com que quem hospeda abriu o jogo. Sem `pad`, ou com um valor fora do formato ou do catálogo, vale o controle de fábrica, e a partida começa do mesmo jeito. O perfil dos botões nunca é mandado. Ver "O controle da partida".

```
{"v":1,"from":2,"type":"takes_pad"}
{"v":1,"from":1,"type":"start","invite":7,"mode":"pads","players":[1,2],"port":55435,"pad":"6btn"}
```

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
| `no_power` | papel host sem 5 V (`lume-link no-power`, iniciado pelo `usb-gadget`; sem sessão, sem porta e sem FIFO) | |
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
- `takes_pad`: `true` no centro que hospeda quando todos os outros jogadores abrem com o controle que ele disser. Ausente: um deles é de uma versão antiga, e o jogo abre com o de fábrica.
- `pad`: em `match`, no membro, o controle de quem hospeda (um id do catálogo deste console). Ausente: o de fábrica.

Um arquivo de outra versão, cortado ou sem o que a fase garante é lido como se não existisse. Também o de um `lume-link` que morreu sem apagá-lo (o `pid` não roda mais, ou é um zumbi): a partida dele acabou, e o `lume-run` mostra o aviso de queda e sai do modo desempenho (achado pelos testes de ponta a ponta, 9.6). O `title` do jogo fica neste arquivo, que está em RAM; nenhum log o copia.

### Testes de ponta a ponta no PC (9.6)

`cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e` (também roda no `cargo test --manifest-path lume/Cargo.toml` de todo merge; ~15 s). Dois consoles simulados no loopback, cada um numa raiz temporária própria (`LUME_RUN`, `XDG_RUNTIME_DIR`, `LUME_STORAGE`): o `lume-link` real, iniciado com a mesma linha de comando do `usb-gadget` (lida do script: se um lado mudar sem o outro, o teste falha), o `lume-run` real (compilado do mesmo workspace), e falsos o launcher (escreve os pedidos da 5.2 e os arquivos de lançamento), o RetroArch (o script de frontend grava os argumentos; a porta de comandos responde `NETPLAY_CONNECT`, grava o estado no `SAVE_STATE` e encerra no `QUIT`), o `lume-menu` (os avisos) e o serviço de energia (a FIFO, `match on/off`). O núcleo falso escreve o `link-want`; o `link-cable` é lido nos dois lados. Os testes conferem só o que se observa: os argumentos do RetroArch, os comandos na porta, os arquivos de estado, as linhas da FIFO e os avisos.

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
- **Termina sozinho:** o membro que não acha o centro em 30 s, e o centro que fica 60 s sem nenhum membro (o cabo foi a um PC). `--search-ms 0` tira o limite (busca até o `SIGTERM`); desde a 5.7 o `usb-gadget` inicia o centro do cabo assim, e o para quando a interface do cabo some. Saída 0, com o evento `search: ...`. Não é para reiniciar: o próximo início é a próxima subida da rede do cabo.
- **Saída 1:** não escutou no endereço pedido, ou não criou o FIFO (evento `FAIL`). **Saída 2:** opções erradas.
- **Escuta:** só o centro, só nos endereços de `--listen`, na porta 55430 (`--port`). O membro não abre porta nenhuma (D4); o teste confere pelos sockets do processo.
- **Identidade:** `--model` (o `board` do `lib.sh`), `--name` (padrão `Lume <MODELO>`), `--build` (padrão: o `build:` de `/boot/VERSION`); a arquitetura vem do próprio binário.
- **Tempos** (opções em milissegundos, curtas só nos testes): procura `--search-ms` (30000 no membro, 60000 no centro), nova tentativa `--retry-ms` 1000, resposta ao convite `--answer-ms` 300000 (5 minutos, para achar o jogo numa lista longa; quem convida cancela quando quiser), do aceite ao início `--start-ms` 30000, `--ping-ms` 1000 e `--drop-ms` 4000 (um console calado por 4 s caiu: o aviso sai antes dos 5 s da spec).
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
| `serving` | `lume-run` de quem hospeda | `invite`, `port` e, num sistema com mais de um controle, `pad` (o que o jogo abriu) | `starting`, com `play.start` de porta 0 (desde a P-150 também num membro que hospeda: vai ao centro como a mensagem `serving`) |
| `end` | `lume-run` | `invite`, `reason` (`quit`, `sleep`, `save_copy`, `start_failed`) | `starting` ou `match`; depois de `lost`, avisa que o jogo fechou |
| `busy` | `lume-run` | `on` e, desde a 5.5, `auto` (a oferta de um jogo que se liga sozinho) | um jogo aberto fora de partida (`true`) e fechado (`false`) |

```
{"v":1,"req":"invite","system":"gba","core":"gpsp_lume","core_version":"0.91-r3","modes":[{"id":"wireless","max":4}],"game":"ABCD","title":"Exemplo"}
{"v":1,"req":"accept","invite":33554433,"system":"gba", ...}
{"v":1,"req":"serving","invite":33554433,"port":55435}
{"v":1,"req":"busy","on":true}
{"v":1,"req":"busy","on":true,"auto":{"system":"gba","core":"gpsp_lume", ...}}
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
| qualquer, `play.auto` | partida automática do cabo direto (5.5): o launcher não mostra nada; o `lume-run` do jogo aberto cuida de tudo |
| `match` vira `session` ou `search` | a partida acabou para todos; `reason` diz por quê (`quit`, `link_lost`, `sleep` ...): aviso na tela, o jogo segue sozinho |

O `lume-ui` não precisa acordar para isso: o arquivo é trocado inteiro (rename), e um `inotify` na pasta `/run/lume/link/` basta.

### Regras da sessão

- **Estrela:** cada membro fala só com o centro. O centro joga em toda partida: um convite do centro vai a todos os membros; o de um membro vai só ao centro, porque os membros não se alcançam (sem encaminhamento, spec `usb-otg`). Uma partida entre dois membros precisa de um repasse no centro, que não existe (pendência aberta, só com hub).
- **Quem hospeda:** o centro, ou quem convidou com `port` (5.3: o jogo já está aberto e serve a partida; o centro conecta nele pelo endereço da conexão da sessão). Desde a P-150, num modo em que só quem hospeda tem o jogo (`content = "host"`), quem convidou hospeda sempre: um membro que convidou pelo launcher (sem `port`) recebe `host`, abre o servidor (fase `starting` com `play.start` de porta 0, como o centro) e responde `serving`.
- **Sem o jogo (P-150):** um aceite com `no_game` só serve num modo `content = "host"`, e só se quem convidou (quem hospeda) tem o jogo; os outros modos pedem o jogo em todos. Sem o catálogo, nenhum modo aceita um console sem o jogo (`no_mode`).
- **Um convite por vez:** outro convite durante um convite ou uma partida recebe `refuse` com `busy`. Desde 2026-12-25 (tarefa 5.10) um console com `busy` ligado não recusa mais sozinho: o convite aparece sobre o jogo aberto.
- **Formação:** o centro confere cada aceite (mesmo core e mesma versão; o primeiro modo do convite que todos têm, para esse número de jogadores, com o `same` do catálogo: `game` e `arch`; sem catálogo, tudo igual). Aceite que não serve recebe `refuse` com `core_version` ou `no_mode`; com todos respondidos e nenhum aceite, o convite acaba com o motivo da última recusa. A partida forma quando o modo enche ou todos responderam (ou no fim dos 60 s, com quem aceitou); quem sobrou recebe `refuse` com `full`, e quem convidou recebe o `accept` de cada jogador.
- **Início:** o centro manda `start` quando todos mandaram `ready` e quem hospeda serve (`serving`, ou o `port` do convite). Sem isso em 30 s, `end` com `start_failed`.
- **Queda:** um console calado por 4 s, ou com a conexão fechada, saiu. No centro: a lista muda, e o convite ou a partida dele acaba com `link_lost` para os outros. No membro: na partida, fase `lost`; fora dela, volta a procurar o centro por 30 s.
- **Versão diferente:** o centro responde com o próprio `hello` e fecha; os dois ficam na fase `version` até o cabo sair, sem tentar de novo.
- **Chamado automático (5.5):** um `invite` com `auto` é aceito na hora por um console com `busy` ligado e uma oferta `auto` (um jogo que se liga sozinho aberto, sem convite nem partida em curso), e recusado com `busy` por qualquer outro, mesmo parado no launcher; nenhuma tela mostra um `play` com `auto`. O membro chama ao entrar na sessão ou quando o jogo abre; o centro chama só quando o jogo dele abre (ou um `lume-link` novo é avisado). Dois chamados cruzados: o centro desiste do seu (`end` com `cancelled`) e aceita o do membro; o membro ignora o do centro. O jogo que fecha (`busy` desligado) antes do início encerra o chamado com `quit`.

### Log

Linhas `lume-link: ...` no stderr (o `lume-usb` as manda ao log do boot) e eventos da categoria `link` no `events.log` (ver `docs/LOGS.md`), em inglês, nunca com o título do jogo nem o nome dos consoles (vêm do outro console): início (`center: listening on ...`, `member: looking for the center at ...`), `member <n> joined: <modelo> build <build> <arch>`, `member <n> left: <motivo>`, `joined the session as member <n>`, `invite <n> from ...: <sistema> <core> <versão> modes ...`, `invite <n>: accepted by member <n>`, `refused by member <n>: <motivo>`, `invite <n>: match <modo> for members ..., member <n> hosts`, `match <n> started: <modo>, members ..., port <p>`, `<invite|match> <n> ended: <motivo>`, `version: ...` (`FAIL`), `search: ...` (`FAIL`), `center lost ...` (`FAIL`), `stopped`.

## Proxy no PC (`lume link-proxy`)

Liga dois ou mais consoles através do PC, sem cabo entre eles. Serve só para desenvolvimento. É um projeto à parte, em `tools/link-proxy/` (ver o `README.md` dele), e vai para outro repositório no futuro.

**Teste automático de uma partida** (abre o jogo nos dois, confere a ligação e devolve saves e configuração):

```
uv run python tests/device/link_match.py --game <texto do nome do arquivo> --cut
```

Com `--keep-open --record <pasta>`, ele deixa a partida para uma pessoa e guarda os botões dos dois consoles e os saves de antes e depois.

### Suíte de partidas sem ninguém nos consoles (tarefa 9.7)

`tests/device/link_suite.py` roda uma partida do `link_match.py` para cada sistema com modo de ligação no catálogo (`link` no `systems.json`), com os dois consoles nos cabos do PC e ninguém nos controles. Antes de cada sistema, os dois vão para a tela inicial do launcher (um jogo aberto é fechado; uma pasta `/run/lume-link-test` de uma partida antiga que não devolveu as coisas faz o sistema falhar sem mexer em nada). Saves e configurações voltam ao fim de cada partida, aconteça o que acontecer.

**Configuração da suíte.** Um TOML **fora do git** (em `cache/` ou `var/`), porque diz os jogos; as gravações de botões ficam na mesma pasta. Nada dele entra no repositório nem nos registros.

```toml
center = "r36s"          # quem hospeda (padrão r36s)
hold = 60                # segundos de partida, depois dos botões gravados
min_speed = 0.98         # fração dos fps nominais que os dois mantêm
cut = true               # o proxy corta a partida no fim; os dois jogos seguem sozinhos
replay_delay = 3         # segundos entre o jogo abrir e os botões gravados
open_timeout = 60        # segundos que o launcher tem para abrir cada jogo (tabuleiros, CDs)
skip = []                # tipos de conferência que não contam (ver abaixo)

[systems.<sistema>]      # as mesmas chaves, só para este sistema; e use_core
[systems.<sistema>.r36s]
game = "<texto do nome do arquivo>"
replay = "<sistema>-r36s.evrec"   # opcional, relativo à pasta da configuração
[systems.<sistema>.ga36]
game = "<texto do nome do arquivo>"
```

O jogo é achado pela posição na grade do launcher, como no `link_match.py` (o texto tem de achar um jogo só), e aberto pelo `open_game` do `lume dev run`, que espera a linha de início do `lume-run` **daquele sistema** por `open_timeout` segundos (o padrão do `lume dev` é 60, que basta: o `lume-run` escreve a linha ao iniciar o RetroArch, antes de o jogo carregar). Quando o passo falha, a mensagem dele vai para a conferência. Um sistema cujo core padrão não liga (os tabuleiros de arcade) usa sozinho o core do sistema que tem o modo (`fbneo`); `use_core` troca.

**Comandos:**

```
uv run python tests/device/link_suite.py list --config <suite.toml>
uv run python tests/device/link_suite.py run --config <suite.toml> [--only <sistema>]... [--report <arquivo>]
uv run python tests/device/link_suite.py record --config <suite.toml> --system <sistema> --console r36s|ga36
```

- `list`: os sistemas com modo de ligação e se a configuração tem cada um.
- `run`: uma partida por sistema (ou só os de `--only`, repetível). Sistema que falta na configuração aparece como "not run" e não conta como falha. No fim, a tabela: sistema, cada conferência (`pass`, `FAIL`, `skip`, `-` quando não se aplica), o resultado, a velocidade da partida (`fps match`, a menor dos dois consoles, a que é julgada), os fps médios de cada console durante a partida (medido/nominal, com `+` quando passa do nominal) e o tempo de ida e volta tirado do log do core quando ele existe (`round trip` do `gpsp`, `answer avg` do `gambatte`). A tabela não tem nome de jogo e vai também para `cache/tmp/link-suite/report-<hora>.txt` (fora do git). Sai com 1 se algum sistema falhar, 2 com a configuração errada.
- `record`: com uma pessoa no console, abre o jogo do sistema só nele, espera `replay_delay` s como na partida, grava os botões até a sala de ligação do jogo (`lume dev record`; Enter no PC termina) e guarda `<sistema>-<console>.evrec` ao lado da configuração. Serve para os jogos de GBA e de GB/GBC, que só usam o cabo na sala de ligação, e para o N64. Saves e configurações do console voltam no fim.

**Conferências (tipos da tabela):**

| Tipo | O que confere |
|---|---|
| `run` | os dois na tela inicial, os dois jogos abrem, os botões gravados tocam |
| `connect` | o centro escuta, conectado nos dois, ainda conectado depois de `hold`; cabo do core ligado (GB/GBC) e o *lockstep* rodando (N64) |
| `data` | dados nos dois sentidos pelo proxy (no GB/GBC só com botões gravados) |
| `desync` | nada de core sem netplay, dessincronia ou sincronia recusada no log do netplay ou do core, **só nas linhas desta partida** (a partir da marca tirada antes de abrir o jogo; até 2026-12-21 a leitura pegava o fim do log e cobrava do Master System e do Mega Drive a dessincronia da partida de SNES de antes) |
| `match_on` | o modo desempenho da partida em vigor nos dois, **pelo estado do serviço de energia** (a testemunha imediata: `/run/lume/power/state`, `power.state` numa imagem anterior à `lume-integration` 3.2): `match on` e `scenario game`, sem linha `manual` e sem `enabled ... 0`, e o `pid` do estado vivo. O `events.log` é só a segunda testemunha: a linha `profile:` do jogo (`performance match on`, ou o `on` da própria pessoa) aparece no detalhe quando já está no cartão, e não ter chegado ainda não reprova (ver abaixo) |
| `speed` | a velocidade da partida durante o `hold`, já no modo desempenho (uma amostra das métricas a cada 5 s): a menor média dos dois consoles, de pelo menos `min_speed` do nominal |
| `cut` | quando o `hold` acaba, o proxy corta as conexões (sinal `SIGUSR1`), os dois veem o corte, cada jogo segue sozinho e, na primeira amostra das métricas cuja janela de 5 s começou 10 s depois do corte, roda na própria velocidade (no máximo 110% do nominal); a amostra é esperada por até 45 s |

**Modo desempenho da partida (5.7).** Toda partida roda no modo desempenho nos dois consoles. A suíte abre a partida por fora do launcher (os argumentos do netplay numa cópia em RAM do script do frontend), então o `lume-run` não sabe que é uma partida e não manda nada. A suíte faz o que o `lume-run` faz: assim que os dois jogos rodam e estão conectados, manda `match on` para o FIFO do serviço de energia (`/run/lume/power/cmd` desde a `lume-integration` 3.2, `/run/lume/power` numa imagem anterior; a mesma linha de `lume_core::power`, aberto em leitura e escrita como o `pw_send` do `lume-power`, para nunca esperar) e confere que entrou em vigor antes de começar a medir. No fim, aconteça o que acontecer, manda `match off` (o fim do jogo também limpa a partida no serviço).

**De onde a suíte lê o modo desempenho (2026-12-21, à noite).** O `lume-power` escreve o estado (`pw_state_write`) antes do evento `profile:` (`pw_switch`), e o evento só chega ao `events.log` do cartão com a descarga em lote do `lume-logd` (a cada 60 s, numa troca de estado do frontend). No R36S o `match on` já estava no `power.state` mais de 5 s antes de o evento aparecer, e a conferência reprovava sem o modo estar errado. Agora o estado decide, com a leitura de `/run/lume/power/state` (arquivo do contrato: `version 1`, `pid`, depois as linhas `chave valor`) e, numa imagem anterior à 3.2, de `/run/lume/power.state`; o `pid` precisa estar vivo (o estado não é apagado quando o serviço para). Reprovam: sem `match on`, fora de jogo (`scenario` diferente de `game`), modo manual (`manual <perfil>`: a partida não muda nada) e perfis desligados (`enabled <origem> 0`), os mesmos casos em que o `pw_match` não aplica nada. O `events.log` é lido depois, com até 5 s de espera, e o detalhe da conferência diz o que ele mostra (`performance match on`, `performance game on`, ou "no profile event yet" se a descarga ainda não veio); o que ele mostra não muda o resultado.

**A leitura do jogo sozinho depois do corte (2026-12-21, à noite).** Na rodada das 18:36 a conferência `R36S: alone at its speed` saiu `None of None fps` no centro em toda partida, e a do membro funcionava. A suíte lia só a última linha de `/run/lume/logs/metrics.pending`, o lote em RAM. Pelo código do `lume-logd` (`logs_flush` no `logs.sh`, `trace_sample` no `logd.c`), o lote vai para o cartão (`/storage/logs/metrics/boot-<n>.csv`) a cada 60 s, em toda troca de estado do frontend e **a cada amostra enquanto o RetroArch não responde ao `GET_STATUS`** (`no_answer`), e o arquivo some nessa troca até a amostra seguinte: uma leitura nesse instante, ou com o frontend sem resposta, não acha linha alguma (sem linha, o `fps_nominal` também sai vazio, como no registro). A linha também sai sem `fps` quando o estado do frontend não é `game` (`paused`, `menu`, `no_answer`) ou na primeira amostra depois de uma troca. Não dá para dizer do código qual dos casos o R36S estava; a suíte agora não depende dele: lê as últimas linhas do arquivo do cartão **e** do lote, junta, tira as repetidas e as de um boot antigo, usa a primeira amostra com `fps` cuja janela começou 10 s depois do corte (pela hora de funcionamento do console tirada na hora do corte) e espera por ela até 45 s; sem amostra, o detalhe diz por quê (nenhuma linha depois do corte, ou "N rows after the cut, none with an fps (frontend: ...)"), o que mostra na próxima rodada se o centro ficou sem resposta depois do corte (um achado do produto, não da suíte).

**A velocidade de cada console e a da partida.** O fps das métricas é o contador de quadros de vídeo do RetroArch (patch `0004`) a cada 5 s. Ele conta também a imagem que o RetroArch mostra de novo enquanto o netplay espera o outro console (`video_driver_cached_frame` quando o pré-quadro do netplay para), e enquanto o netplay alcança o outro (`catch_up`) o limitador de quadros fica desligado, então essas repetições não seguem a tela. Por isso o membro do netplay (o GA36 na rodada de 2026-12-21) leu 70 a 90 fps em jogos de 60. Os quadros do jogo nos dois andam juntos (a poucos quadros um do outro): o console que não acompanha lê a própria velocidade, o outro lê mais. A velocidade da partida é a **menor** das duas médias; a de cada console fica na tabela só como informação, com `+` quando passa do nominal. Nos cores que ligam por conta própria (cabo do GB, netpacket do GBA, *lockstep* do N64) cada console tem de manter a velocidade de qualquer jeito, e a menor também é a que conta.

**O corte no fim do `hold`.** Até 2026-12-21 o proxy cortava cada conexão um tempo fixo depois de ela abrir (`--cut-after`, com uma folga de 30 s). Uma abertura de jogo lenta, ou um passo de abrir que esperou o tempo todo, levava esse tempo para dentro do `hold`, e a partida caía no meio ("still connected after 31 s"). Agora a suíte manda `SIGUSR1` ao proxy quando o `hold` termina, e o proxy corta na hora todas as conexões abertas, com a linha `cut on purpose` e os bytes de cada uma; os dados são conferidos também com `cut`. Para o sinal chegar ao proxy, a suíte o roda no próprio Python (`python -m lume_link_proxy.cli`), não por `uv run`. O `--cut` do `link_match.py` sozinho continua encerrando o proxy e não confere os dados.

**Depois do corte, o jogo sozinho em velocidade livre.** Na rodada de 2026-12-21, o GA36 (membro) seguiu sozinho a centenas de quadros por segundo depois do corte (até ~1.040 fps num jogo de 60): o netplay do RetroArch 1.22.2 liga o modo sem bloqueio para alcançar o outro (`catch_up`) e só o desliga num pós-quadro de netplay, que não acontece mais depois que a conexão cai. A conferência `cut` agora pega isso; a correção é um patch do RetroArch (desligar o `catch_up` ao desconectar).

**O patch `0026` (tarefa 9.8, código 2026-12-21).** A causa, conferida no fonte fixado do RetroArch 1.22.2 (`network/netplay/netplay_frontend.c`): o console que fica para trás liga o alcance em `netplay_sync_input_post_frame` (`netplay->catch_up = true` e `INP_FLAG_NONBLOCKING`, que desliga o limitador de quadros e põe vídeo e áudio sem bloqueio pelo `driver_set_nonblock_state`). Só esse mesmo pós-quadro desliga o alcance, quando o console chega ao outro ou quando a conexão já não está jogando. No membro que perde o centro, porém, a queda vai direto ao fim: um erro de leitura ou de envio chama `netplay_hangup`, e o `netplay_pre_frame` ou o `netplay_post_frame` chamam em seguida `netplay_disconnect` → `deinit_netplay`, que libera o estado do netplay sem outro pós-quadro. O `catch_up` some com a estrutura e o `INP_FLAG_NONBLOCKING` fica ligado: o jogo sozinho roda tão rápido quanto o console consegue. O mesmo vale para o fim pelo comando de desligar o netplay. O centro que perde o último membro continua com o netplay ligado e já era coberto: com menos de dois jogadores, o pós-quadro desliga o alcance. O `0026` desliga, no `deinit_netplay` e antes de liberar o estado, um alcance que ainda esteja ligado: limpa o `catch_up` e o `INP_FLAG_NONBLOCKING` e chama `driver_set_nonblock_state`, e o log diz `[Netplay] Catch-up ended with the connection (Lume).`. Um avanço rápido ligado pelo jogador (`RUNLOOP_FLAG_FASTMOTION`, que o RetroArch liga junto com o `INP_FLAG_NONBLOCKING`) não é tocado; numa partida do Lume ele nem é permitido. Prova no PC: o patch aplica sobre `0001`-`0025` (teste `tests/unit/test_retroarch_patches.py`, que confere também que o alcance é desligado antes do `netplay_free`) e o `netplay_frontend.c` com `0025` e `0026` compila sem aviso no `lume-builder:3.25-x86_64`. Falta a prova nos consoles: o RetroArch novo (`pkgrel` 128) nos dois e a suíte de novo, em que a conferência `cut` falha quando o jogo sozinho passa de 110% do nominal.

**A abertura que pulava de sistema (2026-12-21).** O `open_game` do `lume dev` contava só três peças fixas no Dock (Favoritos, Recentes, Ajustes). Com uma foto em `ROMS/screenshots`, o launcher mostra também a peça Fotos (launcher-adjustments 21.2), e todo sistema alcançado andando para a esquerda a partir dos Favoritos ficava uma peça adiante: a suíte pediu arcade e abriu o CPS-1, pediu CPS-1 e abriu o CPS-2, e assim até o PlayStation, que abriu o N64. O passo de abrir esperava a linha do sistema pedido até os 60 s e falhava, e esses 60 s levavam o corte do proxy para dentro do `hold`. A falha de netplay "Falha em inicializar a Netplay" daquela rodada era o jogo que estava na mesma posição na grade do CPS-2, com o *romset* incompleto para o FinalBurn Neo, não o jogo da configuração. O `lume dev` agora conta a peça Fotos quando a pasta tem uma imagem que o launcher lista.

**GB, GBC e N64 na suíte (2026-12-21, à noite).** Os três já estão em `link_systems` (o core padrão deles liga nos dois consoles) e a configuração aceita `replay`, `replay_delay`, `open_timeout` e `min_speed` para cada um. O caminho que o `run_match` toma vem do modo do core (`match_kind`, com teste de unidade nas duas arquiteturas):

| Sistema | Caminho | O que a suíte faz de diferente |
|---|---|---|
| GB, GBC | `cable`: o cabo do próprio `gambatte_lume` (`how = "core_options"`) | sem argumentos de netplay no script do frontend; as opções do core de cada papel (centro servidor no endereço dele no cabo, membro cliente do endereço do PC) vão para a cópia em RAM de `config/Gambatte/Gambatte.opt` (e do `.opt` do jogo, se houver) e voltam no fim; o proxy repassa a porta 56400; a conferência `connect` lê as linhas `link: connected` **desta partida** (até esta data lia o fim do log inteiro, com as de um jogo anterior); `data` só com botões gravados, porque o jogo só usa o cabo na sala de ligação |
| N64 | `lockstep`: o `parallel_n64_lume` pelo netpacket (`how = "netpacket"`) | `--host` e `--connect` do netplay do RetroArch como no GBA; o mesmo jogo nos dois (o *lockstep* exige); o log do core (`[parallel-n64] link:`) decide: o *lockstep* roda (linhas por segundo) e nada de `desync` nem sincronia recusada; a velocidade conta o N64 no GA36, o ponto fraco |

Exemplo de configuração (os textos são marcadores: o arquivo fica fora do git):

```toml
[systems.gb]
replay_delay = 5            # segundos depois de o jogo abrir até o primeiro botão gravado
[systems.gb.r36s]
game = "<texto do jogo A de GB>"
replay = "gb-r36s.evrec"
[systems.gb.ga36]
game = "<texto do jogo B de GB, o outro lado da troca>"
replay = "gb-ga36.evrec"
# o mesmo para [systems.gbc]

[systems.n64]
replay_delay = 30           # o N64 demora a chegar ao menu; o gravador também espera isso
open_timeout = 150
[systems.n64.r36s]
game = "<texto do jogo de N64>"
replay = "n64-r36s.evrec"
[systems.n64.ga36]
game = "<o mesmo texto>"
replay = "n64-ga36.evrec"
```

**Gravar os botões, uma vez, com uma pessoa no console.** Valem para cada um dos dois consoles e para cada sistema (`<sistema>` = `gb`, `gbc` ou `n64`; `<console>` = `r36s` ou `ga36`). Os saves voltam ao que eram no fim de `record` e de toda partida, então **a gravação sai do ponto em que o save está**:

1. No console, jogue pelo launcher como de costume e **salve no próprio jogo** (não um save state) no ponto de onde o caminho parte, feche o jogo e volte à tela inicial: GB e GBC, de pé na frente da porta da sala de ligação (ou na mesa do atendente); N64, sem ponto de save: o caminho parte do título (não há sala de ligação), e um save do jogo, se houver, volta ao que era. Faça isso nos dois consoles, com os jogos da configuração.
2. Ponha os dois jogos na configuração, com o `replay_delay` do sistema (GB e GBC: o tempo que o jogo leva para aceitar botões depois de abrir, em geral 5 s; N64: o tempo até o título ou o menu aceitar botões, 20 a 30 s). O `record` espera esse tempo antes de ligar o gravador, e a partida espera o mesmo antes de tocar o arquivo, então os dois começam do mesmo ponto.
3. No PC, com o console no cabo (só ele precisa estar):

   ```
   uv run python tests/device/link_suite.py record --config <suite.toml> --system <sistema> --console <console>
   ```

   O PC leva o console à tela inicial, abre o jogo dele, espera `replay_delay` s, liga o gravador e escreve `recording on the <CONSOLE>: go to the game's link menu, then press Enter here`.
4. **No console**, aperte os botões que levam o jogo ao ponto em que ele passa a esperar o outro console, e pare nesse último botão:
   - **GB e GBC:** entre na sala de ligação, fale com o atendente e escolha a troca (ou a batalha) até a última confirmação que faz o jogo esperar o outro lado. Sem o outro console o jogo vai mostrar um erro de ligação depois disso; não aperte mais nada. Os dois consoles gravam o mesmo caminho para o mesmo tipo de partida (o jogo A e o jogo B escolhem a mesma opção).
   - **N64:** no título e nos menus, escolha o modo de dois jogadores e confirme até a partida começar (personagem, pista...). No console que é o jogador 1 (o centro, `r36s` por padrão) são os menus todos; no que é o jogador 2, aperte o que o jogo pede do segundo controle (entrar, escolher personagem). Se o jogo não pedir nada do segundo controle, grave um único toque inofensivo (um direcional): uma gravação sem nenhum botão é recusada.
5. De volta ao PC, **Enter**. O `record` para o gravador, traz o arquivo para `<pasta da configuração>/<sistema>-<console>.evrec`, devolve save e configurações do console e escreve a linha `replay = "..."` para pôr na configuração.
6. Repita para o outro console e para os outros sistemas. Depois, a partida: `uv run python tests/device/link_suite.py run --config <suite.toml> --only <sistema>` (a conferência `data` do GB e do GBC passa a valer com os botões gravados; no N64 os dados do *lockstep* já passam sem eles, e a gravação serve para medir a velocidade dentro da partida, não no menu).

Sem gravação, a partida do GB, do GBC e do N64 roda mesmo assim: confere o cabo ligado (GB e GBC) ou o *lockstep* rodando (N64) e a velocidade no menu, mas não a ida e volta de dados nem a velocidade dentro do jogo.

**Pontos abertos para a próxima janela de aparelho (achados do produto, não da suíte).** Vistos nas rodadas de 2026-12-21; as causas não foram achadas e nada aqui as supõe.

- **Arcade (FinalBurn Neo):** a partida roda a ~46 de 60 fps no GA36 (membro) e a ~51 no R36S (rodada das 18:15), abaixo de 98%.
- **CPS-2:** a partida não conecta (`connect` e `data` reprovam; sem amostra de fps no R36S, 60,0 fps no GA36 sozinho). A "Falha em inicializar a Netplay" da primeira rodada foi de um jogo do CPS-2 com *romset* incompleto na posição da grade, e a abertura errada do `open_game` já foi corrigida; falta ver o CPS-2 com a configuração certa.
- **PlayStation:** ~50 de 60 fps (R36S), 58,8 no GA36, na rodada das 18:15 (40 e 45 na primeira, sem o modo desempenho).
- **Sega CD:** ~56 de 59,92 fps (53,9 na primeira rodada, sem o modo desempenho).
- **Depois do corte, o centro sem amostra:** se a leitura nova (acima) também sair vazia no R36S, o detalhe da conferência diz se foi por não haver linha ou pelo estado do frontend (`no_answer`, `paused`), e isso passa a ser um achado do produto.
- Medidas que a janela deve repetir com tudo corrigido: os 32X (49,2 de 50, 98,4%) e os que passaram por pouco (Neo Geo 58,8 de 59,18).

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
| sinal `SIGUSR1` | corta na hora todas as conexões abertas, como o `--cut-after` (a suíte usa no fim do `hold`) |

Cada conexão aparece na tela, com a duração, os bytes nos dois sentidos e como terminou.

**O que ele não prova:** o papel da porta, a energia, o driver do lado host e o atraso do cabo direto. O proxy soma dois trechos de USB, então a velocidade medida por ele não vale como resultado. O `--cut-after` encerra a conexão com erro; um cabo arrancado é silêncio até o tempo esgotar, e isso só o cabo mostra.

## Partidas de GB, GBC e GBA: as duas máquinas em cada console (2027-01-02)

Com o cabo pela rede, cada transferência do jogo esperava uma ida e volta entre os consoles. Um jogo que
faz centenas delas por segundo caía a menos da metade da velocidade. Agora **cada console roda as duas
máquinas**, a do seu jogador e a do outro (escondida), com o cabo entre elas dentro do próprio console. Pela
rede passam só os botões, 2 quadros adiantados, e um resumo do estado a cada 60 quadros; se os resumos
diferem, o estado é mandado de novo.

| | GBA (`gpsp_lume`, patches `0008` e `0009`) | GB e GBC (`gambatte_lume`, patches `0006` e `0007`) |
| --- | --- | --- |
| A outra máquina | segunda cópia do core, numa thread | segundo objeto `GB` no mesmo core |
| Rede | o netpacket do RetroArch | uma conexão própria, numa thread, porta 56400 |
| Jogos | o mesmo jogo, a mesma BIOS e as mesmas opções; senão, os dois voltam ao cabo pela rede | podem ser diferentes: o jogo vai pela rede |
| Desligar (para testes) | `LUME_GBA_PAIR=0` | `LUME_GB_PAIR=0` |
| Log | linhas `gpsp-pair`, a cada 600 quadros | linhas `pair: start as the ...`, a cada 600 quadros |

- **Os dois consoles precisam da mesma imagem.** O `display_version` dos dois cores mudou, então o
  convite recusa um console com o core antigo em vez de ligar errado.
- **Som:** as telas dos dois consoles não têm a mesma frequência, e o mais rápido espera o outro. O core
  estica o som desse console em até 2% (`lume_pair_sound.h`, igual nos dois cores), sem chave do RetroArch.
- **O outro saiu ou parou:** o jogo segue sozinho; no GBA, depois de 10 s de silêncio.
- **Limites:** dois consoles. O modo de um cartucho só e as partidas de 3 e 4 continuam pelo cabo de rede.

**Medido nos dois consoles** (RetroArch real, core em RAM, pelo proxy do PC): GB a dois, 59,1 quadros por
segundo nos dois (antes, 37 no começo); GBC, 59,2 com 360 transferências por segundo; GBA, 59,0 com perto de
960 transferências por segundo (antes, 25). Nenhuma dessincronia. No GBA sobra um corte de som de ~0,14 s
na hora de conectar. **Pendente:** repetir com o cabo direto e com o usuário jogando.

## Cabo link do GBA no `gpsp` (estudo D12)

O `gpsp` do Lume (`gpsp_lume`) emula o cabo link comum do GBA pelo netpacket do RetroArch: o modo multijogador do registrador serial (patch `0001`), o modo normal de 8 e 32 bits (patch `0005`) e, para o modo de um cartucho só, um GBA sem cartucho que recebe o programa pela BIOS (patch `0006`; abaixo, "Modo normal e modo de um cartucho só"). São os patches `aports/_lume_patches/libretro-gpsp/*.patch`, aplicados só nos builds `_lume` do core (o gerador `lume cores-lume` o copia); o aport do Alpine fica intacto. O modo serial automático (o padrão) já liga o cabo quando há uma partida do RetroArch; jogando sozinho, nada muda. Há também o valor `link` na opção "Link Cable Connectivity".

**Papéis:** quem hospeda a partida é o GBA 1 (pai); quem conecta é o 2, 3 ou 4 (filho), pelo número de cliente do RetroArch.

**Como funciona: o filho segue o relógio do pai.** Cada console roda um GBA. O filho nunca passa do relógio do pai (ciclos emulados), e assim cada transferência acontece no mesmo instante emulado nos dois, como no hardware:

| Mensagem (`LNK2`, palavras de 32 bits) | De, para | Conteúdo |
|---|---|---|
| `TIME` | pai, todos | o relógio do pai, a cada 4096 ciclos enquanto o cabo está no modo multijogador |
| `XFER` | pai, todos | sequência, o relógio do início, a duração e a palavra do pai |
| `REPLY` | filho, pai | sequência e a palavra do filho naquele instante |
| `DONE` | pai, todos | sequência e as quatro palavras |

O filho responde ao chegar no início da sua vaga da transferência (o relógio do início mais uma palavra por GBA antes dele, como no cabo, patch `0004`), ou na hora se o jogo dele já escreveu a palavra desde a transferência anterior (os jogos escrevem uma vez por transferência). Até 2026-12-21 a resposta saía no relógio do início: a BIOS que recebe um programa escreve a palavra seguinte na interrupção da transferência anterior, e a BIOS do pai começa a próxima no ciclo seguinte ao fim da anterior; o filho respondia com a palavra velha e o envio falhava na primeira palavra de dados. O pai espera as respostas (até 50 ms) e completa depois da duração; o filho completa no mesmo ciclo, com as mesmas palavras. Um filho que não responde não é esperado: a vaga dele vale `FFFF`. "Responde" é medido em tempo (respondeu no último segundo, patch `0003`), não em transferências: até 2026-12-21 era "nas últimas 16 transferências", e um jogo com 6 por quadro passa de 16 em menos de 3 quadros; um filho que ficasse esse tanto para trás (uma pausa, um quadro lento) nunca mais era esperado, ficava para trás para sempre e o jogo do pai via o outro como desligado.

**Por que assim:** dois desenhos anteriores falharam. Com o pai sem esperar e as respostas alinhadas a um quadro antes, o jogo de corrida ligava, mas jogos que trocam blocos de dados (16 palavras por quadro, cada uma dependendo da anterior) davam "erro de comunicação". Com o pai esperando, mas o filho livre no próprio ritmo, o filho chegava a ~34.000 ciclos fora do lugar quando o intervalo entre transferências mudava, e o handshake de um jogo de aventura de quatro nunca fechava. Seguindo o relógio, os dois casos fecham.

**O custo:** cada transferência espera uma ida e volta pela rede. Num trecho com 16 por quadro (~960 por segundo), pelo proxy do PC (~3,5 ms por ida e volta), o jogo cai para ~14 quadros/s; com 1 por quadro, nada muda. O cabo direto entre os consoles deve ter uma ida e volta menor, e o log mostra quanto (abaixo).

**Medido em 2026-12-20**, no banco de testes do PC (`tools/gba-link-harness`) e, nos consoles, pelo proxy (sem nome de jogo):

| Jogo (2 jogadores) | Resultado |
|---|---|
| corrida de karts | reconhece o cabo, menus, personagens, pista e corrida, nos consoles e no PC |
| aventura cooperativa (rosa) | reconhece o cabo, troca os dados do arquivo e chega à fase, nos consoles (~14 quadros/s no trecho de 16 transferências por quadro) e no PC |
| aventura de quatro | reconhece o cabo e chega à escolha da fase, no PC; nos consoles, ainda a provar com o core novo |
| corrida futurista (2026-12-21) | no PC: reconhece o cabo, entrada dos dois, carros, pista e largada da corrida nos dois, também em condições de console (abaixo); nos consoles, não ligou no teste do usuário e espera a prova com os patches `0002` e `0003` (10.4) |

**A corrida futurista (2026-12-21, no PC).** O jogo usa o modo multijogador de 16 bits, como os outros (SIOCNT `608b`: multijogador, 115200 bauds, com interrupção), no modo de vários cartuchos. Ele não para de transferir: **6 transferências por quadro (360 por segundo) nos menus e na corrida**, em rajadas de 6 a ~18.000 ciclos uma da outra, uma vez por quadro. Os outros jogos medidos no mesmo banco: corrida de karts ~9 por quadro nos menus e 1 na corrida, aventura de quatro 13 por quadro, aventura cooperativa 1 por quadro. O modo de um cartucho só é o *multiboot*: o outro GBA, sem cartucho, recebe o programa pela BIOS (abaixo, "Modo normal e modo de um cartucho só"). Nos consoles, enquanto o sistema não abre um console sem o jogo, o modo a escolher no jogo é o de vários cartuchos.

Provas no banco de testes, com o core do PC (sem recompilador) e os três patches:

| Condição | Resultado |
|---|---|
| rápido (sem ritmo), e a 60 Hz com vsync | os dois chegam à corrida, 360 de 360 palavras do filho a tempo por segundo, nenhuma espera esgotada |
| "console": CPU mais lenta (+20 ns por ciclo, ~5,6 ms por quadro), 0,5 ms de ida pela rede, quadros fora de fase em 8 ms | os dois chegam à corrida, a **~46 de 60 quadros/s**: o pai espera ~0,85 s por segundo, ida e volta média ~2,4 ms e máxima ~18 ms (um quadro do filho que já tinha terminado) |
| o mesmo, com uma pausa de 300 ms do filho no menu de ligação | 5 esperas esgotadas na pausa e a ligação volta sozinha |

Sem o console no cabo não se sabe qual foi a falha no teste do usuário; o que o banco mostra: (1) o custo é a espera de uma ida e volta por transferência, e com 360 por segundo ele pesa mesmo na corrida, ao contrário do jogo de karts (1 por quadro na corrida); o log do frontend mostra quanto (`waited`, `round trip`); (2) o filho que ficava mais de 16 transferências para trás nunca mais era esperado (corrigido no `0003`; o banco mostrou esse estado com um filho 3 quadros atrás: 0 palavras a tempo, para sempre). Um alinhamento dos quadros do filho com os do pai (TIME no fim de cada quadro) foi medido e descartado: a mesma velocidade (46,1 quadros/s), só a espera passa do pai para o filho.

**Pedido de cabo (`link-want`, patch `0002`, para a 5.7).** Enquanto o jogo deixa a porta serial no modo multijogador (ou, desde o patch `0005`, por ~3 s depois de começar uma transferência no modo normal), o core grava o pid do processo (o RetroArch) e um fim de linha em `$XDG_RUNTIME_DIR/lume/link-want` (sem a variável, `/run/user/<uid>/lume/link-want`; a pasta é criada se faltar). O arquivo sai quando o jogo fica fora do modo por ~3 s (180 quadros) e ao descarregar o jogo ou desligar o core. A conferência é uma vez por quadro, no fim do quadro, e só há uma operação de arquivo por mudança; uma passagem pelo modo dentro de um quadro (o jogo de corrida futurista testa a porta assim ao ligar) não conta. Vale também sem partida. No log: `[gpSP] link: the game wants the cable (siocnt 200b), wrote <arquivo>` e `[gpSP] link: the game no longer wants the cable, removed <arquivo>`. O `lume-run` só liga a sondagem automática enquanto o arquivo existe com um pid vivo.

**O log da ligação** (no log do frontend, `ROMS/logs/frontend/boot-<n>.log`, linhas `[gpSP] link: ...`): início e fim da sessão, quem entrou e saiu, entrada e saída do modo multijogador, e uma linha por segundo enquanto o cabo está em uso. No pai: transferências, palavras dos filhos a tempo, tempo esperando, **ida e volta média e máxima** (a velocidade da ligação) e esperas esgotadas. No filho: transferências, respostas antecipadas, **escritas tardias** (o jogo mudou a palavra depois de uma resposta antecipada: esse jogo quebra a regra de uma escrita por transferência e precisa de olhar), tempo esperando, esperas esgotadas, ressincronizações e se está seguindo o pai.

**O banco de testes do PC** (`tools/gba-link-harness`, README lá) imita um console: atraso de rede (`LINKHOST_LAT_US`), tempo ocupado por quadro, quadros fora de fase, uma pausa, ritmo de 60 Hz com vsync, e mostra a velocidade e o `link-want` de cada lado.

### Modo normal e modo de um cartucho só (tarefa 10.5, 2026-12-21, no PC)

**Quem usa cada modo.** Um GBA sozinho no banco (`linkhost` com a porta 0), com uma sonda no registrador serial, rodou os ~370 jogos de GBA da pasta do usuário por 2.400 quadros cada, apertando Start e A. Nenhum usa o modo normal entre dois GBAs nesse trecho: o modo normal aparece só como sonda do adaptador sem fio (32 bits, relógio interno) e do Game Boy Player (32 bits, escravo); os jogos com o adaptador ou o Game Boy Player na lista do core nem passam pelo cabo. O modo normal entre dois GBAs é raro (troca de dados de alguns jogos, periféricos); sem um jogo do usuário que o use, a prova é um programa de teste próprio (`tools/gba-link-harness/normal-test.c`). O modo de um cartucho só (*multiboot*, sempre no modo multijogador) é o de vários jogos de corrida, de festa e de quebra-cabeça; a prova é o jogo de corrida de karts.

**Modo normal (patch `0005`).** Dois GBAs; quem dá o relógio é o jogo (relógio interno), não o papel na partida, e o outro é o escravo armado (relógio externo, bit de início ligado). Mensagens novas do `LNK2`:

| Mensagem | De, para | Conteúdo |
|---|---|---|
| `NSTATE` | cada lado, o outro | pronto (escravo armado) ou não, o SO e o dado, no relógio do pai |
| `NXFER` | pai, filho | o pai dá o relógio: início, duração, o dado do pai e se ele já tem o dado do filho |
| `NREPLY` | filho, pai | o dado do filho, se ele estava pronto (só quando o pai não o viu pronto antes) |
| `NDONE` | pai, filho | a troca aconteceu (idem) |
| `NCXFER` | filho, pai | o filho deu o relógio: o dado dele e se o pai estava pronto naquele relógio |

O filho aplica os estados do pai ao chegar no relógio deles; o pai aplica os do filho na hora (o filho está atrás, então já são passado). Assim o SI de cada lado mostra o SO do outro no tempo emulado dele, e um mestre que espera o SI baixo antes de começar (o procedimento do GBATEK) só começa com o outro pronto. O dado de um escravo armado não muda até chegar um relógio, então o mestre que viu o outro pronto pega o dado dele **sem ida e volta**: o filho completa ao chegar no relógio do início, e o pai completa quando o `NCXFER` chega. Um mestre que começa sem olhar o SI espera o outro (até 50 ms) ou recebe `FFFFFFFF`. Depois de uma troca o SO fica alto até o jogo armar de novo (o GBATEK deixa em aberto se o hardware faz isso sozinho; assim o mestre nunca pega um escravo que ainda não preparou o dado seguinte). O dado de 8 bits é o `SIODATA8` em `0x400012A`, o mesmo registrador do `SIOMLT_SEND`. O modo normal conta como cabo em uso por ~3 s depois de o jogo começar uma transferência: o pai conta o relógio, o filho o segue, o `link-want` existe e o log diz `link: player N entered normal mode` e `left normal mode`.

**Modo de um cartucho só (patches `0004` e `0006`).** Aberto sem conteúdo (`RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME`), o core roda um GBA sem cartucho: a área do cartucho lê vazia, a BIOS real liga, não acha jogo e espera um programa pelo cabo, alternando entre o modo normal e o multijogador, como um GBA ligado sem cartucho. A BIOS livre embutida no `gpsp` não tem *multiboot*: sem o `gba_bios.bin` o core recusa com uma mensagem. No log: `link: no cartridge, the BIOS waits for a program over the cable`. O envio só passou depois do patch `0004` (a palavra do filho na vaga dele, acima).

**Provas no banco** (core do PC sem recompilador, os seis patches):

| Prova | Resultado |
|---|---|
| programa de teste, modo normal, 32 e 8 bits, cada lado dando o relógio (4 fases de 240 trocas) | as 960 trocas certas nos dois lados, rápido e em condições de console; no rápido, nenhuma espera do pai |
| jogo de corrida de karts no modo de um cartucho só, o outro lado sem cartucho | a BIOS do outro recebe o programa, o jogo dele mostra a escolha de pista e a corrida começa nos dois |
| regressão: corrida de karts, aventura de quatro, aventura cooperativa (rosa) e corrida futurista, todos no modo de vários cartuchos | as mesmas telas de antes (escolha de personagem, escolha de fase, fase, corrida), nenhuma espera esgotada |

**O custo.** No modo normal com o mestre esperando o SI a cada troca, cada troca espera o estado do outro chegar: em condições de console (0,5 ms de ida, quadros fora de fase em 8 ms, CPU mais lenta) foram ~30 a 60 trocas por segundo, cerca de uma por quadro, sem queda de quadros (59,73 quadros/s nos dois). Um jogo que troca 1 KB em palavras de 32 bits leva uns 5 s. No modo de um cartucho só, o jogo de karts manda ~8 mil transferências pela BIOS até o programa rodar, ~69 mil a mais pelo próprio programa e ~13 mil ao escolher a pista, uma ida e volta cada. Em condições de console (as mesmas acima) as idas e voltas dessas rajadas ficaram em ~1,25 ms, e o envio todo levou **~2 min** até a escolha de pista; depois, ~9 transferências por quadro nos menus (~30 quadros/s) e 1 por quadro depois de carregar a pista (~42 quadros/s: a ida e volta sobe a ~7 ms porque o lado sem cartucho responde no quadro seguinte dele; a corrida em si foi vista só no teste rápido). Nenhuma espera esgotada além de uma em cada mudança de fase.

**Para jogar nos consoles:** o sistema abre o console sem o jogo desde a tarefa 10.6 (P-150); ver "Entrar sem o jogo (P-150)", logo abaixo.

### Entrar sem o jogo (P-150, tarefa 10.6, 2026-12-21)

O modo de um cartucho só do GBA de ponta a ponta: o console que tem o jogo convida, o outro entra **sem ter o jogo**, abre o `gpsp_lume` sem conteúdo, a BIOS real recebe o programa pelo cabo e os dois jogam.

**Catálogo.** O `gpsp_lume` tem, depois do `cable`, o modo `single-pak`: `netpacket`, até 4, `same = ["core_version"]`, `content = "host"` (só quem hospeda tem o jogo) e `bios = ["gba_bios.bin"]` (o que o console sem o jogo precisa na pasta `bios`). Regras dos campos em `docs/CATALOG.md`. A oferta de todo jogo de GBA leva os dois modos, `cable` primeiro: com o jogo nos dois lados a partida é sempre `cable`, como antes.

**Sessão (`lume-link`).** O console sem o jogo aceita com `no_game` (seção "Mensagens da sessão"): o código e o título do convite, a versão do core dele e só os modos `content = "host"` que o catálogo dele tem para o sistema e o core do convite (`linkmatch::no_game_offer`). O centro escolhe o modo como sempre (o primeiro do convite que todos têm); um console sem o jogo só cabe num modo `host`, e esse modo exige o jogo em quem convidou, que hospeda (`compat::choose`). Quem hospeda: o centro que convidou; o membro que chamou com o jogo aberto (5.3, com `port`); ou, mensagem nova, o membro que convidou pelo launcher, a quem o centro manda `host` (ele abre o servidor e responde `serving`). Provas de duas e de três instâncias em `lume/lume-link/tests/session.rs`.

**Launcher.** No convite de um jogo cujo modo aceita um console sem o jogo (o launcher não sabe se o jogo do outro tem o modo de um cartucho só; o convite só diz o modo do core): sem jogo desse core aqui, Aceitar vai direto à pergunta "Entrar sem o jogo?"; com outros jogos de GBA, eles vêm primeiro em "Com qual jogo?" e "Entrar sem o jogo" fica antes de Recusar. A pergunta diz o que fazer no outro console ("No {c}, abra {g} no modo de um cartucho só. O jogo vem pelo cabo em uns 2 minutos."), afirmativa em cima e foco em Recusar. Confirmado: confere a BIOS (sem ela, o aviso "Falta a BIOS do GBA" e o convite recusado), manda o aceite com `no_game`, diz `ready` sem cópia de save e, no início da partida, grava o pedido de abertura sem conteúdo (`launch::no_game`: `system=gba`, `core=gpsp_lume`, `path=` vazio, `link=member <servidor> single-pak`, o argv do runner sem a ROM). O mesmo vale para o convite feito pelo menu do Fn (5.3): o jogo aberto oferece os dois modos e hospeda no lugar. Telas no protótipo (`?tela=link-sem-jogo`, `-lista`, `-espera`, `-bios`), **implementadas antes da aprovação do usuário** e marcadas para a revisão dele (`revisao.html`, grupo "P-150"; régua em `docs/lume-launcher/design-das-telas.md`).

**`lume-run`.** Um pedido com `link=` e sem `path` num modo `content = "host"`, este console membro (`linkrun::no_game_plan`): o RetroArch abre com `-L <core>` e nada depois, com os argumentos de cliente (`--connect <servidor> --port 55435`), as regras da partida (D8: menu sem pausa, sem Carregar estado nem Reiniciar) e as configurações do netplay de toda partida. Os saves e os estados desse console vão para `$XDG_RUNTIME_DIR/lume/single-pak` (em RAM: `savefile_directory` e `savestate_directory` só desta execução, sem estado automático) e somem com o jogo: o programa que a BIOS recebeu não tem cartucho onde gravar, e o RetroArch dá ao save de um core sem conteúdo o nome do core, que não deve ficar no cartão. **Sem a BIOS** (`/storage/bios/gba_bios.bin`): nada abre, o `lume-run` manda `end` com `start_failed` (o outro console é avisado) e deixa `link-notice` (`no_bios`) para o launcher, que mostra o aviso ao voltar. Um host nunca abre sem o jogo.

**Modo desempenho (regra do usuário, 2026-12-21).** O envio do programa são ~90 mil transferências, uma ida e volta cada: os dois consoles ficam no modo desempenho (`match on` ao serviço de energia, regra 2 da 5.7) **desde a abertura do jogo**, não só quando a partida começa: o console sem o jogo assim que o core abre, e o que hospeda assim que o jogo dele abre como servidor (fase `starting`). Um jogo que o launcher abre como partida (`link=`) já pede o modo desempenho na abertura; os testes `a_console_without_the_game_opens_the_core_alone_connects_and_runs_in_the_performance_mode` e `the_host_of_a_single_pak_start_serves_and_runs_in_the_performance_mode_from_its_launch` (`lume/lume-run/tests/run.rs`) conferem. No convite feito pelo menu do Fn, o host já está com o jogo aberto e entra no modo desempenho quando a partida começa (5.7).

**RetroArch 1.22.2: sem patch.** Conferido em `network/netplay/netplay_frontend.c` (`netplay_handshake_info`, `netplay_handshake_pre_info`): o cliente manda o CRC do conteúdo (`content_get_crc()`, 0 sem conteúdo) e quem recebe só compara se o próprio CRC não é 0, e um CRC diferente só gera um aviso (`MSG_CONTENT_NETPACKET_CRC32S_DIFFER` no modo `netpacket`), sem recusar; o nome do core tem de ser igual (é o mesmo `gpsp_lume`), a versão diferente só avisa, e o SRAM não é conferido no modo `netpacket`. O core sem conteúdo (`RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME`) passa pelo mesmo `content_load`, e o `CMD_EVENT_NETPLAY_INIT` do fim do carregamento (`runloop.c`, `event_init_content`) liga o cliente do `--connect`.

**Prova nos consoles (a fazer).** Depende do pacote do `gpsp_lume` com os patches `0004` a `0006` e do `lume-launcher` desta tarefa na imagem, e da BIOS no cartão do console sem o jogo:

1. Copiar `gba_bios.bin` para a pasta `bios` do cartão do console que **não** tem o jogo (só o dele precisa).
2. Os dois consoles no cabo, em sessão (o launcher mostra o outro console).
3. No console com o jogo de corrida de karts: menu do jogo, "Jogar com outro console".
4. No outro console: Aceitar; se ele tiver outros jogos de GBA, escolher "Entrar sem o jogo" na lista; na pergunta, subir para "Entrar sem o jogo" e apertar A.
5. No console com o jogo, quando ele abrir: entrar no modo de um cartucho só do jogo (o menu de vários jogadores, "um cartucho") e iniciar o envio.
6. Esperar o envio (~2 min em condições de console; o log do frontend mostra `link: no cartridge, the BIOS waits for a program over the cable` no console sem o jogo e as linhas `round trip` nos dois), e jogar até a corrida nos dois.
7. Conferir no log do `lume-run` dos dois: `match on` logo depois da abertura; no console sem o jogo, `link: no copy of the game here: the core opens with no content`. Ao fechar, nada em `/storage/saves` com o nome do core.
8. Repetir pelo menu do Fn: com o jogo aberto no console que o tem, "Chamar outro console"; o outro entra sem o jogo como no passo 4.
9. Sem a BIOS: tirar o `gba_bios.bin` e convidar de novo: o aviso "Falta a BIOS do GBA" e nenhum jogo aberto; o console que convidou vê a recusa.

A saída B (dois GBAs em cada console) foi medida com o `mgba_splitscreen` no GA36: 54 a 56 de 59,73 quadros/s ainda nos menus, com um núcleo cheio. Ficou de fora.

**Para testar (GBA):** `tests/device/link_match.py --core <pasta>` monta em RAM um core em teste (`<pasta>/<arch>/gpsp_libretro.so`) por cima dos dois cores de GBA do console. Os consoles suspendem por falta de uso: durante uma prova longa, `idle after=0` no `power.conf` do cartão e `reload` em `/run/lume/power/cmd`, desfeitos no fim.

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

### Ligação automática do GB e do GBC (8.3)

Pedido do usuário (2026-12-21): o GB e o GBC se ligam sozinhos pelo cabo C-C direto, como o GBA (5.5, 5.7). Código e testes de 2026-12-21, só no PC; a prova nos consoles está pendente (8.3).

**Pedido de cabo (`link-want`, patch `0002` do `gambatte`).** O mesmo contrato do `gpsp`: enquanto o jogo usa a porta serial, o core grava o pid do processo e um fim de linha em `$XDG_RUNTIME_DIR/lume/link-want` (sem a variável, `/run/user/<uid>/lume/link-want`; a pasta é criada se faltar). "Usar a porta" é escrever no registrador SC com o bit 7 ligado (começar uma transferência no relógio interno, ou armar uma no relógio externo) ou deixar uma armada no relógio externo: é o que o jogo faz na sala de ligação. O arquivo sai quando o jogo fica ~3 s (180 quadros) sem usar a porta, ao descarregar o jogo e ao desligar o core. A conferência é uma vez por quadro, no fim do quadro, uma operação de arquivo por mudança. No log: `[Gambatte] link: the game wants the cable, wrote <arquivo>` e `[Gambatte] link: the game no longer wants the cable, removed <arquivo>`. Um jogo que deixasse a porta armada fora da sala de ligação manteria a sondagem do R36S (pouca energia, ver 5.5); a prova no aparelho diz se algum jogo faz isso.

**A escolha: o cabo ligado com o jogo aberto, sem reabrir.** As opções do core (`gambatte_gb_link_mode`, porta, endereço) só entram quando o jogo abre, e a interface de comandos do RetroArch não escreve opções; reabrir o jogo pelo save state, como no caminho de reserva do GBA, perde alguns segundos e mexe no slot do usuário. Então o patch `0002` lê um arquivo pequeno do sistema, `$XDG_RUNTIME_DIR/lume/link-cable`, com uma linha `server <ip> <porta>` ou `client <ip> <porta>`, e liga esse cabo no jogo que roda (o mesmo código do cabo da 8.1, `NetSerial::start`). Para ficar barato, o core só lê o arquivo quando o `link-want` aparece e depois uma vez por segundo enquanto o `link-want` existe ou um cabo do arquivo está de pé; fora da sala de ligação, nenhuma leitura. Enquanto esse cabo está de pé ele vale mais que as opções do core; o arquivo apagado (ou uma linha inválida, dita uma vez no log) tira o cabo e volta ao das opções (nenhum, ou o de uma partida aberta pelo launcher). No log: `the system set the cable as the server|client, server <ip> port <porta>` e `the system took the cable away (no valid <arquivo>)`, além das linhas do cabo (`listening on`, `connected ...`).

**A partida começa sozinha**, pelo mesmo caminho da 5.5 (sondagem do R36S, sessão, `invite` com `auto`), com a oferta do modo `cable` do `gambatte_lume` (sem as configurações de netplay de espera):

1. Os dois `lume-run` copiam o save e mandam `ready`.
2. O centro grava `link-cable` com `server <endereço dele na ligação> 56400` (o endereço vem do `start` com porta 0 do `lume-link`; a porta é a da opção `..._port` do modo, 56400) e manda `serving` com a porta 56400. O core escuta só nesse endereço (D11).
3. Na fase `match`, o membro grava `client <ip do centro> 56400`; o core dele conecta (nova tentativa a cada segundo). Nenhum `NETPLAY_*`, nenhum save state, nenhuma reabertura; os dois mostram "Ligado ao ..." e seguem a partida como o host do GBA (aviso da queda e do fim, `end` ao fechar, modo desempenho, regras D8).
4. O fim da partida (queda, o outro saiu) ou do jogo apaga `link-cable`, e o core tira o cabo em até 1 s. Um `link-cable` deixado por um jogo anterior é apagado antes de cada jogo.

Os jogos podem estar fora da sala de ligação quando a partida começa: o core do membro só lê `link-cable` quando o jogo dele entra na sala, e conecta nessa hora.

**Testes (2026-12-21, sem aparelho).** O banco `tools/gb-link-harness` (README lá) roda o core do PC com os dois patches e uma ROM mínima feita por ele: `link-want` com o pid ao armar uma transferência; `link-cable` de servidor sobe o cabo no jogo aberto e o lado armado responde a uma transferência; apagar o arquivo derruba o cabo; `link-cable` de cliente conecta; linha inválida tira o cabo; descarregar apaga o `link-want`; uma transferência no relógio interno grava o `link-want`, que sai ~3 s depois; sem `link-want`, o `link-cable` não é lido. Todos passaram. `lume-run` (`linkrun` e `tests/run.rs`): a oferta e o modo do `gambatte_lume` do catálogo da imagem; a linha do arquivo; o centro sem configurações de netplay, `link-auto` pelo `link-want`, `ready` e `serving` 56400 com `server <ip> 56400`, aviso, `match on`, o arquivo apagado na queda e no fim do jogo, `end` ao fechar; o membro só com `ready`, `client <ip do centro> 56400` no início da partida, nenhum comando do RetroArch nem reabertura, o slot do usuário intacto, o arquivo apagado quando o centro encerra, e um arquivo velho apagado antes do jogo.

## Multijogador por netplay (sistemas de dois controles)

Estes sistemas não têm cabo link: o multijogador deles é com dois controles no mesmo console. Entre dois consoles, é o netplay comum do RetroArch 1.22.2, por **sincronização de entrada** (`NETPLAY_MODUS_INPUT_FRAME_SYNC` em `network/netplay/netplay_frontend.c`): os dois consoles rodam o mesmo jogo, e cada um manda só os botões do seu jogador a cada quadro. Quando a entrada do outro ainda não chegou, o RetroArch segue com a anterior e, ao recebê-la diferente, volta ao estado guardado daquele quadro e refaz os quadros até o atual (*rollback*). No catálogo é o modo `pads` (`how = "input"`, 2 consoles) do core padrão de cada sistema de dois controles (nos tabuleiros de arcade, do FinalBurn Neo, uma das alternativas); a tabela abaixo diz quais sistemas, com que core e por quê. Formato em `docs/CATALOG.md`.

### Sistemas (2026-12-21)

Valores lidos nas fontes, não medidos: o `savestate_features` do `.info` do `libretro-core-info` 1.22.2 (os builds `_lume` copiam o do upstream), os avisos de estado (`RETRO_SERIALIZATION_QUIRK_*`) e o código de save state de cada core no commit fixado no `aports/`. O atraso é o ponto de partida (`netplay_input_latency_frames_min` e `_range` do modo); a prova no aparelho (11.6) confirma ou ajusta.

| Sistema | Core | `.info` | Avisos do core | Entre GA36 e R36S | Atraso (mín. + faixa) | Situação |
|---|---|---|---|---|---|---|
| NES | `fceumm_lume` (o `nestopia` saiu da imagem em 2026-12-21: um core por sistema) | deterministic | nenhum | sim | 1 + 2 | modo `pads` (11.1) |
| SNES | `snes9x2005_plus_lume` | deterministic | nenhum (mas o tamanho do estado muda entre 32 e 64 bits) | sim, com os patches 0001 e 0002 dos builds `_lume` (11.9; prova no aparelho pendente) | 1 + 2 | modo `pads` (11.1) |
| Master System, Mega Drive, SG-1000, Sega CD | `genesis_plus_gx_lume` | deterministic | nenhum com o patch 0001 dos builds `_lume` (o upstream avisa `PLATFORM_DEPENDENT`) | sim, com o patch (11.7; prova no aparelho na 11.8) | 1 + 2 | modo `pads`; no Sega CD **pausado** (`paused`, P-153: o centro fica abaixo da velocidade cheia) |
| 32X | `picodrive_lume` | deterministic | nenhum | sim (11.6, 2026-12-23) | 1 + 2 | modo `pads`; voltou na 11.12 (49,2 de 50 fps) |
| TurboGrafx-16 e -CD | `mednafen_pce_fast` | deterministic | nenhum | sim | 1 + 2 | modo `pads` |
| Atari 2600 | `stella_lume` | deterministic | nenhum | sim | 1 + 2 | modo `pads` |
| PlayStation | `pcsx_rearmed_lume` | deterministic | nenhum | sim | 2 + 2 | modo `pads`, com o patch 0002 do core; **pausado** (`paused`, P-153: o centro a ~50 fps e o GA36 sem memória como centro) |
| Arcade, CPS-1, CPS-2, CPS-3, Neo Geo | `fbneo`, `fbneo_pgo_lume` | deterministic | `ENDIAN_DEPENDENT` (os dois são little-endian) | sim | 2 + 2 | modo `pads` (alternativa; o CPS-3 só nele) |
| Arcade, CPS-1, CPS-2, Neo Geo | `fbalpha2012_lume` (o padrão) | deterministic (com os patches 0001–0007, 11.10) | nenhum | sim, estado igual byte a byte nos dois | 1 + 2 | modo `pads` (11.10) |
| Arcade | `mame2003_plus`, `mame2003_plus_pgo_lume` | basic | nenhum | — | — | **fora**: o RetroArch recusa |
| Game Gear | `genesis_plus_gx_lume` | — | — | — | — | **fora**: um controle só (o cabo Gear-to-Gear não é emulado pelo core) |

**Escolha de core por jogo (11.10).** Quando o jogador escolheu para um jogo um core que não faz partida (por exemplo o `mame2003_plus` numa placa, mais rápido no GA36), a partida abre o jogo no core do sistema nos dois consoles; a escolha continua valendo para o jogo sozinho e o cartão não muda (`link_effective` no lume-ui).
| Doom | `prboom_lto_lume` | basic | — | — | — | **fora**: o core tem um jogador; o multijogador do Doom é o jogo em rede dele mesmo, não dois controles |
| GB, GBC, GBA | — | — | — | — | — | cabo link (seções acima, 7.x e 8.x) |
| N64, PSP | — | — | — | — | — | outro estudo |

**Genesis Plus GX entre 32 e 64 bits.** O core avisa `RETRO_SERIALIZATION_QUIRK_PLATFORM_DEPENDENT` em `retro_init` (`libretro/libretro.c`), e com razão: o save state copia estruturas inteiras com ponteiros dentro, `Z80_Regs` (`daisy`, `irq_callback`, `core/z80/z80.h`) e o `YM2612` (`FM_SLOT.DT`, `FM_CH.connect1` a `connect4` e `mem_connect`, `core/sound/ym2612.c`). Num ARM de 32 bits o ponteiro tem 4 bytes e no de 64, 8 com alinhamento de 8, então o estado do GA36 e o do R36S têm tamanhos e posições diferentes. O RetroArch recusa a conexão entre os dois ("This core does not support netplay between different platforms"), e até a 11.7 o modo levava `arch` em `same`.

**O patch da 11.7** (`aports/_lume_patches/libretro-genesis-plus-gx/0001-state-one-save-state-layout-on-32-and-64-bit.patch`, só nos builds `_lume` e `-lto-lume`; decisão do usuário de 2026-12-21: com leitor do formato antigo). Cada ponteiro dessas estruturas, e também o `patchrom` do OPLL Nuked (`opll_t`, `core/sound/opll.h`, gravado quando a opção do YM2413 é "nuked"), ganha um campo de 8 bytes alinhado em 8 em todo build (`LUME_PTR_SLOT`, `core/lume_ptr_slot.h`): é o formato do build de 64 bits, que fica como era. A gravação zera os campos; a leitura mantém os ponteiros do processo (`daisy` e `irq_callback` do Z80, `patchrom`) ou os refaz como antes (`DT` pelos índices e `setup_connection`). Os tamanhos ficam presos por `_Static_assert` (`Z80_Regs` 88 bytes, `YM2612` 3576, `opll_t` 392; os antigos de 32 bits 76, 3336 e 384, conferidos no build sem patch do armv7). O estado novo termina com a marca `LUME-PTR64-STATE` nos últimos 16 bytes do buffer de `STATE_SIZE` (0xfd000), depois dos dados de qualquer sistema. Um build de 32 bits que lê um estado sem a marca converte o formato antigo de 32 bits: os save states que o usuário já tem no GA36 continuam abrindo. Um build de 64 bits lê qualquer estado antigo como sempre, e o core sem patch do R36S lê o estado novo (a marca fica num trecho que ele não lê). Com o patch, o core não avisa mais `PLATFORM_DEPENDENT`, o modo perdeu o `arch` e o `package()` confere a marca na biblioteca. Um save state antigo do R36S não abre no GA36 (nem abria antes).

**Prova no PC (2026-12-21, sem os consoles).** O core com e sem o patch compilado para x86_64 e, sob a QEMU, para armv7 (as flags do GA36) e aarch64 (as do R36S), nos contêineres `lume-builder:3.25-*`, e o `tools/core-ab-harness/staterun.c` em cada um: estado no quadro 1200 (1500 no Sega CD; 240 com o OPLL Nuked, lento sob a QEMU) e 300 quadros depois (60 com o OPLL Nuked), com os botões fixos do `runner.c`, num jogo de Mega Drive, num de Master System (nas opções padrão, com o YM2413 do MAME, e com o FM ligado no OPLL Nuked) e num de Sega CD dos jogos de teste do usuário.

- O estado do armv7, o do aarch64 e o do x86_64 no mesmo quadro têm **os mesmos bytes** (0 bytes diferentes), e os 300 quadros seguintes dão as mesmas imagens, o mesmo som e o mesmo estado final nos três.
- O estado de cada um carregado em cada outro (armv7 no aarch64 e no x86_64, aarch64 e x86_64 no armv7) dá a mesma linha que carregado no próprio build: imagens, som e estado final iguais.
- **Formato antigo do GA36:** o estado do armv7 sem patch, carregado no armv7 com patch, dá as mesmas imagens e o mesmo som que no build sem patch, e o mesmo estado final que o estado novo carregado.
- **R36S sem mudança:** o estado do aarch64 sem patch e o do aarch64 com patch diferem só nos campos dos ponteiros (agora zerados) e na marca; o antigo abre no build com patch com o mesmo resultado do novo, e o novo (do R36S ou do GA36) abre no core sem patch com as mesmas imagens e o mesmo som. A exceção é o OPLL Nuked: o core sem patch do aarch64 cai (falha de segmentação) ao carregar qualquer estado com ele, até o que ele mesmo gravou, porque lê o ponteiro `patchrom` de outro processo; o core com patch carrega esses estados (o antigo também), por manter o ponteiro do processo. É um defeito do upstream que o patch corrige, não uma mudança de formato.
- O som e 3 bytes do estado (o tempo do som) depois de carregar não repetem os da gravação contínua, nem no core sem patch: o Genesis Plus GX recomeça o som ao carregar. Por isso a prova compara carga com carga. As tabelas de som (`sin`, `pow`) saíram iguais nas três arquiteturas: o som e o estado final bateram também.

A prova nos consoles (o par GA36 e R36S pelo proxy do PC, como a 11.2) é a 11.8.

**Snes9x 2005 entre 32 e 64 bits (11.9).** Achado da primeira rodada da suíte (9.7): na partida de SNES o GA36 (cliente) registra `[Netplay] Netplay savestate loading failed: Prepare for desync!` sem parar, e o R36S (host) reenvia o estado (MB de tráfego). O core não avisa `PLATFORM_DEPENDENT`, então o RetroArch aceita a conexão; o defeito aparece depois. O `retro_serialize` copia `SCPUState`, `SICPU` e `SSA1` byte a byte (`libretro.c`), e essas estruturas têm ponteiros (`CPU.PC`, `PCBase`, `WaitAddress`, os opcodes, os 8.192 ponteiros dos mapas do SA-1) e campos `long` (`CPU.Cycles`, `NextEvent`, ...), de 4 bytes no armv7 e 8 no aarch64. Medido nos dois builds: `retro_serialize_size` = **531.676 bytes no armv7 e 564.544 no aarch64** (`SCPUState` 80 e 128, `SICPU` 52 e 64, `SSA1` 32.872 e 65.680; o resto é igual, `time_t` tem 8 bytes nos dois no musl). O host manda o estado do tamanho dele, o RetroArch do cliente aumenta o buffer para esse tamanho (`netplay_frontend.c`, `NETPLAY_CMD_LOAD_SAVESTATE`) e chama `retro_unserialize` com ele, e o core recusa porque o tamanho não é o seu (`size != retro_serialize_size()`). Não é versão do core nem configuração do RetroArch: o mesmo commit (`a79dfe9`) nos dois.

**O patch 0001 da 11.9** (`aports/_lume_patches/libretro-snes9x2005-plus/0001-state-one-save-state-layout-on-32-and-64-bit.patch`, só em `libretro.c`, levado pelo `lume cores-lume` ao `_lume` e ao `-lto-lume`, com a marca `LUME-PTR64-STATE` conferida no `package()`). As estruturas da memória não mudam (nada no caminho quente do emulador); muda só o que vai para o estado:

- O estado tem sempre o formato do build de 64 bits: `lume_w_cpu`, `lume_w_icpu` e `lume_w_sa1`, cópias das três estruturas com cada ponteiro e cada `long` num campo de 8 bytes alinhado em 8. Os tamanhos ficam presos por `_Static_assert` em todo build (128, 64 e 65.680), e no build de 64 bits cada campo é conferido contra a estrutura real (`offsetof`), então um save state antigo do R36S tem o mesmo formato.
- Nenhum valor de ponteiro vai para o estado. A leitura refaz `PC`, `PCBase` e as tabelas de opcodes como antes (`S9xSetPCBase`, `S9xFixCycles`). `CPU.WaitAddress` e `CPU.PCAtOpcodeStart`, que o laço de espera da CPU compara com o `PC`, vão como o endereço SNES a que apontam (procurado primeiro no banco do `PC`, depois em cada bloco do mapa) e são achados de novo na leitura, depois do mapa de memória do estado no lugar.
- Do SA-1, só os campos que a leitura usa (a leitura do upstream já ignorava os outros, que só faziam dois jogos iguais terem estados diferentes); os bytes do bloco do APU que o APU não escreve ficam zerados.
- `ICPU.UNUSED1` e `ICPU.S9xOpcodes` (16 bytes) levam a marca `LUME-PTR64-STATE`. Um estado com a marca guarda o evento da CPU que estava pendente: o upstream chamava `S9xReschedule` ao carregar, que pula para o evento seguinte (ele é feito para depois de tratar um evento) e perdia um HBlank, então um jogo carregado se afastava do que continuou rodando (medido: `WhichEvent` 0 virava 1 e `NextEvent` 1027 virava 1368; 300 quadros depois o `CPU.WaitCounter` diferia). No netplay isso é dessincronia na conferência do CRC (`netplay_check_frames`).
- Estados antigos: um build de 64 bits lê os seus (mesmo formato, sem a marca: os dois ponteiros do laço de espera caem para nulo e a leitura reagenda como antes); um build de 32 bits ainda lê um estado do tamanho antigo de 32 bits pelo caminho do upstream. Um save state antigo do R36S não abre no GA36 (nem abria antes).

**O patch 0002 da 11.9: a emulação também diferia.** A prova do 0001 achou um segundo defeito, fora do estado: o mesmo jogo, com os mesmos botões, sai diferente no armv7 e no aarch64 (no jogo #2, no quadro 1200: 147 bytes do APU, 4 da RAM e o `PC`, `Cycles` e os ponteiros do laço de espera da CPU; as imagens ainda iguais, o som não). Mesmo com o estado igual, o netplay entre os dois consoles se afastaria. A causa é a conta do tempo do SPC700 (`S9X_APU_GET_CLOCK` em `source/apu_blargg.c`): `ratio_numerator` (`uint32_t`) vezes `CPU.Cycles - reference_time` (`long`). No aarch64 o produto é `long` de 64 bits com sinal; no armv7, `unsigned long` de 32 bits, que dá a volta (acima de 2^32, ou abaixo de zero quando o tempo da CPU fica antes do de referência), e o APU roda até outro tempo. O patch `0002-apu-spc700-time-in-64-bit-arithmetic-on-every-build.patch` faz a conta em 64 bits em todo build, igual ao que o build de 64 bits já fazia (nada muda no R36S), com a divisão de 32 bits quando o valor cabe em 32 bits, o caso comum (no Cortex-A7, sem a divisão de 64 bits da biblioteca a cada leitura de porta do APU). Com ele, o armv7 sai igual ao aarch64 e ao x86_64.

**Prova no PC (2026-12-21, sem os consoles).** O core com e sem o patch compilado para x86_64 e, sob a QEMU, para armv7 (as flags do GA36, NEON conferido) e aarch64 (as do R36S), nos contêineres `lume-builder:3.25-*`, e o `tools/core-ab-harness/staterun.c` em cada um: estado no quadro 1200 e 300 quadros depois, com os botões fixos, nos três jogos livres de `var/roms_default/snes` (homebrew, citados pela posição).

- **Antes (cores sem patch):** o estado tem 531.676 bytes no armv7 e 564.544 no aarch64, e cada um recusa o do outro (`retro_unserialize` falso). E a emulação já se afasta (o defeito do 0002): no jogo #2 o estado do armv7 no quadro 1200 já difere do aarch64 em 155 bytes (APU, RAM, CPU; medido com o 0001 só), e nos 300 quadros seguintes o armv7 e o aarch64 diferem no som no #2 e na imagem e no som no #3; o #1 ainda sai igual.
- **Com os patches 0001 e 0002:** `retro_serialize_size` = 564.544 nas três arquiteturas; o estado do armv7, o do aarch64 e o do x86_64 no mesmo quadro têm **os mesmos bytes** (0 bytes diferentes nos três jogos), e os 300 quadros seguintes dão as mesmas imagens, o mesmo som e o mesmo estado final.
- O estado de cada arquitetura carregado em cada outra (9 combinações por jogo) dá as mesmas imagens e o mesmo estado final, **byte a byte igual ao da gravação contínua** (0 bytes diferentes): o jogo carregado segue como o que continuou rodando, que é o que o netplay confere. O som depois de carregar não repete o da gravação contínua, mas é o mesmo em toda carga e também no core sem patch (o buffer de saída do som fica fora do estado).
- **Formato antigo do GA36:** o estado do armv7 sem patch (531.676 bytes), carregado no armv7 com patch, dá as mesmas imagens e o mesmo som que no core sem patch.
- **R36S:** o estado antigo do aarch64 abre no build com patch com as mesmas imagens e o mesmo som; o estado novo abre no core sem patch do aarch64, também igual.
- O `staterun` agora passa o estado no tamanho do arquivo, como o RetroArch; antes cortava o arquivo no tamanho do core, e um estado do aarch64 cortado no armv7 sem patch travava ou caía.

A prova nos consoles (o par GA36 e R36S pela suíte 9.7 ou pelo `link_match.py`, como a 11.2) é a parte aberta da 11.9: a sessão principal faz o pacote `libretro-snes9x2005-plus-lume` nas duas arquiteturas e roda a suíte de novo.

**PicoDrive entre 32 e 64 bits.** O core não avisa nada, e o estado tem formato próprio que um core de 68000 lê do outro. Mas o build de armv7 usa os núcleos em assembly ARM (Cyclone no 68000, DrZ80 no Z80, o YM2612 em assembly) e o de aarch64 os em C (FAME, CZ80): dois emuladores de CPU diferentes, cuja contagem de ciclos não tem garantia de ser igual. Por isso o modo do 32X levou `arch` até a prova no par misto (11.6): em 2026-12-23, 5 minutos a 49,8 de 50 quadros/s, no máximo 26 bytes diferentes de 679.240, sem ninguém nos controles, e o usuário decidiu liberar entre o GA36 e o R36S.

**PlayStation: o patch 0002.** O `pcsx_rearmed` liga, no padrão `auto` de uma CPU de vários núcleos, uma thread que compila os blocos do dynarec; enquanto ela compila, o bloco roda no interpretador (`ari64_execute_threaded_slow`), que conta ciclos de outro jeito. Os ciclos de um quadro passam a depender do tempo da thread: os dois consoles se afastam e um quadro refeito sai diferente do original. O patch `aports/libretro-pcsx-rearmed/0002-netplay-dynarec-thread-off.patch` (os builds `_lume` o copiam) desliga a thread quando o RetroArch diz que a sessão é de netplay (`RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT` = `ROLLBACK_NETPLAY`, perguntado em cada `retro_serialize`), como a opção "disabled", até o fim da sessão; fora do netplay nada muda. O resto do estado é portátil: a estrutura `psxRegisters` é gravada só até antes dos ponteiros (`offsetof(psxRegisters, gteBusyCycle)`). O GTE do armv7 usa rotinas NEON e ARM e o do aarch64 as suas: as duas seguem o GTE em C bit a bit (o dynarec as confere com `DRC_DBG`), a confirmar na prova.

**Arcade no FinalBurn Neo.** O padrão dos tabuleiros, o FB Alpha 2012, tem `savestate_features = "serialized"` no `.info`, abaixo do `deterministic` que o netplay pede: o RetroArch recusa ("Core does not support netplay.") e o modo não existe nele. O MAME 2003-Plus tem `basic`, mesma recusa. O FinalBurn Neo, já no catálogo como alternativa de todos os tabuleiros (o arcade é o único sistema que mantém alternativos, decisão do usuário de 2026-12-21) e padrão do CPS-3, é `deterministic`, só avisa `ENDIAN_DEPENDENT` (os dois consoles são little-endian) e foi escrito para o netplay: grava o contexto do 68000 sem os ponteiros (`m68k_context_size_no_pointers`), não usa o Cyclone no ARM justamente para o estado valer entre plataformas (`retro_common.cpp`) e desliga as pontuações salvas (`hiscore`) quando o contexto é de netplay (`retro_memory.cpp`). Na partida o jogo abre no FinalBurn Neo nos dois consoles; o romset tem de ser o do FinalBurn Neo, não o do FB Alpha 0.2.97.29. O `fbneo_pgo_lume` só existe no armv7: com o R36S no `fbneo`, os dois são a mesma fonte e a mesma versão (o PGO não muda o resultado de nenhuma conta), mas a sessão (6.1) precisa aceitar os dois como o mesmo core.

**Por que o atraso maior no PlayStation e no arcade.** No netplay o RetroArch grava um save state a cada quadro e, quando a entrada do outro chega diferente, carrega um e refaz os quadros. No PlayStation o estado tem 4,25 MB (`retro_serialize_size` = 0x440000): só copiá-lo a cada quadro já é cerca de 255 MB/s, uma parte grande da memória do Cortex-A7 do GA36, que já roda o PlayStation perto do limite. No arcade, o CPS-2 e o Neo Geo são os sistemas mais pesados do GA36. Começar com 2 quadros (33 ms) de atraso faz o outro console quase sempre chegar a tempo, e a faixa de 2 deixa subir até 4 quadros (67 ms) quando refazer não cabe. O NES, o SNES, os Sega, o PC Engine e o Atari, mais leves, começam em 1 quadro, como no 11.1. Se a prova mostrar o GA36 abaixo da velocidade, o próximo passo é o mínimo 3; se sobrar folga, o mínimo 1.

**Jogadores:** quem hospeda (o centro) é o jogador 1. Quem conecta recebe a primeira porta livre do host, a 2. O controle do próprio console dirige a porta recebida: o RetroArch lê, para cada porta que o console recebeu, o primeiro controle local do mesmo tipo (`get_self_input_state`), e com `netplay_client_swap_input = "true"` (padrão) o cliente usa os botões configurados do jogador 1. Nada é remapeado, e `netplay_request_device_pN` fica desligado: um pedido de porta fixa só atrapalharia com três consoles.

**O que o core precisa:**

- **Save state determinístico.** O RetroArch recusa o netplay de entrada ("Core does not support netplay.") quando o `.info` do core declara `savestate_features` abaixo de `deterministic`, ou quando o core avisa que o estado é incompleto ou de uma sessão só (`RETRO_SERIALIZATION_QUIRK_INCOMPLETE`, `_SINGLE_SESSION`). Sem `.info`, vale determinístico (`core_info.c`). Os builds `_lume` copiam o `.info` do upstream, só com outro `corename` (`lume cores-lume`). Os valores de cada core estão na tabela acima; a prova no aparelho (11.2, 11.6) confere a mensagem no log.
- **Entre 32 e 64 bits.** O GA36 é ARM de 32 bits e o R36S de 64. Um core que avisa estado dependente da plataforma (`RETRO_SERIALIZATION_QUIRK_PLATFORM_DEPENDENT`) é recusado na conexão ("This core does not support netplay between different platforms"). Um core que não avisa pode ter o mesmo defeito escondido: a conexão abre e o cliente recusa o estado do host a cada envio (`Netplay savestate loading failed: Prepare for desync!`), como o Snes9x 2005 antes da 11.9. O `link_match.py` trata essas mensagens como falha. No catálogo, `arch` em `same` marca o modo que só vale entre consoles da mesma arquitetura (hoje nenhum: o Genesis Plus GX deixou de avisar com o patch da 11.7, e o PicoDrive do 32X passou na prova da 11.6).
- **Mesmo jogo e mesma versão do core** nos dois (`same = ["core_version", "game"]`): ao contrário do GBA, a troca entre jogos diferentes não existe aqui. As opções do core que mudam a emulação (região, *overclock*, limite de sprites) também têm de ser iguais; o netplay não as sincroniza.
- **O estado do host vence.** Na conexão o host manda o save state inteiro, e o cliente começa dele. Um core que guarda a SRAM no estado leva a do host para o cliente; ao fechar, o cliente pode gravar no próprio save o progresso da partida do host. A cópia do save antes da partida (D7, 6.2) cobre isso, e a prova confere o save do membro.

**Configurações só da partida** (as duas primeiras valem para toda partida, GBA incluído; as outras vêm da chave `retroarch` do modo no catálogo):

| Chave | Valor | Por quê |
|---|---|---|
| `netplay_public_announce` | `false` | o padrão anuncia a partida no lobby público da internet |
| `netplay_nat_traversal` | `false` | o padrão pede ao roteador uma porta aberta |
| `netplay_input_latency_frames_min` | `1` (`2` no PlayStation e no arcade) | atraso local mínimo, em quadros, para a entrada do outro chegar antes de ser preciso refazer quadros |
| `netplay_input_latency_frames_range` | `2` | deixa o RetroArch subir o atraso até 3 quadros (50 ms; 4 quadros, 67 ms, no PlayStation e no arcade) quando refazer não cabe no quadro |
| `netplay_check_frames` | `600` | a cada 600 quadros o host manda o CRC do estado; diferente, o cliente pede o estado inteiro (cada comparação vai ao log desde o patch 0029, `[Netplay] Lume check: ...`; antes, nada era registrado) |
| `netplay_client_swap_input` | `true` | o controle do cliente como o jogador dele, com os botões do jogador 1 |
| `run_ahead_enabled` | `false` | ligado, o RetroArch tira os quadros do *run ahead* do atraso mínimo do netplay (conta sem sinal) |
| `preemptive_frames_enable` | `false` | outro mecanismo de save state por quadro, que soma ao *rollback* |

**Por que o atraso pode subir:** o RetroArch mede quanto custa rodar um quadro e calcula quantos quadros caberiam num tempo de quadro, menos 2. Quando há mais quadros sem a entrada do outro do que isso, ele sobe o atraso, até o mínimo mais a faixa. Com mínimo 0 e faixa 0 (os padrões) ele nunca sobe, e cada entrada atrasada vira quadros refeitos. No Cortex-A7 do GA36 um quadro do SNES ou do Mega Drive já gasta boa parte dos 16,7 ms, então refazer mesmo um quadro derruba a velocidade. O host manda o seu mínimo e o seu máximo ao cliente, então valem os do host. Pelo cabo a ida e volta é de ~1 ms, e o atraso que sobra vem da fase entre os quadros dos dois consoles; 1 a 3 quadros é o ponto de partida, a medir na prova.

**Ainda a ver no aparelho:** o netplay mantém os dois consoles no mesmo quadro, então uma diferença pequena de taxa de quadros entre os dois painéis vira uma espera curta de vez em quando no mais rápido. Entre 32 e 64 bits, o estado pode ter bytes diferentes com a mesma emulação: aí o primeiro CRC já difere e o RetroArch desliga as conferências sem aviso, e só a tela dos dois mostra uma dessincronia. A pausa (D8) é `netplay_allow_pausing`, desligado por padrão e regra da 6.1 para todos os modos.

**Para testar:** `uv run python tests/device/link_match.py --system <sistema> --game <texto do nome do arquivo>`, o mesmo jogo nos dois, com os consoles no PC e o proxy aberto pelo próprio teste. Ele soma as configurações do modo às da sessão e falha se o log do netplay disser que o core não aceita netplay ou que houve dessincronia. Nos tabuleiros de arcade, `--use-core fbneo` põe em RAM o FinalBurn Neo do console (biblioteca e `.info`) por cima do FB Alpha 2012 só até o fim do teste, e usa as configurações do modo dele.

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

### Prova nos consoles (tarefas 12.3 a 12.6)

1. **12.3 Pacote** (CPU, `ARCH`): `lume pkg` do `libretro-parallel-n64-lume` nos dois consoles, e um jogo sozinho na mesma velocidade de antes.
2. **12.4 Determinismo entre GA36 e R36S** (GA36, R36S, sem o usuário): o `.so` do pacote nos dois pelo `link_match.py --core`, a mesma partida de 2 jogadores com o recompilador por 10 minutos; o log sem `desync`, o tempo do `SYNC` e os quadros mostrados duas vezes. Se divergir, repetir com `parallel-n64-cpucore = cached_interpreter` nos dois (mais lento) para separar o recompilador do resto.
3. **12.5 O usuário joga** (GA36, R36S, USUARIO): 5 minutos em cada sentido; a velocidade da dupla igual à do GA36 sozinho, que é o mais lento e dita o ritmo dos dois; o atraso de 2 quadros aceito.
4. **12.6 Catálogo:** o modo `pads` com `how = "netpacket"` e até 4 consoles no `parallel_n64_lume`, e o `link_match.py` lendo o log do *lockstep*.
5. **Três e quatro consoles:** pendência P-152.

## MSX e ColecoVision: a emulação é igual em 32 e 64 bits?

Estudo de 2026-12-26 (tarefa 5.1 da change `neogeo-pocket-core`, D7). Pergunta: o `bluemsx`, com os patches do projeto e as flags de CPU de cada console, emula **exatamente igual** no GA36 (armv7, Cortex-A7) e no R36S (aarch64, Cortex-A35)? Só assim uma partida pode mandar o estado uma vez e depois só os botões.

**Veredito: segue, com patch.** O core como estava **não** servia. Com o `0006-lume-same-state.patch` (pequeno, em `aports/libretro-bluemsx/`), as duas arquiteturas dão a mesma imagem, o mesmo som e o mesmo estado em todos os quadros, e o estado de uma continua na outra com a mesma máquina e o mesmo som (no máximo um quadro solto de imagem diferente, logo depois da carga). A prova é no PC, com a QEMU em modo usuário; nos consoles ela ainda não foi feita. O conteúdo do **disquete** não está no estado; a 5.2 o manda à parte (próxima seção).

### Método

`tests/bluemsx/equal_test.py` compila o core como o pacote `lto_lume` (as flags da distribuição, a CPU do console e LTO) nas imagens de build armv7, aarch64 e x86_64 (referência) e roda o mesmo programa de teste nas três:

```sh
.venv/bin/python tests/bluemsx/equal_test.py --tarball .cache/distfiles/libretro-bluemsx-<commit>.tar.gz
```

- **O programa** (`equal_test.c`) gera os próprios cartuchos e a própria BIOS, sem nenhum arquivo proprietário; os casos `cbios-*` usam a C-BIOS, que é livre. É um passeio ao acaso pelo hardware: VDP (registradores, VRAM, status, comandos, paleta, interrupções de linha e de quadro, sprites), PSG, SCC, FM, som de 1 bit, relógio, chip S1985, as duas portas de controle, teclado e a CPU; no ColecoVision, o SN76489 e os dois controles; no caso do disco, a controladora. Cada valor lido de volta entra na semente do sorteio: **um bit diferente muda tudo o que vem depois**.
- **Botões** fixos por número de quadro, diferentes para os dois jogadores.
- **`run`:** 3.000 quadros (os mesmos casos também com 13.000, porque o relógio da emulação tem 32 bits e dá a volta perto do quadro 12.000). A cada quadro, um hash da imagem e um do som; a cada 10, um do estado.
- **`cross`:** o estado do quadro 1.500 de cada arquitetura é carregado em cada uma, num processo que jogava outra coisa havia 5, 700, 1.501 ou 1.900 quadros, e os 1.500 quadros seguintes são comparados com os de quem nunca parou.
- **`checks`** (só x86_64): tirar o estado não muda nada; a memória alocada e as variáveis locais começam com lixo de valores diferentes; o jogo e a BIOS em outra pasta.

### Resultado

Quadros diferentes entre armv7 e aarch64 (a x86_64 deu o mesmo que a aarch64) e, na carga cruzada, contra quem nunca parou:

| Máquina (caso) | Antes: 3.000 quadros | Com o patch: 3.000 e 13.000 quadros | Antes: carga cruzada | Com o patch: carga cruzada |
|---|---|---|---|---|
| MSX (`msx`) | igual | igual | 4 quadros de som | igual |
| MSX, C-BIOS (`cbios-msx`) | igual | igual | 8 quadros de som | igual |
| MSX2 (`msx2`) | **diverge no quadro 839**: imagem 2.151, som 2.162, estado 217 de 300 | igual | diverge de vez (medido só na x86_64, 200 quadros) | máquina e som iguais; 1 imagem |
| MSX2, C-BIOS (`cbios-msx2`) | só o estado (300 de 300) | igual | diverge de vez | igual |
| MSX2+ (`msx2+`) | igual | igual | diverge de vez | máquina e som iguais; 1 imagem |
| MSX2+, C-BIOS (`cbios-msx2+`) | igual | igual | diverge de vez | máquina e som iguais; 1 imagem |
| ColecoVision (`coleco`) | igual | igual | igual, ou 1 imagem | igual, ou 1 imagem |
| MSX com disco (`msx-disk`) | igual | igual | diverge (discos diferentes) | igual, com o mesmo disco nos dois |

As colunas "Antes" são de uma versão anterior do programa, que ainda não exercitava o S1985.

A carga cruzada de 13.000 quadros (6.500 depois da carga, passando pela volta do relógio) foi feita entre armv7 e aarch64, nos dois sentidos, com `cbios-msx`, `msx2`, `msx2+` e `coleco`: nenhuma diferença, nem de imagem. Os `checks` passaram nos oito casos; com lixo na memória, o som e a máquina não mudam, e a imagem muda só no quadro 1 e em mais um quadro do MSX2 e do MSX2+, mostrados antes do primeiro desenho completo.

"Antes" é o core sem o patch 0006. A carga cruzada falhava igual de qualquer arquitetura para qualquer uma, até na própria: não era diferença entre 32 e 64 bits, era o estado incompleto.

### O que estava errado e o patch 0006

| Causa | Efeito | Correção |
|---|---|---|
| `RTC.c`: um programa que grava um mês inexistente faz o core ler fora da tabela de dias do mês | a data, e tudo o que depende dela, muda com o build: **a única diferença de emulação entre 32 e 64 bits** | a busca para no fim da tabela |
| `sramMapperS1985.c`: cores e padrão usados sem valor inicial (MSX2 da C-BIOS) | estado diferente a cada build | começam em 0 |
| `Common.h`: SCREEN 8, 10 e 12 do MSX2+ não recalculam a página quando a base muda no meio da linha (as SCREEN 5, 6 e 7 recalculam) e leem antes da memória de vídeo | uma linha da imagem diferente em 3 de 3.000 quadros; nunca volta para o jogo | recalculam também |
| modo e memória do relógio e os 16 bytes do S1985 fora do estado | o jogo diverge depois da carga se usa o relógio | entram no estado |
| máscaras de colisão de sprites do V9938/V9958 (`SpriteLine.h`) fora do estado | uma colisão pode sair diferente logo depois da carga (visto na leitura do código, não num teste) | entram no estado |
| endereço, filtro e realimentação do FM, e o clique do teclado (`KeyClick.c`) fora do estado | alguns quadros de som diferentes depois da carga | entram no estado |

Os campos novos ficam ao lado dos antigos, e um estado antigo continua abrindo: o que ele não tem fica como está, como antes. Conferido com estados do core sem o patch nos dois cores: 200 quadros depois, a mesma máquina, menos quando o programa grava um mês inexistente. **Muda para quem joga sozinho:** carregar um estado também devolve a memória do relógio do MSX2 daquele momento (antes ficava a do cartão).

### O que o código mostra

- **Relógio do console:** só o `rtcCreate` lê a hora, ao abrir a máquina; depois o relógio anda pelo tempo emulado e está no estado. A seção `date.txt` do estado guarda a hora do dia, só como informação.
- **Sorteio, ponto flutuante e threads:** nenhum no caminho da emulação.
- **`long` e ponteiros:** o estado não tem ponteiros e os campos têm 32 bits. O `long` muda de tamanho só em chips que as máquinas do Lume não têm (MoonSound, VLM5030).
- **Nomes de arquivo:** o caminho do jogo, do disco e das ROMs vai dentro do estado, e a carga não o usa. Depois do nome de cada seção sobram bytes sem valor.

### Tamanho do estado

O core pede sempre 4 MB (`retro_serialize_size`) e usa pouco: 0,84 MB no ColecoVision, 0,91 MB no MSX e 1,37 a 1,39 MB no MSX2 e no MSX2+. Desses, 614 KB são a última imagem. Com zlib no nível 1 ficou entre 24 e 60 KB no teste; um jogo de verdade, com a RAM cheia, ocupa mais.

### O que a 5.2 precisa respeitar

1. **Mandar só a parte usada** do estado, e o próprio host também carrega os bytes que mandou, como no N64: assim fica igual até o que está fora do estado.
2. **O hash de dessincronia** não pode ser do estado inteiro: ficam de fora `date.txt`, `framebuffer`, os caminhos e os bytes depois do nome de cada seção. RAM, VRAM e registradores bastam. O `diskDensity` da controladora de disco nunca recebe valor no MSX e também fica fora.
3. **Iguais nos dois lados, ou a partida não abre:** a máquina e os arquivos da BIOS, o jogo, e as opções `bluemsx_msxtype`, `_cartmapper`, `_nospritelimits`, `_vdp_synctype`, `_ym2413_enable`, `_additional_cart`, `_sound_io_enable`, `_sunriseide_enable` e `_lume_pad`.
4. **Teclado na tela:** o estado dele fica fora do save state. Desligar na partida, ou mandar as teclas em passo.
5. **Disquete:** o conteúdo do disco e o que o jogo gravou nele (`.sav`) ficam fora do estado. Só com os dois discos iguais byte a byte a partida continua igual.
6. **Memória do relógio do convidado:** ao fechar, o core grava no cartão a que está em uso, que na partida é a do host. A cópia do save antes da partida tem de cobrir o `.cmos` e o `S1985.SRAM`.

### Não coberto

Os consoles de verdade; as BIOS originais; MoonSound, MSX-AUDIO e as outras expansões; fita; a controladora de disco do MSX2+; os mapeadores de cartucho além do Konami com SCC e do ColecoVision comum; os controles especiais (volante, trackball, mouse). A linha da imagem que estava pela metade na hora da carga pode sair errada num quadro solto: o desenho de cada modo de tela guarda a posição fora do estado, e nenhum programa consegue ver isso.

## Partida de MSX e ColecoVision (5.2)

`aports/libretro-bluemsx/0007-lume-link-lockstep.patch`: o desenho do N64 (acima) para dois consoles. Quem hospeda é o jogador 1 e manda a máquina uma vez, também no meio do jogo; depois só os controles viajam, 2 quadros adiantados. `lume_link.c` é a sessão, `lume_link_core.c` o que ela precisa do core. **Feito só no PC; falta a prova nos consoles (6.2). O modo está ligado no catálogo desde 2026-12-26, a pedido do usuário.**

### O que viaja

Protocolo `lume-msx-lockstep-2` (o `-1` mandava os botões; um core com ele é recusado, com aviso, e cada um segue sozinho). O RetroArch só avisa quando ele difere, então a versão vai também na primeira mensagem.

| Mensagem | De, para | Conteúdo |
|---|---|---|
| `HELLO` | convidado, host | hashes do jogo, da máquina com a BIOS e das opções; repetida a cada 3 s até a resposta |
| `REFUSE` | host, convidado | o motivo da recusa |
| `SYNC`, `CHUNK` | host, convidado | a máquina, com zlib no nível 1, em pedaços de até 60.000 bytes |
| `INPUT` | os dois | o que o jogador faz num quadro, **já pelo mapa de teclas do console dele**: linhas do joystick, teclado numérico do ColecoVision e teclas do MSX. 32 bytes |
| `HASH` | convidado, host | o hash de cada janela de 32 quadros |
| `END` | os dois | o fim e o motivo |

- **A máquina** é a parte usada do estado, sem a data, os caminhos dos arquivos e o conteúdo da BIOS, mais o que o estado não tem: a memória de save do cartucho, a fita e o que o jogo gravou no disquete. O host carrega os mesmos bytes que mandou.
- **O relógio do MSX2** está no estado: na partida vale o do host.
- **Pacote recebido não é confiável:** tamanho, índice e tamanho descompactado são conferidos antes do uso, e a máquina só entra se tiver as mesmas partes, com os mesmos tamanhos, da que está aberta. O patch também fecha a leitura além do fim de um estado estragado (`SaveState.c`).

### Regras da partida

| Situação | O que acontece |
|---|---|
| Jogo, BIOS, máquina, opção de emulação ou versão do core diferente | recusa nos dois, com aviso na tela e o motivo no log; cada um segue sozinho. Só hashes são comparados |
| Disco rígido, ou sistema que não é MSX nem ColecoVision | recusa |
| Dessincronia | o host manda a máquina de novo, até 3 vezes; na quarta a partida acaba |
| Queda do cabo ou o outro fecha | o jogo segue sozinho, como no N64 |
| O outro mudo (menu aberto) | espera até 5 s, repetindo a imagem; depois segue sozinho. Quando ele volta, o host manda a máquina de novo |
| Reset e troca de disco | os do host valem e mandam a máquina de novo; os do convidado são recusados |
| Carregar estado, trapaças | recusados nos dois |
| Opção mudada na partida | só vale depois do fim |
| Mapas de teclas diferentes | cada jogador usa o do seu console, e a troca vale na hora, também na partida (`msx-core` 5.2). No MSX o convidado é o joystick da porta 2: os botões sem mapa seguem como antes (só direção, A e B), e um botão do mapa dele aciona a tecla, no teclado que os dois dividem, ou o botão do joystick **dele** |
| Avanço rápido | cada quadro espera os botões do outro: não passa à frente |
| Teclado na tela | ligado, em passo: aparece só em quem o abriu, e as teclas dos dois se somam. Muito jogo de MSX só começa pelo teclado |

**Os saves do convidado são dele.** Antes de receber a máquina do host, o core guarda a do convidado e para de gravar arquivos. Ao fechar o jogo, ou num reset depois da partida, a máquina guardada volta e só então ele grava: fica no cartão o que havia no momento da entrada. Se o console cair no meio, nada foi gravado. O que não passa pelo core é o **estado automático do RetroArch ao sair**: ele teria a máquina do host e precisa ficar desligado na partida (4.4).

**Sozinho** nada muda além de um teste por quadro e da recusa de um buffer de estado menor que 4 MB. Conferido contra o core sem o patch nas três arquiteturas, 3.000 quadros em cada um dos oito casos: mesma imagem, mesmo som e mesma máquina; na x86_64, a mesma velocidade (12.000 quadros em 3,1 s nos dois). O `equal_test.py` da 5.1 passou inteiro com o patch.

### Prova no PC (2026-12-26)

```sh
.venv/bin/python tests/bluemsx/link_test.py --build --tarball .cache/distfiles/libretro-bluemsx-<commit>.tar.gz
```

Dois processos com o core, ligados por um `netpacket` falso com atraso e variação; cartuchos e BIOS gerados pelo teste, ou a C-BIOS. Imagem, som e máquina comparados a cada quadro (a máquina a cada 10).

| Prova | Resultado |
|---|---|
| 10.000 quadros em passo, os oito casos da 5.1, x86_64 nos dois | tudo igual |
| O mesmo, host aarch64 com convidado armv7, e o contrário: MSX, MSX2, MSX2+ (C-BIOS), ColecoVision e disco | tudo igual nos dois sentidos |
| Atraso de 0, 2 e 10 ms, com variação de até metade | igual; a 60 quadros por segundo, nenhum quadro repetido |
| Entrada no meio do jogo (quadro 1.500) | igual |
| Jogo, BIOS, máquina, disco, versão ou uma de cinco opções diferente | recusa nos dois |
| Cabo solto ou processo morto, de cada lado | o outro segue sem parar |
| Um lado parado 7 s | o outro espera 5 s e segue; a partida volta sozinha |
| Reset, estado, disco, opção e teclado na tela durante a partida | igual depois de cada um |
| Mapas de teclas diferentes nos dois lados, 10.000 quadros: MSX, MSX2, MSX2+ e ColecoVision, x86_64; MSX2 e ColecoVision com host aarch64 e convidado armv7, e o contrário | tudo igual, e as teclas de cada mapa chegam aos dois |
| Mapa trocado no meio da partida, com botões apertados; mapa só num lado; teclado na tela com mapas | igual |
| O core de antes do mapa (protocolo 1), como host e como convidado | recusa nos dois, que seguem sozinhos |
| Um byte da RAM trocado no convidado | visto e corrigido; repetido, a partida acaba depois de 3 correções |
| Saves do convidado (relógio, cartucho, disco), também com o host morto no meio | os do momento da entrada |
| Pacotes cortados, estragados e trocados, e 300 máquinas estragadas por caso, com ASan e UBSan | nenhum acesso fora da memória causado por eles |

"Tudo igual" aceita até 5 quadros soltos de imagem com uma linha que estava pela metade quando a máquina foi mandada (o limite conhecido da 5.1); apareceu no máximo 1 nas provas de 10.000 quadros. O UBSan acusa um defeito antigo do core, também sem partida: a cor de alguns sprites é lida depois do fim da paleta, ainda dentro da própria estrutura; só afeta a imagem, e o teste o ignora.

**Tamanhos:** a máquina tem 0,8 a 1,4 MB e foi com 14 a 43 KB (os cartuchos do teste são simples; um jogo de verdade ocupa mais). Do pedido ao primeiro quadro em passo: 9 a 47 ms na x86_64 e 55 a 128 ms com ARM na QEMU. Na partida, cada console manda 32 bytes por quadro, mais 24 a cada 32 quadros do lado do convidado: uns 2 KB por segundo.

**Não coberto:** os consoles de verdade e a velocidade do GA36; as BIOS originais; fita; os mapeadores além dos do teste; trapaças e avanço rápido durante a partida, que só foram conferidos no código. Os valores de cada campo de uma máquina recebida (o número de um banco, por exemplo) não são conferidos um a um: o teste com máquinas estragadas não achou acesso fora da memória, mas não prova que não haja.

### O convite de MSX e ColecoVision (4.4)

Código em `lume/lume-core/src/linkfit.rs` (os resumos) e `lume/lume-link/src/compat.rs` (a regra). Tudo no PC, com testes; nos consoles, nada.

| O que se compara | Como | Diferente |
|---|---|---|
| Jogo | CRC-32 e tamanho dos bytes. Num `.zip`, os que o próprio arquivo guarda, do jogo que o RetroArch abre: o jogo solto e o compactado são iguais. Num `.m3u`, todos os discos, na ordem. Um `.7z` só é igual a outro `.7z` igual | `no_mode`, "Estes jogos não se ligam" |
| BIOS | os 12 arquivos que as máquinas do core usam, no MSX; `coleco.rom`, no ColecoVision. Um que falta nos dois é igual | `bios`, "BIOS diferentes" |
| Opções | as 11 que mudam a máquina (`options_same`), no arquivo que o RetroArch usaria: o do jogo, senão o da pasta, senão o do core | `options`, "Opções diferentes" |

- A comparação sai na ordem da tabela, no aceite, **antes** de copiar o save e de abrir os jogos. Os dois consoles veem o motivo, no launcher e no menu do Lume, nas folhas que já existiam.
- **O core decide por último**, com os hashes dele. O convite pode deixar passar o que ele recusa: o mesmo arquivo de BIOS com conteúdos diferentes em duas pastas do cartão, por exemplo.
- **Só na partida:** `savestate_auto_save`, `run_ahead_enabled` e `preemptive_frames_enable` em `false`. O RetroArch só lê isso ao abrir, então quem chama com o jogo aberto também o reabre, no mesmo ponto, como nos sistemas de dois controles.
- **Não se liga sozinho pelo cabo:** é preciso convidar.

### O que o core pede

- **Catálogo:** no `bluemsx_lto_lume` (e em qualquer outra variante do core), modo `pads`, `max` 2, `how` `netpacket`, `same` com `core_version` e `game`, sistemas do MSX e do ColecoVision, ligados desde 2026-12-26 a pedido do usuário, com a prova na 6.2 (feito na 4.4). Nenhuma opção do core liga a partida: basta a sessão `netpacket`.
- **RetroArch:** `savestate_auto_save` desligado na partida (o campo `retroarch` do modo), pelo motivo acima. `run_ahead_enabled` e `preemptive_frames_enable` também: os dois carregam estado, e o core recusa.
- **BIOS e opções:** a oferta do convite avisa antes (D7, acima), mas quem decide é o core. Uma recusa não fecha o jogo: sai o aviso na tela e a linha no log, e a sessão do RetroArch continua aberta até alguém a encerrar.
- **Log** (`[bluemsx] link: ...`, na saída de erro): `session started as player N`, `player 2 joined`, `sync N: ...`, `match refused: <motivo>`, `desync: ...`, `match over on frame F of sync N: <motivo>; the game goes on alone`, `session ended (player N)` e, a cada 60 quadros, `player N: 60 frames, K shown twice, waited ... ms (longest ... ms), D desyncs, sync E`.

## Cabo serial comum dos cores (Neo Geo Pocket e WonderSwan)

`aports/_lume_shared/serial-link/lume_serial_link.{h,c}` (tarefa 4.1 da `neogeo-pocket-core`, D4) leva os bytes de uma porta serial emulada entre dois consoles pelo `netpacket`. O core continua com toda a emulação da porta; a peça cuida da fila nos dois sentidos, da sessão, da conferência de versão, da queda e do `link-want`. O cabeçalho é o contrato: diz quando chamar cada função.

**Uma fonte, cópias iguais.** O patch de cada core cria os dois arquivos byte a byte iguais à fonte; o `tests/unit/test_serial_link.py` compara todo patch dos aports que os traga. Mudança só na fonte, depois nas cópias.

**Não inclui o `libretro.h`.** O do Beetle NeoPop é antigo: nele o `SET_NETPACKET_INTERFACE` é a chamada 76, retirada do RetroArch, com outros parâmetros. A peça traz as definições do 1.22.2 (chamada 78), e o core não deve registrar a interface por conta própria.

| Assunto | Regra |
|---|---|
| Fila | 1.024 bytes em cada sentido. Cheia, o byte **novo** é recusado e contado; o jogo nunca espera |
| O outro parado (menu aberto) | no máximo 1.024 bytes a caminho: o outro lado diz quantos o core já leu. Sem isso o envio do RetroArch encheria o buffer e travaria o jogo (`netplay_send_flush` bloqueia sem limite de tempo) |
| Versão | protocolo (`ngp-sio/1`) e versão do core iguais nos dois; diferente, os dois recusam, dizem no log e nenhum byte passa. O RetroArch só avisa |
| Queda | o envio passa a perder os bytes, como num cabo solto; o que já chegou ainda pode ser lido; outro console pode entrar na mesma sessão |
| Terceiro console | recusado, a não ser que o segundo esteja mudo há 3 s |
| Tempo por byte | 64 bits no relógio de quem manda, mais 8 bits livres; a peça só carrega |
| Em passo (opcional) | `lsl_grant`: "nada meu antes do tempo T"; `lsl_wait_grant` espera a promessa do outro, no máximo 50 ms por quadro somados, e depois não espera mais até ele voltar |
| Save state | nada da peça entra; com sessão aberta o core recusa carregar um estado |

**No log** (`[<core>] link: ...`): início e fim da sessão, quem entrou e saiu, cabo ligado ou recusado e, uma vez por segundo com o cabo em uso, bytes enviados, recebidos e recusados, esperas esgotadas e a ida e volta (que inclui a espera pelo quadro de cada lado).

**Provado só no PC** (2026-12-26, `tools/serial-link-harness`): os testes do banco passaram em x86_64 com ASan e UBSan, e com o anfitrião em aarch64 e o convidado em armv7 pela QEMU. O Neo Geo Pocket (4.2) e o WonderSwan (4.3) já a usam; nada rodou nos consoles.

**No catálogo (4.4)** os dois têm o modo `cable`, para 2 consoles, ligado desde 2026-12-26 a pedido do usuário (a prova nos consoles é a 6.2). Só a versão do core tem de ser igual. O Neo Geo Pocket e o Color se ligam entre si. Os dois se ligam **sozinhos** pelo cabo direto quando o jogo entra no menu de ligação (`link-want`), como no GBA: hospedar e entrar acontecem no jogo aberto. Os nomes dos protocolos (`ngp-sio/1`, `ws-sio/1` e, no MSX, `lume-msx-lockstep-2`) ficam só nos cores: o convite compara a versão do core, que já os cobre.

### Neo Geo Pocket: a porta serial do `mednafen_ngp` (4.2)

Patch `aports/libretro-mednafen-ngp/0002-lume-link-cable.patch`; a porta está em `mednafen/ngp/serial.c`, protocolo `ngp-sio/1`.

| Assunto | Como ficou |
|---|---|
| Ritmo | 19.200 baud com paridade (11 bits por byte, o que a BIOS deixa nos registradores 0x51 a 0x53): 29 bytes por quadro, nos dois sentidos. O core não emula outra velocidade |
| Chamadas da BIOS | um buffer de envio e um de recebimento, de 256 bytes cada (o tamanho é escolha nossa). Envio cheio: `COM_BUF_FULL`; as chamadas de estado dizem quantos bytes há. `COMINIT` esvazia os dois |
| Registrador 0x50, interrupções e micro DMA | a escrita sai pela mesma porta; cada byte recebido fica no registrador e gera **uma** interrupção de recepção; cada byte que saiu gera uma de envio |
| RTS desligado | os bytes do outro esperam; depois de 60 quadros assim, são descartados, para não prender o outro console |
| Sem o outro console | igual ao core sem o patch: o byte enviado é aceito e perdido, a interrupção de envio é imediata e nada chega |
| `link-want` | o jogo **envia ou pede bytes** em pelo menos 8 quadros, sem 30 seguidos de pausa. Só iniciar a porta, mexer no RTS ou esvaziá-la uma vez não conta |
| Save state | carregar é recusado com a sessão aberta, mesmo à espera do outro; o formato não mudou |
| Quem se liga | os dois consoles com o mesmo protocolo e a mesma versão do core. O sistema do catálogo (`ngp` ou `ngpc`) e o jogo não entram na conferência: o cabo real une os dois modelos |

**Limites.** A BIOS emulada não liga o nível das interrupções seriais no `COMINIT` (o core sem o patch também não): elas só chegam ao jogo que escreve no registrador 0x77. Um jogo que só espera a interrupção, sem enviar nem perguntar, não acende o `link-want`.

**Provado só no PC**, em x86_64 (`tests/ngp/link_test.c`, pelo `run_tests.sh`): dois processos com um cartucho gerado pelo teste, nas quatro formas de usar a porta (BIOS byte a byte e em blocos, interrupções, micro DMA), com 0, 2 e 10 ms de atraso em cada sentido; pausa, RTS, queda dos dois lados, versão diferente e pacotes inválidos. Sem sessão, imagem, som e estado iguais aos do core só com o patch 0001 em 900 quadros. Nenhum jogo e nenhum console ainda.

### WonderSwan (4.3)

Patch `aports/libretro-mednafen-wswan/0002-lume-link-cable.patch`, protocolo `ws-sio/1`. O `comm.c` continua com a porta; os dois consoles correm **livres**, sem esperar um pelo outro (números e motivo no D6 do design da `neogeo-pocket-core`).

- **Enviar:** o byte vai para a fila quando o jogo o escreve, com a velocidade no bit 0 das marcas; "pronto para enviar" volta depois de 3.200 ciclos (9.600) ou 800 (38.400). Com a fila cheia (o outro parado) a porta fica ocupada por até 1 s emulado; depois o jogo segue e os bytes se perdem, como num fio.
- **Receber:** cada byte leva o tempo de um byte para entrar, contado de quando foi achado na fila ou do byte anterior, então uma rajada da rede não atropela o jogo. Byte por ler, *overrun* e interrupções são os de sempre. Com a porta desligada os bytes saem da fila no mesmo ritmo e se perdem.
- **Rede:** o core envia e consulta a cada 40 linhas com a porta ligada, e envia antes de esperar a tela e o som.
- **`link-want`:** porta ligada **e** em uso no quadro: o jogo leu ou escreveu a porta, ou espera uma interrupção dela. Porta só esquecida ligada não conta.
- **Save state:** recusado com sessão aberta, mesmo antes de o outro chegar. O formato não muda, e os estados abrem nos dois sentidos entre o core com e sem o patch.
- **SRAM:** um cartucho trava na batalha se quatro bytes da SRAM nunca foram escritos; o upstream os preenche com o cabo ligado, e aqui isso acontece a cada ligação, só se estiverem zerados.
- **Chamada 109:** o core ainda a pede primeiro. O RetroArch 1.22.2 recusa, e só então a peça comum é usada.

Provado só no PC (`tests/wswan/link_test.c`, pelo `run_tests.sh`): dois cores em dois processos com 0, 2 e 10 ms de ida, nas duas velocidades. Nada rodou nos consoles.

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
| `game` (runner nativo: LÖVE, 13.2) | não usa o RetroArch | nenhuma; papel, servidor e nome no ambiente (ver "Partida de jogos LÖVE") |

- **Opções do RetroArch:** vão como `--lume-set CHAVE=VALOR` antes de tudo no argv do script do frontend, que guarda os valores do usuário no cartão antes de abrir o RetroArch e os devolve quando ele fecha (ou no próximo início, depois de um `kill`). A `retroarch.cfg` do usuário fica byte a byte igual à de um jogo sozinho (`test_match_keys_leave_the_users_config_byte_identical`). Os argumentos do netplay vêm depois dos pares `--lume-*` do launcher.
- **Atalhos fora (D8):** `input_load_state`, `input_reset`, `input_toggle_fast_forward` e `input_hold_fast_forward`, com os `_btn` e `_axis`, em `nul`. O Lume não liga nenhum deles ao controle; um teclado no console ligaria.
- **Netplay:** `netplay_public_announce`, `netplay_nat_traversal`, `netplay_use_mitm_server` e `netplay_allow_pausing` em `false`.
- **Opções do core (`core_options`):** um arquivo da sessão em RAM (`$XDG_RUNTIME_DIR/lume/link-core-options.opt`) feito do arquivo do usuário que o RetroArch usaria (o do jogo, senão o da pasta, senão o do core, na pasta do `corename` do `.info`) com as opções do papel por cima; o RetroArch o lê e grava só ele (`global_core_options = true`, `core_options_path`, `game_specific_options = false`), e ele some com o jogo. Os arquivos do usuário não são tocados.

**O controle da partida (`controller-profiles` D6, 3.3).** Num sistema com dois controles ou mais no catálogo, o `lume-run` troca nos argumentos as chaves do controle (`lume_pad_map`, `lume_pad_type_p1`, `lume_pad_type_p2`, `lume_core_options`, `lume_turbo_xy`) pelas da partida, na abertura pelo launcher e na reabertura pelo menu do Fn:

- quem hospeda usa o controle que escolheu se o arquivo de estado tem `takes_pad`, senão o de fábrica, e o diz no `serving`;
- o convidado usa o `pad` do arquivo de estado, senão o de fábrica;
- o perfil dos botões é o de cada console para aquele controle (`Options::match_pad`), e as escolhas do cartão não mudam.

No log: `link: the pad of the match is 6btn (the host's), the buttons here are fight`. O tipo por porta (Mega Drive, PlayStation) o netplay também manda: quem hospeda lê `input_config_get_device` de cada porta e o convidado o recebe no `SYNC` e chama `core_set_controller_port_device` (`network/netplay/netplay_frontend.c`, RetroArch 1.22.2).

**Testes:** `cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e pad` (dois `lume-link` e dois `lume-run` reais, perfis e controles diferentes, e a versão antiga dos dois lados, por um relé que tira do cabo o que ela não manda). Com `LUME_OLD_LINK=<lume-link compilado de antes da 3.3>` o lado antigo é esse programa.

**Durante a partida (D8):**

- **Menu do Lume sem pausa:** nada de `PAUSE_TOGGLE` nem `SIGSTOP`. O `lume-menu` desenha o mesmo menu de sempre num plano livre da tela, por cima do jogo correndo (comando `menu-live`): o fundo é a imagem do jogo no momento da abertura, e o jogo segue no plano dele. Sem plano livre ou com o `lume-menu` fora, fica o widget do RetroArch (`LUME_MENU`, patch 0012), como reserva. Os botões ficam com o menu, que numa partida não tem Reiniciar nem Carregar estado.
- **Fora da partida:** Fn+L1 (carregar estado) e Fn+B (menu do RetroArch, cujo Quick Menu carrega estado e reinicia) não chegam ao jogo; o aviso "Não vale na partida" mostra o nome da ação. Avanço rápido não tem atalho do Lume; os do RetroArch ficam fora pelas opções acima.
- **Sem suspensão por falta de uso:** só o launcher suspende sozinho, e nunca com um jogo aberto (`docs/LAUNCHER.md`). O launcher esperando um convite ou a abertura (fases `invite` e `starting`) é coisa da 5.2.
- **Botão de ligar:** antes de responder `suspend_ok`, o `lume-run` pede ao `lume-link` o fim da partida (`sleep`), que avisa os outros.
- **Fim e queda:** ao fim do jogo, por qualquer caminho, o pedido de fim (`quit`), uma vez por jogo; uma partida já encerrada pela suspensão não manda outro. O pedido é o `end` congelado da 3.2, no FIFO `/run/lume/link/cmd` (D15), aberto sem esperar: `{"v":1,"req":"end","invite":3,"reason":"quit"}`, com o convite lido no arquivo de estado (ou o último visto; 0 se nunca houve). Até a 5.5 o `lume-run` mandava `{"cmd":"end",...}`, que o `lume-link` recusava. Um jogo aberto sozinho manda `busy` ligado ao abrir e desligado ao fechar. Com a partida aberta, o `lume-run` lê o arquivo de estado a cada segundo: fase `lost`, volta à busca ou `lume-link` ausente dão "O GA36 desconectou / O jogo continua só aqui"; fase `session` com motivo `quit` ou `sleep` dá "O GA36 saiu do jogo". Um aviso por jogo, e o jogo continua.
- **Partida sempre em modo desempenho (5.7, regra do usuário):** `match on` ao `lume-power` quando a partida começa (com o jogo aberto, sem reiniciar) e `match off` quando o fim dela aparece; o modo do usuário volta. Ver "Regras do primeiro teste com o cabo (5.7)".

**Cópia do save antes da partida (D7, 6.2).** `lume/lume-core/src/savecopy.rs`, para o launcher (5.2, ao aceitar) e para o `lume-run` (5.3, antes da primeira chamada com o jogo aberto):

```text
/storage/saves/<pasta do conteúdo>/<nome>.srm (e .rtc)     o save do RetroArch (e do WonderSwan)
/storage/saves/<pasta do conteúdo>/<nome>.flash            Neo Geo Pocket
/storage/saves/<pasta do conteúdo>/<nome>.sram, <nome>.dsk.sav   MSX: cartucho e o que o jogo gravou no disquete
/storage/saves/<pasta do conteúdo>/*.cmos, S1985.sram      MSX: relógio e memória da máquina, de todos os jogos da pasta
/storage/saves/.link-copies/<pasta>/<nome>/000007-20261220-164000/   uma cópia
/storage/saves/.link-copies/<pasta>/<nome>/000008-....part/          cópia cortada: nunca listada
```

- `backup` lê o save, grava cada arquivo numa pasta `.part` com `fsync`, **lê de volta e compara** (o leitor USB da bancada já escreveu lixo em gravações pequenas), só então renomeia e apaga as mais antigas que as 5 últimas. Cartão cheio dá `NoSpace` (a tela "Cartão cheio" e a partida não abre); outra falha, `Io`; leitura diferente, `Mismatch`. Em qualquer falha a pasta `.part` some e as cópias de antes ficam. Jogo sem save: `NoSave`, a partida pode abrir.
- **Limites no MSX e no Neo Geo Pocket:** esses cores dão ao save o nome do arquivo que abrem. Num `.zip` cujo jogo tem outro nome, e nos discos de um `.m3u`, o save fica fora da cópia. No MSX a partida não o altera, porque o core guarda os saves do convidado. Voltar a uma cópia do MSX devolve também o relógio e a memória da máquina, que os outros jogos da pasta dividem.
- O número ordena as cópias mesmo com o relógio errado; a data e a hora (`date()`, `time()`) são o que a tela mostra.
- `restore` (o usuário no launcher, sem jogo aberto): lê a cópia escolhida, guarda o save atual como uma cópia nova (a restauração se desfaz) e troca cada arquivo inteiro (gravação atômica) conferindo a leitura. A mais antiga das cinco também volta, mesmo saindo da lista pela cópia nova.

**Testes (2026-12-21, sem aparelho):** `lume-core` (`linkmatch`, `savecopy`: cartão cheio, cópia interrompida, sexta cópia, leitura errada, restauração da mais antiga), `lume-run` (`linkrun` e `tests/run.rs`: partida de dois controles sem pausa e sem SIGSTOP, menu sem Reiniciar, Fn+L1 e Fn+B com o aviso, `sleep` antes do `suspend_ok`, aviso de queda, fim uma vez por jogo, o jogo seguinte sozinho sem nada da partida, cabo do GB com o arquivo de opções da sessão e o do usuário byte a byte igual, modo que a imagem não tem) e `tests/unit/test_retroarch_cfg.py` (as opções da partida pelo script do frontend, com a configuração do usuário byte a byte igual, também depois de um `kill`).

**Pendente no aparelho e na integração:**

- O menu da partida em plano próprio foi visto nos dois consoles em 2027-01-02, no GBA e no GB, pelo comando direto ao `lume-menu`: mesma aparência do menu normal e 59 quadros por segundo com ele aberto. Falta abri-lo pelo Fn e nos outros sistemas de partida (9.4, "menu do Lume aberto por 30 s").
- **D11 no netplay do RetroArch:** o host do netplay escuta em todas as interfaces (`init_tcp_socket` com `AI_PASSIVE` e sem endereço, `network/netplay/netplay_frontend.c`), e o build tem a descoberta na rede local. Com o Wi-Fi ligado, a porta da partida aceita conexão por ele: a prova 9.4 ("nenhuma porta aceita conexão pelo Wi-Fi") falha assim. Desde a 5.8: o patch 0025 do RetroArch faz o host com `LUME_NETPLAY_BIND=<endereço>` escutar só nesse endereço (sem cair para "todos" se não conseguir: o netplay não sobe e o log diz por quê) e não responder à descoberta; o `lume-run` passa a variável ao centro de uma partida aberta pelo launcher (`link=center <ip>:<porta>`, `linkrun::bind_address`). O host automático da 5.5 ainda escuta em todas: quando o jogo abre não há cabo nem endereço da ligação, e a variável só é lida ao abrir o RetroArch (ver "Entrar na partida com o jogo aberto (5.8)").
- **Membro antes do host:** o `--connect` do RetroArch tenta uma vez; se o membro abrir antes do servidor do centro estar de pé, ele fica sozinho. O `lume-link` só manda o `start` com o servidor pronto (D4), mas o RetroArch do centro leva alguns segundos para abrir; por isso o `serving` do centro espera a porta da partida escutar (2026-12-24, ver "Launcher (5.2)").
- `fbneo_pgo_lume` (GA36) e `fbneo` (R36S) são o mesmo core para a partida, mas `MatchInput::from_state` exige o mesmo nome da oferta: a sessão (3.2) tem de tratar os dois como iguais, e o `lume-run` de cada lado abre o seu.
- As opções de fábrica de um core ainda não aplicadas no cartão (`seed_defaults` do frontend) entram no arquivo do usuário só no início do RetroArch, depois de o `lume-run` montar o arquivo da sessão: na primeira partida depois de uma imagem nova, uma opção nova de fábrica pode faltar só nessa partida.

### Launcher (5.2)

Código em `lume/lume-ui/src/app/link_panel.rs`, telas do protótipo aprovado na 5.1 (`src/link.js`, `link.css`). Código e testes de 2026-12-21, sem aparelho.

- **Leitura do estado:** uma thread com `inotify` na pasta `/run/lume/link/` manda ao laço o arquivo lido a cada troca (`Ev::Link`). Sem cabo a pasta não existe e a thread só confere a pasta a cada 5 s; o laço não acorda. Nenhuma folha tem timer: os três pontos da espera ficam parados (o "lite" do protótipo).
- **Linha "Jogar com outro console":** depois de Iniciar, com o modelo do outro console como valor; só em sessão com outro console, ou nas fases `version` e `no_power` (as folhas "precisa ser atualizado" e "cabo sem energia"), e só para jogo de core libretro com modo no catálogo. Some na busca e sem `lume-link`.
- **Convite enviado:** `invite` com a oferta do jogo (`lume_core::linkmatch::offer_of`: modos do catálogo, versão do core do `.info`, código do cabeçalho da ROM ou `unknown`, título). Folha de espera com Cancelar (`cancel`, ou `end` com `cancelled` depois do aceite). O fim do convite em `session` dá a folha: `refused` e `timeout` "não aceitou" (Convidar de novo em cima, foco em Voltar), `busy` e `full` "em outro jogo", `no_mode` e `core_version` "não se ligam", `bios` "BIOS diferentes", `options` "Opções diferentes", `link_lost` e a sessão perdida fecham a folha com o aviso "O GA36 desconectou".
- **Convite recebido:** sobre qualquer tela (fecha o menu de sistema, acende a tela apagada), foco em Recusar; B também recusa; mostrado uma vez por número de convite; um `play` com `auto` (5.5) nunca aparece. Aceitar com o mesmo jogo neste console entra direto nele, sem lista, e segue para a cópia do save (regra do usuário de 2026-12-23). O jogo é procurado pelo nome da lista **e pelo nome do arquivo**, porque um convite feito de dentro do jogo leva o nome do arquivo: primeiro o igual, depois o igual sem região entre parênteses, pontuação e acentos (`lume_core::text::same_game`); com dois iguais (duas regiões), o de mesmo código no cabeçalho, senão o primeiro. Só sem um jogo de mesmo nome, Aceitar abre "Com qual jogo?": os jogos deste console no core da oferta, nos sistemas com um modo em comum, os de nome parecido primeiro, e Recusar por último; ▲ no primeiro vai ao último jogo. Sem nenhum jogo assim, o aceite vira recusa (linha no log).
- **Início:** na fase `starting` o launcher copia o save do jogo (6.2) e manda `ready`; cópia que falha manda `end` com `save_copy` e mostra "Cartão cheio" ou "Não foi possível copiar o save". Quem hospeda (o centro, num convite sem porta) abre o jogo já no `starting` com `link=center <ip da ligação>:55435 <modo>` (`MatchInput::to_serve`), e o `lume-run` dele manda `serving` no primeiro segundo do jogo rodando (`linkrun::serve_request`); os outros abrem na fase `match` com `MatchInput::from_state`. O arquivo de lançamento é o de um jogo sozinho, mais a linha `link=`.
- **Cópias do save:** a última linha de "Save states" (que passa a abrir com cópias mesmo sem estados), com a data da mais nova; A abre a lista (capa, data e hora, a mais nova em cima), A numa cópia pergunta "Voltar a esta cópia?" (afirmativa em cima, foco em Não) e `SaveSet::restore` troca o save, guardando o atual como cópia.
- **Suspensão por falta de uso:** adiada (como com o PC no cabo) enquanto uma folha de convite está aberta ou a fase é `invite` ou `starting`.
- **Escolhas sem tela no protótipo, para revisão:** B recusa o convite e cancela a espera (no protótipo B só fechava); a linha aparece também em `version` e `no_power`; a falha da cópia que não é cartão cheio ganhou título e texto próprios; o convidado que recebe `no_mode` vê "não se ligam" com o nome do jogo que ele escolheu.
- **Cabo sem energia (`no_power`, 2026-12-24):** num console sem *role switch* (GA36), com o adaptador no lugar (pino ID baixo), o PMIC sem VBUS e nenhum aparelho USB visto por 5 s (`NOPOWER_AFTER`), o `usb-gadget` inicia `lume-link no-power`, que só escreve essa fase até ser encerrado; ela sai quando a energia ou um aparelho aparece, ou quando o adaptador sai. O R36S alimenta o cabo e nunca chega a ela. Provado só na suíte do PC.
- **Orientação sozinha (3.3):** quando o estado entra em `version` ou `no_power`, a folha ("O GA36 precisa ser atualizado", "O cabo está sem energia") aparece sem a pessoa abrir o menu, sobre qualquer tela menos um convite em curso, uma vez por `lume-link` (pid) e fase; um cabo novo mostra de novo. Evento `link FAIL guidance: the other console speaks protocol <v>, this one 1: <quem> needs an update` ou `link FAIL guidance: this console is the host of the cable and gives it no power (no_power)` no `events.log`. **Falta quem escreva `no_power`:** o `lume-link` ainda não sabe que o papel host está sem 5 V (depende da 1.4 e do `usb-gadget`); a tela está pronta para quando ele souber.
- **`serving` com o servidor de pé (2026-12-24):** o `lume-run` do centro só o manda quando a porta da partida já escuta (`/proc/net/tcp` e `udp`), porque o `--connect` do membro tenta uma vez; sem ver a porta em 20 s, manda assim mesmo e o registra (`not seen listening`).
- **Pontos abertos:** um `session` alheio que chegue entre o `invite` mandado e o primeiro estado dele seria lido como o fim desse convite; o código do cabeçalho só existe para o GBA, então os modos com `game` em `same` dos outros sistemas comparam `unknown` com `unknown` (menos MSX e ColecoVision, que desde a 4.4 comparam os bytes do jogo).

### Chamar o outro console com o jogo aberto (preparação da 5.3)

Lido no RetroArch 1.22.2 (`retroarch.c`, `runloop.c`, `command.h`, `tasks/task_netplay_find_content.c`, `network/netplay/netplay_frontend.c`):

- **Comando:** `NETPLAY_HOST_TOGGLE` pela porta de comandos de rede (a mesma do `QUIT`), que vira o atalho `RARCH_NETPLAY_HOST_TOGGLE` e o evento `CMD_EVENT_NETPLAY_HOST_TOGGLE`. Não há `NETPLAY_ENABLE_HOST` separado na interface de comandos. É uma alternância: mandado com o netplay ligado (hospedando ou conectado), ele desconecta.
- **O que ele faz depende do core** (`CMD_EVENT_NETPLAY_ENABLE_HOST`):
  - core com a interface de pacotes (`netpacket`, o `gpsp` do GBA): liga o servidor **no jogo aberto** (`RARCH_NETPLAY_CTL_ENABLE_SERVER` e `CMD_EVENT_NETPLAY_INIT`), sem recarregar; o core é avisado de que a partida começou e segue de onde está;
  - core de sincronização de entrada (`input`, os de dois controles): `task_push_netplay_content_reload` **descarrega o core e reabre o conteúdo do começo** como host. O ponto do jogo se perde (a SRAM é gravada ao descarregar);
  - `core_options` (GB e GBC): o comando não serve; as opções do cabo só valem quando o core abre (não há comando de rede que mude opções do core).
- **Quem entra no meio recebe o estado:** quando um cliente conecta, o host marca `force_send_savestate` e manda o save state inteiro (`NETPLAY_CMD_LOAD_SAVESTATE`); o cliente começa dele. Então, uma vez hospedando, o outro console entra no ponto do jogo do centro.
- **As configurações do netplay são as do início:** a interface de comandos só tem `GET_CONFIG_PARAM`, sem escrita. Um jogo aberto sozinho que depois vira centro usaria o anúncio no lobby público e o pedido de porta ao roteador do padrão. Por isso o `lume-run` dá a um jogo RetroArch aberto sozinho cujo core tem um modo `netpacket` as configurações do netplay da partida e a porta 55435 só para aquela execução (`standby_keys`); desde a 5.5 também sem sessão, porque o cabo pode entrar com o jogo aberto. O `lume-link` tem de usar essa porta numa partida começada assim.
- **No `lume-run`** (`linkrun.rs`): `HOST_COMMAND`, `ask_host(porta)` (manda o comando; teste com o texto que chega à porta) e `host_way(how)`: `InPlace` para `netpacket`, `Reopen` para `input` e `core_options` (desde a 4.4 da `neogeo-pocket-core` quem decide é `LinkMode::in_running_game()`: um `netpacket` com chaves em `retroarch`, MSX e ColecoVision, também reabre). Para `Reopen`, a 5.3 faz o que a tarefa já prevê: grava um save state, fecha o RetroArch e reabre o mesmo jogo como partida (`link=` com o papel de centro) a partir desse estado, com aviso. Num patch do RetroArch, o caminho do `netpacket` (iniciar o netplay no jogo aberto) poderia valer também para o `input` (o cliente recebe o estado na conexão de qualquer jeito), mas isso muda o ponto em que o netplay começa a guardar estados e não foi provado; fica descrito, sem patch.

### O convite com um jogo aberto, e a procura pelo launcher (5.10)

- **Convidado num jogo:** o `lume-run` acompanha o arquivo de estado por `inotify` (nada roda sem mudança) e mostra a pergunta no `lume-menu`, com o jogo pausado, em qualquer emulador ou programa. Recusar (B também) manda `refuse`, e o jogo continua. Aceitar grava `link-accept` com o número do convite e fecha o jogo como pelo menu; o launcher lê o arquivo ao abrir, espera o mesmo convite por até 5 s e o aceita sozinho: o jogo de mesmo nome entra direto, senão vem a lista "Com qual jogo?".
- **Cabo achado pela sondagem:** a ligação cai com o `link-auto`, então o `lume-run` segura a bandeira entre um jogo e o outro. O launcher a apaga se o convite não seguir.
- **Sem jogo que se ligue:** o convidado manda `refuse` e vê "Nenhum jogo para esta partida".
- **Procura pelo launcher:** "Jogar com outro console" aparece em todo jogo que se liga, também sem sessão, enquanto o `usb-gadget` roda. A linha não espera o cabo ser reconhecido (decisão do usuário, 2026-12-25): é ela que leva o jogador a verificar, e assim o R36S não precisa sondar o cabo no launcher. Sem ninguém na sessão, A grava `link-search` com o pid do `lume-ui`; a folha espera 25 s (Cancelar apaga o pedido), e o convite sai sozinho quando o outro console entra. No GA36 a folha pede para procurar também no outro console, porque ele não alimenta o cabo.

### Chamar outro console pelo menu do Fn (5.3, 5.4)

Código e testes de 2026-12-21, sem aparelho; as telas da 5.4 esperam a aprovação do usuário no console. O estado do menu é do `lume-run` (`menu.rs`, e `linkcall.rs`, separado do `linkrun.rs`); quem desenha é o `lume-menu`, que ganhou uma linha embaixo do título para as folhas (`título\t\tlinha|opção|...|foco`; o widget do RetroArch recebe só título e opções).

- **A linha:** depois de Reiniciar, antes dos itens de save state, em todo jogo RetroArch (e, desde a 5.10, LÖVE) aberto sozinho cujo core tem um modo de ligação no catálogo, qualquer que seja o modo (regra "um jeito de jogar"). Em sessão com outro console: "Chamar outro console", com o modelo do outro à direita. Sem sessão (sem `lume-link`, ou na busca): "Procurar outro console". Nenhuma das duas numa partida, no widget do RetroArch ou com o aplicativo sem resposta. O estado do `lume-link` é lido ao abrir o menu e a cada segundo com ele aberto.
- **Chamar:** a cópia do save (6.2) uma vez por jogo (cartão cheio ou falha: a folha, e nada sai), depois o `invite`. Core com modo `netpacket` sem chaves em `retroarch` (GBA, Neo Geo Pocket, WonderSwan): só os modos `netpacket` e `port` 55435; aceito (fase `starting` do próprio convite), o menu fecha e o RetroArch hospeda no jogo aberto (`NETPLAY_HOST_TOGGLE`, uma vez); o `lume-link` já conta quem convida como pronto e servindo. Na fase `match`: aviso "Ligado ao R36S / Jogando com outro console", e as regras da partida (D8: menu sem pausa, sem Reiniciar nem Carregar estado, fim avisado ao outro). Os outros modos, sem porta: `ready` na fase `starting`; o centro reabre o jogo como servidor (`MatchInput::to_serve`) e o membro, na fase `match`, como membro (`from_state`), os dois pelo save state no slot atual (o caminho da 5.5, slot do usuário guardado e devolvido).
- **O outro console** recebe o convite no launcher (5.2). `MatchInput::from_state` passou a dar o papel pelo primeiro jogador: um membro que convida com porta hospeda, e o centro conecta nele.
- **Folhas:** espera ("Convite enviado", Cancelar; B também cancela, com `cancel` ou `end`); fim pelo motivo, como no launcher: `refused`/`timeout` "não aceitou" ("Chamar de novo" em cima, foco em OK), `busy`/`full` "em outro jogo", `no_mode`/`core_version` "não se ligam", `bios` "BIOS diferentes", `options` "Opções diferentes", `link_lost` ou cabo fora "desconectou"; um convite que o `lume-link` não mostra em 5 s conta como desconectado. Um `session` com o motivo de um convite antigo só vale como fim se o arquivo de estado mudou depois da chamada. O Fn fecha o menu com a chamada em curso; o resultado vira um aviso.
- **Procurar:** o `lume-run` (usuário `game`, sem root) grava `link-search` com o pid do jogo na pasta dele (`/run/user/1000/lume/`, como o `link-auto`). O `usb-gadget` lê o arquivo a cada volta (um `read` que falha quando não existe, sem processo) e o apaga: com a rede do gadget de pé (outro console dá energia), o `lume-link` membro procura o centro de novo (ele desiste em 30 s e não volta sozinho); no R36S (*role switch*) o papel host (`console-host`) com a espera inteira e os logs; no GA36 sem rede, só o evento. Eventos: `usb OK link search: asked from the game menu, ...`. A folha espera uma sessão por 25 s: achou, a linha vira "Chamar outro console"; não achou, "Nenhum console no cabo".
- **Pontos abertos:** no `input` com o chamador membro, o centro hospeda e o estado dele vence na conexão: o ponto do jogo de quem chamou se perde na partida (o save está copiado); para o chamador hospedar sempre, o convite teria de levar porta e o reabrir correr contra o `--connect` do outro (ver "Membro antes do host"). O aviso "O jogo reabre no mesmo ponto" (texto da 5.5) é cortado nos 384 px do cartão em en e es. Nada disso foi visto no aparelho.

## Ligação automática pelo cabo C-C (5.5)

Pedido do usuário (2026-12-21): com um jogo de GBA aberto, ligar um cabo USB-C para USB-C entre os dois consoles liga os dois sozinhos, sem menu. Código e testes de 2026-12-21, só no PC; a prova nos consoles está pendente.

**Por que o R36S sonda.** Num cabo C-C nenhum lado vê o outro: o R36S não sente VBUS e nenhum dos dois tem controlador CC; o GA36 não fornece VBUS (P-54). Mas o GA36 vira device sozinho quando recebe VBUS, como num PC (a rede do gadget sobe e o `lume-usb` inicia o `lume-link` membro). Então só o R36S pode procurar, ligando o papel host por um instante.

**Quem conta como "jogo que se liga sozinho".** Um jogo RetroArch cujo core tem, no catálogo, um modo de ligação com `how = "netpacket"` e sem chaves em `retroarch` para o sistema (o GBA no `gpsp_lume`, modo `cable`; o pacote com o patch do cabo, 10.3, entra na imagem no build da 9.1) ou, desde a 8.3, com `how = "core_options"` (o GB e o GBC no `gambatte_lume`: o cabo do próprio core, ligado com o jogo aberto pelo arquivo `link-cable`; ver "Ligação automática do GB e do GBC (8.3)"). O `lume-run` decide ao abrir o jogo, pelo catálogo, e:

- escreve `link-auto` na pasta de execução dele (`/run/user/1000/lume/link-auto`, em RAM) com o pid do jogo, e apaga ao fechar; desde a 5.7, só enquanto o jogo está no menu de ligação (o `link-want` do core, ver "Regras do primeiro teste com o cabo (5.7)");
- dá ao jogo as configurações de netplay da partida e a porta 55435 só para essa execução (`standby_keys`), mesmo sem sessão (só no modo `netpacket`: o cabo do `gambatte` não usa o netplay);
- avisa cada `lume-link` que aparece (um `pid` novo no arquivo de estado, lido a cada segundo durante o jogo) com `busy` ligado e a oferta do jogo em `auto`: sistema, core, versão do core (`display_version` do `.info`), os modos `netpacket`, o código do cabeçalho da ROM (`0xAC`, ou `unknown`) e o título.

**A sondagem no `usb-gadget` (só no R36S).** A cada volta do laço, com o arquivo `link-auto` presente e o processo do jogo vivo, a porta livre (UDC `not attached` há `HOST_BACK_WAIT` s, desde 2026-12-30, ver "Cabo vivo sem carga"; VBUS lido 1 nunca é porta livre, ver a 5.6 abaixo: nunca VBUS com um PC no cabo) e nenhum adaptador OTG: o papel host (`console-host`) por `PROBE_WAIT` (1,5 s) a cada `PROBE_EVERY` (5 s, mais ou menos até `PROBE_JITTER` = 2 s ao acaso desde a 5.6), em voltas curtas de `PROBE_POLL` (0,25 s) enquanto espera. Fica no papel host só se um console Lume aparecer. Um aparelho USB que responde à sondagem (aparece em `/sys/bus/usb/devices`) ganha a espera inteira de `CONSOLE_HOST_WAIT` (20 s) para mostrar a rede; se não for um console Lume, as sondagens param até o jogo fechar. A sondagem para quando o jogo fecha (a ligação que ela achou cai junto: VBUS desligado, o GA36 vê o cabo sair) e quando um PC aparece; volta quando o PC sai. O GA36 nunca sonda (não tem *role switch*). Uma procura do menu do jogo (`link-search`) durante uma sondagem passa a ser da procura, com a espera inteira e os logs.

**Log: uma linha por mudança de estado, nunca por sondagem.** No log do kernel (`lume-usb: auto link: ...`) e no `events.log` (`usb OK auto link: ...`): `probing for another console every 5 s`, `stopped probing (no game waits for a link)` (até a 5.7: `the game closed`), `stopped probing (a PC or another console powers the cable (UDC configured, VBUS ...))`, `the link ended, probing again`, `a USB device that is not a Lume console is on the cable, no more probes for this game`, e o `console-host: another console on <if>` de quando acha. Os passos de uma sondagem que não achou ninguém (papel, VBUS, espera) não vão a log nenhum; os erros (`ERROR: ... otg_switch is still ...`) vão sempre.

**Custo (estimado; a medir na prova do aparelho).**

- Sem jogo de GBA aberto: nada novo no `usb-gadget` além de uma abertura de arquivo que falha por volta (a cada 2 s, sem processo); o teste de processos da suíte confere zero processos por volta no R36S sem jogo. No `lume-run`, nada.
- Com o jogo aberto e sem cabo: VBUS ligado ~1,5 s a cada ~5 a 7 s (cerca de 25% do tempo) com nada pendurado no cabo, mais o controlador `dwc2` no papel host nesse tempo; o regulador de *boost* sem carga gasta poucos mA. Estimativa: da ordem de alguns mW em média, bem abaixo de 1% do consumo de um jogo. O `cdc_ncm` é carregado uma vez por serviço (nenhum `modprobe` por sondagem); cada sondagem são ~6 voltas de comandos internos do shell, sem processo (o `sleep 0.1` da espera do regulador só roda se ele não seguir o papel na hora). O `lume-run` passa a acordar uma vez por segundo durante um jogo de GBA para ler o arquivo de estado do `lume-link` (que não existe sem cabo).
- Ligados: o R36S alimenta o GA36 pelo cabo enquanto o jogo dele está aberto (o GA36 carrega pela bateria do R36S). É o preço do cabo; fechar o jogo no R36S desliga o VBUS.

**A partida começa sozinha.** Com a sessão formada (o `lume-link` centro no R36S, membro no GA36):

1. O membro com o jogo aberto manda um `invite` com `auto` ao entrar na sessão (ou quando o jogo abre); o centro com o jogo aberto aceita na hora com a oferta dele. Se o jogo do centro abriu depois, é o centro que chama e o membro aceita. Jogos de GBA diferentes nos dois valem (cada um roda o seu, como numa troca); o core e a versão têm de ser iguais. Sem jogo que se ligue sozinho do outro lado: `refuse` com `busy`, nada na tela.
2. O centro (R36S) hospeda: `start` com porta 0 na fase `starting`.
3. Os dois `lume-run` copiam o save (6.2; uma falha manda `end` com `save_copy`) e mandam `ready`. O do R36S manda `NETPLAY_HOST_TOGGLE` ao RetroArch (uma vez por jogo: é uma alternância) e `serving` com a porta 55435. O `lume-link` manda o `start` e os dois passam a `match`.
4. R36S: o jogo segue onde estava, já hospedando; aviso "Ligado ao GA36 / Cabo link conectado" (en: "Linked with the GA36 / Link cable connected"; es: "Conectada a la GA36 / Cable link conectado").
5. GA36, desde a 5.8: o `lume-run` manda `NETPLAY_CONNECT <ip do centro> 55435` ao RetroArch, que entra na partida com o jogo aberto, sem reiniciar; aviso "Ligado ao R36S / Cabo link conectado" (ver "Entrar na partida com o jogo aberto (5.8)"). Só quando o RetroArch recusa ou não responde em 3 s vale o caminho da 5.5: o `lume-run` mostra "Ligando ao R36S / O jogo reabre no mesmo ponto" (en: "Linking with the R36S / The game reopens at the same point"; es: "Conectando a la R36S / El juego se reabre en el mismo punto"), grava um save state no slot atual do RetroArch, fecha o jogo e o abre de novo na hora, sem passar pelo launcher, com `link=member <ip do centro>:55435 <modo>` e `-e <slot>` (o RetroArch carrega o estado ao abrir). O estado do usuário daquele slot (e a imagem) fica de lado como `<arquivo>.lume-keep`, por renomeação no cartão, e volta assim que o jogo reaberto carregou (primeiro quadro, ou 20 s sem as telas de carregamento); se o console desligar no meio, volta no próximo jogo aberto sozinho. Estado que não grava em 15 s: o slot volta como estava, `end` com `start_failed`, aviso "Não foi possível gravar", e o jogo segue sozinho.
6. Cabo tirado: cada um segue sozinho com o aviso da queda (6.1); o R36S volta a sondar enquanto o jogo dele estiver aberto, e o cabo de volta liga de novo (o GA36 reabre de novo, o R36S já hospeda e só manda `serving`).
7. Um jogador fecha o jogo: o `end` com `quit` vai ao outro ("O R36S saiu do jogo"); `busy` desligado.

**Correção junto (6.1).** O `lume-run` mandava o fim da partida como `{"cmd":"end","reason":...}`, que o `lume-link` recusa; agora manda o `end` congelado da 3.2, com o convite. E um jogo aberto sozinho manda `busy` ligado e desligado, como o contrato pedia.

**Testes (2026-12-21, sem aparelho).** `tests/usb/test_usb_gadget.sh` (pela `tests/integration/test_shell_suites.py -k usb`): sem jogo nenhuma sondagem; um `link-auto` de um processo morto não conta; com o jogo, sondagens curtas e o papel device com VBUS desligado entre elas; a sondagem dita uma vez e os passos dela fora do log; `cdc_ncm` uma vez; um PC no cabo para as sondagens e o VBUS fica desligado, e elas voltam quando ele sai; o outro console achado fica (o `lume-link` centro no endereço da ligação, VBUS ligado); o jogo fechado desliga tudo e não sonda mais; um aparelho que não é console ganha a espera inteira e as sondagens param; TERM durante uma sondagem deixa o papel device; o GA36 nunca sonda; zero processos por volta no R36S sem jogo. `lume-link` (`tests/session.rs`): o cabo entra com os dois jogos abertos e a partida começa sozinha com o R36S hospedando; chamado sem jogo do outro lado recusado com `busy` sem nada na tela (também com o outro parado no launcher); o centro chama quando o jogo dele abre; o jogo fechado antes do início encerra para os dois; chamados cruzados formam uma partida só. `lume-core`: os campos novos sem mudar nenhuma linha congelada. `lume-run` (`linkrun` e `tests/run.rs`): o centro copia o save, hospeda uma vez só, avisa o início e a queda, e um `lume-link` novo é avisado de novo; o membro grava o estado, fecha, reabre como membro com `-e` sem passar pelo launcher, devolve o slot do usuário e não reabre de novo; estado que não grava deixa o jogo sozinho com o slot intacto; o arquivo `link-auto` só com um core `netpacket`; os textos nos três idiomas.

**Prova nos consoles (pendente).** Depende do pacote do `gpsp_lume` (modo `cable`, `netpacket`, no catálogo) na imagem (10.3). Passos:

1. Imagem com esta change nos dois; nenhum dos dois no cabo do PC (o cabo C-C ocupa a porta OTG).
2. R36S com um jogo de GBA aberto, sem cabo: `events.log` com uma única linha `auto link: probing ...`; um minuto sem outra linha de `console-host`.
3. GA36 com um jogo de GBA aberto; ligar o cabo C-C. Esperado: em até ~7 s o R36S acha o GA36 (`console-host: another console on usb...`), os dois `lume-link` em sessão, `automatic invite` no log do `link`, o aviso "Ligado ao GA36" no R36S, e o GA36 fecha e reabre no mesmo ponto com o aviso. Conferir que o estado do slot do GA36 voltou a ser o do usuário (data do arquivo).
4. Troca ou batalha pelo cabo sem fio do jogo; depois tirar o cabo: aviso da queda nos dois, os dois seguem.
5. Religar o cabo: liga de novo (o GA36 reabre de novo; o R36S não liga o host duas vezes).
6. Fechar o jogo no R36S: VBUS desligado (o GA36 para de carregar), `stopped probing (no game waits for a link)`.
7. Cabo do PC no R36S com o jogo aberto: `stopped probing (a PC ...)`, nenhum VBUS (conferir `/sys/class/regulator/*/state` do `otg_switch` em `disabled` o tempo todo).
8. Custo: corrente da bateria do R36S (método da battery-tracking) com o jogo aberto e sem cabo, com e sem a sondagem (`PROBE_EVERY` alto), anotada aqui.
9. No GA36 reaberto (cliente do netplay aberto com `-e`): conferir que o jogo está no ponto em que estava antes da ligação, e não no estado do R36S (o host `netpacket` não deveria mandar o estado dele: cada um roda o seu jogo).

**Pontos abertos.** Um PC ligado durante os ~1,5 s de uma sondagem fica com duas fontes de VBUS nesse instante (o papel host não lê o estado do UDC); um pendrive USB-C ligado direto no R36S com o jogo aberto recebe VBUS em pulsos até as sondagens pararem (uma espera de 20 s); os textos dos avisos novos ainda não passaram pelo protótipo; o netplay cliente com `-e` no `gpsp` não foi visto no aparelho; o launcher (5.2) ainda não usa `play.auto` (não há tela de convite ainda).

### Procura sozinha e conexão velha (5.11, 2026-12-26)

**O que acontecia.** Só o R36S alimenta o cabo, e só sondava com um jogo de GBA ou GB aberto. Nos
outros jogos dependia da busca do menu, que também falhava: a PHY do R36S não sente o cabo sair, o UDC
ficava `configured` (medido: 65 minutos) e a rede do gadget seguia de pé. A busca no R36S caía então
no caminho do membro ("procurar o centro"), e a do GA36 é sempre essa: os dois esperavam.

**A conexão velha (`stale_watch`).** Só em console com role switch, com o UDC `configured`:

- sem VBUS por `PORT_FREE_AFTER` (3 s), ou com o VBUS que caiu e voltou, o serviço escreve
  `disconnect` e `connect` em `soft_connect`. O estado passa a `not attached` e a rede cai; um PC
  que esteja ali enumera de novo. Uma vez por queda do VBUS, com uma linha no `events.log`;
- uma busca pedida nesse intervalo espera, em vez de seguir como membro;
- nunca no GA36: a leitura de VBUS dele oscila com o PC ligado.

**A procura sozinha.** Com a porta livre, o R36S sonda a cada `PROBE_IDLE_EVERY` (10 s; 0 desliga),
no launcher e sobre qualquer jogo, sem linha de log por sondagem. Achado o outro console, a sessão
fica de pé até o cabo sair, então o convite do GA36 chega. Um aparelho que não é um Lume para a procura.

**Custo e risco.** O cabo fica com 5 V por ~1,5 s a cada ~10 s, sem nada pendurado; a corrente não foi
medida. Um PC ligado durante uma sondagem encontra duas fontes de VBUS por até ~1,5 s, como já
acontecia com um jogo de GBA aberto.

**Não coberto.** Às 21:00 de 2026-12-26 o PC perdeu o R36S 0,3 s depois de enumerar, com o VBUS sempre
em 1 nas leituras: sem queda vista, nada dispara a religação. Não havia sondagem rodando. Uma queda
mais curta que uma volta do laço também não é vista.

### Entrar na partida com o jogo aberto (5.8)

Pedido do usuário (2026-12-21): na ligação automática, o jogo do membro não pode reiniciar. Código e testes de 2026-12-21, só no PC; a prova nos consoles está pendente.

**O que o RetroArch 1.22.2 já fazia.** O menu dele ("conectar a uma sala", `action_ok_netplay_connect_room` em `menu/cbs/menu_cbs_ok.c`) entra numa partida sem recarregar o conteúdo quando o core usa a interface de pacotes: `RARCH_NETPLAY_CTL_ENABLE_CLIENT` e `CMD_EVENT_NETPLAY_INIT_DIRECT` com `"<ip>|<porta>"` sobre o jogo aberto. Para os outros cores ele sempre recarrega (`task_push_netplay_crc_scan` e `CMD_EVENT_NETPLAY_INIT_DIRECT_DEFERRED`). Faltava só um comando de rede que chegasse a esse caminho: o `--connect` vale só ao abrir.

**Patch 0024 (`aports/retroarch/0024-netplay-connect-network-command.patch`).** Comando novo na interface de comandos de rede (porta 55355, só em 127.0.0.1 pelo patch 0009), na tabela de comandos com argumento (`action_map` de `command.h`):

```text
NETPLAY_CONNECT <ip> [<porta>]         sem porta: netplay_ip_port
-> NETPLAY_CONNECT OK <ip> <porta>     cliente iniciado no jogo aberto
-> NETPLAY_CONNECT ERROR <motivo>      usage | not-netpacket | busy | failed
```

- `not-netpacket`: o core não usa a interface de pacotes (core de sincronização de entrada, ou nenhum conteúdo). **Decisão:** o comando recusa esses cores. O RetroArch recarrega o conteúdo para um cliente deles (os ganchos do netplay e o estado do core começam juntos), e o cliente recebe o estado do host ao conectar de qualquer jeito; entrar sem recarregar mudaria o ponto em que o netplay começa a guardar estados, nunca provado. Para eles vale a reabertura.
- `busy`: o netplay já está ligado (hospedando ou conectado); `failed`: a conexão não começou (endereço errado, nada escutando). `usage`: argumento malformado.
- O `OK` sai quando o cliente começou o aperto de mão, não quando a partida já corre; uma queda depois disso é vista pelo `lume-link` como sempre.

**Patch 0025 (`aports/retroarch/0025-netplay-host-bind-address.patch`).** `LUME_NETPLAY_BIND=<endereço numérico>`: o host escuta só nesse endereço (`AI_NUMERICHOST`, sem o `in6addr_any` do upstream e sem cair para "todos") e não responde à descoberta na rede local; vazia ou ausente, nada muda. Lida uma vez. Cliente e servidor de retransmissão não a leem.

**No `lume-run`** (`linkrun.rs`, `main.rs`): no `match` de uma partida automática, o membro manda `linkrun::connect_command(servidor)` (`NETPLAY_CONNECT 10.55.237.17 55435`) e espera a resposta sem parar o laço (`linkrun::Join`, olhado a cada `CHECK_EVERY` e no fim do prazo):

| Resposta | O que acontece |
|---|---|
| `OK` | o jogo segue, já na partida; aviso "Ligado ao R36S / Cabo link conectado"; a partida acompanhada como no host (aviso da queda, `end` com `quit` ao fechar o jogo) |
| `ERROR <motivo>` | log `RetroArch refused the join (<motivo>)` e a reabertura da 5.5 (save state, fechar, reabrir com `-e`) |
| nada em `CONNECT_WAIT` (3 s) | log `RetroArch did not answer the join` e a reabertura (um RetroArch sem o patch 0024 só registra um comando desconhecido) |

Como no host automático, o jogo que entrou no lugar não ganha os atalhos do próprio RetroArch fora da partida (`MATCH_KEYS`, D8) que a reabertura dava pela linha `link=`: o RetroArch dele abriu com as configurações de espera (`standby_keys`), e nenhum comando de rede muda uma configuração (só há `GET_CONFIG_PARAM`). Desde a 5.7 as regras D8 do lado do `lume-run` valem para ela (e para a do host): sem o atalho de Carregar estado nem o do menu do RetroArch, menu Lume sem Reset nem Carregar estado, sem pausa; o Lume não liga nenhum atalho do RetroArch aos botões, então sobra só um teclado ligado ao console. O centro de uma partida aberta pelo launcher recebe `LUME_NETPLAY_BIND` com o endereço da ligação; o jogo que hospeda depois de aberto (ligação automática e "Chamar outro console") recebe nela um arquivo (patch 0030, abaixo).

**Prova de build (2026-12-21).** Os dois patches aplicam sobre 0001-0023 (`tests/unit/test_retroarch_patches.py`, que aplica todos sobre a fonte original) e `command.c`, `retroarch.c`, `input/input_driver.c` e `network/netplay/netplay_frontend.c` compilam sem aviso no contêiner `lume-builder:3.25-x86_64` (configure com networking e comandos). O build inteiro para em arquivos que pedem `linux-headers`, que o contêiner não tem; nada a ver com os patches.

**Testes (2026-12-21, sem aparelho).** `linkrun`: o texto exato do comando, a leitura das respostas, `OK` entra, `ERROR busy` e o silêncio voltam à reabertura (esta só depois dos 3 s), o endereço do `bind` só para o centro de netplay. `tests/run.rs`: o membro entra no jogo aberto (sem `SAVE_STATE` nem `QUIT`, o mesmo processo, o slot do usuário intacto, um comando por partida, `end` ao fechar); o RetroArch recusa e o membro reabre como antes, com o `NETPLAY_CONNECT` antes do `SAVE_STATE`; o RetroArch calado e o membro reabre depois de ~3 s.

**Prova nos consoles (pendente).** Com o pacote do RetroArch novo nos dois e o pacote do `gpsp_lume` com o modo `netpacket` (10.3): os passos 3 a 5 da 5.5, agora esperando que o GA36 **não** feche o jogo (`joined the R36S in the running game` no log do `lume-run`, nenhum `SAVE_STATE`), que a troca pelo cabo sem fio funcione, e que o jogo do GA36 continue no ponto dele (o host `netpacket` não manda estado). Religar o cabo: entra de novo sem reiniciar. Com o Wi-Fi ligado, numa partida aberta pelo launcher, a porta 55435 não aceita conexão pelo Wi-Fi (9.4).

**Patch 0030 (`aports/retroarch/0030-netplay-bind-address-from-a-file.patch`, 2026-12-24).** O jogo que se liga sozinho abre antes do cabo, então o endereço não cabe no ambiente, e o host escutava em todas as redes, também no Wi-Fi (contra o D11). Com `LUME_NETPLAY_BIND=/<arquivo>`, o RetroArch lê o endereço na primeira linha do arquivo cada vez que começa a hospedar. O `lume-run` grava `link-bind` logo antes do `NETPLAY_HOST_TOGGLE`: o endereço que o `lume-link` anuncia para a partida ou, quando ele ainda não anunciou, o deste console no cabo (`/run/lume/usb/state`). Sem endereço, o host não começa e a partida acaba com `start_failed`. Se o cabo volta com outro console e o endereço muda, o host antigo é encerrado e um novo começa.

**Pontos abertos.** O N64 com `netpacket` (12.6) usa o mesmo comando quando houver partida automática para ele; os atalhos do próprio RetroArch (`MATCH_KEYS`) no jogo que entrou no lugar (o mesmo do host; um teclado só).

### Regras do primeiro teste com o cabo (5.7)

Primeiro teste com o cabo direto (usuário, 2026-12-21: R36S centro, GA36 membro, os dois tinham acabado de sair do cabo do PC). Código e testes de 2026-12-21, só no PC; a prova nos consoles está pendente.

**1. Um host novo no cabo reinicia a rede do cabo.** O usuário teve de tirar e pôr o cabo muitas vezes. No `events.log`: o GA36 saiu do PC com o UDC ainda `configured` (o VBUS dele pisca, então VBUS 0 com o UDC `configured` é tratado como *glitch* e a rede fica); quando o R36S ligou o VBUS, o GA36 registrou só `device: disconnected` e `device: connected` (o `logd`), nunca `network: down/up`: o gadget foi desligado e enumerado de novo entre duas voltas do `usb-gadget`, que leu `configured` dos dois lados. A rede e o `lume-link` membro da sessão do PC ficaram, e o membro já tinha desistido (30 s sem centro); o centro do R36S esperou 60 s (`search: no console joined in 60 s; stopping`) com o GA36 enumerado (`host_devs=1`). Agora:

- **Device (`usb-gadget`):** a função NCM desliga o *carrier* a cada desconexão e liga de novo quando um host a escolhe, e o kernel conta as mudanças (`/sys/class/net/usb0/carrier_changes`). Com a rede no ar, cada volta lê esse contador (uma leitura, sem processo); se mudou e o *carrier* está ligado de novo, é uma enumeração nova: a rede recomeça do zero (endereço, concessão nova do `udhcpd`, SSH, `lume-link` membro), com o evento `network: a new host on usb0, started again`. Um *glitch* de VBUS sem desconexão não mexe no contador: a regra do *glitch* continua. Com um PC, MTP e SSH ficam como hoje; um PC que enumera de novo (cabo tirado e posto rápido) também recomeça a rede, como já acontecia quando a volta via o UDC sair de `configured`.
- **Centro (`usb-gadget` e `lume-link`):** o centro do cabo é iniciado com `--search-ms 0` (busca sem limite, opção nova do `lume-link`) e só para quando a interface do cabo some (`host-remove`, o outro console saiu, ou a sondagem desligou o VBUS).

**2. Toda partida roda em modo desempenho (regra do usuário).** Jogo lento numa partida (22,6 fps de 59,73 nos dois): a CPU ficou no clock mínimo (600 MHz quase o tempo todo), porque a *thread* do emulador dorme esperando a resposta do outro console e o `schedutil` mantém o clock baixo; o usuário confirmou que o modo desempenho resolve. **Regra:** toda partida multijogador, em qualquer modo de ligação (cabo direto, convite, sincronização de entrada, `netpacket`, `core_options`), roda em modo desempenho nos dois consoles, ligado com o jogo aberto quando a partida começa (sem reiniciar o jogo) e de volta à escolha do usuário quando ela acaba. Se o modo já está ligado pelas linhas do usuário (`performance`, `performance_system`, `performance_game`), nada muda.

- **`lume-power`:** linha nova no FIFO `/run/lume/power`: `match on` e `match off`. Num jogo, `match on` aplica o perfil de novo na hora com o modo desempenho (evento `profile: game -> game (...) (performance match on)`) e `match off` volta ao perfil da escolha do usuário; nada acontece com o modo já ligado pelo usuário, no modo manual, com os perfis desligados (`enabled 0`), nem fora de um jogo. Na suspensão a partida fica guardada e volta com o `resume`. `game`, `end`, `menu` e `idle` limpam a partida (um jogo novo começa sem ela). O `power.state` ganha a linha `match on` enquanto ela dura. Os dois consoles aplicam cada um a sua regra; não há mensagem entre eles para isso.
- **`lume-run`:** manda `match on` quando a partida começa no jogo aberto e `match off` quando o fim dela aparece no arquivo de estado do `lume-link` (o jogo segue sozinho): partida aberta pelo launcher (convite da 5.2, nos dois papéis, desde a abertura do jogo), membro reaberto (5.5), partida automática hospedada no jogo aberto (5.5) e membro que entrou no jogo aberto (5.8). O `end` do fim do jogo limpa a partida no `lume-power` também.

**3. A ligação automática começa no menu de ligação do jogo.** Antes, o R36S sondava o cabo com qualquer jogo de GBA aberto. Agora o `link-auto` (a bandeira que o `usb-gadget` sonda) só existe enquanto o core diz que o jogo está no menu de ligação. Contrato com o patch do `gpsp` (branch `lume-link-gpsp3`): o core escreve `$XDG_RUNTIME_DIR/lume/link-want` (`/run/user/1000/lume/link-want`) com o pid dele e uma quebra de linha quando o jogo passa a porta serial ao modo multijogador, e apaga o arquivo quando o jogo sai desse modo e ao descarregar. Um core antigo nunca escreve: o jogo dele não é sondado.

- O `lume-run` lê o `link-want` a cada segundo do jogo (já lia o estado do `lume-link`): um pid vivo cria o `link-auto` (com o pid do jogo); sem ele, o `link-auto` sai depois de 10 s de folga (`WANT_GRACE`: um jogo que sai do modo por um instante entre duas telas do menu não derruba a sondagem). Enquanto a partida automática que este console hospeda dura, o `link-auto` fica mesmo fora do menu (tirar derrubaria o cabo no meio da partida). Um `link-want` deixado por um jogo anterior é apagado antes de cada jogo.
- O `usb-gadget` para de sondar quando o `link-auto` some (`stopped probing (no game waits for a link)`) e desliga o VBUS de uma ligação que a sondagem achou.
- **GB e GBC (`gambatte`, modo `core_options`):** desde a 8.3 também se ligam sozinhos, com o mesmo contrato do `link-want` (patch `0002` do `gambatte`); ver "Ligação automática do GB e do GBC (8.3)".

**4. SNES e os outros sistemas de dois controles: só pelo convite.** O usuário tentou SNES a dois e não ligou: a ligação automática (5.5) cobre só os cores `netpacket` (GBA no `gpsp`). Os sistemas de sincronização de entrada (`how = "input"`: SNES, NES, Mega Drive e os outros de "Multijogador por netplay") ligam pelo convite do launcher (5.2: "Jogar com outro console" no menu do jogo), que estava no branch mas ainda não instalado nos consoles. A ligação automática não vai a esses modos nesta tarefa.

**Testes (2026-12-21, sem aparelho).** `usb-gadget` (`tests/usb/test_usb_gadget.sh`): o *glitch* de VBUS sem desconexão mantém a rede; o *carrier* desligado sozinho não reinicia nada; o contador que mudou com o *carrier* ligado reinicia a rede uma vez, com concessão nova e um `lume-link` membro novo, MTP e SSH de volta; o centro com `--search-ms 0`; a bandeira que some com o jogo aberto para a sondagem. `lume-link` (`tests/session.rs`): o centro sem limite de busca não desiste e aceita um membro que chega tarde. `lume-power` (`tests/unit/test_power_service.py`): `match on` liga o modo com o jogo aberto e `match off` volta à escolha do usuário; com o modo já ligado nenhuma escrita; partida guardada na suspensão e limpa no fim do jogo. `lume-run` (`linkrun` e `tests/run.rs`): o `link-want` com pid vivo, morto ou lixo; a bandeira segue o menu de ligação, a folga e a partida; `match on`/`match off` na partida aberta pelo launcher, na hospedada e na do membro que entrou no jogo aberto; no centro automático, `match on` depois do início, `match off` na queda e `end` no fim.

**Prova nos consoles (pendente).** Os dois saindo do cabo do PC: ligar o cabo C-C uma vez, sem tirar e pôr; o GA36 registra `network: a new host on usb0, started again` e o membro entra; o centro não para sozinho. Numa partida: `performance match on` no `events.log` dos dois, o clock no topo e os fps cheios; a partida acaba e o perfil volta. Com o `gpsp` novo: sem sondagem com o jogo fora do menu de ligação, sondagem ao entrar nele.

### Cabo vivo sem carga (2026-12-30)

**O que acontecia (visto no R36S, 11h46 a 11h51).** O carregador ficou sem energia com o PC no cabo de
dados. O `online` do `rk817-charger` foi a 0, e o PC continuou ali: o serviço soltou o gadget 27 vezes, e
o PC enumerou de novo em 0 a 2 s depois de cada uma. Dois defeitos, repetidos no PC pela suíte:

- **O laço:** soltar tira o UDC de `configured`, e isso apagava a marca "já soltei nesta queda".
- **Os 5 V contra o PC:** `port_free` dava a porta como livre com 3 s de VBUS 0, mesmo com o UDC em
  `configured`, e na hora em que o UDC saía dele. A sondagem ligava o VBUS com o PC no cabo (na suíte, 6
  vezes em 12 s). No console, o `Mode Mismatch Interrupt: currently in Host mode` do `dwc2` combina com isso.

**O que muda.** No R36S o `online` segue o carregador e não prova que o PC saiu. Quem diz é o UDC:

- **Porta livre** só com o UDC em `not attached` há `HOST_BACK_WAIT` (10 s; o PC volta em até 2 s). O
  mesmo tempo vale no início do serviço. O UDC é lido de novo logo antes de escrever o papel host.
- **Soltar sozinho** só depois de um VBUS 1 visto com o UDC em `configured`, uma vez por queda. O PC que
  enumera com o VBUS já em 0 está vivo e não é solto até a carga voltar (aí, no máximo uma vez).
- **A busca do menu**, com o UDC em `configured` e sem VBUS, solta uma vez para saber se o PC está lá:
  se ele volta, o membro procura na rede dele; se não, o console alimenta o cabo depois da espera.

**O que não cobre.**

- Sem carregador o tempo todo: tirado o cabo do PC, o UDC preso em `configured` não se solta sozinho. O
  convite do outro console só chega depois de uma busca no menu do R36S ou de ligar o carregador.
- Um PC dormindo ou desligado não enumera: depois de solto, não há como separá-lo de um cabo tirado.
- Um PC ligado durante uma sondagem ainda encontra as duas fontes por até ~1,5 s (5.11).

**Prova no R36S (pendente).** Com o PC no cabo de dados, tirar o carregador: uma linha `let go of the old
connection` e o `otg_switch` em `disabled` o tempo todo. Depois tirar o cabo do PC, ligar o GA36 e ver o convite.

### Dois R36S no mesmo cabo (5.6)

Pedido do usuário (2026-12-21): dois R36S num cabo C-C nunca podem dar VBUS os dois ao mesmo tempo. Código e suíte de 2026-12-21, só no PC; a prova com dois R36S está pendente. Os dois cartões já levam os conjuntos do GA36 e do R36S, nada a mudar nisso.

**Regra.** Quem sonda primeiro alimenta o cabo e é o centro. O outro vê o VBUS no PMIC (`rk817-charger`, `online` = 1), não escreve o papel host, vira device como com um PC (a rede do gadget sobe e o `lume-usb` inicia o `lume-link` membro) e para de sondar (`stopped probing (a PC or another console powers the cable ...)`). Quando o centro desliga o VBUS (jogo fechado), o outro volta a sondar depois de `HOST_BACK_WAIT` s com o UDC em `not attached`.

**Corrida (os dois sondam juntos).** No `usb-gadget`:

1. **Parte aleatória no período** (`probe_next`): a próxima sondagem vem em `PROBE_EVERY` ± até `PROBE_JITTER` s (5 ± 2 s), sorteada pelo `$RANDOM` do `ash` do busybox (comando interno, sem processo); sem ele, um gerador pequeno semeado uma vez pelo endereço do console (do número de série) e pelo pid. Dois R36S que sondaram juntos uma vez não repetem.
2. **VBUS lido de novo logo antes do papel host** (`ch_on`): depois de `port_free` e de derrubar a rede do gadget, e imediatamente antes de escrever `host` no *role switch*. VBUS 1 recusa: a sondagem em silêncio (estado `refused another host powers the cable ...`, sem log), o pedido à mão com a recusa de sempre.
3. **VBUS 1 nunca é porta livre** (`port_free`), diga o UDC o que disser: um PC ou o outro R36S. Por `VBUS_SETTLE` (1 s) depois de este console desligar o próprio VBUS, um VBUS 1 ainda pode ser o dele descendo: nada é decidido nesse intervalo (a sondagem à mão é recusada).
4. **Os dois host ao mesmo tempo.** Se os dois leram VBUS 0 e escreveram `host` na mesma fração de segundo, só dá para separar o VBUS do outro do próprio se o PMIC não ler o próprio *boost*. Isso é aprendido (`self_vbus_learn`): uma sondagem que ficou com o VBUS ligado por `VBUS_SETTLE` s com o PMIC ainda em 0 prova que o próprio VBUS não aparece (`console-host: own VBUS not seen by the PMIC`, uma vez por serviço). Daí em diante, VBUS 1 enquanto este console espera como host é o outro R36S, e ele sai do papel host na hora (`console-host: another console powers the cable ..., this one stays a device`; na suíte, em ~0,1 s). Sem essa prova, os dois ficam juntos no máximo um `PROBE_WAIT` (1,5 s) e a parte aleatória os separa na volta seguinte.

**O que o driver diz (kernel 7.3.9, `drivers/power/supply/rk817_charger.c`).** O `online` do `rk817-charger` é `plugged_in`, que só muda nas interrupções de *plug-in* e *plug-out* do PMIC (lido de `RK817_SYS_STS` no início); não depende do papel USB nem do regulador `otg_switch`. O driver não diz se o próprio *boost* acende o *plug-in* (o próprio autor do driver não testou o modo OTG, no comentário da tensão de entrada). E o bring-up do R36S registrou que a porta OTG não carrega e que o `bvalid` sobe com o carregador DC, o que sugere que o pino de entrada do carregador é o da porta DC; já o achado de 2026-12-21 (o PMIC vê o cabo do PC sair) diz o contrário. Por isso a regra funciona dos dois jeitos: o próprio VBUS visto ou não, e o caso a confirmar está na prova. Se o `online` seguir só a porta DC, o carregador DC ligado bloqueia a sondagem (VBUS 1 nunca é porta livre) e o VBUS do outro R36S não é visto: aí a regra se apoia só na parte aleatória e no `PROBE_WAIT` curto, e a leitura do VBUS tem de vir de outro lugar (um ponto aberto).

**Carga de um R36S pelo outro (D9).** O R36S device recebe os 5 V do centro; se esse VBUS chegar ao carregador dele, ele carrega pela bateria do centro. O driver só deixa gravar `charge_full` e `constant_charge_voltage_max` (bateria); o limite de corrente de entrada fica fixo em 1,5 A, escrito pelo próprio driver no *plug-out*, sem propriedade no sysfs. Limitar durante a ligação pede um patch do driver (uma propriedade `input_current_limit` gravável): ponto aberto, decidido depois da prova medir se há carga.

**Prova com dois R36S (pendente; R36S, USUARIO).** Os dois com esta change, nenhum no cabo do PC, carregador DC fora:

1. Antes do cabo, nos dois: `cat /sys/class/power_supply/rk817-charger/online` com a porta OTG vazia (esperado 0); depois ligar o papel host num deles pela procura (`sh -c 'echo $$ > /run/user/1000/lume/link-search; sleep 25'`, por SSH; até a `lume-integration` 3.1 era `usb-gadget console-host on`) e, com o host ligado e nada no cabo, ler de novo (1 = o PMIC vê o próprio *boost*; 0 = não vê, e o log traz `own VBUS not seen by the PMIC`).
2. Com o carregador DC ligado e a porta OTG vazia, ler `online` (1 aqui = o `online` segue a porta DC: anotar, a regra perde a leitura do VBUS do outro).
3. Um jogo de GBA aberto nos dois, cabo C-C ligado: em até ~7 s só um fica host (`otg_switch` `enabled` só nele, `disabled` no outro o tempo todo), o outro com `stopped probing (a PC or another console powers the cable ...)`, os dois `lume-link` em sessão.
4. Abrir os jogos ao mesmo tempo várias vezes (ou religar o cabo): nunca os dois com `otg_switch` em `enabled` por mais de uma sondagem; anotar quantas vezes os dois sondaram juntos (`another console powers the cable` no log).
5. Medir a corrente de entrada do R36S device (`current_avg` da bateria) ligado ao outro: carrega ou não. Se carregar, decidir o patch do limite de entrada.
6. Fechar o jogo do centro: VBUS desligado, o outro volta a sondar e passa a centro se o jogo dele continuar aberto.

**Testes (2026-12-21, sem aparelho).** `tests/usb/test_usb_gadget.sh`: os intervalos entre sondagens ficam em 1 ± 0,5 s (com as voltas do laço) e não são todos iguais; VBUS 1 aparecendo logo antes do papel host (durante a queda da rede do gadget) recusa a sondagem em silêncio, sem papel host nem VBUS; o VBUS do outro para a sondagem e o gadget volta a subir como device com o `lume-link` membro; com o próprio VBUS aprendido como invisível, o outro R36S ligando junto faz este sair do papel host numa volta e não sondar mais enquanto o VBUS do outro durar; o outro saindo, a sondagem volta.

## Partida de jogos LÖVE (grupo 13)

No LÖVE não há netplay do RetroArch: a partida existe só se o próprio jogo tiver rede, e o Lume só diz ao jogo o papel e o endereço. O LÖVE 11.5 da imagem traz o `enet` (UDP) e o LuaSocket 3.0-rc1.

**Contrato (13.2).** O jogo de uma partida aberta pelo convite do launcher recebe no ambiente:

| Variável | Valor | O que o jogo faz |
|---|---|---|
| `LUME_LINK_ROLE` | `center` ou `member` | `center` hospeda, `member` entra |
| `LUME_LINK_SERVER` | `<ip>:<porta>` | o centro escuta na porta, o membro conecta no endereço |
| `LUME_LINK_NAME` | o modelo do console (`R36S`, `GA36`); pode faltar | o nome do jogador |

- **Porta:** sempre a da partida, 55435, a mesma do netplay do RetroArch (escolha do usuário, 2026-12-23), em TCP ou UDP. O jogo usa a porta que recebe, não a própria de fábrica.
- **Sem as variáveis**, o jogo foi aberto sozinho e não deve procurar ninguém.
- **O membro pode abrir antes de o centro escutar** (o `serving` sai um segundo depois de o jogo do centro abrir): o jogo tenta conectar de novo até conseguir.
- **Fim:** fechar o jogo encerra a partida nos dois lados (`end` com `quit`). Se a ligação cai, o Lume avisa na tela e o jogo segue: cabe a ele tratar a perda da própria conexão.

**No sistema.** O catálogo declara os modos de um runner nativo em `runner_links` (`docs/CATALOG.md`); o `love` tem o modo `lan`, até 4 consoles, `same = ["core_version", "game"]`. O id do runner faz o papel do core na oferta, no convite e na linha `link=`; o código do jogo é o nome do arquivo sem a extensão (`linkmatch::file_code`), então os dois consoles precisam do mesmo jogo **com o mesmo nome de arquivo**. O launcher mostra "Jogar com outro console" em todo jogo LÖVE: ele não sabe quais têm rede, e um jogo sem ela só abre sozinho nos dois. Qualquer erro na linha `link=` abre o jogo sozinho, com o motivo no log do `lume-run`.

**O controle num jogo LÖVE.** O primeiro joystick (`love.joystick.getJoysticks()[1]`) é o aparelho bruto, que o Lume segura e que não manda nada (no R36S, o `adc-joystick`; no GA36, um com o mesmo nome do controle). O controle do Lume vem depois. Use os eventos (`love.gamepadpressed`) ou percorra todos os que respondem `isGamepad()`, nunca só o primeiro (medido nos dois consoles em 2026-12-23).

**Nos testes** (`link_love.py`) as mesmas chaves podem vir de um arquivo de `/tmp` (`role=`, `server=`, `name=`), que também liga o jogo automático (`auto=1`). O caminho do produto, sem esse arquivo, é o `link_love_invite.py`: sessão real do `lume-link` pelo proxy, convite e aceite pelos botões do launcher, o ambiente do jogo conferido e o fim da partida (`uv run python tests/device/link_love_invite.py --seconds 14 [--game zombies] [--member-invites]`).

**Jogos do teste** (`uv run python tests/device/link_love.py --game <jogo>`, só durante o teste em `roms/love`, fora da imagem): cada jogo real vem do upstream num commit fixo (`tests/device/love/<jogo>/source.toml`, com sha256) e os patches do Lume (`patches/`), montados num `.love` na hora.

| Jogo | Licença | Rede | Adaptação | Partida (2026-12-23, pelo proxy, R36S centro) |
|---|---|---|---|---|
| Link Pong (`linkpong`, nosso) | do projeto | TCP, *lockstep* das entradas, hash do estado por segundo | — | 60 s: os mesmos 3.600 quadros e o mesmo placar, nenhum hash diferente |
| NAtoms (GreffMASTER, fork do KleleAtoms) | MIT | ENet/UDP 5047, cliente e servidor, por turnos | controle como cursor e tela escalada ao display; a partida pelo `LUME_LINK_*`, direto ao lobby; jogo automático do teste | uma partida inteira, 55 jogadas de cada lado, o mesmo vencedor e o mesmo tabuleiro |
| Zumbis (`lua-top-down-multiplayer`, Prashant Gupta) | MIT (as imagens vêm no repositório sem licença própria) | ENet/UDP 22122, cliente e servidor em tempo real, 30 atualizações por segundo | um jogo de 640x480 com o servidor dentro do jogo do centro; anda pelo direcional, mira pelo analógico direito ou no zumbi mais perto, atira com A; jogo automático do teste | 120 s: 30,1 e 28,4 atualizações por segundo, maior intervalo ~90 ms, RTT 20 e 26 ms |
| Lume Tennis (`tennis`, nosso) | do projeto | TCP, *lockstep* das entradas, hash do estado por segundo | — | 300 s: os mesmos 18.000 quadros e o mesmo placar, 300 conferências sem diferença; os cenários com defeito estão abaixo |

**O que a partida de agilidade mostra.** Um jogo LÖVE em rede é, em geral, cliente-servidor sem previsão: cada console move o próprio jogador na hora e vê o outro com o atraso da rede (o RTT) mais o intervalo entre as atualizações do servidor (33 ms nesse jogo); os inimigos e os tiros vêm do servidor. Pelo proxy do PC o membro perdeu ~6% das atualizações (o ENet descarta as que chegam tarde), sem tranco visível. É o contrário do netplay do RetroArch, em que os dois consoles rodam o mesmo jogo quadro a quadro e esperam ou voltam no tempo.

**Lume Tennis** (change `lume-tennis`, `tests/device/love/tennis/`). Tênis de 1 contra 1, só para dois consoles, com a câmera atrás do próprio jogador: A forte, B efeito, X lob, o direcional anda e mira, Select mostra a linha de medidas da ligação. As regras (`sim.lua`), o robô do teste (`bot.lua`) e a rede (`net.lua`) não usam o LÖVE e rodam no `luajit` do PC. Conferido só no PC (2026-12-24), por `tests/unit/test_love_tennis.py` (no `luajit`): as regras, partidas inteiras entre dois robôs, e duas partidas ligadas por um transporte em memória com atraso, blocos segurados, silêncio e corte, sem nenhum hash diferente. Nos dois consoles, pelo proxy do PC (2026-12-24): os quatro cenários abaixo, a partida pelo convite, a imagem conferida, Select nos dois e X no R36S (botões mandados pelo `lume dev keys`). Falta o usuário jogar pelo cabo direto.

O teste nos dois consoles joga sozinho pelo proxy do PC. Cada cenário liga um defeito do `lume link-proxy` e tem o próprio julgamento. Todos passaram nos consoles em 2026-12-24, com as medidas da tabela seguinte.

```
uv run python tests/device/link_love.py --game tennis --scenario good --center r36s --seconds 60
uv run python tests/device/link_love.py --game tennis --scenario delay --center r36s --seconds 60
uv run python tests/device/link_love.py --game tennis --scenario loss --center r36s --seconds 60
uv run python tests/device/link_love.py --game tennis --scenario cut --center r36s
uv run python tests/device/link_love_invite.py --game tennis --center r36s --seconds 30
```

| Cenário | Defeito no proxy | Passa quando |
|---|---|---|
| `good` (o padrão) | nenhum | os dois chegam ao último quadro com 59,4 quadros por segundo e a tela a 98% do painel, uma conferência por segundo, nenhuma diferença, o mesmo placar com pontos dos dois lados e o `mark` de referência |
| `delay` | `--delay 80` | o mesmo, sem julgar a velocidade, que é só informada; a ida e volta medida prova que o atraso esteve na ligação (160 ms ou mais) |
| `loss` | `--loss 2` | como o `delay`; a maior parada prova que houve blocos segurados (100 ms ou mais) |
| `cut` | `--cut-after 20` | os dois gravam `peer=lost`, sem diferença até o corte, e o jogo continua aberto 5 s depois. Prova só a conexão encerrada; o silêncio do cabo tirado não passa por aqui |

| Partida de 2026-12-24 | Quadros por segundo | Maior parada | Ida e volta (maior) | Diferenças |
|---|---|---|---|---|
| `good`, R36S centro, 60 s | 60,0 e 60,1 | 15 ms | 37 ms | 0 em 60 |
| `good`, GA36 centro, 300 s | 60,0 nos dois | 91 ms | 112 ms | 0 em 300 |
| `delay`, R36S centro | 42 nos dois | 73 ms | 201 ms | 0 em 60 |
| `loss`, R36S centro | 47 nos dois | 327 ms | 236 ms | 0 em 60 |
| `cut`, R36S centro | até o corte, 20 s | — | — | 0 em 19 |

O `mark` foi 932084663 em todas as que passaram do quadro 1200.

**No cartão:** `uv run python tests/device/love_card.py --host <ip> --host <ip>` põe `lume-tennis.love`, a capa e a ficha no `gamelist.xml` dos consoles. A ficha mantém o que o console gravou (vezes jogado, favorito), e as entradas mortas dos testes (`lume-test-*`) saem.

- **`mark`** é o hash do quadro 1200. Os robôs decidem só pelo estado, então ele é o mesmo nos dois consoles e em todos os cenários. A referência (`TENNIS_MARK`, em `link_love.py`) muda junto com a versão das regras (`sim.RULES`), e o teste de unidade confere as duas com o jogo.
- **Duração:** pelo menos 40 s, com folga sobre os 23 s em que o segundo robô pontua. Com 300 s entra uma partida até o fim (192 s de jogo).
- **Pelo convite**, ninguém joga sozinho: o teste segura Direita em cada console, e a chave `across=<centro>:<membro>` do resultado (cm à direita de cada jogador) tem que crescer para os dois jogadores nos dois consoles.

**Descartados na busca (13.3):** `vs` (sem licença), `aerohockey` (sem licença do código, 1366x768 e mouse), OpenAstro (teclado e mouse, em desenvolvimento).

## GA36 como host sem 5 V (experimento, tarefa 1.4)

A porta OTG do GA36 não fornece energia (P-54): com um adaptador, o MUSB para em `VBUS_ERROR in a_wait_vrise` e o outro console nunca aparece. Os dois consoles têm bateria e os dados do USB 2.0 não dependem dos 5 V, então o patch do kernel `0039-phy-sun4i-usb-optionally-host-without-Vbus.patch` deixa o PHY declarar o VBUS válido no papel host. **É uma hipótese: ainda não foi testada no aparelho.** O patch vem desligado e, sem ele ligado, nada muda no PC, no hub nem no boot.

Prova, com o adaptador OTG no GA36 e o cabo USB-A para USB-C até o R36S:

1. Com o GA36 no PC, ligar o experimento até o próximo boot: `lume dev --host 10.55.8.213 sh 'echo Y > /sys/module/phy_sun4i_usb/parameters/host_without_vbus'`.
2. Tirar o cabo do PC e ligar o adaptador e o cabo ao R36S. O parâmetro vale a partir da próxima troca do cabo.
3. Resultado positivo: o `events.log` do GA36 registra `link: host role, Lume R36S on usb<n>` e os dois entram em sessão. Negativo: nenhum `host_devs=1` e o log do kernel ainda mostra `VBUS_ERROR` ou nenhuma enumeração.
4. Um reboot desliga o experimento. Com resultado positivo, provar de novo o PC, o hub e o boot com ele ligado, e o usuário decide se entra de fábrica; com negativo, o hub alimentado fica como exigência.
