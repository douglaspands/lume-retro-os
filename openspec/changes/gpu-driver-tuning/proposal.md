# Drivers de vídeo ajustados às demandas dos emuladores

## Why

O perfil dos emuladores pesados mostra o driver de vídeo entre os maiores custos: no R36S, 25% da thread de vídeo do Saturn e 23% do N64 são código do driver, fora o tempo que ele gasta no kernel. Uma imitação de uma única correção no driver, medida na mesma cena com e sem ela, levou o Saturn de 60% para 75% da velocidade e o N64 de 71% para 76%. Cada sessão de emulador já contornou defeitos do driver no próprio emulador; corrigidos no driver, eles valem para todos os sistemas. O usuário pediu (2026-12-28) uma change própria, que receba as demandas das outras sessões.

## What Changes

- **Lista de demandas:** as sessões dos emuladores registram o que o driver faz de caro, com números, e a change ordena por ganho e risco.
- **R36S, Panfrost (OpenGL ES):** os blocos de memória guardados para reuso continuam ligados à memória do programa, com um teto. Já aprovado pelo usuário.
- **R36S, Panfrost e PanVK:** investigação, com funções nomeadas, do custo de cada desenho e de cada envio à GPU; no Vulkan, as constantes que os shaders releem da memória (P-147) e o vértice que espera os pontos do quadro anterior.
- **GA36, lima:** investigação da procura de índices em memória sem cache e da lista que cresce a cada desenho, hoje contornadas só no emulador de PSP.
- Cada patch novo é apresentado ao usuário, com motivo e plano, antes de ser escrito.
- O portão dos patches passa a servir também para os que não mexem no compilador de shaders, e passa a exigir imagem igual, memória com teto e estabilidade.
- **Fora:** o driver fechado da ARM (P-143), o clock da GPU e troca de versão do Mesa.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `gpu-driver`: o portão de cada patch cobre os que não são do compilador; o registro traz a demanda de origem; requisitos novos para a memória guardada pelo driver e para a aprovação e a marcação dos patches.

## Impact

- `aports/mesa` (patches `lume-gpu` e `pkgrel`), nos dois consoles, e a base glibc dos ports (`rootfs/glibc/`), que a spec obriga a ter a mesma série.
- Todo programa que desenha: launcher, RetroArch, emuladores standalone, ports. Um erro aqui aparece em todos os sistemas.
- O cache de shaders do cartão é refeito a cada build novo do Mesa.
- `docs/tuning/`, e em `docs/PENDENCIAS.md` o P-147, o P-89 e o P-137.
- Changes que mandam demandas: `emulator-code-tuning` (N64, PSP, SNES) e `saturn-emulator`.
