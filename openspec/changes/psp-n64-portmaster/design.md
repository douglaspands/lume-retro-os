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
- PSP e N64 abrindo pelo launcher nos dois consoles, com opções de fábrica leves e a marca de
  experimental no GA36.
- Ports glibc do PortMaster abrindo pelo `port-run`, isolados, como `game`, com Fn+Start.
- Tudo construído e testado sem o console; a janela de aparelho só mede e decide.

**Non-Goals:**
- Emuladores standalone, Vulkan/ParaLLEl-RDP, RetroArch glibc, o app do PortMaster baixando
  ports pela rede (fica com o Wi-Fi da `launcher-adjustments`), a imagem `vm` com a base glibc,
  perfis de energia do R36S (P-108).

## Decisions

### D1. Cores libretro, um aport por core e o par `_lume`
`ppsspp` (atualizado para a tag estável mais nova do upstream que compila com o `ffmpeg6` do
Alpine), `mupen64plus_next` e `parallel_n64`, cada um com o par `_lume` (flags da CPU, P-114),
medido contra o upstream antes de virar padrão. Por arquitetura: aarch64 com GLES3 e o dynarec
aarch64 (`FORCE_GLES3=1`/`WITH_DYNAREC=aarch64` no mupen; `USING_GLES2=ON` no PPSSPP, que escolhe
GLES3 em tempo de execução); armv7 com GLES2 e `-marm` (o dynarec ARM recusa Thumb, como no
`pcsx_rearmed` e no `picodrive`). *Alternativa:* standalone (PPSSPPSDL, mupen64plus SA): exige
SDL2 com KMSDRM fora do RetroArch e perde slots, atalhos Fn e a medição pelo `GET_STATUS`; fica
como reserva medida, fora desta change.

### D2. Marca de experimental no catálogo
Campo opcional `experimental_archs` (lista de `armv7`, `aarch64`, `x86_64`) em cada sistema do
`systems.json`, validado pelo `lume_tool/catalog.py` (arquitetura desconhecida é erro) e lido pelo
`lume-core::catalog`. A regra "mesmos cores nos três alvos" e o `core_by_arch` ficam como estão:
a marca só informa. O `lume-ui` desenha a marca no Dock e no cabeçalho da lista (protótipo e régua
antes do código, regra do projeto). *Alternativa:* `boards` tirando o sistema do GA36: rejeitada
pela decisão do usuário (GA36 experimental, não ausente).

### D3. Opções de fábrica e assets do PPSSPP
As opções de fábrica de cada core vão em `lume-retroarch-cfg` (arquivos `.opt` de fábrica, como
o `gpSP.opt` da 15.1). Os assets do PPSSPP (fontes, `flash0`) vêm no pacote em
`/usr/share/lume/bios-seed/PPSSPP/` e são copiados para `ROMS/bios/PPSSPP/` pela semeadura de
fábrica que já existe, só o que falta, sem sobrescrever (o exFAT não tem links).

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
bibliotecas** (sem shell, Python nem `coreutils`, D0): `libc6`, `libstdc++6`, `libsdl2-2.0-0`
(KMSDRM), `libasound2`, `libdrm2`, `libgles2`/`libegl1` pela `libglvnd`, e o **Mesa compilado por
nós** na mesma versão do `aports/mesa`, só com `lima`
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
namespace, e só os binários glibc usam a base. Subcomando `lume-glibc runtime <nome>`: monta um
runtime do PortMaster (`$controlfolder/libs/<nome>.squashfs`, nomes numa lista fixa) dentro do
namespace já criado, só se o processo estiver num namespace aberto pelo próprio ajudante; o
`funcs.txt` do Lume troca o `$ESUDO mount` dos scripts por essa chamada. *Alternativa:* `chroot`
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
- Launcher: testes do `lume-ui` para a marca; régua sobre o protótipo aprovado.

## Risks / Trade-offs

- [Ajudante setuid root é superfície de ataque] → comportamento fixo, argumentos validados
  contra caminhos absolutos fixos, sem variáveis de ambiente lidas antes de largar o root,
  `NO_NEW_PRIVS`, testes das recusas; revisão de código antes do merge.
- [Base maior que o previsto] → medir no primeiro build (meta ~25 a 45 MiB por arquitetura,
  teto do slot 128 MiB); a lista de pacotes fica no manifesto para revisão.
- [Port que precisa de programa glibc (Python, shell glibc) ou de caminho que os ligamentos do
  Debian não cobrem] → o `port-run` mostra o aviso; se forem muitos nos ports medidos, a reserva
  de D0 (container) entra numa change seguinte.
- [N64 e PSP lentos no GA36 (Mali-400, GLES2)] → marca de experimental e a medição na J1
  decidem se ficam; o R36S é o alvo oficial.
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
