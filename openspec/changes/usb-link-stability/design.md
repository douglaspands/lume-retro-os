# Design: usb-link-stability

## Context

No R36S o controlador é o dwc2; no GA36, o musb (sunxi). Nos dois, o serviço `lume-usb` (`usb-gadget`) monta o
gadget com MTP e rede (NCM) e acompanha o estado do controlador (UDC).

### Medido em 2026-12-26

**R36S (build `20261226-121032`, boot 172), PC e console lado a lado:**

| Hora | PC | Console |
|---|---|---|
| 12:46:38 | reconhece o console na porta 4 do hub | `connected` às 12:46:42 |
| 12:50:59 | a rede para de enviar (`NETDEV WATCHDOG`); repete 16 vezes até 13:05:51 | nenhum evento |
| 13:06:15 | cabo retirado | `disconnected` às 13:06:17 |
| 13:06:18 a 13:07:23 | vê um aparelho na porta, mas ele não responde (`error -110`, `-62`) | `udc=not_attached` |
| depois, em porta do PC e com o cabo do GA36 | nenhum sinal | `not_attached` até 13:18:22 |
| 13:18:51 | reconhece o console depois do reinício | `connected` |

O sistema seguia vivo: gravou eventos às 13:06:18 e reiniciou limpo às 13:18:25, pelo launcher. O papel da porta
era `device` durante toda a falha. O log do kernel não tem mensagem do dwc2 nesse intervalo.

Conclusão: o USB do R36S travou, e o reinício resolveu. **Ainda não se sabe** o que o travou nem se religar o
gadget bastaria.

**GA36:** 243 desconexões na porta 1 do hub, com `error -71` (erro de sinal) e `Cannot enable. Maybe the USB cable
is bad?`. O console viu as mesmas quedas (148 voltas da rede no boot 554). No cabo do R36S, em porta direta do
PC, ficou das 12:40:03 às 13:15:54 sem queda. Num terceiro cabo, em outra porta direta, houve um `Cannot enable`
ao ligar e uma desconexão às 13:18:27, enquanto os cabos eram trocados: não dá para dizer se foi queda ou mão.

O GA36 também falhou na porta 4 do hub. A rodada sem queda mudou o cabo e a porta ao mesmo tempo, então não separa
um do outro.

**GA36, segunda queda (boot 559, porta direta do PC, com um jogo aberto e testes rodando):**

| Hora | PC | Console |
|---|---|---|
| 15:05:49 | `USB disconnect`, quatro `Cannot enable`, `unable to enumerate USB device` | rede cai; `udc=default` com `vbus=1`; `disconnected` às 15:05:52 |
| até 17:19 | nenhum sinal na porta | sistema vivo: o jogo seguiu aberto por mais de duas horas |
| 17:19:07 a 17:19:12 | nenhum sinal | cabo tirado e recolocado (`vbus` 0 e 1), e o `udc` continua em `default` |
| 17:20:36 | nenhum sinal | reinício limpo pelo launcher; às 17:21:02, sem cabo, `udc=not_attached` |
| 17:21:14 | reconhece o console, no cabo do R36S e em outra porta | `configured`, rede no ar |

O `udc` preso em `default` mesmo sem `vbus` sugere que o controlador do console travou, como no R36S, e não só um
cabo ruim. **Não está provado:** o reinício e a troca do cabo e da porta vieram juntos. Falta ligar o cabo antigo,
na porta antiga, com o console já reiniciado.

**Antes da `fast-boot`:** os erros já existiam. Na mesma porta 1 do hub eles aparecem em 17 de dezembro, e o PC
registrou 210 `Cannot enable` entre 19 e 21; a `fast-boot` começou no dia 23. As quedas subiram muito no dia 26, e
o travamento do R36S só foi visto agora. No período também mudaram o kernel dos consoles (6.18.62 para 7.3.9, dia
18), o `lume-usb` (`lume-link`, 20 a 24) e o kernel do PC (7.3.9 para 7.3.10, dia 23). A revisão da tarefa 1.2, no
fim deste arquivo, ordena as suspeitas.

## Goals / Non-Goals

**Goals:** achar a causa em cada console; corrigir na origem; voltar sozinho quando o USB travar; deixar claro no
log de quem é a falha.

**Non-Goals:** compensar cabo ruim por software; mudar o papel da porta ou o desenho da `lume-link`; testes de
horas (o usuário pediu testes curtos).

## Decisions

### D1. Dois problemas, duas investigações
Os sinais são diferentes: no R36S o console não responde; no GA36 o sinal chega com erro. Cada um tem a sua tarefa
e a sua conclusão. *Alternativa:* procurar uma causa única. O hub pode
ter provocado as duas falhas, mas não explica por que o R36S só voltou com o reinício.

### D2. Primeiro registrar, depois mexer
A ferramenta (`tests/device/usb_watch.py`) junta o log do PC, o `events.log` e, na falha, os registradores do
controlador (`/sys/kernel/debug/<udc>/`), o contador de interrupções e o estado do gadget. Como a rede do cabo cai
junto, um coletor no console grava na RAM e é lido depois da volta, ou no cartão quando for preciso reiniciar.
*Alternativa:* ligar o rastreio do kernel sempre; pesa e muda o tempo das coisas.

### D3. Uma variável por vez, em testes curtos
Cada rodada dura até 5 minutos e muda só uma coisa: cabo, porta (direta ou hub), tráfego (parado, cópia, os dois
sentidos), jogo aberto ou não. No R36S começa pela condição em que travou: ligado ao hub e parado por uns 5
minutos. O número de rodadas sem falha vai no resultado, porque a falha não é constante.

### D4. `fast-boot`: revisar pelo código, comparar só com a falha na mão
A revisão cobre o que pode chegar ao USB: ordem dos serviços, `udev`, clock no carregamento, kernel e
`usb-gadget`, desde 20 de dezembro. Comparar builds só faz sentido depois que a falha se repetir no
atual; sem isso, um build antigo "sem falha" não prova nada. A comparação usa builds `--experiment`.

### D5. Recuperação no `usb-gadget`, por etapas
Suspeita de travamento: há VBUS no PMIC e o UDC está `not attached` por alguns segundos. O VBUS sozinho não basta,
porque o carregador na porta DC também o liga. Por isso a tentativa precisa ser barata, com espera crescente e
limite. A ordem é: desligar e ligar o gadget no UDC; se não voltar, reiniciar o driver do controlador, só se a
investigação provar que isso é seguro. Não age com a rede no ar, numa partida ou procura da `lume-link`, no papel
host nem dormindo. O travamento com o UDC ainda `configured` (12:50 a 13:06) precisa de outro sinal, que a
investigação do R36S deve apontar.
*Alternativa:* só recuperar, sem achar a causa; esconderia o defeito e derrubaria a rede no meio de uma cópia.

### D6. Correção do kernel como patch numerado
Antes de escrever um patch, procurar correção já aceita no Linux estável para o dwc2 e o musb.

## Risks / Trade-offs

- **A falha não se repete** → o coletor fica pronto para a próxima vez, e a recuperação entra mesmo assim, com
  o travamento simulado no teste.
- **A recuperação derruba uma ligação boa** → as condições do D5, com teste para cada uma.
- **Religar o gadget não basta** → a investigação testa isso no console travado, antes de escrever o código.
- **A causa do GA36 é cabo ou porta** → a conclusão é essa, com a evidência na documentação, e nada muda no código.

## Migration Plan

Correção em build normal, um console de cada vez. Para voltar atrás, o build anterior.

## Open Questions

- O que travou o dwc2? A tarefa 2.1 responde.
- Religar o gadget destrava o R36S? A tarefa 2.1 responde e decide a etapa do D5.
- As quedas do GA36 seguem o cabo, a porta ou o console? A tarefa 2.2 responde.

## Revisão das mudanças (tarefa 1.2)

Feita só pela leitura do código e do log do PC, sem tocar nos consoles. Ela ordena as suspeitas; não prova a causa.

**Resultado:** nenhuma mudança da `fast-boot` tem um caminho plausível até as duas falhas. A suspeita mais forte
não é uma mudança do projeto: é o hub do PC.

- O R36S sempre esteve em porta direta. O dia 26 foi a primeira vez dele no hub, e foi quando travou.
- Outro aparelho no mesmo hub, que não é console, também falhou (`error -71`) às 12:49:04, dois minutos antes de a
  rede do R36S parar. Numa porta direta ele voltou a funcionar.
- O GA36 falhou em duas portas do hub. Os erros dele ali já aparecem em 17 de dezembro, antes da `lume-link`, da
  `fast-boot` e do kernel 7.3.9 nos consoles.

O hub pode explicar o começo da falha do R36S, mas não por que o console só voltou com o reinício. Essa parte segue
sem causa conhecida.

### Suspeitas, da mais forte para a mais fraca

| Mudança | Efeito possível no USB | Teste que confirma ou descarta (até 5 min) |
|---|---|---|
| R36S ligado ao hub (26/12; não é código) | Um erro elétrico ou um reset do hub deixa o dwc2 num estado de que ele não sai | R36S parado no hub; depois o mesmo cabo em porta direta |
| GA36 no hub (desde 17/12, pelo menos; não é código) | Erro de sinal (`-71`) e novas conexões seguidas | O mesmo cabo no hub e em porta direta (tarefa 2.2) |
| Procura da `lume-link` no R36S (`0d638ac8`, `79cdf12e`, `076cd5b0`, 20 e 21/12) | Alterna a porta entre device e host, o que mexe no dwc2. Só ocorre com um jogo que se liga sozinho aberto e a porta tida como livre. Fraca: o papel ficou `device` e não há evento | Procurar `auto link` e `console-host` no `events.log` de 12:46 a 13:06; depois, uma rodada com um jogo desses aberto e outra sem |
| Kernel dos consoles de 6.18.62 para 7.3.9 (`10f13909`, 18/12) | No dwc2 mudou a hora de limpar as filas (FIFO) no reset do USB, e isso é uma correção. No musb e nos dois PHYs não há mudança de função. Fraca | Só se a falha se repetir: build `--experiment` com o 6.18.62 |
| Rede do cabo reiniciada num host novo (`b4ca564c`, 21/12) | Só reinicia a rede, não o gadget. É consequência da queda, não causa | Nenhum |
| Opção de USB e SSH (`b5f06b17`, 20/12) | Remonta o gadget, mas só quando o usuário troca a opção | Conferir no `events.log` que não houve troca |
| Clock no boot e no carregamento (`e5e38b03`, `bc50dc6a`, 24/12) | Sem caminho: muda só o governor da CPU, por até 30 s. O R36S parou 4 minutos depois de conectar | Conferir no `events.log` se havia carregamento às 12:50 |
| Ordem dos serviços e `udev` em duas partes (`6c22dd65`, `8994b43d`, `9c966b55`, 23 e 24/12) | Sem caminho: ocorre uma vez, perto do boot | Nenhum |
| Mensagens do kernel na serial (`83b75d46`, 23/12) | Sem caminho: o log na memória é o mesmo | Nenhum |
| Patch 0039 do PHY do GA36 (`a10ef945`, 24/12) | Sem caminho: desligado por padrão e só age no papel host | Nenhum |
| Patch 0038 da GPU (`2879a442`), drivers de rede USB do GA36 (`a22c03f9`) e `lume-sleep` (`a061913d`) | Sem caminho: GPU, papel host e registro de estado | Nenhum |

A retirada de drivers do kernel não chegou a entrar na `fast-boot` (ficou na P-154), então não há o que testar.

### Correções no Linux estável depois do 7.3.9

O estável atual é o 7.3.11. **Nenhuma correção encontrada combina com os sintomas**, e nenhuma vale um patch
avulso. As do 7.3.10 entram na próxima troca normal de versão. O commit citado é o da linha principal.

| Correção | Primeira versão | O código está no nosso 7.3.9? | Serve aqui? |
|---|---|---|---|
| `3146702513` f_ncm: uso de memória já liberada em `ncm_wrap_ntb()` | 7.3.10 | Sim | Só com falta de memória; causaria erro do kernel, não este silêncio |
| `597d3babb5` f_ncm: aviso repetido em `ncm_set_alt()` | 7.3.10 | Sim | Não: afeta a economia de energia do USB (LPM), desligada no R36S |
| `46c53aa3b8` ncm: validar os blocos recebidos | 7.3.10 | Sim | Não: exige um PC que mande dados malformados |
| `0f02f0a79b` f_ncm: memória liberada duas vezes ao religar | 7.3.10 | Sim | Não: exige os descritores da Microsoft (`os_desc`), que o `usb-gadget` não usa |
| `39fbb9ba88` udc: conexão pendente ao ligar o UDC | 7.3.10 | Sim | Não: o dwc2 e o musb não usam essa função |
| `7d242cc34b` e `101813b801` f_fs: leitura e escrita assíncronas | 7.3.10 | Sim | Só se o `umtprd` usar esse modo (não conferido) |
| `37f9e28baa` musb: sinal de conexão ligado ao dormir | 7.3.10 | Sim | Não: o `lume-sleep` já desliga o gadget antes de dormir |
| `cea2b866ed` musb: tarefas pendentes ao remover o driver | 7.3.10 | Sim | Só ao retirar o driver do GA36 |
| `44969e9a46` dwc2: pacote maior que o espaço, sem DMA | 7.4 | Sim | Só sem DMA; o driver liga o DMA quando o chip permite (conferir na 2.1) |
| `3424a1e606` dwc2: limpeza das filas no reset | já no 7.3.9 | Correção já presente | É a mais parecida (o USB não se recupera), mas já a temos |
| `78585f90fe` f_ncm: envio parado com a fila cheia | já no 7.3.9 | Correção já presente | Já a temos |

Não apareceu correção para os PHYs `inno-usb2` e `sun4i-usb`. A busca foi pelos títulos dos changelogs do 7.3.10,
7.3.11 e 7.4; uma correção com título genérico pode ter escapado.

### O que destrava o R36S

**Pelo código, desligar e ligar o gadget no UDC já reinicia o núcleo do dwc2.** Reiniciar o driver só é preciso se o
problema estiver no PHY ou no clock. Falta provar no console travado (tarefa 2.1).

| | Desligar e ligar no UDC | Retirar e recolocar o driver |
|---|---|---|
| Reinicia | Núcleo do dwc2, filas, endpoints e interrupções | O mesmo, mais o PHY, os clocks e a alimentação |
| Não reinicia | PHY, clocks e alimentação | A linha de reset do chip, ausente no device tree |
| Interface `usb0` | Continua a mesma; a conexão cai e volta | Continua enquanto o gadget existir; a conexão cai |
| MTP | O `umtprd` recebe o aviso de desligamento; se fechar e reabrir o canal, o gadget fica solto e o `gadget_watch` o religa | O mesmo risco |
| Papel da porta | Não muda | O arquivo do papel some e volta em `device`; um adaptador OTG em uso cai |
| Partida da `lume-link` | Cai | Cai |

Cuidados para o D5 e a tarefa 3.2:

- O kernel não devolve erro se o reinício falhar. É preciso ler o log: `HANG! Soft Reset timeout` indica o núcleo
  sem resposta, em geral por falta de clock do PHY (já visto no R36S em 15/11). Só nesse caso, ou se o PC não
  reconhecer o console em alguns segundos, passar para o driver.
- Religar no UDC só funciona com o dwc2 no papel device. Em host, o kernel ignora o pedido sem avisar.
- Para reiniciar o driver, a ordem mais segura é: desligar o gadget no UDC, retirar o driver, recolocar e ligar o
  gadget. Sem o primeiro passo, o arquivo UDC guarda o nome antigo, o kernel religa o gadget sozinho e uma escrita
  nossa recebe erro de ocupado.
- O `gadget_watch` só age com o UDC vazio, por isso não reagiu no dia 26. A recuperação precisa impedir que ele
  religue o gadget ao mesmo tempo.
- No dwc2, `not attached` também é o estado normal sem PC. O sinal sozinho não prova o travamento.
