# Demandas dos emuladores para os drivers de vídeo

A coordenadora reúne aqui o que cada sessão mediu e só ela edita este arquivo (decisão do usuário, 2026-12-28).
A sessão do driver investiga na ordem do ganho possível e manda o resultado à coordenadora, que atualiza o
estado e avisa quem pediu. "Suspeita" é o que ainda não foi medido. Nenhum nome de jogo entra aqui.

| ID | Console | De quem | O que foi medido | Estado |
|---|---|---|---|---|
| G1 | R36S, GLES | Saturn, N64 | O driver desliga e religa à memória os blocos que ele mesmo guardou: 535 vezes por segundo no Saturn (85 ms por segundo só nas chamadas, fora as faltas de página depois), 225 no N64 (41 ms). Imitação da correção: Saturn 60,3 → 75,4% (duas rodadas por lado); N64 70,9 → 75,8%, 15% menos CPU por quadro | **patch 0003 na série**. Com o driver compilado: Saturn 60 → 78% (cena pesada); N64 67 → 74%, e 88 a 90% somado ao 0036 do RetroArch; nenhum jogo pior. Faltam 30 min sem travar e a memória ao longo do tempo |
| G2 | R36S, GLES | Saturn, N64 | Cada bloco recebe um nome no kernel mesmo sem depuração. Vale menos de 1 ponto no Saturn | vai junto com G1 |
| G3 | R36S, GLES | Saturn, N64 | Código do driver: 25% da thread de vídeo do Saturn; 22,7% do N64, espalhado, sem um ponto quente. A biblioteca medida não tem nomes de funções | investigar |
| G4 | R36S, GLES | Saturn, N64 | Envios à GPU: 320 por segundo no Saturn (40 ms), 255 no N64 (38 ms). Cada lote gera até dois (geometria e pintura), então são uns 3 lotes por quadro no N64; suspeita: a imagem do jogo, a passagem para a tela e um não identificado | investigar; talvez seja do emulador |
| G5 | R36S, Vulkan | PSP | ~80% dos acessos à memória nos shaders de vértice releem constantes (P-147). O passo `pan_nir_opt_push_ubo` existe e o PanVK não o usa. O contorno (0007) rendeu 13,3 → 15,3 quadros/s num jogo e nada no outro | não fazer no driver (leitura, 2.3): no Vulkan o buffer pode mudar até o envio, e a cópia que o GLES faz não vale; o contorno 0007 do PPSSPP é o caminho certo |
| G6 | R36S, Vulkan | PSP | `panvk_queue_submit_batch`: todo envio espera o anterior, então o vértice de um quadro não roda junto com os pontos do quadro anterior. Limite que resta na cena em que a GPU ainda segura. Suspeita da sessão: é o maior ganho possível, mas exige rastrear as dependências reais | depende do teto, a medir na 2.2: tirar a espera não basta, porque o kernel põe em fila todo envio que divide um bloco, e todos dividem dois. O GLES do R36S tem a mesma fila. Só ajuda onde a GPU é o limite |
| G7 | R36S, Vulkan | PSP | `CmdDrawIndexed` vira sempre indireto, com trabalhos em série. O contorno (0004) rendeu 5,8 → 13,3 e 3,8 → 7,8 quadros/s: o defeito é caro, e outro programa em Vulkan paga por ele | não fazer no driver (leitura, 2.3): os índices só são finais no envio; o contorno 0004 resolve no PSP |
| G8 | GA36, GLES 2 | PSP | `u_vbuf_get_minmax_index` lê os índices de memória sem cache (contorno 0005: 5,2 → 6,0 quadros/s) e `lima_job_add_bo` percorre a lista inteira por bloco (contorno 0006: 6,0 → 7,6, à custa de recargas de cor e profundidade que uma tabela por identificador evitaria) | medir em outro sistema antes |
| G9 | GA36, GLES 2 | P-89 | Um shader de GBA a 26,7 quadros por segundo, 60 na imagem de fábrica; suspeita no compilador `ppir` | investigar por último |
| G10 | R36S, GLES | N64 | Espera pela tela na cena pesada: 75,4 e 75,9% com vsync, 90,4% sem (uma rodada, com o G1 imitado) | **não é do driver:** patch 0036 do RetroArch. No SDL o mesmo caso é o G17 |
| G11 | R36S, Vulkan | P-140 | O desenho do N64 por compute (parallel-RDP) não roda no PanVK da Mali-G31 | recusado antes; fora desta change, a não ser que G5 a G7 mudem isso |
| G12 | R36S, Vulkan | PSP | `gpu_queue_submit` manda os blocos do command buffer inteiro em cada lote, dois envios por lote (o próprio Mesa tem um FIXME). O contorno (0008) rendeu 8,1 → 10,5 quadros/s num jogo e baixou a thread de desenho de 97 para 44% de um núcleo | patch pequeno, dá para imitar antes. O PSP já o contorna (0008): só vale se outro programa em Vulkan da imagem ganhar. O usuário aprovou o patch; imitação antes |
| G13 | R36S, GLES | Saturn | Textura que a CPU atualiza em pedaços continua comprimida (AFBC): cada atualização vira uma cópia numa área temporária e um desenho da GPU ("AFBC write staging blit", 2,5 por imagem na cena pesada). A volta para o formato linear só conta reescrita da textura inteira | contado com `PAN_MESA_DEBUG=perf`; **fim da lista:** sem compressão nenhuma a cena pesada caiu de 76,4 para 73,0% (uma rodada por lado) |
| G17 | R36S, GLES | Saturn, ports | O SDL segura a GPU (`eglWaitSync`) até a troca de tela. Num jogo no limite da GPU: 86,2 e 85,9% com a espera, 100,4 e 100,4% sem. Na cena limitada pela CPU, +1,3 ponto | **não é do driver:** o Saturn usa `SDL_KMSDRM_ATOMIC=0`. Comparar um port pesado |
| G18 | R36S, GLES | Saturn | Nesse mesmo jogo, a GPU passa 78 a 85% do tempo na geometria e só 15 a 17% pintando; nos outros quatro a geometria fica entre 5 e 28% | só medir: vértices, índices, passes sem desenho; sem patch até lá |

## Lima (GA36): o que o código mostra

Pedido do usuário (2026-12-28): o lima mais eficiente e mais seguro, com mais peso nesta change. Os itens abaixo
vêm da leitura do Mesa 26.3.1 e **ainda não foram medidos**; a medida diz quais valem um patch.

| ID | Tipo | O que o código faz | Onde |
|---|---|---|---|
| L1 | eficiência | Ao receber uma textura, espera sem limite a GPU terminar o que usa a anterior, em vez de trocar de bloco | `lima_resource.c`, `lima_texture_subdata` e `lima_transfer_map` |
| L2 | eficiência | Textura refeita a cada quadro passa por uma cópia a mais, na ordem de ladrilhos, até o driver perceber que ela muda sempre | `lima_should_convert_linear` |
| L3 | eficiência | A busca de um bloco guardado para no primeiro ocupado e pede um novo ao kernel | `lima_bo_cache_get` |
| L4 | eficiência | A lista de blocos de um envio é percorrida inteira a cada bloco (G8) | `lima_job_add_bo` |
| L5 | eficiência | Os índices são lidos de memória sem cache para achar o menor e o maior; o resultado só é guardado para o mesmo trecho (G8) | `lima_draw_vbo_indexed` |
| L6 | eficiência | A cópia entre texturas passa pela CPU; o próprio Mesa marca como a melhorar | `lima_resource_context_init` |
| L7 | segurança | A memória guardada para reuso não tem teto, e fica ligada ao programa: o kernel não pode retomá-la. Só sai depois de 6 s parada | `lima_bo_cache_put` |
| L8 | segurança | Se o envio à GPU falha, o driver escreve uma linha e segue: a imagem se perde e nem o jogo nem o log do Lume ficam sabendo | `lima_job.c` |
| L9 | segurança | Não se sabe como o GA36 se recupera de uma GPU travada no meio do jogo | kernel, módulo `lima` |
| L10 | memória | O RetroArch usa 62 a 63 MB de memória de GPU em sistemas 2D (o launcher usa menos de 5). Descobrir o que são: suspeita de blocos em uso, não guardados | medido no `fdinfo` em dois sistemas; **resolvido fora do driver:** eram as imagens do menu Ozone, 51 dos 63 MB. O menu passou a ser o rgui (11 a 12 MB) |

## Outros cores e ports

Pergunta do usuário (2026-12-28): analisar os outros cores e os ports do PortMaster mostra mais melhorias para o driver?
Nada abaixo foi medido ainda.

| ID | Console | De quem | O que medir | Por quê |
|---|---|---|---|---|
| G14 | os dois | ports | Um port leve e um pesado: motivos de cada envio (`PAN_MESA_DEBUG=perf`), blocos ligados e desligados por segundo, CPU da thread de desenho | Os ports usam OpenGL de formas que nenhum emulador daqui usa (motores prontos, OpenGL antigo traduzido). Eles carregam **outra cópia do driver**, a da base glibc: sem a tarefa 1.5, nenhum patch chega a eles |
| G15 | R36S, Vulkan | ports | O G12 num port em Vulkan | Já houve um port em Vulkan provado aqui, então o PPSSPP pode não ser o único que ganha com o G12 |
| G16 | os dois | cores 2D | A chegada da imagem do jogo à GPU: tempo da troca de textura por quadro, nos dois drivers | Os cores que desenham na CPU passam todos por ela, a cada quadro. Um ganho pequeno (L1, L2, G13) valeria para quase todos os sistemas, em bateria mais que em velocidade |

## Descartadas

- O G1 no GA36. O `lima` já guarda os blocos ligados à memória (`lima_bo.c`).

## Requisitos pedidos pelas sessões

- **PSP:** medir cada correção com o contorno do PPSSPP desligado e ligado, porque ele esconde o ganho. 0004 e 0008 ligam pelo driver ser o PanVK; 0006, pelo nome da GPU.
- **PSP:** no mundo aberto do R36S o limite é a CPU do emulador (GPU 30,7% ocupada); um driver melhor não deve mudar essa cena.
- **N64:** imagem e som iguais com o driver novo, nos dois consoles.
- **Regra do Panfrost sobre código feito com IA:** lembrada pelo PSP; o usuário aprovou os patches sabendo dela, só no Lume e sem envio (spec da change).

## Pedidos às sessões

| Sessão | Pedido em | Resposta |
|---|---|---|
| Saturn (coordenadora) | 2026-12-28 | G1 a G4 |
| N64 | 2026-12-28 | respondida: G1, G3 (libgallium 22,7 e 31% em duas cenas, sem ponto quente, 132 e 373 desenhos por imagem), G4 e G10 |
| PSP | 2026-12-28 | respondida: G5 a G8 e G12 |
| SNES | 2026-12-28 | nada: o core desenha na CPU, sem perda medida. Os 54 a 55 quadros mostrados no GA36 são o ritmo do painel dele (55,7 Hz, P-93) |
