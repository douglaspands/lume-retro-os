# Design

## Contexto

O motivo está na proposta. O estado de hoje, que molda a solução:

- **Imagem musl (Alpine 3.24):** o manifesto da imagem traz `sdl2 2.32.10-r0` (o SDL2 original), `sdl2_ttf`, `sdl2_image`, `sdl2_mixer` e `sdl2_gfx`. O índice do Alpine 3.24 também tem:
  - `sdl3` 3.4.10 e `sdl3_ttf` 3.2.2;
  - `sdl2-compat` 2.32.68, que depende de `so:libSDL3.so.0` e fornece `so:libSDL2-2.0.so.0`;
  - `gcompat` 1.1.0, que depende de `libucontext` e `libobstack` e fornece `libc6-compat`, o carregador `ld-linux-<arch>` e a `libgcompat.so.0`.

  Não há `sdl3_image` nem `sdl3_mixer`. O `love` 11.5 depende de `so:libSDL2-2.0.so.0`. O `rootfs/slots.toml` põe `sdl2` e `sdl2_*` no slot `runtime`.
- **Quem usa o SDL na imagem:**
  - `lume-launcher` (crate Rust `sdl2` 0.37, `depends="sdl2"`);
  - `love`;
  - `ppsspp-standalone` 1.20.4 (`USE_SYSTEM_LIBSDL2`, patch `0001-sdl-opaque-alpha-before-swap`);
  - `mupen64plus-standalone-test`;
  - o app do PortMaster (PySDL2).

  O RetroArch é compilado sem SDL e não muda.
- **Ports glibc hoje** (`psp-n64-portmaster` D0, D4 e D5; spec `glibc-ports`):
  - o `port-run` reconhece um binário glibc pelo carregador dele e o abre pelo `lume-glibc`, um ajudante privilegiado de comportamento fixo;
  - o `lume-glibc` monta o slot `glibc` do `SLOTS` em `/opt/lume-glibc`, liga o carregador e o `ld.so.cache` da base em `/lib` e `/etc`, monta os runtimes `.squashfs` pedidos (Godot `frt` etc.), volta ao usuário `game` e faz `exec`;
  - a base é Debian 12 por snapshot, só com bibliotecas: `libc6`, `libstdc++6`, `libasound2`, `libudev1`, `libdrm2`, `libexpat1`, `zlib1g`, `libzstd1`, `libbz2-1.0`, `libgomp1`, `libglib2.0-0` e `libvulkan1` no arm64, mais o SDL2 2.32.10 e a Mesa compilados por nós (`src/lume_tool/glibc_base.py`).
- **Contagem de quadros:** o patch de kernel 0036 soma em `drm-page-flips` cada `drmModePageFlip` aceito e cada commit atômico real que pede `DRM_MODE_PAGE_FLIP_EVENT`. Desde a tarefa 1.4 (D4, hipótese 1), soma também todo commit atômico real e aceito que põe um framebuffer novo num plano primário, uma vez por commit (o que pede o evento e troca o framebuffer conta uma vez só). Quem lê a soma:
  - o `lume-powerctl` (modo auto, pelos arquivos DRM abertos pelo jogo);
  - o HUD do `lume-run`;
  - o `bench_collect`, o `ppsspp_bench` e o `tuning`.

  Com o PPSSPP 2.0 (SDL3 3.4 próprio), a leitura deu `pacing=0 sync=0` (`overclock-and-factory-settings` 4.4). A causa não foi investigada.
- **Ajustes por variável de ambiente que o Lume usa:** `SDL_VIDEODRIVER`, `SDL_RENDER_DRIVER`, `SDL_RENDER_SCALE_QUALITY`, `SDL_NO_SIGNAL_HANDLERS`, `SDL_GAMECONTROLLERCONFIG`, `SDL_GAMECONTROLLERCONFIG_FILE` e `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS` (runners, `port-run`, `control.txt`, `lume-ui`).

## Objetivos e não objetivos

**Objetivos:**
- Uma versão de SDL3 e uma de `sdl2-compat` no sistema inteiro, com cada passo reversível por build.
- A medida do estado de hoje (imagem SDL2 e ports pelo glibc nativo) feita **antes** de qualquer troca, para os A/B terem base.
- Uma prova clara entre o `gcompat` e o glibc nativo. Ela foi feita no GA36, e a decisão do usuário fechou o assunto: os jogos ficam sempre no glibc (D6).
- Uma avaliação completa, por app, da escada de SDL do D10, e o A/B da base glibc no SDL3.

**Não objetivos:**
- Portar código de terceiros para a API do SDL3: patches do PPSSPP 1.20.4, do LÖVE ou dos ports. O `gptokeyb` é cliente do `lume-input` e não usa SDL. O nosso `lume-ui` é a exceção (D1).
- Adotar o PPSSPP 2.0 sem a regra do D10. A decisão de 2026-12-16 da `overclock-and-factory-settings` (o GA36 fica no 1.20.4, porque o 2.0 foi ~11% mais lento) vale até a escada medir de novo; a regra da tolerância continua.
- Trocar os `sdl2_ttf`, `sdl2_image`, `sdl2_mixer` e `sdl2_gfx`. Eles continuam, sobre o compat.

## Decisões

### D1. SDL3 nativo onde o upstream já o tem; senão, o `sdl2-compat` (revisada pelo usuário em 2026-12-17)

- **Primeiro o SDL3 nativo:** um app usa a versão SDL3 do próprio upstream, quando existe (o PPSSPP 2.0, por exemplo). O degrau só vale se passar pela regra do D10.
- **Sem compatibilidade, o `sdl2-compat`:** o app continua compilado para a API do SDL2, e a `libSDL2-2.0.so.0` é o `sdl2-compat`. É o caso do LÖVE 11, do PySDL2 do PortMaster e dos ports compilados para SDL2.
- **O `lume-ui` é portado** para o SDL3 nativo, pelo crate `sdl3` (pedido do usuário, 2026-12-17). Ele é o único código nosso que usa o SDL; o `lume-run`, o `lume-menu` e o `lume-index` não usam. Com o porte, o `lume-launcher` deixa de depender do `sdl2-compat`.

Portar código de terceiros continua fora: o compat cobre quem não tem versão SDL3 no upstream.

**Decisão do usuário, 2026-12-17, depois do inventário da 2.7:** não forçar o SDL3 nos apps e emuladores já escolhidos. O que só aceita SDL2 fica no `sdl2-compat`. O PPSSPP continua no 1.20.4, e o 2.0 não entra só por ser SDL3. Com isso, o único SDL3 nativo novo é o do `lume-ui`, e a 2.8 e a 2.9 não se aplicam.

### D2. Uma versão só, a do Alpine

A imagem usa o `sdl3` 3.4.10 e o `sdl2-compat` 2.32.68 do Alpine 3.24. Pelo `gcompat`, os ports usam essas mesmas bibliotecas. Se alguma base glibc continuar (D8), ela compila as mesmas duas versões, de tarballs com SHA512 fixo, e um teste de unidade as compara com as do índice do Alpine em cache.

### D3. O SDL2 original fica fora pela lista e pelo teste

O `rootfs/packages.txt` lista o `sdl2-compat` e o `sdl3`, e o `slots.toml` os põe no slot `runtime` no lugar do `sdl2`. Assim o `apk` não escolhe o provedor de `so:libSDL2-2.0.so.0` sozinho. O build confere o manifesto e falha se aparecer o pacote `sdl2`.

### D4. Contagem de quadros: investigação antes de qualquer troca

Primeiro nó do grafo. No aparelho, medir o `drm-page-flips` de um app SDL3 (o PPSSPP 2.0 de teste), acompanhar com `strace -e ioctl` as chamadas de flip e ver quais arquivos o `lume-powerctl` acha. As hipóteses, em ordem:

1. **O KMSDRM do SDL3 faz commits atômicos sem `DRM_MODE_PAGE_FLIP_EVENT`.** O patch 0036 passa a contar todo commit atômico real que troca o framebuffer de um plano primário. O conserto fica no kernel e vale para qualquer cliente.
2. **O SDL3 abre o DRM num arquivo ou processo que o `lume-powerctl` não acha.** O conserto vai na busca de clientes dele.
3. **O zero veio do jeito de rodar o `ppsspp-next`** (`/run/ppsspp-builds/`, outro cgroup). Nada a consertar, só o registro.

Entre o kernel e um patch no SDL3, a preferência é o kernel. Um patch no SDL3 obrigaria a manter um SDL3 nosso no musl, em vez do pacote do Alpine.

### D5. Ajustes por variável de ambiente

Para cada variável da lista do Contexto, conferir no código se o `sdl2-compat` 2.32.68 traduz o nome do ambiente para o do SDL3. Onde não traduz, o runner ou o `port-run` exporta também o nome do SDL3. Os dois nomes juntos não conflitam. O `SDL_RENDER_SCALE_QUALITY` não existe no SDL3. Se o compat não o traduzir, o efeito (o filtro do render) é conferido na imagem.

**Resultado da conferência (tarefa 2.3, 2026-12-17).** Código lido nas tags `release-2.32.68` do `sdl2-compat` (`src/sdl2_compat.c`) e `release-3.4.10` do SDL (`include/SDL3/SDL_hints.h`, `src/SDL_hints.c` e os arquivos citados). Quem define cada variável no Lume:

- `SDL_VIDEODRIVER`: runners (`env=` do `lume-run`);
- `SDL_RENDER_DRIVER`, `SDL_RENDER_SCALE_QUALITY` e `SDL_NO_SIGNAL_HANDLERS`: `lume-ui` (`sdl2::hint::set`). Depois do porte (2.10), o `lume-ui` define só o `SDL_RENDER_DRIVER` e o `SDL_NO_SIGNAL_HANDLERS`, e o filtro linear vai em cada textura (`set_scale_mode`), porque o SDL3 não tem a dica `SDL_RENDER_SCALE_QUALITY`;
- `SDL_GAMECONTROLLERCONFIG` e `SDL_GAMECONTROLLERCONFIG_FILE`: `port-run`, `control.txt`, `pm_launch.txt` e `ppsspp-run`;
- `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS`: `ppsspp-run`.

| Variável | Tradução |
|---|---|
| `SDL_VIDEODRIVER` | **Compat:** está em `renamed_hints` → `SDL_VIDEO_DRIVER` (`sdl2_compat.c:670`), copiada no ambiente na partida (`:911-916`) e no `SDL_SetHint`/`SDL_GetHint` (`:682-692`, `:755`, `:771`). **SDL3** também lê o nome antigo se o novo faltar (`SDL_hints.c:96-97`). |
| `SDL_RENDER_DRIVER` | **SDL3 lê o mesmo nome:** `SDL_HINT_RENDER_DRIVER "SDL_RENDER_DRIVER"` (`SDL_hints.h:3289`), lido ao criar o renderer em `SDL_render.c:1108` (e no framebuffer da janela em `SDL_video.c:330`). |
| `SDL_RENDER_SCALE_QUALITY` | **Compat:** o próprio compat lê a dica pelo nome antigo (`SDL3_GetHint("SDL_RENDER_SCALE_QUALITY")`, `sdl2_compat.c:6648`) e aplica o filtro em cada textura criada (`:6673`, `:6684`). `nearest`/`linear`/`best` ou número: o `"1"` do `lume-ui` vira `SDL_SCALEMODE_LINEAR` (`SDL_surface.h:90-91`), o mesmo efeito do SDL2. O efeito na imagem continua conferido na 2.5. |
| `SDL_NO_SIGNAL_HANDLERS` | **SDL3 lê o mesmo nome:** `SDL_hints.h:2975`, lido em `SDL_quit.c:150`. |
| `SDL_GAMECONTROLLERCONFIG` | **SDL3 lê o mesmo nome:** `SDL_hints.h:907`, lido em `SDL_gamepad.c:2937`. |
| `SDL_GAMECONTROLLERCONFIG_FILE` | **SDL3 lê o mesmo nome:** `SDL_hints.h:923`, lido em `SDL_gamepad.c:2974`. |
| `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS` | **SDL3 lê o mesmo nome:** `SDL_hints.h:1246`, lido em `SDL_joystick.c:861`. |

Fora da lista, só em testes: o `SDL_VIDEO_DOUBLE_BUFFER` (runner de teste `tests/device/tuning/love-runner.toml`) tem o mesmo nome no SDL3 (`SDL_hints.h:3706`, lido no KMSDRM em `SDL_kmsdrmvideo.c:2098`), e o `SDL_AUDIODRIVER` (fixture do `test_tuning.py`) é traduzido pelo compat para `SDL_AUDIO_DRIVER` (`sdl2_compat.c:658`) e lido pelo SDL3 como fallback (`SDL_hints.c:98-99`).

- **Nenhuma variável precisa do nome do SDL3 exportado por nós.** Os runners, o `port-run` e o `control.txt` não mudam.
- No SDL3, como no SDL2, a variável de ambiente vence a dica posta pelo app com prioridade normal (`SDL_hints.c:264-275`), então o `SDL_RENDER_DRIVER` do ambiente continua valendo sobre o padrão do `lume-ui`.
- O `test_ports_control.py` falha se um script do Lume ou o `lume-ui` passar a definir uma variável `SDL_` fora desta tabela, para que ela seja conferida do mesmo jeito.

### D6. Prova final: musl, `gcompat` e glibc nativo (decisões do usuário, 2026-12-17)

> **Fechada pelo usuário em 2026-12-17: "para games é para sempre usar o glibc".** No GA36, o port 1 abriu pelo nativo (55,1 quadros/s, 63,9% de CPU). Pelo `gcompat` 1.1.0 ele não abriu: `Error relocating Apotris.armhf: fcntl64: symbol not found`, o único símbolo ausente que o musl listou. O usuário aceitou a perda. Os ports e jogos glibc ficam na base glibc nativa nos dois consoles, e a escada de C (musl, `gcompat`, glibc) deixa de existir. A D7 não se aplica. A D8 vale para os dois consoles. O desvio de teste da 3.1 sai (5.4). O texto abaixo fica como registro da prova.

A comparação é dos sistemas que poderiam ficar contra o que existe hoje. A escada de C do D10 vai do musl ao glibc nativo:

| | musl (M) | `gcompat` (B) | Nativo (A) |
|---|---|---|---|
| Binário | compilado por nós do fonte do port (3.4), fora da imagem | o original do port | o original do port |
| Carregador | o do musl da imagem | carregador do musl com a `libgcompat` | glibc 2.36 da base Debian |
| SDL | o da imagem: SDL3 nativo, se o port tiver versão SDL3 no upstream, ou o `sdl2-compat` | SDL3 3.4.10 da imagem, pelo `sdl2-compat` | SDL2 2.32.10 da base |
| Mesa, ALSA, `libstdc++` | os da imagem | os da imagem | os da base |
| Imagem | a mesma, já no SDL3 (depois da 2.4) | a mesma | a mesma |

O degrau M só existe para o port com fonte aberto. O binário musl é posto no lugar do original só durante a medida, e o original volta no fim.

- **Como medir sem trocar a imagem:**
  - uma receita de desenvolvimento põe o `gcompat`, o `libucontext` e o `libobstack` do Alpine 3.24 da arquitetura do console em `/run/lume-gcompat/`, conferidos por SHA256;
  - um desvio de teste, ligado só pelo arquivo `/run/lume/port-glibc-gcompat` (dono root, some no reboot), faz o binário glibc abrir pelo `gcompat`, com o mesmo ambiente;
  - sem o arquivo, nada muda.

  O lugar do desvio é decidido na 3.1. O preferido é o `lume-glibc`, que já cria o namespace e já liga o carregador em `/lib`: ali basta ligar o carregador do `gcompat` em vez do da base, sem montar o slot. O desvio só vale com o arquivo de dono root, e um teste confere que sem ele o caminho é o de hoje.
- **Ordem:** A, B, M, A, B, M sem reboot, ligando e desligando o desvio e trocando o binário, com o clock fixo (`bench1200`).
- **Medidas, por port e sem nome de jogo:**
  - se abre ou não, e com que erro (`events.log`, log do port);
  - fps médio e pior janela (`drm-page-flips`, depois da D4);
  - CPU do processo;
  - RSS e memória livre;
  - tempo do `port-run` até o primeiro flip;
  - botões, imagem e som, conferidos pelo usuário.
- **Ports de prova:** os que já abrem (Apotris, Starcatcher com o runtime `frt` e GZDoom em GL, e também em Vulkan no R36S), mais os que o usuário escolher.
- **Decisão por console e por port, pela regra do D10.** Entre o `gcompat` e o nativo, no empate fica o `gcompat`. O `gcompat` perde se algum port que abre pelo nativo não abrir, ou se uma medida passar da tolerância (D9).
- **Riscos conhecidos do `gcompat`:**
  - no armhf do GA36, o musl armv7 usa `time_t` de 64 bits e os binários glibc armhf antigos usam 32, então estruturas como `stat` e `timespec` podem não casar;
  - bibliotecas glibc que o port traz na pasta (como a `libfluidsynth` do GZDoom) passam a carregar a GLib e a `libbz2` do musl;
  - símbolos GNU que a `libgcompat` não cobre.

  Tudo isso aparece como "não abre" ou como medida pior, e decide naquele console.

### D7. Troca para o `gcompat` nos consoles em que ele não perder

> **Não se aplica** (D6, decisão do usuário de 2026-12-17). Fica como registro do desenho considerado.

O desenho final depende do que a prova mostrar, e a 4.1 o fecha antes do código. O ponto de partida:

- **Imagem:** o `gcompat`, mais as bibliotecas musl que a base Debian supria e a imagem ainda não tem (`libbz2`, `libgomp`, `glib` e outras que a prova pedir), entram no slot `runtime`. Com o `gcompat`, o `/lib/ld-linux-<arch>` passa a existir na imagem.
- **`port-run`:** o binário glibc sem runtime abre direto, pelo carregador do `gcompat`, sem o `lume-glibc`. As variáveis que apontam para `/opt/lume-glibc` (EGL e ICD do Vulkan) passam a apontar para os da imagem.
- **`lume-glibc`:** fica só com o papel que ainda precisa de root, montar os runtimes `.squashfs` do PortMaster num namespace. Não monta mais a base nem liga carregador. Se só um console adotar o `gcompat`, o modo da base continua para o outro.
- **Slots:** o slot `glibc` sai do console que adotou o `gcompat`, e o `glibc_base.py` deixa de gerar a base dele.
- **Spec `glibc-ports`:** o delta é escrito na 4.1:
  - o requisito "Port glibc nunca carrega biblioteca musl" passa a valer só para a base nativa;
  - o requisito "Biblioteca ausente vira evento" passa a ler a mensagem do carregador do musl (`Error loading shared library`).
- **Port que ganhou no musl:** a 4.1 decide como ele é entregue. As opções são um pacote nosso, o binário instalado na pasta do port ou um runner. O port que fica no `gcompat` ou no nativo segue o desenho acima.
- **Volta:** `git revert` dos commits da troca e um novo build. O slot `glibc` é refeito pelo `glibc_base.py`, que continua no repositório enquanto um console o usar.

### D8. Base glibc no SDL3, nos dois consoles

Com a D6 fechada, a base glibc fica nos dois consoles e passa ao SDL3, como o resto do sistema ("migrar para o SDL3", decisão do usuário).

**Debian 13 na base (decisão do usuário, 2026-12-17).** A base sai do Debian 12 (bookworm, glibc 2.36) para o Debian 13 (trixie, glibc 2.41), seguindo a diretriz do projeto: leve, quase rolling, com as bibliotecas estáveis mais novas, tendo o Fedora como referência.
- **Por que não o glibc mais novo (2.44, de 2026-07-25):** o Fedora o tem, mas deixou o armhf. Um `glibc-lume` compilado por nós obrigaria a manter a base inteira (`libstdc++`, ALSA, udev, `libdrm` e as outras) e as correções de segurança do glibc, sem ganho para os ports, que vêm compilados para glibc antigos.
- **O que continua sendo o mais novo:** a Mesa e o SDL3, compilados por nós sobre a base.
- **Snapshot:** o primeiro depois do 13.8 (2026-11-21).
- **Risco no armhf (GA36):** o Debian 13 fez a transição do `time_t` de 64 bits no armhf (pacotes `*t64`, como `libasound2t64`). Um port armhf antigo que passa `time_t` a uma dessas bibliotecas pode quebrar. A 5.3 confere o port de prova no GA36. Se quebrar, a decisão volta ao usuário: manter uma cópia sem t64, ou o bookworm só no armhf.

- O `SDL2_OPTIONS` vira `SDL3_OPTIONS`, com o mesmo desenho: KMSDRM, GLES, ALSA e udev por `dlopen`, Vulkan só no arm64, sem X11, Wayland, Pulse, PipeWire, D-Bus ou IBus. Os nomes das opções são conferidos no `CMakeLists.txt` do 3.4.10, porque o CMake ignora opção desconhecida sem erro.
- O `sdl2-compat` é compilado contra os headers do SDL3 e carrega a `libSDL3.so.0` por `dlopen`. O `test_lume_glibc.sh` confere que ela está no `ld.so.cache` da base.
- A/B só do slot `glibc`, por `push`, na ordem A, B, A, B, porque o `lume-glibc` aceita apenas o slot do manifesto. No empate, fica o SDL3.

### D9. Tolerância e empates

Empates (decisões do usuário, 2026-12-17):
- `gcompat` contra o glibc nativo: no empate, fica o `gcompat`;
- SDL3 contra SDL2, na imagem e numa base que continue: no empate, fica o SDL3.

"Empate" quer dizer os mesmos ports abrindo e todas as medidas dentro da tolerância. Tolerância aprovada pelo usuário em 2026-12-17:

| Medida | Tolerância |
|---|---|
| fps | até 3% abaixo |
| tempo até o launcher aparecer | até 100 ms a mais |
| memória livre num jogo | até 10 MB a menos |
| tempo até o primeiro quadro de um port | até 200 ms a mais |

Tudo medido com o clock fixo, para o controlador de energia não mexer no resultado.

### D10. As escadas e a avaliação completa (pedido do usuário, 2026-12-17)

Cada app é avaliado degrau por degrau na escada de **SDL**: o SDL3 nativo (o upstream tem versão SDL3, ou o nosso `lume-ui` portado), depois o `sdl2-compat`. A escada de **C** dos ports (musl, `gcompat`, glibc) foi retirada pela D6: os ports ficam no glibc nativo, e o SDL deles é o da base (D8).

**Regra de escolha:**
- vale o primeiro degrau que abre e fica dentro da tolerância do D9 contra o melhor degrau medido;
- um degrau que não abre fica como "sem compatibilidade", com a causa anotada (símbolo, `time_t`, biblioteca, API);
- os empates do D9 continuam.

**A tabela completa** (6.1) traz, por console e por app, mais a base glibc SDL2 × SDL3, cada degrau com:
- se abre;
- fps;
- CPU;
- memória;
- primeiro quadro;
- a conferência do usuário;
- o degrau escolhido.

Tudo sem nome de jogo. A 2.7 faz o inventário dos apps: quem tem versão SDL3 no upstream, a versão e a licença.

#### Inventário (2.7)

Conferido em 2026-12-17 nas fontes primárias do upstream (tags, páginas de releases, `CMakeLists.txt` das tags e do `main`, pedidos de mudança abertos) e no índice do Alpine 3.24. "Estável" quer dizer uma release publicada com tag, não um branch de desenvolvimento nem um PR em rascunho.

| App | Versão no Lume hoje | SDL3 estável no upstream | Licença | Fonte | Consequência para a 2.8 |
|---|---|---|---|---|---|
| LÖVE | 11.5 (pacote `love` 11.5-r1 do Alpine 3.24, no slot `runtime`; roda no `sdl2-compat`) | **Nenhuma.** A última release e a última tag são a 11.5 (2023-12-03, SDL2). O `main` já exige o SDL3 (`find_package(SDL3 3.1.3 REQUIRED CONFIG)`) e é o LÖVE 12 em desenvolvimento, sem tag nem release. O Alpine 3.24 e o edge têm só o 11.5-r1 | zlib | https://github.com/love2d/love/releases, https://github.com/love2d/love/tags, https://github.com/love2d/love/blob/main/CMakeLists.txt, https://pkgs.alpinelinux.org/packages?name=love*&branch=v3.24 | **Fica no `sdl2-compat`.** Sem pacote de teste: compilar um branch de desenvolvimento do LÖVE fica fora da regra de "versão estável". Se o usuário quiser medir o LÖVE 12 mesmo assim, é um pedido à parte, e o resultado não escolhe degrau |
| PPSSPP standalone | 1.20.4 (`aports/ppsspp-standalone`, SDL2 por cima do `sdl2-compat`) | **Sim: a 2.0**, release de 2026-12-09, e a **2.0.1**, de 2026-12-16 (a mais nova). O `CMakeLists.txt` das duas só procura `SDL3` e `SDL3_ttf`, não há opção de SDL2. A 1.20.4 (2026-05-16) é a última série SDL2. O Alpine 3.24 tem só o `ppsspp` 1.19.3-r2 (SDL2) | GPL-2.0 ou posterior (README: "GPL 2.0 (and later)") | https://github.com/hrydgard/ppsspp/releases, https://raw.githubusercontent.com/hrydgard/ppsspp/v2.0.1/CMakeLists.txt, https://raw.githubusercontent.com/hrydgard/ppsspp/v2.0/CMakeLists.txt | **Pacote de teste já existe** (`ppsspp-standalone-next`, 2.0, `sdl3-dev` e `sdl3_ttf-dev` do Alpine). A 2.8 só o atualiza para a 2.0.1 e tira do comentário a frase "since the image has SDL2 only" (a imagem já tem o SDL3). O GA36 continua no 1.20.4, pela decisão do usuário de 2026-12-16 (o 2.0 foi cerca de 11% mais lento), a menos que a regra do D10 meça o contrário na 2.9 |
| mupen64plus standalone | Fora da imagem: só o pacote de teste `mupen64plus-standalone-test` (commits fixados de 2026-12-16: `core` eb40331, de 2026-12-07; `ui-console`, `audio-sdl`, `input-sdl`, `rsp-hle`, `rice`, `glide64mk2`, `GLideN64`, `gles2n64`), compilado contra o `sdl2-compat-dev`. A imagem usa os cores do RetroArch (`parallel_n64`, `mupen64plus_next`), que não usam o SDL | **Nenhuma.** A última release é a 2.6.0 (2024-07-15, SDL2). O SDL3 existe só no PR #1117 do `mupen64plus-core` ("Add support for SDL3"), aberto como rascunho desde 2025-01-22, com a lista de pendências ainda aberta (joystick no `eventloop.c`, o `input-sdl`) e PRs irmãos no `audio-sdl` (#52) e no `ui-console` (#94). Não há `mupen64plus` no Alpine 3.24 | GPL-2.0 (o core diz "General Public License version 2"; o APKBUILD declara `GPL-2.0-or-later`, a conferir se for ao pacote final) | https://github.com/mupen64plus/mupen64plus-core/releases, https://github.com/mupen64plus/mupen64plus-core/pull/1117, https://github.com/mupen64plus/mupen64plus-core/blob/eb403312af/LICENSES | **Fica no `sdl2-compat`.** Sem pacote de teste SDL3: o único caminho é o PR em rascunho, fora da regra de versão estável. O degrau SDL3 do N64 standalone fica "sem versão estável" na tabela da 6.1 |
| App do PortMaster | Não vem na imagem: o usuário copia a pasta `PortMaster/` da release do PortMaster para `ROMS/roms/ports/`. A imagem dá só o `python3` e o SDL2 do sistema (`PYSDL2_DLL_PATH=/usr/lib`) mais `sdl2_ttf`, `sdl2_image`, `sdl2_mixer` e `sdl2_gfx`. A pasta traz o PySDL2 0.9.17 em `exlibs/sdl2` (binding do SDL 2.26, por `ctypes`) | **Nenhuma.** O `PortMaster-GUI` (última release 2026.12.16-1557) usa o PySDL2 nas bibliotecas `pugwash`; o PySDL2 0.9.17 (2024-12-30) é a última release e não tem versão SDL3. Não há pedido sobre SDL3 no repositório do PortMaster | MIT (`PortMaster-GUI`); PySDL2: domínio público (CC0), com a zlib como alternativa | https://github.com/PortsMaster/PortMaster-GUI/releases, https://github.com/PortsMaster/PortMaster-GUI/tree/main/PortMaster/exlibs, https://github.com/py-sdl/py-sdl2/releases | **Fica no `sdl2-compat`.** Não é compilado por nós, então não há pacote de teste: o app roda por `ctypes` na `libSDL2-2.0.so.0` do `sdl2-compat`. A 2.9 só repete a abertura do app e os botões nos dois consoles |

Resumo da escada: dos quatro apps, **só o PPSSPP** tem uma versão SDL3 estável no upstream. Os outros três ficam no degrau `sdl2-compat` por falta de versão SDL3 estável, e isso conta como "sem compatibilidade nativa", não como falha do degrau. A 2.8 se reduz a atualizar o `ppsspp-standalone-next` (2.0 para 2.0.1) e conferir que ele compila contra o `sdl3` da imagem; a 2.9 mede o PPSSPP nos dois degraus. O LÖVE 12 e o `mupen64plus` em SDL3 são reavaliados quando saírem em release, e uma nova checagem de versão pode refazer esta tabela. O `lume-ui` (nosso) é o outro app no degrau SDL3 nativo, pela 2.10. Pontos a confirmar: a licença do PPSSPP e do `mupen64plus-core` foi lida do README e do arquivo `LICENSES` das fontes, e o texto "ou posterior" do `mupen64plus` vem só do APKBUILD; a API de buscas do GitHub não indexa o código do `mupen64plus-core`, então a ausência do SDL3 nele vem da lista de PRs e das tags.

### D11. Sobre nas Configurações (P-92, pedido do usuário, 2026-12-17)

**Movida para a `launcher-adjustments` em 2026-12-18** (decisão do usuário: "o Sobre vai ficar no launcher"): lá ela é a D13, com o grupo 17 de tarefas e o requisito na spec `game-launcher`. O texto abaixo fica como registro.

O pedido é mostrar a versão e as bibliotecas do sistema a quem quiser explorá-lo. Ele entra nesta change porque mostra justamente o que ela muda (SDL3, `sdl2-compat`, a base Debian 13), e porque a 2.10 já mexe no `lume-ui`.
- **Lugar:** um item "Sobre" (en "About", es "Acerca de") nas Configurações, ao lado de "Sistema". O Sistema continua com os dados ao vivo do aparelho; o Sobre traz o que muda só com um build. A posição exata sai do protótipo (7.1).
- **Conteúdo, nesta ordem:**
  - o sistema: o nome, a versão (`/etc/os-release`), o build e a data (`/boot/VERSION`);
  - o console e o kernel (a versão do `uname`);
  - as bibliotecas principais, com a versão: SDL3, `sdl2-compat`, Mesa, RetroArch e a base dos jogos (Debian e glibc);
  - "Todos os pacotes": uma lista rolável com o nome e a versão de cada pacote instalado.
- **De onde vêm os dados:** lidos ao abrir a tela, nunca no boot (P-58):
  - os pacotes, do banco do `apk` (`/lib/apk/db/installed`), lido e analisado só nessa hora;
  - a base glibc, de um arquivo de versão que o build deixa ao lado do slot. Hoje a base só é montada dentro do namespace de um port, então a 7.2 decide onde esse arquivo fica, sem montar a base para ler.
- **Custo:** nenhum processo novo e nenhuma leitura fora da tela. A lista de pacotes só existe na memória enquanto a tela está aberta.
- **Textos:** en, pt e es. Os nomes e as versões dos pacotes ficam como estão, sem tradução.
- **Fora:** o changelog (P-90).

## Decisões finais (6.1, registradas em 2026-12-18)

| | GA36 | R36S |
|---|---|---|
| **Imagem** | SDL3 com o `sdl2-compat` (2.5, 2026-12-17: quadros iguais no PPSSPP em OpenGL, conferência do usuário normal no launcher, no LÖVE, no PPSSPP e no app do PortMaster) | SDL3 com o `sdl2-compat` (2.6, 2026-12-17/18: 59,0 quadros/s no PSP nos dois backends, igual ao SDL2; o controlador lê os quadros do SDL3) |
| **Launcher** | SDL3 nativo (2.11, 2026-12-17: mediana de 25,52 s até o launcher, contra 25,92 s no SDL2; usuário: "aparentemente está igual") | SDL3 nativo (2.11, 2026-12-18: mediana de 25,17 s contra 24,69 s, empate; usuário, jogando: "está funcionando tudo ok") |
| **Base glibc dos ports** | Debian 13 com SDL3 (5.3, 2026-12-17: o primeiro quadro passou da tolerância, e o usuário aceitou o atraso "para ter algo mais novo") | Debian 13 com SDL3 (5.3, 2026-12-18: ganha ou empata nos ports de prova; usuário, jogando: "está funcionando tudo ok") |

Nenhum lado voltou ao SDL2. As tabelas com os números estão no `docs/tuning/ga36.md` e no `docs/tuning/r36s.md`.

**Tabela do D10, por app e por port** (sem nome de jogo; os números estão nas tabelas de `docs/tuning/`):

| App ou port | Degrau escolhido | Por quê |
|---|---|---|
| `lume-ui` (launcher) | SDL3 nativo | o porte (2.10) recuperou a abertura que o compat tinha perdido no GA36 |
| LÖVE 11.5 | `sdl2-compat` | sem release SDL3 estável no upstream (o LÖVE 12 está em desenvolvimento) |
| PPSSPP 1.20.4 | `sdl2-compat` | decisão do usuário (2026-12-17): não forçar o SDL3 nos apps escolhidos; o 2.0 SDL3 foi ~11% mais lento no GA36 |
| `mupen64plus` standalone | `sdl2-compat` (fora da imagem) | o SDL3 só existe num PR em rascunho |
| App do PortMaster | `sdl2-compat` | o PySDL2 não tem versão SDL3 |
| Ports glibc (port 1, runtime `frt`) | base glibc nativa com SDL3 | jogos sempre no glibc (usuário, 2026-12-17); o `gcompat` não abriu o port 1 (`fcntl64`) |
| GZDoom | — | saiu do cartão nos dois consoles (pedido do usuário, 2026-12-17) |

**Continuação:** o SDL3, o `sdl2-compat` e a base glibc passam às versões do Alpine 3.25 na `distro-upgrade` (3.2 de lá). O "Sobre" (D11) foi para a `launcher-adjustments`.

## Riscos / Trade-offs

- [O conserto da contagem exige patch de kernel] → segue o fluxo dos patches numerados, com o kernel refeito na fila de builds. O patch 0036 continua contando os clientes antigos.
- [O `apk` escolhe o `sdl2` original por dependência de algum pacote] → listas explícitas e conferência do manifesto (D3).
- [O launcher abre mais devagar no boot] → medido no A/B da imagem. Se perder, a imagem volta ao SDL2.
- [GUID e CRC do controle mudam no SDL3, e a `gamecontrollerdb` dos ports deixa de casar] → a linha do Lume com CRC 0 casa com qualquer nome, e a prova de botões é feita nos dois consoles.
- [O desvio de teste do `gcompat` fica ligado por engano] → depende de um arquivo de dono root em `/run`, que some no reboot, e um teste confere o caminho sem ele.
- [O `gcompat` ganha num console e perde no outro] → a D7 mantém o modo da base no `lume-glibc` para o outro, e cada console tem os seus slots.
- [Ports com runtime (`frt`) pelo `gcompat`] → o runtime é glibc e é montado pelo `lume-glibc` reduzido. O Starcatcher está nos ports de prova para cobrir isso.
- [Memória: o PPSSPP 2.0 deixou 40 a 60 MB a menos livres] → a medida de memória separa o SDL3 do PPSSPP, porque o 1.20.4 roda no compat.

## Plano de migração

1. Medir o estado de hoje: imagem SDL2 e ports pelo glibc nativo.
2. Investigar a contagem de quadros (D4) e consertar, se for preciso.
3. Imagem musl com o compat e o SDL3, e A/B dela nos dois consoles.
4. Prova final (D6), sobre a imagem do passo 3.
5. Por console: troca para o `gcompat` (D7) ou base glibc no SDL3 (D8).
6. Registro das decisões. Cada lado volta pelo `git revert` dos commits dele e um novo build.

