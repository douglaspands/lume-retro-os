# Proposal

## Why

Os componentes do Lume conversam por arquivos de estado, FIFOs e sockets em `/run/lume/` e `/run/user/1000/lume/`, cada canal com o formato e o lugar que a change que o criou escolheu. Hoje são cerca de 20 canais: `power` + `power.state`, `powerctl.state`, `sleep/`, `link/{state,cmd}`, `usb/` (`address`, `console-host`, `link.<if>.*`), `bt/`, `net/`, `card/`, `clock/`, `audio/output`, `progress/`, `hud`, `input.sock`, `retroarch-extra.cfg` e os sinais `link-auto`, `link-want`, `link-cable`, `link-search`. Na semana do `lume-link` isso cobrou o preço: a chamada do `usb-gadget` ao `lume-link` não batia com o contrato dele, o pedido de fim do `lume-run` não era o formato congelado da 3.2, e cada sinal novo entre o core, o `lume-run` e o `usb-gadget` ganhou um arquivo próprio. O usuário pediu (2026-12-21) uma forma única de falar com todos os componentes, sem um framework novo nem um processo central sempre ligado: a prioridade do boot (P-58) e a da bateria continuam valendo.

## What Changes

- **Inventário** de todos os canais entre componentes (quem escreve, quem lê, formato, versão, quando existe), num documento só, `docs/SERVICOS.md`.
- **Contrato único** para canal novo e para os de hoje que forem migrados: `/run/lume/<serviço>/state` (estado, gravado inteiro e de forma atômica, com a linha `version <n>`) e `/run/lume/<serviço>/cmd` (pedidos, uma linha por pedido, sem bloquear quem pede), mais `events.log` para o histórico. Sinais efêmeros de um jogo (os `link-*` de `/run/user/1000/lume/`) passam a ter um lugar e um formato declarados no mesmo documento.
- **Clientes no `lume-core`** para todos os canais, inclusive os dos serviços em shell (`lume-power`, `usb-gadget`, `lume-btd`, `lume-netd`, `card-event`, `clock`): nenhum programa em Rust lê ou grava um desses arquivos à mão.
- **Comando `lume-ctl` no console** (Rust, no pacote `lume-launcher` ou num pacote próprio, sem processo residente): `lume-ctl status` (o estado de todos os serviços), `lume-ctl watch` (eventos e mudanças de estado ao vivo, por inotify) e `lume-ctl <serviço> <pedido>` (os pedidos que cada serviço aceita). Usado na depuração, por scripts e pelo `lume dev` no PC.
- **Testes de contrato**: cada formato congelado com testes nos dois lados (o escritor e o leitor), e uma suíte que confere que todo canal do inventário tem cliente, teste e documentação.
- **Migração dos canais de hoje** com compatibilidade: um canal antigo só muda de lugar ou de formato com os dois lados atualizados no mesmo build; os que não valem a migração ficam documentados como estão.
- **Sem barramento central**, sem processo novo sempre ligado e nada novo no caminho do boot.

## Capabilities

### New Capabilities
- `service-interfaces`: os canais entre os componentes do sistema (estado, pedidos, eventos e sinais de jogo): o contrato comum, o inventário, os clientes compartilhados, o `lume-ctl` e os testes de contrato.

### Modified Capabilities

## Impact

- Código: `lume/lume-core` (clientes novos ou unificados), um binário novo `lume-ctl` em `lume/`, os serviços em shell em `aports/lume-*` (só onde um canal migrar), `lume-run`, `lume-ui`, `lume-link`, `lume-menu` (passam a usar só os clientes).
- Documentação: `docs/SERVICOS.md` novo; `docs/LOGS.md`, `docs/LUME-LINK.md` e `docs/LAUNCHER.md` apontam para ele.
- PC: `lume dev` pode usar o `lume-ctl` do console para estado e pedidos.
- Sem dependência nova; sem custo no boot nem com o console parado.
