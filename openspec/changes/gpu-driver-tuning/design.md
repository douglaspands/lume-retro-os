# Design

## Context

Mesa 26.3.1 em `aports/mesa`, com a série `lume-gpu`. R36S: Mali-G31, `panfrost` (GLES) e PanVK. GA36: Mali-400, `lima` (GLES 2). A GPU não tem memória própria: tudo sai da RAM do console (926 MB no R36S), e não há limite fixo por programa.

### Demandas recebidas (2026-12-28)

| ID | Console | De quem | O que foi medido | Estado |
|---|---|---|---|---|
| G1 | R36S, GLES | Saturn, N64 | O driver desliga e religa à memória os blocos que ele mesmo guardou: 535 vezes por segundo no Saturn (85 ms por segundo só nas chamadas, fora as faltas de página depois), 225 no N64 (41 ms). Imitação da correção: Saturn 60,3 → 75,4% (duas rodadas por lado); N64 70,9 → 75,8%, 15% menos CPU por quadro | aprovada, patch escrito |
| G2 | R36S, GLES | Saturn, N64 | Cada bloco recebe um nome no kernel mesmo sem depuração. Vale menos de 1 ponto no Saturn | vai junto com G1 |
| G3 | R36S, GLES | Saturn, N64 | Código do driver: 25% da thread de vídeo do Saturn; 22,7% do N64, espalhado, sem um ponto quente. A biblioteca medida não tem nomes de funções | investigar |
| G4 | R36S, GLES | Saturn, N64 | Envios à GPU: 320 por segundo no Saturn (40 ms), 255 no N64 (38 ms) | investigar; talvez seja do emulador |
| G5 | R36S, Vulkan | PSP | ~80% dos acessos à memória nos shaders de vértice releem constantes; o driver GLES as põe em registradores, o PanVK não (P-147, caminho b) | investigar |
| G6 | R36S, Vulkan | PSP | O vértice de um quadro não roda junto com os pontos do quadro anterior | investigar |
| G7 | R36S, Vulkan | PSP | Desenho com índices vira indireto, com mais três trabalhos em série. Contornado no PPSSPP | corrigir na origem serve a outros programas; prioridade baixa |
| G8 | GA36, GLES 2 | PSP | Procura de índices em memória sem cache e lista percorrida que cresce a cada desenho. Contornado no PPSSPP | medir em outro sistema antes |
| G9 | GA36, GLES 2 | P-89 | Um shader de GBA a 26,7 quadros por segundo, 60 na imagem de fábrica; suspeita no compilador `ppir` | investigar por último |

Descartado: o G1 no GA36. O `lima` já guarda os blocos ligados à memória (`lima_bo.c`).

## Goals / Non-Goals

**Goals:** menos tempo de CPU no driver, em todos os sistemas; tirar dos emuladores os contornos que o driver puder resolver; cada ganho provado no aparelho.

**Non-Goals:** driver fechado da ARM (P-143, adiado pelo usuário); clock e piso da GPU (o de 480 MHz já travou o R36S duas vezes, e a decisão é do usuário); versão nova do Mesa; enviar patches ao upstream; tirar os contornos já aceitos do PPSSPP nesta change.

## Decisions

**D1. Os blocos guardados continuam ligados, com teto de 32 MB por programa (G1).** Enquanto um bloco está ligado, o kernel não consegue retomar a RAM dele; sem teto, o driver poderia segurar memória que o resto do sistema precisa. Acima do teto vale o comportamento de antes. Os blocos parados continuam devolvidos pela regra de tempo que o driver já tem. *Alternativas:* sem teto (risco de falta de memória); mudar cada emulador para não trocar de buffer (não vale para todos, e o Saturn não melhorou assim).

**D2. Medir com nomes antes de propor (G3, G4).** Um Mesa com símbolos, montado por cima do instalado só durante o teste, diz em que funções estão os 25%. Só depois a demanda vira proposta de patch, ou volta para o emulador.

**D3. Imitar antes de escrever.** Quando der, a correção é imitada de fora (uma biblioteca carregada antes do driver) e medida. Foi o que mostrou o valor do G1 em uma tarde. Sem ganho na imitação, não há patch.

**D4. Comparar sempre a partir do mesmo save state**, alternando com e sem o patch, com o console a até 58 °C no início. A diferença entre rodadas do mesmo programa é de 1 a 2 pontos.

**D5. Sessão própria, em `out/worktrees/gpu-driver-tuning`, branch `wt/gpu-driver-tuning`.** Ela recebe demandas pela tabela acima e pelas mensagens das outras sessões, e pede os consoles, o build e o merge à coordenadora. As sessões dos emuladores não mexem em `aports/mesa`.

**D6. Uma série só para os dois consoles e para a base glibc.** Um patch do R36S compila também no GA36; ele só pode mudar a pasta do próprio driver, para o outro console não ser afetado.

## Risks / Trade-offs

- [Um erro no driver quebra a imagem de tudo, ou trava a GPU] → conformidade, comparação de imagem, 30 minutos de jogo, e a imagem anterior guardada para voltar.
- [Memória presa sob pressão] → teto do D1, conferido em 30 minutos de jogo.
- [Um bloco reusado com dados velhos aparece na tela] → o driver já reusava os mesmos blocos; a comparação de imagem cobre.
- [Mesa novo muda o arquivo do patch] → patch pequeno; na troca de versão ele é refeito ou sai.
- [O ganho real menor que o da imitação] → o número que vale é o do driver compilado.
- [Base glibc desatualizada em relação à imagem] → tarefa própria; a spec exige a mesma série.

## Open Questions

Nenhuma que mude a primeira onda. Os patches de G3 a G9 dependem do que a investigação mostrar e da aprovação do usuário.
