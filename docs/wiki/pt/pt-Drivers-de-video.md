# Drivers de vídeo: o mínimo para um console novo

O driver de vídeo é o programa que entrega os desenhos dos jogos à GPU. O Lume parte do Mesa e soma patches próprios, a série **`lume-gpu`** (`aports/mesa/`). Esta página lista o que um console novo precisa ter para ficar **pelo menos** no nível do GA36 e do R36S, e como conferir cada item.

- **Os dois drivers de hoje:** `lima` no GA36 (Mali-400, OpenGL ES 2) e `panfrost` no R36S (Mali-G31, OpenGL ES 3.1). O R36S também tem Vulkan, pelo PanVK.
- **(M)** quer dizer medido no console; **(L)**, só lido no código. Cada número vale para o console em que foi medido. **Em outra GPU, nenhum ganho é prometido: é preciso medir.**
- **Geral** é o que qualquer console precisa; **desta GPU** é o que só se mostrou útil naquele hardware.
- As medidas completas estão em `docs/tuning/ga36.md` e `docs/tuning/r36s.md`.

## As mecânicas

### Velocidade do driver

| Mecânica | Por que importa | GA36 (`lima`) | R36S (`panfrost`) | Como conferir num driver novo |
|---|---|---|---|---|
| **OpenGL em uma segunda thread** (geral). O emulador só anota os desenhos, e outro núcleo conversa com o driver | Sem ela, um núcleo faz tudo e os outros sobram. N64 pesado: 76 → 98% no GA36 e 87 → 98% no R36S (M). No R36S, 98% é o teto: a tela mostra 59 quadros por segundo e o jogo pede 60 | Patch `0005`, ligado de fábrica só no N64 (`parallel_n64`) | Patch `0006`, ligado de fábrica também só no N64 | O driver precisa declarar `map_unsynchronized_thread_safe`, e só pode fazer isso depois de revisto o mapeamento de memória. Passa com: thread `:gl0` no processo, `glthread_race` e `glshare_race` sem célula errada, detector de corrida sem aviso no driver e imagem idêntica |
| **Memória guardada continua mapeada** (geral). O driver reaproveita blocos sem pedir de novo ao kernel | Sem isso, o R36S mapeava blocos de novo 535 vezes por segundo no Saturn. Com a correção: Saturn 60 → 78%, N64 67 → 74% (M) | Já é assim no Mesa (L) | Patch `0003`, de fábrica | `tests/device/drm_calls.py`: poucas chamadas para mapear e soltar blocos com o jogo já em andamento |
| **Teto da memória guardada** (geral) | Sem teto, o driver pode segurar RAM que o jogo precisa (L) | Sem teto próprio; sobram cerca de 300 MB de RAM com um jogo aberto (M) | 32 MB; o Saturn usa de 3 a 18 MB (M) | `tests/device/gpu_memory.py` e `driver_soak.py`: a memória para de crescer |
| **Achar um bloco sem percorrer a lista** (desta GPU; conferir nas outras) | A busca pesava com muitos blocos. N64 pesado: 72,4 → 76,0% (M) | Patch `0004`, de fábrica | Sem patch: essa busca não apareceu como problema | `driver_ab.py --profile`: nenhuma busca em lista entre as funções mais caras |

### Tela e ritmo dos quadros

| Mecânica | Por que importa | GA36 | R36S | Como conferir num driver novo |
|---|---|---|---|---|
| **O Vulkan acha a tela** (geral, se houver Vulkan). Em muitos chips, a tela e a GPU são dispositivos separados | Sem isso, um programa Vulkan em tela cheia não abre | Não se aplica: não há Vulkan | Patch `0001`, de fábrica | O PPSSPP abre com o Vulkan |
| **O Vulkan mantém as cores da tela** (geral, se houver Vulkan) | O Mesa zera a gama e a cor ao assumir a tela, e o jogo perde o ajuste do jogador | Não se aplica | Patch `0002`, de fábrica | Mudar a cor nas Configurações e abrir um jogo em Vulkan: o ajuste continua |
| **Jogo atrasado não espera a tela** (geral). É do RetroArch, não do driver | A espera tira mais tempo de quem já está lento. Cena pesada no R36S: 75 → 90% (M) | Patch `0036` do RetroArch, de fábrica | O mesmo | `driver_ab.py` numa cena abaixo de 100%; um jogo na velocidade certa mantém o ritmo |
| **No SDL, quem espera a tela é a CPU, não a GPU** (geral, para jogo limitado pela GPU) | No modo padrão do SDL, a GPU espera a troca de quadro antes de começar o próximo. Saturn: 86 → 100% com `SDL_KMSDRM_ATOMIC=0` (M) | Não medido: o Saturn usa um core do RetroArch, sem SDL | Ligado só no Saturn; falta medir num port pesado | Medir com e sem a variável, num jogo limitado pela GPU |
| **Quadro 2D escrito direto na memória da GPU** (desta GPU) | Evita uma cópia por quadro. Mega Drive: clock médio de 970 → 918 MHz (M) | De fábrica desde 2026-12-30. Saturn, cena pesada: 82 → 90% da velocidade, junto com a imagem repetida que não é reenviada (M) | De fábrica (`LUME_FRAME_DMABUF=1`) | `tuning_ab.py` com um plano como o `frame-upload-r36s` |

### O que o SDL precisa do driver

| Precisa | Por que importa | Como conferir |
|---|---|---|
| Tela pelo KMS/DRM, com GBM e EGL (geral) | O console não tem servidor de janelas: sem isso, nem o launcher abre | O launcher aparece e abre um jogo |
| Os nomes `libEGL.so.1` e `libGLESv2.so.2` (geral) | Alguns programas pedem o nome sem número, que o Alpine não traz; o Lume informa o certo por variável (`SDL_VIDEO_EGL_DRIVER`, `SDL_VIDEO_GL_DRIVER`) | O programa abre sem erro de biblioteca |
| Os mesmos patches na base glibc dos ports (geral) | Os ports usam outra cópia do driver, que não recebe os patches sozinha | Lista de patches igual à de `aports/mesa`, e um port aberto no console |

### Shaders

| Mecânica | Por que importa | GA36 e R36S | Como conferir num driver novo |
|---|---|---|---|
| **Cache guardado no cartão**, com cópia na RAM durante o jogo (geral) | Sem ele, os jogos compilam tudo de novo a cada vez que o console liga. N64 no GA36: 50% mais trabalho de desenho concluído nos primeiros 10 s; o tempo até o primeiro quadro não mudou (M) | De fábrica nos dois, até 16 MB | `tests/device/shader_cache_ttff.py`; na segunda abertura do jogo, o arquivo do cache não cresce |
| **Compilar antes de jogar** | Evitaria pausas na primeira partida | **Recusada nos dois:** sem ganho (M). No `panfrost`, parte dos shaders só nasce na hora do desenho | `lume gpu precompile`; só entra se a primeira partida melhorar |

### Clock e o que o kernel informa

| Mecânica | Por que importa | GA36 | R36S | Como conferir num driver novo |
|---|---|---|---|---|
| **O clock não muda com a GPU desligada** (desta GPU; testar em toda placa) | No R36S, mudar o clock com a GPU dormindo fez falhar 36 de 36 religadas, e o kernel caía (M) | Não testado | Patch de kernel `0038` | `tests/device/gpu_wake.py`. **Cuidado: num kernel com o defeito, este teste derruba o console.** Só com alguém por perto e nenhum jogo aberto |
| **Sem piso de clock na GPU** (decisão do projeto) | No R36S, um piso de 480 MHz travou a GPU duas vezes (M). Ela chega ao máximo sozinha | Sem piso | Sem piso; teto de 480 MHz, ou 520 com overclock | 30 minutos de um jogo pesado sem travar |
| **Uso da GPU e memória por programa** (geral) | A barra de status e as nossas medidas dependem disso | Patch de kernel `0035` | O kernel já informa | As linhas `drm-engine-*` aparecem no `fdinfo` do jogo |
| **Contagem dos quadros entregues** (geral) | Mede quadros por segundo em qualquer programa | Patch de kernel `0036` | O mesmo | `drm-page-flips` sobe durante o jogo |

## Passo a passo para um console novo

1. **Medir sem patch nenhum**, com o Mesa do Alpine estável e pelo menos quatro jogos (leve, pesado, 2D e 3D): velocidade, tempo de cada thread por quadro, memória, clock e temperatura.
2. **Gravar a base de conformidade** antes de mudar o driver. O console novo precisa entrar primeiro em `src/lume_tool/gpu_conformance.py`.

   ```sh
   uv run lume gpu conformance install --board <console>
   uv run lume gpu conformance run --board <console> --label base
   ```

3. **Conferir cada linha das tabelas** e anotar: já tem, precisa portar, ou não se aplica, com o motivo.
4. **Portar um patch por vez.** Primeiro o motivo medido, depois o patch e a comparação alternada (atual, novo, novo, atual). O driver de teste é montado por cima do instalado e sai no fim.

   ```sh
   uv run python tests/device/driver_ab.py --console <console> --tools <pasta> --watch \
     --systems n64:3 --from-frame 1500 --to-frame 2100 --runs A,B,B,A \
     --lib A=image --lib B=<driver novo> --env B:mesa_glthread=true --shots <pasta>
   ```

   As ferramentas de `--tools` ficam em `tools/gpu-driver-ab/` e são compiladas para o console.
5. **Passar por todos os portões:**
   - ganho maior que a diferença entre duas rodadas iguais, e nenhum outro jogo pior;
   - **imagem idêntica, ponto a ponto**, no mesmo quadro. Se duas rodadas do driver atual já saem diferentes, usar outro quadro ou outro jogo;
   - nenhum atraso a mais no controle (`--delay`);
   - conformidade: `uv run lume gpu conformance compare --board <console> base <novo>`, sem teste que passava e agora falha;
   - 30 minutos seguidos com cinco jogos (`tests/device/driver_soak.py`): sem travar, sem aviso do kernel, com a memória estável, o menu e os save states funcionando.
6. **Registrar** em `docs/tuning/<console>.md`, também o que foi recusado, e recompilar a base glibc dos ports com a mesma série.

> **O que ainda falta nos consoles de hoje:** no GA36, os patches `0004` e `0005` passaram pela comparação de conformidade em 2026-12-30: 17.160 testes de OpenGL ES 2.0, e nenhum piorou. 505 falham igual com e sem os patches, e o Mesa já conhece 504 deles: 458 são de somar ou subtrair na máscara de stencil gravando só parte dos bits, o que pode afetar algum jogo de PSP. No R36S, o `0003` e o `0006` passaram em 2026-12-30: 24.787 testes de OpenGL ES dos grupos que eles tocam, sem nenhuma diferença. Ficaram fora 2.764 testes de textura do GLES 3.0 (filtro, repetição e unidades), por tempo, e 64 de buffers enormes, que não cabem na memória do console. O Vulkan do R36S só tem a base, com um teste a cada cem.

## O que não deu certo

Para ninguém repetir sem um motivo novo:

| Ideia | Onde | Resultado |
|---|---|---|
| Declarar a segunda thread segura sem mudar o driver | `panfrost`, no PC | 24 avisos do detector de corrida: o mapeamento precisa mudar junto |
| Trocar uma textura ocupada por outra, sem esperar a GPU | GA36 | Sem ganho: a espera não apareceu nos jogos medidos |
| Perguntar menos ao kernel se um bloco está livre | GA36 | Sem ganho: quase toda a espera é por trabalho que a GPU ainda não acabou |
| Tirar o emulador do núcleo 0 | R36S | Sem ganho |
| Funções de memória em NEON no lugar das da musl | GA36 | Algumas bem mais rápidas isoladas; nenhum ganho nos jogos |
| Juntar vários desenhos em um | GA36, PSP | Não foi feito: só 2,6% dos desenhos seguidos chegam sem mudança |
| Juntar a saída de vértices de vários desenhos | GA36, PSP | Não foi feito: só compensaria com uns 600 desenhos por quadro ou mais (estimativa) |
| N64 em Vulkan (parallel-RDP) | R36S | 368 falhas da GPU e 9,6 quadros por segundo |
| Desligar a compressão de imagem da GPU (AFBC) no quadro 2D | R36S | Pior que o quadro escrito direto |

## Regra dos patches

Os patches `lume-gpu` escritos por IA levam `Generated-by: LLM` e ficam **só no Lume**. Os autores do Panfrost pedem que não haja código de IA nessa parte do Mesa: nunca enviar ao projeto original.

**Toda melhoria nova de driver que entrar no Lume ganha a sua linha nesta página, no mesmo commit.**

Voltar para [Desenvolvimento](pt-Desenvolvimento).
