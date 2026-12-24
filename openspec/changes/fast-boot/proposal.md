# Proposal

## Why

O usuário quer o boot o mais rápido possível (P-58, prioridade desde 2026-11-15; pedido de novo em 2026-12-23). A `build-speed` levou o GA36 de ~34 s para ~20 s, e hoje os dois consoles iniciam o frontend em ~15 s contados do kernel, com mais ~2 s até o launcher aparecer. A leitura dos logs de 2026-12-23 mostra que boa parte desse tempo é espera, não trabalho: só uma parada no initramfs custa 5,1 s no GA36 e 2,7 s no R36S.

## What Changes

- **Medição por etapa em todo boot**, até o primeiro quadro do launcher (hoje o tempo registrado para no início do frontend), e uma ferramenta que compara dois builds com vários boots.
- **Initramfs sem espera:** a criação das pastas de jogos deixa de esperar os números aleatórios do kernel, e a semente deles passa a ser guardada entre os boots.
- **Console serial quieto por padrão:** só avisos e erros saem na serial; o log do boot continua completo no cartão. Um arquivo na `BOOT` liga o modo verboso.
- **Launcher primeiro:** só o que o launcher e o primeiro jogo precisam fica antes dele. A rede USB sobe em paralelo, sem segurar o launcher, e o resumo de hardware passa para depois dele.
- **Início do launcher mais curto** até o primeiro quadro.
- **Trabalho do boot em mais de um núcleo** (pedido do usuário, 2026-12-23): os dois consoles têm 4 núcleos, e várias etapas ainda formam uma fila num só.

Meta: launcher na tela em até **8 s** no GA36 e **10 s** no R36S, contados do kernel. *(Revisado em 2026-12-24: eram 8 s nos dois; com 7,53 s no GA36 e 9,89 s no R36S, o usuário deu as otimizações por suficientes.)*

Fora do escopo: o kernel menor, o initramfs em mais de um núcleo e o tempo antes do kernel (**P-154**, tirados desta change em 2026-12-24), a abertura dos jogos (**P-155**), trocar o bootloader de fábrica (P-19, P-34, P-43), o segundo kernel dos clones com DTB convertido (P-79) e a suspensão.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `boot-runtime`: entram a meta de tempo até o launcher, a medição por etapa e os números aleatórios sem espera; mudam o boot verboso (a serial fica quieta por padrão), o resumo de hardware (depois do frontend) e a ordem dos serviços (a rede USB deixa de segurar o launcher).

## Impact

- **Initramfs:** `initramfs/init`, `initramfs/lib/storage.sh`, `initramfs/lib/slots.sh`, `src/lume_tool/initramfs.py`.
- **Kernel:** só o `loglevel` da linha de comando em `board/ga36/kernel.config` e `board/r36s/kernel.config`.
- **Serviços:** `rootfs/configure.sh` e os scripts de `lume-core`, `lume-diag`, `lume-usb`, `lume-input`, `lume-audio`, `lume-saves` e `lume-power`.
- **Launcher:** `lume/lume-ui/src/main.rs`.
- **Ferramentas e testes:** `src/lume_tool/push.py` e `dev.py` (leem o evento de fim de boot), `tests/device/`, `test-vm`.
- **Documentação:** `docs/LOGS.md`, `docs/BUILD.md`, os dois `docs/BRINGUP-*.md` e a P-58.
- **Outras changes:** o splash e a barra de carregamento são da `launcher-adjustments` (grupos 11 e 16); esta change não muda o desenho deles.
