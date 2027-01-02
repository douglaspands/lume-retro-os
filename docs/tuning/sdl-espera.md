# A espera por eventos do SDL no KMSDRM

Estudo de 2026-12-31, só no código (SDL 3.4.20, sdl2-compat 2.32.74, PPSSPP 1.20.4, LÖVE 11.5) e nos programas das duas imagens guardadas da tarefa 1.4 de `emulator-code-tuning`. Este estudo não mediu nada; as medidas são da sessão do PSP.

**O defeito:** um programa pede ao SDL para dormir até chegar um evento (`SDL_WaitEvent`, `SDL_WaitEventTimeout`). No KMSDRM o SDL não sabe esperar: acorda a cada 1 ms, procura eventos e dorme de novo.

## Quem cai nela

| Programa | Usa a espera? | Efeito |
|---|---|---|
| PPSSPP com Vulkan (PSP no R36S) | sim, o jogo todo | a thread principal gasta 8,5% a 11% de um núcleo (`r36s.md`) |
| PPSSPP com OpenGL (PSP no GA36) | não | a thread principal desenha |
| Launcher (`lume-ui`) | não, desde 2026-11-14 | espera nos descritores de entrada (`lume/lume-ui/src/input.rs`, `run_keys`) |
| `lume-menu`, `lume-input` | não | não usam o SDL para isso |
| LÖVE | só se o jogo chamar `love.event.wait` | o laço padrão só confere e segue; os jogos não foram conferidos um a um |
| Saturn (`yabasanshiro`) | não | só confere eventos |
| Ports glibc | alguns citam a função no binário | falta ver no código se a usam durante o jogo |

**Conclusão: hoje o único caso confirmado durante o jogo é o PSP no R36S.** Um patch no SDL não se paga só por ele: o SDL da imagem é o pacote do Alpine, sem mudança nossa, e passaria a ser compilado e mantido por nós nas duas arquiteturas. A base glibc dos ports já aceita patch (`rootfs/glibc/patches/sdl3/`), mas não serve ao PPSSPP.

## Recomendação

1. Medir no R36S com a biblioteca de teste da sessão do PSP: 1 ms, 2 ms, 4 ms e espera por evento.
2. Se 4 ms ganhar quase tudo, patch pequeno no PPSSPP.
3. Se a espera por evento ganhar claramente mais, ela também cabe no PPSSPP: os descritores que o SDL abriu estão em `/proc/self/fd` (ideia da sessão do PSP). Limite de 100 ms para o que não passa por eles: controle novo, controle lido por libusb, soltura do botão Home em toque de menos de 250 ms, vibração.
4. Patch no SDL, com o desenho abaixo, só se aparecer outro programa com o defeito.

## Desenho do patch no SDL, se for preciso

O SDL já tem o encaixe: um driver de vídeo pode oferecer `WaitEventTimeout` e `SendWakeupEvent`. O KMSDRM não oferece nenhum dos dois.

- **Esperar:** `ppoll` nos descritores do teclado e do mouse (`SDL_evdev.c`), dos controles abertos (`SDL_sysjoystick.c`, com a trava dos controles), do aviso de aparelho novo do udev e de um `eventfd`.
- **Acordar:** `SendWakeupEvent` escreve no `eventfd`. O SDL já o chama quando outra thread põe um evento na fila ou pede algo à thread principal.
- **O intervalo de 1 ms com controle aberto** (`SDL_events_get_polling_interval`) precisa sair, senão nada muda. Ele fica só quando um controle aberto não tem descritor na lista, como os lidos por HIDAPI.
- **Vibração:** o SDL desliga e renova a vibração dentro dessa procura. Com vibração ativa, o limite da espera é a próxima hora marcada.
- **Nunca pior que hoje:** pelo menos 1 ms entre dois acordares. Um descritor que ninguém lê faria o `ppoll` voltar sem parar.
- **Risco:** todo programa em SDL passa por ali; um botão perdido ou atrasado apareceria em todos. Desfazer é voltar ao pacote do Alpine.
- **Prova:** botão com hora do kernel contra hora de chegada, controle USB ligado e tirado com o jogo aberto, vibração, e velocidade e imagem em PSP, LÖVE, um port e o launcher, nos dois consoles.
