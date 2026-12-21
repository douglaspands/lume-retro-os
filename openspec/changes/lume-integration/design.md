# Design

## Context

Motivação em `proposal.md`. O que existe hoje e limita o desenho:

- **Canais por serviço, cada um no seu formato.** `lume-power` lê uma FIFO `/run/lume/power` e escreve `power.state`; o `lume-link` usa `link/state` (JSON com versão, congelado em `lume-core/src/link.rs`) e `link/cmd` (FIFO com JSON); o `usb-gadget` escreve `usb/address`, `usb/console-host` e `link.<if>.*`; `lume-btd` e `lume-netd` usam pastas `bt/` e `net/` com verbos e respostas; o `card-event` usa `card/status`; o `lume-run` e os cores trocam sinais em `/run/user/1000/lume/` (`link-auto`, `link-want`, `link-cable`, `link-search`). Alguns formatos são linhas `chave valor`, outros JSON, outros um valor solto.
- **O `lume-core` já é o SDK dos programas em Rust**: tem clientes de energia, sono, ligação, Bluetooth, Wi-Fi, relógio, progresso, cartão e cópias do save, quase todos com testes que congelam o formato. Faltam clientes para alguns canais novos e há leitores à mão no `lume-run` e no `lume-ui`.
- **Serviços em shell (busybox)** escrevem e leem esses arquivos com `printf`, `read` e `mv`; não podem usar uma biblioteca Rust.
- **Restrições do projeto:** nada novo no boot (P-58), nenhum processo sempre ligado sem necessidade, CPU zero com o console parado, memória curta no GA36 (512 MB).

## Goals / Non-Goals

**Goals:**
- Um lugar e um jeito de descobrir qualquer canal: o inventário em `docs/SERVICOS.md` e o `lume-ctl`.
- Formatos que não quebram em silêncio: versão em cada estado e testes de contrato nos dois lados.
- Migrar só o que paga a migração; o resto fica documentado como está.

**Non-Goals:**
- Barramento de mensagens (D-Bus próprio, broker, daemon central).
- Trocar FIFOs por sockets ou o contrário onde o canal funciona.
- Rede entre consoles: isso é do `lume-link`, que continua com o protocolo dele.
- API para terceiros ou estabilidade fora do próprio build (os dois lados de um canal sempre vêm no mesmo build, salvo entre dois consoles ligados).

## Decisions

### D1. Contrato de arquivos, não barramento

Cada serviço continua dono dos seus arquivos em `/run/lume/<serviço>/`: `state` (estado inteiro, `version <n>` na primeira linha, gravado num temporário e renomeado) e `cmd` (FIFO, uma linha por pedido, aberta sem bloquear quem pede). O resultado de um pedido aparece no `state` ou no `events.log`, nunca como resposta no `cmd`. **Por quê:** é o que os serviços em shell já sabem fazer, não acrescenta processo nem custo parado, e o inotify basta para acompanhar mudanças. **Alternativa recusada:** um daemon central com socket (custa boot e memória, vira ponto único de falha) e D-Bus (pesado para o GA36 e estranho aos scripts busybox).

### D2. Formato das linhas: `chave valor`, JSON só onde já é JSON

Os estados novos e os migrados usam linhas `chave valor` (o que o shell lê com `read`), com a primeira linha `version <n>`. O `link/state` e o `link/cmd`, que já são JSON congelado e trocam dados com outro console, ficam em JSON. **Por quê:** o shell não tem parser de JSON leve; o `lume-link` é Rust dos dois lados. **Alternativa recusada:** JSON em tudo (obriga `jq` nos serviços em shell, que custa processo por leitura).

### D3. Sinais de jogo em `/run/user/<uid>/lume/` declarados, não movidos

Os sinais entre o core (dentro do RetroArch, usuário `game`), o `lume-run` e o `usb-gadget` (`link-want`, `link-auto`, `link-cable`, `link-search`) ficam onde estão, porque o core roda sem permissão em `/run/lume/`. Entram no inventário com o formato de cada um e ganham cliente no `lume-core`. **Por quê:** mover exigiria abrir permissão de escrita do usuário `game` em pastas do root ou um intermediário.

### D4. `lume-ctl`: um binário pequeno, sem residência

Binário Rust no pacote `lume-launcher` (já cruzado para as duas arquiteturas), com os clientes do `lume-core`. `status` lê os `state` do inventário; `watch` usa inotify nas pastas do inventário e segue o `events.log`; `<serviço> <pedido>` manda a linha pelo cliente. Root só para os canais de root. **Por quê:** reaproveita o build cruzado e os clientes; um script em shell não teria os testes de contrato. **Alternativa recusada:** subcomandos no `lume dev` do PC (só serve com o PC por perto; o `lume dev` passa a chamar o `lume-ctl` do console).

### D5. Inventário gerado e conferido

O `docs/SERVICOS.md` tem uma tabela por serviço; um teste lê o código (caminhos em `aports/lume-*`, em `lume/` e nos patches dos cores) e falha com um caminho fora do inventário ou um caminho do inventário que ninguém usa, e com um programa Rust que nomeia um caminho do inventário fora dos clientes. **Por quê:** o inventário é o que envelhece primeiro; amarrá-lo ao código mantém a verdade.

### D6. Migração por serviço, com os dois lados no mesmo build

Cada serviço migrado é uma tarefa própria: cliente no `lume-core`, escritor em shell ou Rust, leitores, testes de contrato e o inventário, no mesmo merge. Ordem pelo custo de erro: primeiro os canais da semana do `lume-link` (`link-*`, `usb/*`, `match`), depois energia e sono, por fim Bluetooth, Wi-Fi, cartão e relógio. Um canal que já segue o contrato só ganha versão e teste.

## Risks / Trade-offs

- [Migrar um canal quebra um leitor esquecido] → o teste do inventário acha todo leitor pelo caminho; a migração só fecha com ele verde e com a prova nos dois consoles.
- [Dois consoles com builds diferentes ligados] → o `lume-link` já recusa versão de protocolo diferente; os canais locais nunca cruzam consoles.
- [O `lume-ctl` vira um segundo lugar de lógica] → ele só usa os clientes do `lume-core`, sem regras próprias; os testes rodam os mesmos clientes.
- [Custo do `watch` parado] → só roda quando chamado; nada fica residente.

## Migration Plan

Por serviço (D6), cada um num build normal dos dois consoles; volta atrás com o `SLOTS.old` do push, como qualquer build. Nenhum dado do cartão muda de formato: só arquivos em RAM (`/run`).

## Open Questions

- Se o `lume-ctl` deve ficar no pacote `lume-launcher` ou num pacote próprio: decidir pelo tamanho do binário no build (não muda as specs nem as tarefas).
