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

**Antes da `fast-boot`:** os erros já existiam. O PC registrou 210 `Cannot enable` na mesma porta 1 do hub entre
19 e 21 de dezembro, e a `fast-boot` começou no dia 23. Isso não inocenta a `fast-boot`: o número de quedas subiu
muito no dia 26, e o travamento do R36S só foi visto agora. Entre os dois períodos também mudaram o kernel do PC
(7.3.9 para 7.3.10) e o `lume-usb` (`lume-link`, 20 a 24 de dezembro).

## Goals / Non-Goals

**Goals:** achar a causa em cada console; corrigir na origem; voltar sozinho quando o USB travar; deixar claro no
log de quem é a falha.

**Non-Goals:** compensar cabo ruim por software; mudar o papel da porta ou o desenho da `lume-link`; testes de
horas (o usuário pediu testes curtos).

## Decisions

### D1. Dois problemas, duas investigações
Os sinais são diferentes: no R36S o console não responde; no GA36 o sinal chega com erro. Cada um tem a sua tarefa
e a sua conclusão. *Alternativa:* procurar uma causa única; foi o que levou a culpar o hub e o cabo no R36S.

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
A revisão cobre o que pode chegar ao USB: ordem dos serviços, `udev`, clock no carregamento, drivers retirados do
kernel e o `usb-gadget`, desde 20 de dezembro. Comparar builds só faz sentido depois que a falha se repetir no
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
