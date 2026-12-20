# Design

## Context

Motivação em `proposal.md`. Estado atual que molda o desenho:

- Os cores são aports libretro (musl) no slot `runtime` (`rootfs/slots.toml`); o RetroArch é
  compilado com `--enable-opengles --enable-egl --enable-kms` e sem Vulkan, SDL2 e X11. O
  `aports/libretro-ppsspp` (1.18.1, GLES2, `ffmpeg6`, `-marm` no armv7) existe com `arch=""`.
- Slots medidos no build `20261202-011525` (GA36): `base` 28,9 MiB, `runtime` 294,4 MiB, `lume`
  3,2 MiB, com teto de 448 MiB por console (spec `system-image`). O manifesto `SLOTS` já lista
  slots que o init não monta (os `core-*`).
- Ports: `port-run` (`lume-games`) abre `roms/ports/*.sh`; um port glibc sai com o código 3 e o
  aviso do LÖVE (`ports/notice`). A pasta de controle do PortMaster (`control.txt`,
  `device_info.txt` com `CFW_GLIBC=0.0.0`, `funcs.txt`, a persona do controle da P-133) já existe
  em `/usr/share/lume/ports/control`.
- Kernels (P-56, item 4): `NAMESPACES`, `BLK_DEV_LOOP`, `OVERLAY_FS`, `SQUASHFS` (zlib e zstd)
  nos dois; `USER_NS` e `FUSE_FS` só no R36S. Os jogos rodam como `game`, num cgroup por jogo.
- O console não está disponível nesta fase: código e testes no PC (podman com qemu-user para
  armv7 e aarch64); as medições ficam para as janelas J1/J2.

## Goals / Non-Goals

**Goals:**
- PSP e N64 abrindo pelo launcher nos dois consoles, com opções de fábrica de desempenho máximo.
- Ports glibc do PortMaster abrindo pelo `port-run`, isolados, como `game`, com Fn+Start.
- Tudo construído e testado sem o console; a janela de aparelho só mede e decide.

**Non-Goals:**
- Emuladores standalone além do PPSSPP (D9), Vulkan/ParaLLEl-RDP, RetroArch glibc, o app do PortMaster baixando
  ports pela rede (fica com o Wi-Fi da `launcher-adjustments`), a imagem `vm` com a base glibc,
  perfis de energia do R36S (P-108).

## Decisions

### D1. Cores libretro do N64: só o build `_lume`, Glide64 (decisões do usuário, 2026-12-02)
O PSP também começou num core libretro (`ppsspp` 1.20.4 com o FFmpeg 3.0.2 do tarball,
estático, tarefa 2.7) e saiu dele pela D9. O N64: `parallel_n64` com o renderizador
**Glide64** (GLES2, sem ParaLLEl-RDP; precisão `medium`, shader compartilhado). O Rice era a
escolha inicial, mas a medição no GA36 mostrou o contrário do esperado: a CPU é o gargalo e o Rice
do `parallel_n64` é o que mais a gasta (~53 fps e áudio falhando num jogo em que o Glide64 e o
glN64 ficam em 60 fps), além de materiais errados (o usuário viu o Mario "metalizado"). **Um core
de N64 por console** (decisão do usuário, 2026-12-02, pelo `core_by_arch` do catálogo): o
`mupen64plus_next` (GLideN64) é visualmente melhor, mas no GA36 ficou em ~15 fps com a GPU
(Mali-400) no máximo; o GA36 fica com o `parallel_n64` + Glide64 e o R36S (Mali-G31, GLES3) leva o
`mupen64plus_next`, a medir na J2 (se não aguentar, volta ao `parallel_n64`). Os dois pacotes vão
em todas as imagens (o mesmo conjunto de pacotes nos dois consoles do cartão único). O
`mupen64plus_next` (GLideN64) saiu. A imagem leva **só o build `_lume`** de cada um, com os mesmos
argumentos de otimização dos outros cores `_lume` (as flags da CPU do `cores_lume`: `-marm
-mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard` no armv7, `-mcpu=cortex-a35` no aarch64; o
nível de otimização do Makefile do upstream, sem `-Ofast` nem LTO). O aport upstream fica só como
modelo do gerador e não entra na imagem; a comparação com o upstream da P-114 não se faz para
esses dois. Por arquitetura: o dynarec de cada uma, `-marm` no armv7 (o dynarec ARM recusa
Thumb, como no `pcsx_rearmed` e no `picodrive`). *Alternativa:* o mupen64plus standalone com
Rice, como no dArkOS: perde slots, atalhos Fn e a medição pelo `GET_STATUS`; recusado para o
N64. Para o PSP a mesma alternativa foi aceita depois, na D9.

### D9. PSP no PPSSPP standalone (decisão do usuário, 2026-12-02)
No GA36 o core libretro do PSP cai com SIGSEGV quando a thread de som do jogo começa, ou trava no
primeiro quadro de vídeo, nos dois jogos de teste; nem o FFmpeg próprio, nem o interpretador,
nem os buffer effects, nem o build upstream mudaram isso. O PPSSPPSDL da mesma versão (como o
dArkOS usa) roda os mesmos jogos, e o usuário o achou melhor. O PSP passa a ser o standalone nos
dois consoles, e o core libretro sai da imagem e do repositório.

- **Pacote `ppsspp-standalone`:** release 1.20.4, o FFmpeg 3.0.2 estático do tarball (o mesmo
  conjunto de decodificadores da 2.7), as flags da CPU do `_lume` (`-marm -mcpu=cortex-a7
  -mfpu=neon-vfpv4 -mfloat-abi=hard` no armv7, `-mcpu=cortex-a35` no aarch64), `USING_GLES2=ON`,
  `USING_EGL=OFF` (o SDL cria o contexto), sem Vulkan, SDL2 do Alpine; o binário e os `assets/`
  em `/usr/lib/ppsspp-standalone/` (sem semeadura em `bios/`). x86_64 também, para a `vm`.
- **Patch `0001-sdl-opaque-alpha-before-swap`:** o KMSDRM do SDL mostra a janela como ARGB8888,
  e o DE2 do A33 mistura o plano primário pelo alpha sobre o preto; o alpha que o PSP deixa no
  back buffer apagava a tela (preta, ou só sombras). O patch escreve alpha 1 no back buffer antes
  de cada swap, guardando e devolvendo o estado do GL.
- **Runner `ppsspp`** (`runners.d/ppsspp.toml`, `kind native`, saída por SIGTERM) chama
  `/usr/libexec/lume/ppsspp-run`, que: liga a persona arkos do `lume-input` (o controle que o
  dArkOS tem; o `gamecontrollerdb` do PPSSPP o conhece), exporta
  `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1` (sem foco de teclado no KMSDRM, o SDL descartava os
  eventos do controle), põe o memory stick na ROMS (saves e states no cartão, como os outros
  sistemas; o layout exato decidido e testado na 2.10), semeia o `ppsspp.ini` de fábrica só se
  ele faltar e faz `exec` do PPSSPPSDL em tela cheia.
- **`ppsspp.ini` de fábrica** (decisões do usuário, 2026-12-02): resolução 1x, frameskip
  automático até 2, filtro de textura `nearest`, **buffer effects ligados**, lazy texture cache,
  sem filtro anisotrópico, leituras de volta da GPU puladas, sem texturas substitutas, buffer de
  áudio extra. Medido no GA36 (CPU e GPU no máximo, contador do PPSSPP no menu de um jogo de
  teste): com os buffer effects pulados e frameskip 2 o jogo ia a 100%, mas os vídeos ficavam
  pretos (o modo sem buffers não mostra os quadros que o jogo escreve na RAM) e jogos da lista
  `RequireBufferedRendering` do `compat.ini` do PPSSPP (os GTA) ficavam pretos; com os efeitos
  ligados, 57% a 71%. O usuário escolheu os efeitos sempre ligados e sem patch de vídeo (um patch
  `0002` que desenhava os quadros da RAM no modo sem buffers chegou a ser feito e saiu). O ini é um
  só para os dois consoles (o cartão é o mesmo); o R36S mede na J2.
- **Atalhos:** valem o Fn+Start e o menu do Lume com o jogo congelado; save state pelo menu do
  próprio PPSSPP. **Fn+B abre o menu do PPSSPP** (pedido do usuário, 2026-12-02; o mesmo acorde
  do `app_menu` do RetroArch; o Fn+X continua sendo o HUD): a persona não tem teclado, então o
  `lume-input` aperta o guide do console (`pad:BTN_MODE`, pelo código da placa; a saída o troca
  pelo guide da persona, `BTN_TRIGGER_HAPPY5`, que o controle nunca aperta), que o PPSSPP liga à
  pausa (`NKCODE_HOME`); o toque de um botão só vale com a persona ligada e só para um botão que
  ela tem. O runner declara `app_menu` por uma forma
  nova de ação, a do botão do controle virtual (`pad:<BTN_*>`), aceita no validador do catálogo,
  no `lume-core` (`ActionForm`) e no `lume-input`. O L2 do console já abre o menu pelo padrão do
  PPSSPP (gatilho esquerdo).
- **Botões pela posição** (decisão do usuário, 2026-12-02): o de baixo é ×, o da direita ○, o da
  esquerda □, o de cima △, como o RetroArch faz no PSP; o pacote troca a linha da persona no
  `gamecontrollerdb.txt` do PPSSPP (a do PortMaster é pelos rótulos).
- **Limite do GA36** (medido em 2026-12-02 num jogo pesado de teste): na ação a emulação ocupa um
  núcleo inteiro a 1200 MHz (CPU), e o skinning na GPU piorou (7 contra 9 fps); o R36S é o alvo
  dos jogos pesados. Vulkan no R36S: nós 2.14 e 2.15 (pedido do usuário, 2026-12-02; o
  `mesa-vulkan-panfrost` e o `vulkan-loader`, o PPSSPP com os dois backends, trocados pelo menu
  dele; desde a 3.1 da `lume-gpu`, o `mesa-vulkan-panfrost` vem do Mesa do projeto, o
  `aports/mesa`, com o patch `lume-gpu-0001` que entrega ao PanVK o dispositivo KMS da tela).
- **Energia:** a classe `heavy` continua pelo sistema `psp` (o launcher manda `game psp …`).
- *Custo:* sem `GET_STATUS` do RetroArch, a medição de FPS vem do `lume-powerctl` (flips do KMS).

### D2. Sem marca de experimental (decisão do usuário, 2026-12-02)
N64 e PSP entram no catálogo iguais aos outros sistemas, nos dois consoles, sem campo nem marca
de experimental na tela. Os dois ficam no GA36 mesmo com desempenho baixo (decisão do
usuário, 2026-12-02); a medição da J1 só ajusta as opções de fábrica. O campo
`experimental_archs` e o protótipo da marca chegaram a ser feitos (nós 1.1 e 1.2) e foram
revertidos por essa decisão.

### D3. Opções de fábrica
As opções de fábrica dos cores de N64 vão em `lume-retroarch-cfg` (arquivos `.opt` de fábrica,
como o `gpSP.opt` da 15.1), com desempenho máximo (pedido do usuário, 2026-12-02). O PSP tem o
`ppsspp.ini` de fábrica da D9; a semeadura dos assets do PPSSPP em `ROMS/bios/PPSSPP/` saiu com o
core libretro (o standalone os lê ao lado do binário).

### D0. Forma da compatibilidade: carregador no lugar, automática (decisão do usuário, 2026-12-02)
Comparadas sete formas (`gcompat`, carregador no lugar, container `chroot`, `bubblewrap`, `proot`,
recompilar cada port, trocar a base do Lume para glibc). Escolhida a do **carregador glibc no
lugar**, pelo menor custo de hardware (só bibliotecas na base: ~25 a 45 MiB por arquitetura e
~10 a 25 MiB de RAM com o port aberto, contra ~40 a 70 MiB e ~20 a 40 MiB do container) e por ser
automática pelo carregador do binário, sem opção para o usuário. O container `chroot` (forma 3)
fica como reserva medida, se os ports de prova falharem demais: a base de bibliotecas é a mesma,
só se acrescentam shell e ferramentas.

### D4. Base glibc: Debian fixado por snapshot, Mesa nosso, squashfs por arquitetura
Um construtor no `lume_tool` gera `glibc-armhf.squashfs` e `glibc-arm64.squashfs` num container
Debian 12 (glibc 2.36) por `mmdebstrap` com o `snapshot.debian.org` numa data fixa, **só com
bibliotecas** (sem shell, Python nem `coreutils`, D0): `libc6`, `libstdc++6`, `libasound2`,
`libudev1`, `libdrm2`; o **SDL2 compilado por nós** (2.32.10, só KMSDRM, GLES e ALSA, como no
dArkOS; decisão do usuário, 2026-12-02) e o **Mesa compilado por nós**, sem `libglvnd` (o
`libegl1` do Debian puxa o Mesa dele, com X11, xcb e Wayland; o nosso Mesa instala o
`libEGL.so.1` e o `libGLESv2.so.2`), na mesma versão do `aports/mesa`, só com `lima`
(armhf) ou `panfrost` (arm64) mais `kmsro`, sem LLVM (o Mesa do Debian puxa o `libLLVM`,
~100 MiB). O manifesto de pacotes e o SHA256 ficam versionados; dois builds da mesma revisão dão o
mesmo squashfs (`-mkfs-time 0 -all-time 0`). *Alternativas:* glibc do Alpine `gcompat` (não
carrega SDL2/Mesa glibc), Void/Arch ARM (sem snapshot estável), base na ROMS (some num cartão
gravado só com a imagem).

### D5. A base como slot opcional da BOOT
Cada console ganha o slot `glibc` (`<console>/slot/glibc-<hash>`, listado no `SLOTS`, enviado
pelo `lume push` como os outros), que o init **não** monta. Teto próprio de 128 MiB por console,
fora dos 448 MiB do sistema, dentro da regra dos 64 MiB livres da `BOOT` (delta em
`system-image`). Só os consoles levam a base; a `vm` não.

### D6. Entrada no ambiente: o ajudante `lume-glibc`
Binário C estático, setuid root, de comportamento fixo, chamado pelo `port-run` como `game`:
`lume-glibc run <pasta do port> -- <comando>`. Ele confere que a pasta está sob
`/storage/roms/ports/`, faz `unshare(CLONE_NEWNS)` com propagação privada, monta o slot da base
somente leitura (loop por `LOOP_CONFIGURE`) em `/opt/lume-glibc`, liga por cima o carregador glibc
em `/lib/ld-linux-armhf.so.3` ou `/lib/ld-linux-aarch64.so.1` (caminhos livres no Alpine, cujo
carregador é `ld-musl-*`) e um `/etc/ld.so.cache` gerado no build apontando para as pastas da
base, liga as pastas de bibliotecas da base também nos caminhos multiarquitetura do Debian
(`/lib/<triplet>`, `/usr/lib/<triplet>`, livres no Alpine) para binários com RPATH ou `dlopen`
por caminho completo, larga os privilégios (`setgroups`, `setgid`, `setuid` para `game`,
`PR_SET_NO_NEW_PRIVS`) e faz `exec`. Ele é filho do `lume-run`, então continua no cgroup do jogo (Fn+Start). O musl ignora o
`ld.so.cache`, então o `bash`, o `gptokeyb` e as ferramentas do Lume continuam funcionando no mesmo
namespace, e só os binários glibc usam a base. Os runtimes do PortMaster
(`<nome>.squashfs`, nomes numa lista fixa) são montados **antes** de largar o root, pelo
`lume-glibc run --runtime <nome>` que o `port-run` monta a partir do runtime declarado no
`port.json`, porque o `NO_NEW_PRIVS` impede o port de voltar a ser root (decisão do usuário,
2026-12-02); o subcomando `lume-glibc runtime <nome>`, chamado pelo `funcs.txt` do Lume no lugar
do `$ESUDO mount`, só confere que o runtime já está montado. Os arquivos de runtime vêm do
cartão (graváveis por `game`) e o kernel os lê como root: aceito por ora, com a conferência por
sha256 como pendência. *Alternativa:* `chroot`
ou `pivot_root` na base com as pastas do Lume ligadas: obriga a levar o carregador musl e as
bibliotecas das ferramentas do Lume para dentro, e os scripts do PortMaster misturam as duas;
é a forma 3 da D0, reserva medida.

### D7. `port-run` e a identificação da glibc
O `port-run` lê o carregador do binário (já faz) e, para glibc, confere a arquitetura do console
e a presença do slot; abre pelo `lume-glibc run`, ou mostra o aviso (arquitetura, base ausente).
O `device_info.txt` passa a ser gerado no início do port com `CFW_GLIBC` igual à versão da base
gravada no slot (`/opt/lume-glibc/VERSION`).

### D8. Provas sem o console
- Cores: `tests/cores/load_cores.sh` carrega cada `.so` novo nos três arches por qemu-user.
- Base: um container Alpine (armv7 e aarch64) com o slot montado e o `ld.so.cache` mostra, com
  `LD_TRACE_LOADED_OBJECTS=1`, que o binário do Apotris resolve todas as bibliotecas na base e
  que o `bash` musl do mesmo namespace continua rodando.
- Ajudante: testes no PC com `unshare -rm` (namespace de usuário do PC) para a lógica de
  montagem, as recusas e a queda de privilégios; o caminho setuid real só no aparelho.

## Risks / Trade-offs

- [Ajudante setuid root é superfície de ataque] → comportamento fixo, argumentos validados
  contra caminhos absolutos fixos, sem variáveis de ambiente lidas antes de largar o root,
  `NO_NEW_PRIVS`, testes das recusas; revisão de código antes do merge.
- [Base maior que o previsto] → medir no primeiro build (meta ~25 a 45 MiB por arquitetura,
  teto do slot 128 MiB); a lista de pacotes fica no manifesto para revisão.
- [Port que precisa de programa glibc (Python, shell glibc) ou de caminho que os ligamentos do
  Debian não cobrem] → o `port-run` mostra o aviso; se forem muitos nos ports medidos, a reserva
  de D0 (container) entra numa change seguinte.
- [N64 e PSP lentos no GA36 (Mali-400, GLES2)] → ficam assim mesmo (decisão do usuário); a
  medição na J1 ajusta as opções de fábrica; o R36S é o alvo oficial.
- [Slot `runtime` do GA36 passa de 448 MiB com os cores] → medido no build; se passar, os cores
  novos vão para slots `core-*` próprios (P-80), já previstos no manifesto.
- [Mesa nosso no Debian diverge do `aports/mesa`] → mesma versão e o mesmo conjunto de drivers,
  conferidos por teste de manifesto.

## Migration Plan

Fragmentos novos e um slot a mais: `lume build` dos aports e da base, `lume push` leva os slots;
cartões antigos ganham as pastas `n64/` e `psp/` no boot e o slot `glibc` no push. Desfazer:
`SLOTS.old` do push volta ao conjunto anterior; a base sai sem afetar o resto (o `port-run` volta
ao aviso).

## Open Questions

- Data exata do snapshot do Debian e a versão do Mesa: escolhidas no primeiro build da base
  (nó 3.1), registradas no manifesto.
- Lista final de runtimes do PortMaster aceitos pelo `lume-glibc runtime`: começa com o
  `frt_3.5.2` (Starcatcher) e cresce por medição.
