# Tasks

## Grafo de execução

Regras do projeto em `openspec/config.yaml` (`rules.tasks`, `operations.apply`).

**Recursos exclusivos:** `CPU` (um build pesado por vez, sob a proteção de calor), `ARCH:armv7` e `ARCH:aarch64` (um `lume pkg` por arquitetura), `GA36`, `R36S`, `USUARIO` (ação física ou olho humano), `MERGE` (um merge por vez). Sem nó `TREE`. Valem também para as outras changes ativas do branch: `psp-n64-portmaster`, `launcher-adjustments` e `battery-tracking`.

**Executores:** `AG` = subagente em `out/worktrees/<nó>` (código e teste de unidade); `PR` = sessão principal (merge, build, aparelho, aprovação do usuário).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | GA36, R36S, USUARIO | PR | — | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 1.3 | 1.2, 9.1 | GA36, R36S, USUARIO | PR | — | 5 |
| 1.4 | 1.2 | CPU, GA36, USUARIO | PR | — | 5 |
| 1.5 | 1.1 | GA36, R36S | PR | — | 1 |
| 2.1 | 1.1 | — | AG | opus | 2 |
| 2.2 | 1.1 | — | AG | sonnet | 2 |
| 2.3 | — | — | AG | sonnet | 1 |
| 2.4 | 2.3 | GA36, R36S, USUARIO | PR | — | 2 |
| 2.5 | 2.3, 3.2 | GA36, R36S | PR | — | 4 |
| 3.1 | 2.1 | — | AG | opus | 3 |
| 3.2 | 2.1 | — | AG | opus | 3 |
| 3.3 | 3.1, 3.2, 5.1 | — | AG | sonnet | 4 |
| 4.1 | 1.1 | — | AG | opus | 2 |
| 4.2 | 4.1, 5.1 | — | AG | sonnet | 4 |
| 4.3 | 4.1 | — | AG | opus | 3 |
| 5.1 | 1.1 | USUARIO | PR | — | 2 |
| 5.2 | 2.1, 2.2, 5.1 | — | AG | opus | 4 |
| 5.3 | 3.2, 6.1, 5.4 | — | AG | opus | 4 |
| 5.4 | 5.1 | USUARIO | PR | — | 3 |
| 5.5 | 3.1, 3.2, 6.1, 6.2 | — | AG | opus | 4 |
| 5.6 | 5.5 | R36S, USUARIO | AG | opus | 4 |
| 6.1 | 2.1, 2.2 | — | AG | opus | 3 |
| 6.2 | 2.1, 5.1 | — | AG | opus | 4 |
| 7.1 | 1.1 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 2 |
| 7.2 | 7.1 | GA36, R36S | PR | — | 3 |
| 7.3 | 2.2, 7.2 | — | AG | opus | 4 |
| 8.1 | 2.2, 6.1 | — | AG | opus | 4 |
| 8.2 | 8.1, 2.3 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO | PR | — | 4 |
| 9.1 | 1.2, 2.5, 3.3, 4.2, 4.3, 5.2, 6.2, 7.3, 8.1 | CPU, GA36, R36S, USUARIO, MERGE | PR | — | 5 |
| 9.2 | 9.1 | GA36, R36S, USUARIO | PR | — | 5 |
| 9.3 | 9.1, 8.2 | GA36, R36S, USUARIO | PR | — | 5 |
| 9.4 | 9.1 | GA36, R36S, USUARIO | PR | — | 5 |
| 9.5 | 9.1, 1.3, 1.4 | USUARIO | PR | — | 6 |
| 10.1 | 1.5, 7.1 | R36S, GA36 | PR | — | 6 |
| 10.2 | 10.1 | USUARIO | PR | — | 6 |
| 10.3 | 10.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 6 |
| 10.4 | 10.3 | GA36, R36S, USUARIO | PR | — | 6 |
| 11.1 | 2.1 | — | AG | opus | 2 |
| 11.2 | 11.1, 2.3 | GA36, R36S, USUARIO | PR | — | 2 |
| 11.3 | 11.1 | — | AG | opus | 2 |
| 11.4 | 11.1 | — | AG | opus | 2 |
| 11.5 | 11.4 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 2 |
| 11.6 | 11.3, 11.5, 2.3 | GA36, R36S, USUARIO | PR | — | 2 |
| 11.7 | 11.3 | USUARIO | AG | opus | 3 |
| 11.8 | 11.7 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO | PR | — | 4 |
| 12.1 | — | — | AG | opus | 2 |
| 12.2 | 12.1 | — | AG | opus | 2 |
| 12.3 | 12.2 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 |
| 12.4 | 12.3, 2.3 | GA36, R36S | PR | — | 3 |
| 12.5 | 12.4 | GA36, R36S, USUARIO | PR | — | 4 |
| 12.6 | 12.4, 11.1 | — | AG | sonnet | 4 |
| 12.7 | 12.5, 12.6, 9.1 | GA36, R36S, USUARIO | PR | — | 6 |

Modelos aprovados pelo usuário em 2026-12-20; de novo em 2026-12-21 para as ondas 3 e 4 ("pode seguir com as ondas": opus em todos, sonnet na 3.3), com a 5.3 e a 5.4 novas (pedido do usuário: chamar o outro console do menu de dentro do jogo). 11.3 e 11.4 rodaram em opus (subagente da 11.x); o modelo da 11.7 espera a aprovação do usuário, junto com a decisão dos save states antigos. Os do grupo 12: 12.1 e 12.2 feitas a pedido do usuário em `opus`; a 12.6 em `sonnet`, aprovada pelo usuário em 2026-12-21 (com a 5.6 em `opus`, o convite da 5.2 em `opus` e a retirada dos cores alternativos em `sonnet`).

**Acessórios (usuário, 2026-12-20):** há adaptador OTG, cabo USB-A para USB-C e hub USB com fonte.

**Trilhas e caminho crítico (`*`):**

```
*1.1 --+--> *2.1 --> *3.2 --> 3.3 --+
       |       \---> *6.1 --> *8.1 -+
       +--> 2.2 ------------> 5.2 --+--> *9.1 --> *9.3 --> 9.5
       +--> 5.1 --> 4.2, 6.2 -------+      \--> 1.3, 1.4
       +--> 4.1 --> 4.3 ------------+
       +--> 7.1 --> 7.2 --> 7.3 ----+
       +--> 1.2 --------------------+
       +--> 1.5 --> 10.1 --> 10.2
 2.3 --> 2.4
 2.3 --> 2.5 (com 3.2) --> 9.1
 2.3, 11.1 --> 11.2
 8.1 (só o código), 2.3 --> 8.2 --> 9.3
 11.1 --> 11.3 -----------------+--> 11.6
 11.1 --> 11.4 --> 11.5 --------+
 11.3 --> 11.7 --> 11.8
```

**Ondas:**

1. 1.1 e 1.5, na mesma janela, e 2.3 (o proxy, que não precisa do cabo entre os consoles). **Se nenhum arranjo de cabo formar a ligação, a change para aqui** e volta ao usuário.
2. 1.2, 2.1, 2.2, 4.1, 11.1, 11.3 e 11.4 (código), 5.1 (protótipo), 7.1 e 11.5 (build dos cores), 2.4 (primeira partida pelo PC), 11.2 (netplay de NES, Master System, Mega Drive e SNES pelo PC) e 11.6 (netplay dos outros sistemas de dois controles pelo PC).
3. 3.1, 3.2, 4.3, 6.1 (código) e 7.2 (A/B, sem o usuário).
4. 3.3, 4.2, 5.2, 5.3, 6.2, 7.3, 8.1 e 2.5 (a sessão nos dois consoles pelo PC), e 8.2 (cabo do GB pelo PC, na janela JP).
5. 9.1, depois as provas 1.3, 1.4, 9.2, 9.3 e 9.4.
6. 9.5 (dois aparelhos iguais) e o estudo 10.1 e 10.2.

**Janelas de aparelho:**

- **J1 (onda 1):** os dois consoles, um adaptador OTG, um cabo USB-A para USB-C e, se houver, um cabo USB-C para USB-C. O usuário só troca os cabos. Provas: 1.1 e 1.5.
- **JP (onda 2):** os dois consoles no PC pelos cabos de sempre, sem adaptador, e o usuário jogando uma troca com saves de teste. Provas: 2.4, 11.2 e 11.6; a 8.2 na mesma montagem, quando o pacote do `gambatte` estiver pronto.
- **J2 (onda 5):** os dois consoles com o build novo, o hub alimentado e o usuário jogando. Provas: 1.3, 1.4, 9.2, 9.3 e 9.4, com saves de teste.
- **J3 (onda 6):** dois R36S e dois GA36, se o usuário conseguir. Prova: 9.5.

Nenhum nome de jogo, caminho de ROM ou resultado por jogo entra nos registros; capturas que mostram jogos são apagadas depois de lidas.

## 1. Cabo, papéis e energia

- [ ] 1.1 Descobrir qual arranjo de cabo liga o R36S ao GA36, com o build de hoje: adaptador OTG no R36S com cabo USB-A para USB-C, e cabo USB-C para USB-C direto, este nos dois sentidos. Para cada um, anotar o papel da porta, a interface de rede no R36S e o endereço recebido. Verificação: ao menos um arranjo em que o R36S recebe o `.2` da rede do GA36 e o `ping` ao `.1` responde; a tabela em `docs/LUME-LINK.md`.
- [ ] 1.2 (2026-12-20, código pronto: opções e testes; o passo de configuração do kernel 7.3.9, sem compilar, dá os dois drivers como módulo no GA36 e no R36S. Falta compilar o kernel do GA36 e ver no aparelho que nada carrega sem cabo, junto da 9.1) Driver de rede USB do lado host (`USB_USBNET` e `USB_NET_CDC_NCM`) como módulo no kernel do GA36, carregado pelo udev, com os dois kernels conferidos pelo teste de configuração. Verificação: o teste de unidade da configuração passa nos dois, e a imagem do GA36 não carrega o módulo sem cabo.
- [ ] 1.3 GA36 no papel host com o hub alimentado, e o R36S no papel device. Verificação: o `lume-link` reconhece o outro console nos dois lados, e o cabo no PC e o hub com controle e pendrive continuam funcionando.
- [ ] 1.4 Estudo do GA36 host sem 5 V (D9): patch numerado do PHY que declara o VBUS válido só no papel host sem energia externa, em build de teste. Verificação: a ligação se forma, ou não, só com o adaptador e o cabo; com resultado positivo, provar de novo o PC, o hub e o boot, e o usuário decide se entra; com negativo, o hub alimentado fica documentado como exigência.
- [ ] 1.5 Medir no arranjo da 1.1 o atraso (200 pings) e a corrente: se o GA36 puxa carga do R36S e quanto isso encurta a bateria dele. Verificação: os números em `docs/LUME-LINK.md` e a decisão de limitar ou não a entrada do GA36 durante a ligação.

## 2. Formatos compartilhados

- [x] 2.1 (2026-12-20, `lume-core/src/link.rs`, 14 testes; só os formatos, sem rede. Além do D4: `welcome`, `members`, `ping` para a queda em silêncio, e o convite com a lista de modos do jogo, de que o D5 precisa) Congelar no `lume-core` as mensagens da sessão (D4) e o arquivo de estado de `/run/lume/link/`, com número de membro e versão. Verificação: testes de leitura e escrita, mensagem truncada, versão desconhecida e sessão de três membros; formato em `docs/LUME-LINK.md`.
- [ ] 2.2 Modos de ligação por core no catálogo (D5): nome, máximo de membros, forma de ligar e o que tem de ser igual. Verificação: testes do catálogo, com core sem modo e modo de campo inválido recusado com mensagem.

- [x] 2.3 (2026-12-20, feita na sessão principal; no mesmo dia virou um projeto à parte em `tools/link-proxy/`, a pedido do usuário, com testes próprios, um deles com três membros ao mesmo tempo; usado entre os dois consoles na 2.4) `lume link-proxy` no PC (D14): repasse em espaço de usuário entre as redes USB dos dois consoles, com o centro escolhido por opção, portas configuráveis, atraso, perda e corte simulados, e registro. Verificação: testes de unidade com dois servidores locais (repasse nos dois sentidos, atraso, corte, porta ocupada, console ausente), escuta só nos endereços das redes dos consoles, e o uso em `docs/LUME-LINK.md`.
- [ ] 2.4 Primeira partida de GBA pelo proxy com o build de hoje: netplay do RetroArch, modo sem fio do core atual, dois jogos compatíveis e saves de teste. Verificação: o usuário conclui uma troca, e ela está nos dois saves depois de reabrir cada jogo sozinho; um resultado negativo volta ao desenho antes das ondas 3 e 4.
  - 2026-12-20, automático (`tests/device/link_match.py`, sem ninguém nos controles; saves e configuração copiados e devolvidos): **a ligação funciona entre o R36S (64 bits) e o GA36 (32 bits).** Um jogo com o modo sem fio ficou ligado por 61 s, a 59,2 e 59,8 de 59,73 quadros/s, e cada jogo seguiu sozinho depois do corte. O RetroArch mostra ~200 ms de ping na entrada; a origem desse número não foi vista. O jogo de corrida da 10.1, sem modo de ligação no core, conecta e é derrubado pelo próprio core em 3 s.
  - O RetroArch anuncia a partida num lobby público e abre porta no roteador por padrão: `netplay_public_announce` e `netplay_nat_traversal` têm de ir desligados nas opções da partida (6.1).
  - Falta: a troca feita por uma pessoa, com os botões gravados para repetir o teste sozinho.
- [ ] 2.5 Sessão do `lume-link` nos dois consoles pelo proxy, com o programa levado à RAM. Verificação: descoberta, convite aceito e recusado, versão incompatível e queda com o corte simulado, com os eventos certos nos dois logs.

## 3. Ligação e sessão

- [ ] 3.1 (2026-12-21, código e suíte prontos, prova no aparelho pendente: o `usb-gadget` inicia o `lume-link` membro quando a rede do papel device sobe e o centro quando o udev entrega uma interface `cdc_ncm` de um console Lume no papel host, com o `.2` da rede do outro tirado do número de série dele; SIGTERM quando a rede cai ou a interface some; o PC é reconhecido pelo próprio `lume-link`, que desiste em 30 s e não é reiniciado. Pedido do usuário no mesmo dia, cabo USB-C para USB-C: `usb-gadget console-host on|off` põe o R36S no papel host por pedido, com as travas do PC no cabo e do adaptador. A chamada do programa fica em `link_start`/`link_stop`, já no contrato da 3.2 (`center --listen`, `member --center`). Uso em `docs/LUME-LINK.md`. Verificação feita: `tests/usb/test_usb_gadget.sh` no busybox do builder e `tests/unit/test_usb_service.py`. Falta: R36S e GA36 pelo cabo, junto da 1.1 ou da 9.1) `lume-usb` inicia o `lume-link` quando a rede do cabo sobe, nos dois papéis, e o encerra quando ela cai; o NetworkManager não gerencia a interface do papel host. Verificação: suíte de shell do `usb-gadget` com os dois papéis, cabo tirado e cabo no PC.
- [x] 3.2 (2026-12-21, código e testes só no PC, sem aparelho nem `lume pkg`; a prova nos consoles é a 2.5. Crate `lume/lume-link` no pacote `lume-launcher`; contrato com o `lume-usb` (3.1), o launcher (5.2, 5.3) e o `lume-run` (6.1) em `docs/LUME-LINK.md`, "Contrato do `lume-link`". No `lume-core`: os pedidos do FIFO `/run/lume/link/cmd` (D15) congelados com testes, a porta 55430, `arch` no `hello` e `port` no `invite` para quem já joga (5.3), sem mudar as linhas da 2.1. 18 testes com processos (dois e três consoles, aceite até a partida, recusa, tempo esgotado, ocupado, versão do core, sem modo, modo cheio, versão do protocolo nos dois papéis, PC na ponta, membro calado e centro perdido, chamada de quem já joga, nenhuma porta no membro, zero de CPU parado) e 7 de unidade. Limites: o centro joga em toda partida, porque os membros não se alcançam; o proxy do PC precisa de `--port 55430` para a 2.5) Programa `lume-link` (D2, D3, D4): centro que escuta só no endereço da ligação, device que procura o centro por tempo limitado, lista de membros, convite, resposta, conferência de versão e de modo em comum, e queda. Verificação: testes com dois e com três processos na máquina, incluindo recusa, tempo esgotado, outro console ocupado e versão incompatível; nenhuma porta aberta no device.
- [ ] 3.3 Orientação na tela quando o papel host fica sem energia e quando as versões são incompatíveis, em en, pt e es. Verificação: teste do `lume-ui` para cada mensagem e o evento correspondente no log.

## 4. Opção USB

- [x] 4.1 (2026-12-20, provada só no PC: suíte do `usb-gadget` no busybox e `lume-core`; com o dropbear e o busybox da imagem x86 num container, duas sessões abertas caíram e um login novo foi recusado. Com um USB de verdade, MTP e UDC, é a 9.2) Chave `usb_ssh` no `settings.toml` (ligada sem a chave) e o `usb-gadget` obedecendo na hora: desligada, sem SSH, sem cópia e sem MTP, com a rede do cabo de pé (D13). Verificação: suíte de shell com a chave ausente, ligada, desligada, e trocada com sessão aberta e com o cabo ligado.
- [ ] 4.2 Item USB nas Configurações, com o estado, o endereço do console no cabo e o aviso do que muda ao desligar. Verificação: testes do `lume-ui` (régua do protótipo aprovado na 5.1, valor guardado, três idiomas).
- [ ] 4.3 `lume push` e `lume dev` com mensagem clara quando o cabo responde e o SSH está desligado na opção. Verificação: teste de unidade que separa "opção desligada" de "console não ligado".

## 5. Telas

- [x] 5.1 (**Aprovada pelo usuário em 2026-12-20**, com o item das Configurações chamado "USB". Valem as escolhas do protótipo: o convite abre com o foco em Recusar, e as cópias do save ficam dentro de "Save states". Telas em `docs/lume-launcher/prototipo/` (`src/link.js`, `jogo.html`), `?tela=link-*` e `?tela=usbssh*`; textos nos três idiomas, vistas a 640x480 em português e espanhol. No protótipo o menu do jogo mostra todas as opções juntas; no launcher a linha entra depois de Iniciar, com as outras dentro de Configurações.) Protótipo, com a leitura de `docs/lume-launcher/README.md` antes: "Jogar com outro console" no menu do jogo, convite recebido, espera, erros, aviso de queda, item USB e restauração do save. Verificação: aprovação do usuário tela a tela, registrada aqui com a data.
- [ ] 5.2 Menu do jogo e convite no `lume-ui`, lendo o estado do `lume-link`. Verificação: testes de tela contra o protótipo, com e sem outro console, jogo sem modo de ligação, convite aceito e recusado, nos três idiomas; parado, o launcher continua sem gastar CPU.
  - 2026-12-21, código e testes no PC (sem aparelho, sem `lume pkg`; `docs/LUME-LINK.md`, "Launcher (5.2)"): `lume-ui/src/app/link_panel.rs`. Estado lido por inotify na pasta `/run/lume/link/` (uma leitura por troca do arquivo; sem cabo, só um `stat` da pasta a cada 5 s numa thread, o laço nunca acorda; nenhuma folha tem timer: os pontos da espera ficam parados, como o "lite" do protótipo). Linha "Jogar com outro console" depois de Iniciar, com o modelo do outro, só com sessão (ou outra versão, ou porta sem energia, cujas folhas dizem isso) e core com modo no catálogo. Convite com a oferta do jogo (`linkmatch::offer_of`, que o `lume-run` passou a usar também), espera com Cancelar, convite recebido sobre qualquer tela com o foco em Recusar (B recusa; mostrado uma vez; `play.auto` nunca aparece), escolha do jogo, erros (recusa e tempo esgotado, ocupado, sem modo e versão do core, outra versão, sem energia, cartão cheio, cópia que falhou) e aviso de queda. Aceito: cópia do save (6.2) e `ready`; quem hospeda abre o jogo já na fase `starting` com `link=center <ip>:55435 <modo>` (`MatchInput::to_serve`, novo) e o `lume-run` dele manda `serving` quando o jogo roda (`linkrun::serve_request`, novo); os outros abrem na fase `match` (`MatchInput::from_state`). Cópias do save no fim da lista de "Save states" (que passa a abrir com cópias e sem estados), com a pergunta de voltar (afirmativa em cima, foco em Não). O launcher parado não suspende com convite ou início em curso. Testes: `lume-ui/tests/link.rs` (15, nas duas rodadas de fonte: régua a 640x480 em pt, en e es, com e sem outro console, jogo sem modo, convite aceito e recusado, erros, cancelar, queda, cópia que falha, cópias e restauração, sem timer, sem suspensão), unidade em `link_panel`, `slots` e `launch`, `lume-core` (`to_serve`, `offer_of`) e `lume-run` (`serve_request`). Textos novos fora do protótipo: "Não foi possível copiar o save" (só o cartão cheio tinha tela). Falta: a prova nos consoles (2.5/9.1), a ordem do membro antes do servidor no aparelho (o `serving` sai no primeiro segundo do jogo do centro) e a revisão do usuário das escolhas listadas no documento.
- [ ] 5.4 (usuário, 2026-12-21: "durante o jogo, ao abrir o menu (desligar, reiniciar, etc...), ter a opção de chamar o filho para jogar") Protótipo da linha "Chamar outro console" no menu de dentro do jogo (`lume-menu`), com a espera, o aceite, a recusa e o erro, e o convite que o outro console recebe no launcher. Verificação: aprovação do usuário tela a tela, com a régua a 640x480, registrada aqui com a data.
- [ ] 5.5 (usuário, 2026-12-21: "no gba deixe automatico ao colocar a usb e for outro console ele ativar automatico a opção de conectar"; modelo opus aprovado no mesmo dia) Ligação automática pelo cabo USB-C para USB-C com um jogo de GBA aberto: o R36S, com o jogo aberto e sem PC no cabo (UDC fora de `configured`), liga o papel host por ~1,5 s a cada 5 s (`console-host`) e fica nele só se um console Lume responder; o GA36 é o membro (não fornece VBUS). Com a sessão formada e os dois com um jogo de GBA aberto, a partida começa sozinha: cópia do save nos dois (6.2), o R36S passa a hospedar no jogo aberto (`NETPLAY_HOST_TOGGLE`, `netpacket`), o GA36 grava um save state, reabre o jogo como membro e volta ao mesmo ponto, com aviso; cabo tirado: cada um segue sozinho com o aviso da queda. Nunca liga VBUS com um PC no cabo. Verificação: suíte do `usb-gadget` (sondagem só com jogo de GBA aberto e sem PC, para ao achar, para ao fechar o jogo, nunca com o UDC `configured`), testes do `lume-link` e do `lume-run` para o início automático nos dois papéis e a queda; custo da sondagem anotado.
  - 2026-12-21, código e testes no PC (sem aparelho, sem `lume pkg`; `docs/LUME-LINK.md`, "Ligação automática pelo cabo C-C (5.5)"): sondagem no `usb-gadget` pelo arquivo `link-auto` que o `lume-run` escreve (pid do jogo; core com modo `netpacket` no catálogo), 1,5 s a cada 5 s, só com UDC `not attached`, log só por mudança de estado, custo estimado (a medir); protocolo cresce sem mudar linha congelada (`auto` no `invite`, no `play` e a oferta em `busy`); no `lume-run`, o R36S copia o save, hospeda no lugar (uma vez) e manda `serving`, o GA36 grava o estado no slot atual (o do usuário posto de lado e devolvido), fecha e reabre como membro com `-e`, avisos em en/pt/es. Corrigido junto: o fim da partida do `lume-run` no formato congelado da 3.2 (era recusado) e `busy` dos jogos sozinhos. Falta: a prova nos dois consoles (passos no documento), que depende do modo `netpacket` do `gpsp` no catálogo (7.1), e a medida do custo.
- [ ] 5.6 (usuário, 2026-12-21: dois R36S no mesmo cabo C-C nunca dão VBUS os dois) Regra para dois R36S: quem sonda primeiro alimenta o cabo e é o centro; o outro lê VBUS no PMIC (`rk817-charger` `online`), não escreve o papel host, vira device como com um PC (rede do gadget e `lume-link` membro) e para de sondar. Corrida: parte aleatória no período (`PROBE_JITTER`, ±2 s), VBUS lido de novo logo antes de escrever o papel host, VBUS 1 nunca é porta livre (mesmo com o UDC `not attached`), e onde o PMIC não lê o próprio VBUS (aprendido numa sondagem) VBUS 1 com este console esperando como host é o outro R36S e ele sai na hora. Carga de um R36S pelo outro (D9): sem limite de corrente de entrada pelo sysfs no driver RK817, fica como ponto aberto. Verificação: suíte do `usb-gadget` (período dentro dos limites e aleatório, recusa quieta com VBUS 1 logo antes do papel, VBUS do outro para a sondagem e o gadget sobe, os dois host ao mesmo tempo: este sai numa volta); prova com dois R36S no cabo (passos em `docs/LUME-LINK.md`, "Dois R36S no mesmo cabo (5.6)").
  - 2026-12-21, código e suíte no PC (sem aparelho, sem `lume pkg`): `port_free`, `probe_next`, `self_vbus_learn` e a leitura do VBUS em `ch_on` e `ch_tick` no `usb-gadget`; suíte verde. Achado no driver `rk817_charger.c` do kernel 7.3.9: `online` é o estado das interrupções de *plug-in*/*plug-out* do pino de entrada do carregador; nada mostra se o próprio *boost* (`otg_switch`) acende esse estado, nem se o VBUS da porta OTG chega a esse pino ou só o da porta DC (bring-up: "a porta OTG não carrega"). Falta: a prova com dois R36S (R36S, USUARIO), que responde às duas dúvidas.
- [ ] 5.3 "Chamar outro console" no `lume-menu` com o jogo aberto: o console que chama passa a centro sem fechar o jogo (netplay: o RetroArch aberto passa a hospedar pela interface de comando, e o outro conecta e recebe o estado; GBA e GB/GBC: o cabo do core liga na hora), e o outro abre o jogo pelo convite. Antes da primeira chamada, a cópia do save (6.2). Se o RetroArch 1.22.2 não liga o modo host com o jogo aberto, o jogo reabre no mesmo ponto por um save state, com aviso. Verificação: testes do `lume-menu` e do `lume-run` para a chamada, recusa, tempo esgotado e jogo sem modo de ligação, nos três idiomas; a linha some sem cabo e sem modo.
  - 2026-12-21, preparado na 6.1 (lido no RetroArch 1.22.2, `docs/LUME-LINK.md`, "Chamar o outro console com o jogo aberto"): o comando é `NETPLAY_HOST_TOGGLE`; liga o host no jogo aberto só no core com a interface de pacotes (GBA, `netpacket`); no `input` o RetroArch recarrega o conteúdo do começo, e no `core_options` as opções só valem ao abrir, então esses dois reabrem do save state (o caminho que esta tarefa já prevê). Quem conecta recebe o estado do host. No `lume-run`: `ask_host`, `host_way` e as configurações de netplay só da execução para um jogo aberto sozinho com sessão e core `netpacket` (porta 55435, que o `lume-link` tem de usar). Sem patch do RetroArch.

## 6. Partida

- [ ] 6.1 `lume-run` abre a partida com opções só da sessão (D6) e aplica as regras de D8: menu sem pausa, carregar estado, avanço rápido e Reiniciar fora, sem suspensão por falta de uso, aviso de queda e fim. Verificação: testes do `lume-run` para cada regra, e a configuração do usuário idêntica byte a byte depois da partida.
  - 2026-12-21, código e testes prontos, sem aparelho (detalhes em `docs/LUME-LINK.md`, "Partida no `lume-run`"): entrada `MatchInput` (`lume-core/src/linkmatch.rs`: papel, servidor `ip:porta`, modo; sistema, core e jogo do próprio arquivo de lançamento), na linha `link=<papel> <ip:porta> <modo>`, que o launcher monta do estado do `lume-link` com `MatchInput::from_state` (fiação na 5.2). `lume-run/src/linkrun.rs`: `--host`/`--connect` e `--port` nos modos `input` e `netpacket`, opções da partida por `--lume-set` (atalhos de carregar, reiniciar e avanço rápido em `nul`, netplay sem anúncio, sem roteador, sem relay e sem pausa, e a chave `retroarch` do modo), e no `core_options` um arquivo de opções do core só da sessão, feito do arquivo do usuário, apagado com o jogo. Menu sem pausa nem SIGSTOP (pelo widget do RetroArch), sem Reiniciar e sem Carregar estado; Fn+L1 e Fn+B com o aviso "Não vale na partida"; pedido de fim ao `lume-link` ao suspender (antes do `suspend_ok`) e ao fim do jogo, uma vez; aviso de queda e de fim do outro pelo arquivo de estado, lido a cada segundo. Textos novos nos três idiomas (`gametext`). Testes: `linkrun`, `menu`, `launch` e `tests/run.rs` (cinco cenários com o binário), e `test_retroarch_cfg.py` (a `retroarch.cfg` do usuário byte a byte igual depois da partida, também depois de um `kill`; o arquivo de opções do core do usuário byte a byte igual no `tests/run.rs`).
  - Falta: a prova no aparelho (9.4: menu aberto 30 s pelo widget, queda em até 5 s, Wi-Fi), a fiação do launcher (5.2) e o formato do pedido de fim, que segue o que a 3.2 congelar para o FIFO `cmd` (D15). **Achado:** o host do netplay do RetroArch escuta em todas as interfaces, contra o D11; precisa de um patch do RetroArch antes da 9.4 (descrito no documento, não escrito).
- [ ] 6.2 Cópia do save antes da partida, com as 5 últimas por jogo, e restauração pelo launcher (D7). Verificação: testes com cartão cheio, cópia interrompida, sexta cópia e restauração.
  - 2026-12-21, código e testes prontos, sem aparelho: `lume-core/src/savecopy.rs` (`.srm` e `.rtc` em `saves/.link-copies/<pasta>/<jogo>/<número>-<data>/`, cópia numa pasta `.part` com `fsync` e leitura de volta antes de valer, as 5 últimas por número, restauração que guarda antes o save atual como cópia). Testes: cartão cheio (`NoSpace`, nada listado nem deixado), cópia interrompida (nunca listada, limpa pela próxima), sexta cópia, leitura errada, restauração da mais antiga das cinco, jogo sem save. Falta: a chamada no launcher ao aceitar e a tela das cópias em "Save states" (5.2), a chamada antes da primeira chamada com o jogo aberto (5.3) e a prova 9.4 (cópia restaurada depois de um corte).

## 7. GBA

- [ ] 7.1 Pacote de teste do `gpsp` no commit novo, com os modos de cabo por família, fora da imagem, com as flags `_lume`, nas duas arquiteturas. Verificação: `lume pkg` sem erro, `test_aports.py` passa, e um save state e um save do core atual abrem no novo.
- [ ] 7.2 A/B do `gpsp` novo contra o atual nos dois consoles, pelo `tuning_ab`. Verificação: linhas em `docs/tuning/<console>.md`; o novo entra só com velocidade igual ou melhor e clock dentro do ruído, e a imagem conferida por captura.
- [ ] 7.3 Escolha do modo pelo código do jogo no cabeçalho da ROM (D5), com o modo de cabo forçado nos dois lados quando um jogo não tem o sem fio. Verificação: testes com cabeçalhos sintéticos para as três regras e para ROM compactada.

## 8. GB e GBC

- [ ] 8.1 Cabo link por rede do `gambatte` na partida: servidor no centro, cliente no membro, endereço e porta passados como opções da sessão. Verificação: o símbolo de rede presente nos builds das duas arquiteturas e o teste do `lume-run` com as opções certas em cada papel.
  - 2026-12-20, código e testes de unidade prontos, sem aparelho nem `lume pkg` (detalhes em `docs/LUME-LINK.md`, "Cabo link do GB e do GBC no `gambatte`"): patch `aports/_lume_patches/libretro-gambatte/0001-*.patch` só nos builds `_lume` (o cabo do upstream travava o jogo quando o outro lado sumia e escutava em todas as interfaces), com o `package()` conferindo o texto do log do cabo no `.so` (`PATCH_MARKERS`); o `gambatte_lume` virou o único core de GB e GBC da imagem (empatou com o do Alpine no GA36); modo `cable` (`how = "core_options"`) no catálogo, com as opções de cada papel e o endereço do servidor, lidas no Python (`core_option_lines`) e no `lume-core` (`LinkMode::core_options_cfg`); o `link_match.py` roda GB e GBC pelo cabo do core. Provado no PC: o código do cabo com dois processos (ordem, espera esgotada, resposta atrasada, endereço de escuta, endereço mudo, reconexão).
  - Falta: o símbolo nos pacotes das duas arquiteturas (`lume pkg`, na 8.2) e o teste do `lume-run` com as opções de cada papel, que depende da 6.1 (ela grava as opções num arquivo só da sessão).
  - 2026-12-21 (com a 6.1): o teste do `lume-run` com as opções de cada papel existe (`linkrun::tests::the_gb_cable_gets_its_options_in_a_file_of_the_session` e `a_gb_cable_match_reads_its_options_from_a_session_file_and_leaves_the_users_alone`); falta só o símbolo nos pacotes (8.2).
- [ ] 8.2 Cabo do GB pelo proxy do PC, com o pacote novo do `gambatte_lume` levado à RAM: `lume pkg` das duas arquiteturas, depois `tests/device/link_match.py --system gb` e `--system gbc` com `--core`, R36S no centro e GA36 no membro, e o usuário fazendo uma troca com saves de teste. Verificação: `package()` sem erro nas duas arquiteturas (o texto do cabo no `.so`), o `link_match.py` passa (conexão nos dois, `link: connected` no log do core, dados nos dois sentidos), a troca está nos dois saves depois de reabrir cada jogo sozinho, a velocidade fica em pelo menos 98% fora da troca, e o tempo de resposta médio do log anotado em `docs/LUME-LINK.md` (sem nome de jogo); com `--cut`, os dois jogos seguem sem travar.

## 9. Provas no aparelho

- [ ] 9.1 Build dos dois consoles com tudo mesclado e instalação com o usuário por perto. Verificação: suítes completas passam, os dois consoles ligam, o tempo de boot fica dentro do ruído e nenhum processo do `lume-link` roda sem cabo.
- [ ] 9.2 Opção USB no aparelho, nos dois consoles. Verificação: os cenários da spec `usb-otg`: desligar com sessão aberta, reboot desligado, religar com o cabo, ligação entre consoles com a opção desligada.
- [ ] 9.3 GBA e GB/GBC entre o R36S e o GA36, com o usuário: uma troca e uma batalha em cada, com saves de teste, e 10 minutos de partida. Verificação: a troca está nos dois saves depois de reabrir cada jogo sozinho, e a velocidade fica em pelo menos 98% nos dois.
- [ ] 9.4 Queda e regras da partida: cabo tirado no meio de uma troca, um lado encerrando, menu do Lume aberto por 30 s, Wi-Fi ligado ao mesmo tempo. Verificação: avisos em até 5 s, a cópia do save restaurada, e nenhuma porta aceita conexão pelo Wi-Fi.
- [ ] 9.5 Pares iguais: R36S com R36S e GA36 com GA36. Verificação: uma partida em cada par com dois aparelhos; sem eles, o usuário decide se aceita a prova por papel (9.3 e 1.3) e a decisão fica registrada aqui.

## 10. Estudo do cabo link geral do GBA

**Prioridade do usuário (2026-12-20):** três jogos de cabo link comum são o alvo principal da ligação, antes dos jogos de troca e batalha. O core de hoje não liga nenhum deles.

**Achado no mesmo dia, ainda sem medir:** o core libretro `mgba_splitscreen` (MPL 2.0, experimental, do `Spuds0588`, sobre o mGBA) já é a saída B do D12: 2 a 4 GBAs ligados dentro de um core, com save state determinístico, netplay do RetroArch e a tela de um jogador só em cada console ("Focus", por quem vê). A dúvida é a velocidade: ele emula os dois GBAs sem recompilador, e o GA36 é o ponto fraco. Primeiro passo: pacote de teste e velocidade nos dois consoles, com um e com dois GBAs.

- [x] 10.1 (2026-12-20, pelo proxy do PC; números em `docs/LUME-LINK.md`, seção "Cabo link do GBA no `gpsp`") Medir o que decide entre as saídas A e B do D12: transferências por quadro do jogo pedido, atraso entre os consoles (1.5) e custo de duas emulações no GA36. Verificação: os números em `docs/LUME-LINK.md`, sem nome de jogo.
  - Jogo de corrida: ~9,1 transferências por quadro nos menus, 1 na corrida. Esperar o outro console a cada uma custou ~8 ms (o pai caiu para ~14 quadros/s e o jogo não viu o outro). B com o `mgba_splitscreen` no GA36: 54 a 56 de 59,73 quadros/s já nos menus.
- [x] 10.2 (2026-12-20, o usuário: "criar um patch para o gpsp para funcionar"; a preferência é o `gpsp`, e o console escolhe o emulador, nunca a pessoa) Recomendação e decisão do usuário: A, B ou recusado. Verificação: a decisão aqui e, se for A ou B, uma pendência nova em `docs/PENDENCIAS.md` com o resumo do estudo.
  - Decisão: A, numa forma sem espera (o pai não espera o filho; cada resposta chega um quadro depois, no lugar certo da troca). Feita nesta change, nas tarefas 10.3 e 10.4, e não numa change nova, a pedido do usuário; sem pendência nova.
- [x] 10.3 (2026-12-20: `lume pkg` dos dois consoles sem erro, com o patch aplicado, NEON e recompilador conferidos; o `.so` do pacote, levado à RAM pelo `link_match.py --core`, reconhece o cabo nos dois, passa pelos menus de 2 jogadores e roda a corrida com os dois karts andando, a 59,0 e 59,8 de 59,73 quadros/s. A imagem leva o pacote no próximo build, a 9.1. No caminho, o proxy deixou de quebrar quando um console fecha a conexão primeiro, e conta os bytes também numa conexão perdida) Patch do cabo link comum no `gpsp` (`aports/_lume_patches/libretro-gpsp/0001-*.patch`), só nos builds `_lume`, com o gerador `lume cores-lume` levando-o aos aports. Verificação: `test_cores_lume.py` passa, `lume pkg` dos dois consoles sem erro, e a corrida de 2 jogadores de novo com o pacote, pelo `link_match.py --core`.
- [ ] 10.4 Os três jogos de cabo comum do usuário, com ele jogando nos dois consoles (o de corrida, o de aventura de quatro e os dois do herói rosa), e uma troca de um jogo de troca pelo cabo comum. Verificação: cada um chega à partida e joga 5 minutos sem queda, a velocidade fica em pelo menos 98% nos dois, e o resultado (sem nome de jogo) em `docs/LUME-LINK.md`.

## 11. Multijogador por netplay (sistemas de dois controles)

Pedido do usuário (2026-12-20): dois jogadores entre dois consoles nos sistemas de dois controles. Decisão do usuário (2026-12-21): só o core padrão de cada sistema leva o modo, mais as alternativas do arcade (há tabuleiros que só abrem num core); N64 e PSP têm estudo próprio, GB, GBC e GBA são cabo link. Sem cabo link nesses sistemas, é o netplay de sincronização de entrada do RetroArch: o centro é o jogador 1, o membro o 2, com o mesmo jogo nos dois. Estudo e configurações em `docs/LUME-LINK.md`, seção "Multijogador por netplay".

- [x] 11.1 (2026-12-20, só código e testes de unidade, sem aparelho: `test_catalog.py`, `test_link_match.py` e os testes do catálogo no `lume-core`. É a parte de entrada da 2.2; o GBA e o GB continuam nela, na 7.3 e na 8.1. A 6.1 usa `LinkMode::retroarch_cfg()` para as opções da partida) Modo `pads` (`how = "input"`, 2 consoles, mesmo jogo e mesma versão do core) nos cores de NES, SNES, Master System e Mega Drive, com as configurações do RetroArch da partida, o validador do campo `link` dos cores e a leitura no `lume-core`; o `link_match.py` aplica as configurações do modo e confere o log do netplay. Verificação: modo de campo inválido recusado com o core e o modo na mensagem, core sem modo lido como antes, Game Gear sem modo no mesmo core, GBA sem mudança.
- [ ] 11.2 Partida de dois jogadores em cada sistema, pelo proxy do PC com o build de hoje (as configurações vão pela sessão do `link_match.py`, sem imagem nova), R36S no centro e GA36 no membro, depois invertido em um sistema. Verificação: o `link_match.py` passa em cada um (conexão, dados nos dois sentidos, log sem "does not support" nem dessincronia); o usuário joga 5 minutos com cada console movendo só o seu jogador; velocidade de pelo menos 98% nos dois; as telas iguais no fim; o save do membro igual ao de antes. Os números (sem nome de jogo) em `docs/LUME-LINK.md`, com o atraso de entrada que ficou, e o ajuste de `netplay_input_latency_frames_*` no catálogo se a medida pedir.
- [x] 11.3 (2026-12-21, só código e testes de unidade, sem aparelho: `test_catalog.py`, `test_link_match.py` e `two_pad_systems_link_by_input_sync` no `lume-core`) Modo `pads` no core padrão dos outros sistemas de dois controles: SG-1000 e Sega CD (`genesis_plus_gx_lume`), 32X (`picodrive_lume`), TurboGrafx-16 e -CD (`mednafen_pce_fast`), Atari 2600 (`stella_lume`), PlayStation (`pcsx_rearmed_lume`) e os tabuleiros de arcade no FinalBurn Neo (`fbneo`, `fbneo_pgo_lume`); valor `arch` em `same` (só consoles da mesma arquitetura, `LinkMode::same_arch()`) no Genesis Plus GX, que avisa estado dependente da plataforma (**vale também para o Master System e o Mega Drive da 11.1: o par GA36 e R36S da 11.2 é recusado nesses dois**), e no PicoDrive do 32X; atraso inicial de 2 quadros no PlayStation e no arcade; `--use-core` no `link_match.py`. Fora, com o porquê em `docs/LUME-LINK.md`: FB Alpha 2012 (`.info` "serialized") e MAME 2003-Plus ("basic"), recusados pelo netplay do RetroArch; Game Gear (um controle); Doom (o core tem um jogador). Verificação: cada sistema de dois controles com o modo no core padrão, salvo os tabuleiros do FB Alpha 2012, que o têm no FinalBurn Neo; nenhum modo em core sem netplay; atraso maior nos cores pesados; `arch` aceito pelo validador.
- [x] 11.4 (2026-12-21, código; o build é a 11.5 e a prova a 11.6) Patch `aports/libretro-pcsx-rearmed/0002-netplay-dynarec-thread-off.patch`: numa sessão de netplay (`RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT` = `ROLLBACK_NETPLAY`) a thread de compilação do dynarec desliga até o fim da sessão, porque com ela os ciclos de um quadro dependem do tempo da thread e os consoles se afastam; `lume cores-lume` copiou o patch para os builds `_lume`. Verificação: o patch aplica no commit fixado depois do 0001, o arquivo compila (`gcc -fsyntax-only`, com e sem `NDRC_THREAD`), `test_cores_lume.py` passa.
- [ ] 11.5 Build do `libretro-pcsx-rearmed-lume` (e do upstream) com o patch 0002 nas duas arquiteturas. Verificação: o pacote sai nas duas, e o log do core mostra "netplay: dynarec compile thread off" só numa partida de netplay (11.6).
- [ ] 11.6 Partida de dois jogadores pelo proxy do PC, como a 11.2, em cada sistema da 11.3: TurboGrafx-16, TurboGrafx-CD, Atari 2600, PlayStation (com o build da 11.5) e arcade (`--use-core fbneo`, um jogo de CPS-1 ou CPS-2 e um de Neo Geo) no par GA36 e R36S; 32X, SG-1000 e Sega CD primeiro no par misto, esperando a recusa ou a dessincronia que o `arch` prevê, e no par da mesma arquitetura se houver (J3). Verificação: a da 11.2 em cada um; no PlayStation e no arcade, a velocidade do GA36 com o atraso de 2 quadros (subir para 3 se cair abaixo de 98%, descer para 1 se sobrar); no 32X, sem dessincronia em 5 minutos no par misto tira o `arch` do modo do `picodrive_lume`. Os números (sem nome de jogo) em `docs/LUME-LINK.md`.
- [ ] 11.7 Decisão do usuário e patch: estado do `genesis_plus_gx_lume` igual nas duas arquiteturas (`aports/_lume_patches/libretro-genesis-plus-gx/`), com `Z80_Regs` e o `YM2612` gravados no formato de 64 bits (ponteiro num campo de 8 bytes, zerado na gravação e refeito na leitura, como o core já faz com `DT` e `setup_connection`), sem mudar nada no R36S; no GA36 os save states antigos dos sistemas Sega deixam de abrir, ou o patch traz um leitor do formato antigo (decisão do usuário: qual dos dois, ou nenhum). Com o patch, o core deixa de avisar `PLATFORM_DEPENDENT` e o modo perde o `arch`. Verificação: `_Static_assert` dos tamanhos no build das duas arquiteturas; um save state feito no R36S abre no GA36 e o contrário; os save states antigos do R36S abrem.
- [ ] 11.8 Build e prova da 11.7: Master System, Mega Drive, SG-1000 e Sega CD no par GA36 e R36S, como a 11.2.

## 12. Multijogador no N64

Pedido do usuário (2026-12-20): avaliar dois jogadores (ou mais) de N64 entre dois consoles e propor um patch no core. O netplay do RetroArch não roda o N64 aqui (estado de 16,8 MB serializado a cada quadro, `.info` só `serialized`); o caminho é um *lockstep* de entrada dentro do `parallel_n64`, pelo netpacket, sem *save state* por quadro. Estudo, protocolo e provas em `docs/LUME-LINK.md`, seção "Multijogador no N64". Trilha: 12.1 --> 12.2 --> 12.3 --> 12.4 --> 12.5 e 12.6 --> 12.7.

- [x] 12.1 (2026-12-21, estudo nas fontes fixadas: `parallel-n64` `cb83dd0`, `mupen64plus-libretro-nx` `8623e49`, `libretro-core-info` e RetroArch 1.22.2) Responder se o netplay do RetroArch roda o `parallel_n64` e o `mupen64plus_next` entre GA36 e R36S (`savestate_features`, tamanho e custo do estado, determinismo, 32 e 64 bits) e comparar os caminhos (netplay com e sem *rollback*, estado barato, *lockstep* no core). Verificação: o veredito, as evidências e a tabela das opções em `docs/LUME-LINK.md`.
- [x] 12.2 (2026-12-21, provado só no PC, x86_64, interpretador com cache e renderizador por software, dois jogos: de 2 a 4 jogadores, entradas em momentos diferentes e já em jogo, cliente com outra história e outra memória de save; o *save state* inteiro igual ao do host em todos os quadros (até 2.938 por cliente). A prova achou e o patch cobre o contador de VIs dos *hacks* e o estado do áudio HLE, fora do *save state*. O byte trocado de propósito foi acusado e a sessão refeita. `test_cores_lume.py` passa) Patch `aports/_lume_patches/libretro-parallel-n64/0001-lume-link-input-lockstep-over-netpacket.patch`, só nos builds `_lume`, levado pelo `lume cores-lume`, e o banco de testes `tools/n64-link-harness`. Verificação: o `compare.py` sem quadro diferente com 2, 3 e 4 jogadores; um byte trocado de propósito num cliente aparece como dessincronia no log e a sessão é refeita.
- [ ] 12.3 `lume pkg` do `libretro-parallel-n64-lume` nos dois consoles com o patch, conferindo NEON, o recompilador e o perfil de PGO aceito com o `libretro.c` mudado (`-Wno-error=coverage-mismatch`). Verificação: os dois pacotes sem erro, a string `lume-n64-lockstep-1` no `.so` (o patch entrou), e um jogo sozinho na mesma velocidade de antes (60 s, `logd`, GA36). Opcional, antes dos consoles: o banco do PC com os `.so` de armv7 e aarch64 sob `qemu-user` (o recompilador de cada um, um de cada lado), que pede o banco separado em host e cliente por TCP.
- [ ] 12.4 Determinismo entre os consoles, sem o usuário: o `.so` do pacote nos dois pelo `link_match.py --core` (pelo proxy do PC), R36S no centro e GA36 no membro, recompilador nos dois, a mesma partida de 2 jogadores por 10 minutos com botões de roteiro. Verificação: o log dos dois sem `desync`, o `SYNC` com o tempo e o tamanho, quadros mostrados duas vezes abaixo de 1%. Se houver dessincronia, repetir com `parallel-n64-cpucore = cached_interpreter` nos dois para separar o recompilador da GPU e do resto, e anotar a janela de quadros do log.
- [ ] 12.5 O usuário joga, 5 minutos em cada sentido (R36S no centro, depois o GA36), com o cabo direto se a 1.1 já tiver um arranjo, senão pelo proxy. Verificação: cada console move só o seu jogador, as telas iguais no fim, a velocidade da partida igual à do GA36 sozinho no mesmo trecho (±2%, `logd`), o atraso de 2 quadros aceito pelo usuário (ou o novo valor de `LL_DELAY` anotado), o save do membro igual ao de antes (cópia D7). Os números, sem nome de jogo, em `docs/LUME-LINK.md`.
- [x] 12.6 (2026-12-21, só código e testes, sem aparelho; modelo `sonnet` aprovado pelo usuário em 2026-12-21. O validador do Python e a leitura do `lume-core` já aceitavam `netpacket` com até 16 consoles, como o `gpsp_lume`; o modo entrou no `systems.json` e o `link_match.py --system n64` lê as linhas `[parallel-n64] link:` do log do frontend, falha com `desync`, `refused`, `expect a desync` ou contagem de dessincronias acima de 0 nas linhas por segundo, e imprime as linhas por segundo; a prova num aparelho fica na 12.4) Modo de ligação do N64 no catálogo: `parallel_n64_lume` com `{"id": "pads", "max": 4, "how": "netpacket", "same": ["core_version", "game"]}`, o validador e a leitura no `lume-core` aceitando `netpacket` com mais de 2 consoles, e o `link_match.py` sabendo do log `[parallel-n64] link:` (falha com `desync` ou `refused`). Verificação: os testes do catálogo e do `link_match.py` passam; o GBA e o modo `pads` do netplay sem mudança.
- [ ] 12.7 Três e quatro consoles (com a J3 e a 9.1): cada entrada refaz a sessão de todos. Verificação: 5 minutos com 3 e com 4 jogadores sem `desync`, a espera no log de cada um e a velocidade.
