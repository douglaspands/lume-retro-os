# Demandas dos emuladores para os drivers de vídeo

A coordenadora reúne aqui o que cada sessão mediu e só ela edita este arquivo (decisão do usuário, 2026-12-28).
A sessão do driver investiga na ordem do ganho possível e manda o resultado à coordenadora, que atualiza o
estado e avisa quem pediu. "Suspeita" é o que ainda não foi medido. Nenhum nome de jogo entra aqui.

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
| G10 | R36S, GLES | N64 | Cerca de 5 ms por quadro de espera fora da CPU na cena pesada, com o G1 imitado. Suspeita: a troca de imagem presa ao vsync até no quadro repetido, no RetroArch e não no driver | em medição pela sessão do N64 |
| G11 | R36S, Vulkan | P-140 | O desenho do N64 por compute (parallel-RDP) não roda no PanVK da Mali-G31 | recusado antes; fora desta change, a não ser que G5 a G7 mudem isso |

## Descartadas

- O G1 no GA36. O `lima` já guarda os blocos ligados à memória (`lima_bo.c`).

## Pedidos às sessões

| Sessão | Pedido em | Resposta |
|---|---|---|
| Saturn (coordenadora) | 2026-12-28 | G1 a G4 |
| N64 | 2026-12-28 | G1 a G4 e G10; falta quem pede os envios |
| PSP | 2026-12-28 | G5 a G8, do que já estava escrito; resposta esperada |
| SNES | 2026-12-28 | nada: o core desenha na CPU, sem perda medida. Os 54 a 55 quadros mostrados no GA36 são o ritmo do painel dele (55,7 Hz, P-93) |
