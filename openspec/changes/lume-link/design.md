# Design

## Context

Motivação e escopo: `proposal.md`. O que existe hoje e limita o desenho:

- **Papel da porta:** vem do pino ID nos dois consoles. No R36S, o `usb-gadget` troca o *role switch* do `dwc2`; no GA36, o PHY troca sozinho. Um adaptador OTG põe o console no papel host.
- **Energia:** o R36S fornece 5 V no papel host. O GA36 não fornece (P-54): sem 5 V externos o MUSB para em `VBUS_ERROR in a_wait_vrise`; com hub alimentado, o host funciona.
- **Rede:** no papel device cada console publica NCM e dá o endereço `.2` de um `/30` só dele, tirado do número de série, e fica com o `.1`. Dois consoles não colidem, e um host com vários deles ligados teria um `/30` por interface.
- **Driver do lado host:** `cdc_ncm` é módulo no kernel do R36S e está desligado no do GA36.
- **RetroArch 1.22.2:** no modo de pacotes do core (*netpacket*), o netplay só transporta os dados do core: cada lado roda o próprio jogo e usa o próprio save, e conteúdos diferentes dão só um aviso (`network/netplay/netplay_frontend.c`).
- **`gpsp` fixado (2025-01):** só simula o adaptador sem fio. A versão nova acrescenta modos de cabo por família de jogo (`mul_poke`, `mul_aw1`, `mul_aw2`), que recriam o protocolo de cada família; não há cabo genérico. *(Revisado em 2026-12-21: o `gpsp` novo foi descartado; o cabo do GBA é o patch do `gpsp_lume` no commit fixado, tarefas 10.3 a 10.6.)*
- **`gambatte`:** tem o cabo link por TCP (`gambatte_gb_link_mode`), com o endereço do servidor nas opções do core.
- **Atraso medido (2026-12-20):** 2,0 ms de ida e volta entre o PC e o R36S pela rede USB (200 pings, 1,8 a 2,4 ms), com o console carregado. Um quadro do GBA dura 16,7 ms. Entre dois consoles ainda não foi medido.

## Goals / Non-Goals

**Goals:**
- A ligação não conhece jogos nem cores; a partida não conhece o cabo. Cada parte muda sem a outra.
- Nenhum formato supõe exatamente dois consoles.
- Custo zero sem outro console ligado.

**Non-Goals:**
- Partida com três ou mais consoles provada nesta change (P-152).
- Partida provada com dois consoles iguais, R36S com R36S e GA36 com GA36 (P-151); só o código e os testes no PC.
- Partida de Sega CD e de PlayStation na velocidade cheia (P-153): o modo fica no catálogo com `paused`.
- Ligação sem fio, e jogo entre um Lume e outro sistema.

*(Revisado em 2026-12-23: o cabo link genérico do GBA, antes só estudo e decisão, entrou nesta change como implementação, tarefas 10.2 a 10.6.)*

## Decisions

### D1. Três camadas

```
 +------------------------------------------------------------+
 | partida:  modo de ligacao do core, opcoes, saves, lume-run |
 +------------------------------------------------------------+
 | sessao:   membros, convite, compatibilidade, inicio, fim   |  lume-link
 +------------------------------------------------------------+
 | ligacao:  "ha um Lume nesta interface, neste endereco"     |
 +------------------------------------------------------------+
      cabo USB (esta change)        Wi-Fi Direct (futuro)
```

A camada de ligação entrega só uma interface e um endereço. O Wi-Fi Direct entra depois como outra ligação, sem mexer nas camadas de cima. Alternativa recusada: scripts dentro do `usb-gadget`, que prenderiam a partida ao cabo.

### D2. Programa em Rust no workspace `lume/`, sob demanda

O `lume-link` usa o `lume-core` (catálogo, opções, eventos). O `lume-usb` o inicia quando aparece uma interface NCM no papel host ou quando a rede do papel device sobe, e ele termina quando a ligação cai. Nada roda no boot. O estado vai para um arquivo em `/run/lume/link/`, que o `lume-ui` lê como já lê o do controle de energia. Alternativa recusada: serviço permanente, contra a prioridade do boot e a da bateria.

### D3. Estrela com o centro no host USB

```
            +-- membro 2 (device)
 centro ----+-- membro 3 (device)   futuro, por um hub
 (host USB) +-- membro 4 (device)
```

O centro é o console no papel host: é o único que alcança todos os outros, então não é preciso encaminhar pacotes (a spec `usb-otg` proíbe encaminhamento). O servidor da partida (netplay do RetroArch ou cabo do `gambatte`) sempre abre no centro. **Quem convida é qualquer membro**: o convite vai ao centro, que abre o servidor. O limite de membros é do modo de ligação do core (2 no GB, 4 no cabo do GBA), não do protocolo.

### D4. Protocolo próprio, pequeno e versionado

Mensagens sobre TCP na interface da ligação: apresentação (versão do protocolo, identificador da sessão, nome e modelo do console, build), convite (sistema, modo de ligação, versão do core, identificação do jogo), resposta, pronto, início e fim. Cada mensagem leva o número do membro. Versões de protocolo diferentes não formam sessão e dão uma mensagem clara na tela. O formato é congelado por uma tarefa própria, com testes de leitura e escrita, antes dos consumidores.

O centro (host) escuta; o console no papel device procura o centro no endereço `.2` da rede dele por 30 segundos e desiste. Assim o device não abre porta nenhuma, e um PC na outra ponta, que não responde a esse protocolo, continua com o comportamento de hoje.

### D5. Compatibilidade declarada por core

O catálogo ganha, por core, os modos de ligação: nome, número máximo de membros, como ligar (netpacket ou opções do core) e o que tem de ser igual. A versão do core MUST ser a mesma nos consoles. O jogo não precisa ser o mesmo, porque a troca entre versões diferentes de uma família é um uso central. O modo é o primeiro do convite que todos os jogadores têm (`lume-link`, `compat.rs`); a partida não é oferecida quando nenhum modo é comum.

> **Revisado em 2026-12-21:** a escolha pelo código do cabeçalho da ROM (sem fio contra o cabo da família) valia para o `gpsp` novo, que o projeto deixou de usar: o cabo do GBA é o patch do `gpsp_lume` (modo `cable`, tarefa 10.3), o único modo do GBA no catálogo, e não há sem fio para escolher. As tarefas 7.1, 7.2 e 7.3 foram descartadas. O código do cabeçalho continua só na oferta (`same: game` dos modos `pads` e a tela do convite).

Nos sistemas de dois controles (NES, Master System, Mega Drive, SNES) não há cabo: o modo é o netplay de sincronização de entrada do RetroArch (`how = "input"`, tarefa 11.1), e aí o jogo tem de ser o mesmo nos dois, além da versão do core. O formato está em `docs/CATALOG.md`.

### D6. Opções só da partida

O `lume-run` passa as opções da partida por arquivos temporários da sessão, sem gravar na configuração do usuário. O RetroArch lê a configuração da cópia em RAM (`/home/game/.config/retroarch`), não da do cartão; um arquivo gravado só no cartão não tem efeito até o próximo boot.

### D7. Saves

Antes de abrir, cada console copia o save do jogo para uma pasta de cópias no cartão, com data, e confirma a cópia. Ficam as 5 últimas por jogo. Uma falha na cópia cancela a partida. A restauração é feita pelo usuário no menu de Save states do jogo. Alternativa recusada: restaurar sozinho depois de uma queda, porque o outro console pode já ter gravado a troca, e voltar um lado só duplicaria ou apagaria itens.

### D8. Durante a partida

O menu do Lume abre por cima, sem pausar: um lado parado derruba o outro. Carregar save state, avanço rápido e reiniciar ficam fora. A suspensão por falta de uso fica desligada. Se o botão de ligar suspende, a partida termina antes, com aviso ao outro.

### D9. Energia

- **R36S host:** fornece 5 V como hoje. Com um GA36 na outra ponta, medir se ele puxa carga; se puxar, limitar a corrente de entrada no GA36 durante a ligação.
- **R36S device de outro R36S (5.6):** o R36S que sondou primeiro alimenta o cabo; se o VBUS da porta OTG chegar ao carregador do outro, este carrega pela bateria do centro. O driver RK817 do kernel não deixa limitar a corrente de entrada pelo sysfs (só `charge_full` e `constant_charge_voltage_max` são graváveis; o limite de entrada fica fixo em 1,5 A no *plug-out*), então limitar pede um patch do driver: ponto aberto, decidido depois da prova com dois R36S (que mede se há carga).
- **GA36 host com hub alimentado:** caminho conhecido, o plano base do par GA36 com GA36.
- **GA36 host sem 5 V (estudo):** os dois consoles têm bateria, e os dados do USB 2.0 não dependem dos 5 V. O PHY do A33 já recebe o estado do VBUS por bits forçados pelo driver (`ISCR_FORCE_VBUS_*` em `phy-sun4i-usb.c`), então um patch pode declarar o VBUS válido quando não houver 5 V. **Hipótese não testada.** Se falhar, fica o hub.
- **GA36 host sem energia:** o `lume-link` reconhece o estado e a tela orienta inverter o cabo ou ligar a fonte.

### D10. Cabo

A dúvida que abre a change: num cabo USB-C para USB-C direto, os dois podem continuar como device. O arranjo esperado é adaptador OTG num console e cabo USB-A para USB-C até o outro. A primeira tarefa mede os dois arranjos nos dois sentidos, e o resultado entra na documentação. Se o cabo direto não trocar o papel, uma troca de papel por software no menu é avaliada só no R36S, que tem *role switch*.

### D11. Exposição

As portas da sessão e da partida escutam só no endereço da ligação e só enquanto são usadas. O `lume-link` não usa o SSH nem o MTP. O NetworkManager não gerencia a interface da ligação.

### D13. Opção USB

Pedido do usuário (2026-12-20): um interruptor nas Configurações para o acesso pelo cabo; desligado, o cabo serve só para jogar entre consoles. Confirmado por ele no mesmo dia: desligado, o PC perde também os arquivos, e a opção vem ligada de fábrica. Os dois consoles de teste ficam com ela ligada durante o desenvolvimento.

- **O que desliga:** o servidor SSH (e com ele `scp`, `sftp` e `rsync`) **e o MTP**, porque o pedido é que o cabo só sirva para a partida. A rede NCM e o endereço continuam, porque a ligação entre consoles passa por eles; sem serviço nenhum, um PC recebe um endereço e nada mais.
- **Onde fica:** chave `usb_ssh` no `settings.toml` do cartão, lida pelo `usb-gadget`, como a `ssh_wifi`. Sem a chave, vale ligado.
- **Ligado de fábrica:** é o comportamento de hoje, e o `lume push`, o `lume dev` e a manutenção dependem dele. Com ele desligado, o `lume push` falha com uma mensagem que diz para ligar a opção.
- **Volta sem a tela:** mudar a chave no arquivo do cartão, num leitor do PC.

O MTP é uma função do mesmo gadget, então ligar e desligar refaz o gadget e o PC vê o cabo sair e voltar.

### D12. Estudo do cabo geral do GBA

| | A: cabo de verdade pelo USB | B: dois GBAs em cada console |
|---|---|---|
| Passa pelo cabo | cada transferência serial | os botões de cada quadro |
| Sensível a | atraso da rede | CPU |
| Custo | esperar o outro a cada transferência | o dobro de emulação |
| Core | modo novo no `gpsp` | core com duas instâncias ligadas |

Com 2 ms por espera cabem no máximo 8 por quadro, sem sobrar tempo para o resto. O estudo mede o atraso entre os dois consoles, conta as transferências por quadro do jogo pedido e mede o custo de duas emulações no GA36. A folga existe: o `gpsp` roda a 100% no GA36 a 600 MHz dos 1200 MHz. O estudo termina com uma escolha ou com a recusa, e vira outra change.

### D14. Proxy no PC para o desenvolvimento

Pedido do usuário (2026-12-20): testar com os dois consoles no PC, sem ligar um ao outro.

```
 R36S (.1) --cabo-- (.2) PC (.2) --cabo-- (.1) GA36
 centro                 proxy                  membro
```

- **Como funciona:** os dois ficam no papel device. O membro procura o centro no `.2` da rede dele, que aqui é o PC; o `lume link-proxy` escuta nesse endereço e repassa a conexão ao console escolhido como centro, nas portas da sessão e da partida. O membro não muda nada.
- **O centro em desenvolvimento:** o device normalmente não escuta (D4). O proxy inicia o `lume-link` do centro por SSH num modo de desenvolvimento, que escuta no `.1` e termina com o proxy. Por isso a opção USB precisa estar ligada nesse console.
- **Sem privilégio:** repasse em espaço de usuário, portas acima de 1024, escutando só nos endereços das redes dos consoles. Sem `sudo`, sem rota e sem encaminhamento no kernel.
- **Defeitos de propósito:** atraso, perda e corte da conexão por opção, para provar a queda e os limites sem tirar cabo. O registro das mensagens da sessão sai no PC.
- **O que ele não prova:** o papel da porta, a energia, o driver do lado host e o atraso real. O proxy soma dois trechos de USB, então o atraso é maior que o do cabo direto, e a velocidade medida por ele não vale como resultado. As tarefas do grupo 1 e do 9 continuam com o cabo entre os consoles.

- **Projeto à parte (usuário, 2026-12-20):** o proxy mora em `tools/link-proxy/`, com código, testes e instruções próprios, só com a biblioteca padrão do Python e sem importar nada do `lume_tool` (um teste garante). O plano dele é ir para outro repositório e evoluir em paralelo, com vários consoles ao mesmo tempo. Aqui ele é uma dependência por caminho, e o `lume link-proxy` só o chama.

O repasse é genérico, então serve antes de o `lume-link` existir: abre já uma partida com o netplay do RetroArch e o core atual, entre o ARM de 64 bits do R36S e o de 32 bits do GA36.

### D15. Pedidos do launcher ao `lume-link`

O launcher escreve uma linha JSON por pedido (convidar, aceitar com o jogo escolhido, recusar, cancelar) no FIFO `/run/lume/link/cmd`, como já faz com o serviço de rede; só o usuário `game` e o root escrevem nele. Não há resposta pelo FIFO: o resultado é a mudança do arquivo de estado, que o launcher já acompanha. Os pedidos são congelados no `lume-core` junto da 3.2, com os mesmos cuidados das mensagens.

Na 3.2 (2026-12-21) o mesmo FIFO recebe também os pedidos do `lume-run`: `ready` (save copiado), `serving` (o servidor da partida de pé), `end` e `busy` (jogo aberto fora de partida; até 2026-12-24 recusava convites sozinho, hoje o convite aparece sobre o jogo, tarefa 5.10), e o `invite` ganhou `port` para quem já joga (5.3), que então hospeda a partida. Como os membros não se alcançam (D3), o centro joga em toda partida: o convite de um membro vai só ao centro. Contrato em `docs/LUME-LINK.md`, "Contrato do `lume-link`".

## Risks / Trade-offs

- [O cabo não forma a ligação em nenhum arranjo] → é a primeira tarefa; sem ela nada mais começa.
- [O core novo do GBA fica mais lento ou muda o comportamento] → A/B nos dois consoles contra o atual; se perder, fica o atual, e o cabo da família sai da entrega.
- [Simulação de protocolo por família falha em algum jogo] → só os modos provados aparecem no menu.
- [Troca cortada estraga os saves] → D7, e a prova corta o cabo no meio de uma troca com saves de teste, nunca os do usuário.
- [Patch do PHY do GA36 declara VBUS onde não há e confunde o papel device] → o patch age só no papel host; o cabo no PC e o hub alimentado são provados de novo. Um patch de kernel não vai ao padrão sem essa prova.
- [GA36 descarrega o R36S] → medir na primeira ligação (D9).
- [Opção USB desligada e o launcher quebrado deixam o console sem manutenção pelo cabo] → a chave no cartão religa, e o slot anterior do sistema continua disponível.
- [Só há um console de cada modelo] → prova por papel; a prova com dois iguais fica numa tarefa do usuário.

## Migration Plan

Entra como pacotes novos e módulo novo. O kernel do GA36 muda primeiro, sozinho, com a prova de boot. Para voltar atrás, o slot anterior do sistema. Nenhum dado do usuário muda de formato.
