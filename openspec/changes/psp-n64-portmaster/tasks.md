# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor e o vigia
`cache/tmp/tempwatch.py 300 85`), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Outras changes ativas no branch `feature/launcher-adjustments`: `launcher-adjustments` (pausada
pelo usuário em 2026-12-02; nenhum nó dela roda junto).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | — | — | AG | opus | 1 |
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | — | — | AG | opus | 1 |
| 2.3 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | opus | 1 |
| 3.2 | — | — | AG | opus | 1 |
| 3.3 | — | — | AG | opus | 1 |
| 2.4 | 1.1 | — | AG | opus | 2 |
| 2.5 | 2.1 | — | AG | opus | 2 |
| 3.4 | 3.2, 3.3 | — | AG | opus | 2 |
| 1.3 | 1.1, 1.2 (aprovada) | USUARIO | AG | opus | 3 |
| 2.6 | 2.1, 2.2, 2.3, 2.4, 2.5 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 |
| 3.5 | 3.1, 3.2, 3.3, 3.4, 2.6 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 4.1 | 2.6, 3.5 | GA36, CPU | PR | — | 5 |
| 4.2 | 4.1, 1.3 | GA36, USUARIO | PR | — | 6 |
| 4.3 | 4.1, 1.3 | R36S, USUARIO | PR | — | 6 |

Modelos aprovados pelo usuário em 2026-12-02: todos os nós AG em opus ("opus aprovado"), com subagentes em paralelo por onda. A onda 1 (1.1, 1.2, 2.1, 2.2, 2.3, 3.1, 3.2, 3.3) está liberada; as ondas seguintes ainda são mostradas antes de começar, como manda a regra.

```
catálogo   1.1 ──┬── 2.4 ─────────────┐
                 └──────────── 1.3 ──┐ │
protótipo  1.2 ── (aprovação) ── 1.3 │ │
cores      2.1 ── 2.5 ───────────────┼─┤
           2.2 ──────────────────────┼─┤
           2.3 ──────────────────────┼─┴─ 2.6 (build) ──┐
glibc      3.1 ──────────────────────┼──────────────────┤
           3.2 ──┬── 3.4 ────────────┼──────────────────┴─ 3.5 (base + prova qemu) ── 4.1 (GA36) ── 4.2 / 4.3
           3.3 ──┘                   └──────────────────────────────────────────────────────────┘
caminho crítico: 3.3 → 3.4 → 3.5 → 4.1 → 4.2
```

**Ondas:** 1 = 1.1, 1.2, 2.1, 2.2, 2.3, 3.1, 3.2, 3.3 (oito subagentes em paralelo, cada um na
sua worktree `out/worktrees/<nó>`); 2 = 2.4, 2.5, 3.4; 3 = 2.6 (build) e 1.3 (só depois da
aprovação do protótipo); 4 = 3.5 (build); 5 = 4.1; 6 = 4.2 e 4.3. Merges um por vez, cada um
seguido da suíte de unidade e das suítes de shell.

**Janelas de aparelho:** 4.1 (GA36 no cabo, sem o usuário: build, push, provas automáticas por
`lume dev`); J1 = 4.2 (GA36 com o usuário: julgar N64 e PSP experimentais e o Apotris); J2 = 4.3
(R36S com o usuário: medições oficiais de N64 e PSP, Apotris e Starcatcher).

## 1. Catálogo e marca de experimental

- [x] 1.1 Congelar o campo `experimental_archs` do catálogo (D2): lista opcional de `armv7`, `aarch64`, `x86_64` por sistema em `systems.json` (o schema continua 3 se o campo for opcional; senão sobe para 4 com migração), validado em `src/lume_tool/catalog.py` (arquitetura desconhecida é erro), lido por `lume-core::catalog` (`System::experimental_on(arch)`), documentado em `docs/CATALOG.md`. Verificação: `tests/unit/test_catalog.py` (aceita, recusa arquitetura inválida) e teste do `lume-core` (leitura por arquitetura).
- [ ] 1.2 Protótipo da marca de experimental (`docs/lume-launcher/prototipo/`): no item do Dock e no cabeçalho da lista de jogos do sistema, no GA36 (parâmetro de URL para o console), nos três idiomas ("Experimental"), seguindo o estilo único de cabeçalho e o tema; régua a 640x480 numa seção nova de `docs/lume-launcher/design-das-telas.md`. Verificação: o usuário aprova no navegador (anotar a data).
- [ ] 1.3 `lume-ui`: a marca como aprovada na 1.2, lida do catálogo pela arquitetura do console; textos en/pt/es. Verificação: testes do `lume-ui` (marca no GA36, sem marca no R36S, régua igual à tabela da 1.2); J1.

## 2. Cores de PSP e N64

- [x] 2.1 `aports/libretro-ppsspp`: subir para a tag estável mais nova que compila com o `ffmpeg6` do Alpine, `arch="armv7 aarch64 x86_64"` (`-marm` no armv7), assets (fontes e `flash0`) instalados em `/usr/share/lume/bios-seed/PPSSPP/`; par `libretro-ppsspp-lume` com as flags da CPU (P-114); `.opt` de fábrica em `lume-retroarch-cfg` (1x, frameskip automático, `skip buffer effects`, `lazy texture caching`, spline/bezier baixa). Verificação: `tests/unit/test_aports.py` (arch, flags, sha512, `.opt` válido).
- [x] 2.2 `aports/libretro-mupen64plus-next` e `-lume`: GLideN64; aarch64 com `FORCE_GLES3=1` e dynarec aarch64, armv7 com `FORCE_GLES=1`, dynarec ARM e `-marm`, x86_64 GLES; `.opt` de fábrica (320x240, RSP HLE, threaded renderer, framebuffer desligado). Verificação: `test_aports.py` (flags por arquitetura, sha512, `.opt`).
- [x] 2.3 `aports/libretro-parallel-n64` e `-lume`: renderizador GLES2 (`gln64`/`glide64`), sem ParaLLEl-RDP, dynarec por arquitetura e `-marm` no armv7; `.opt` de fábrica. Verificação: `test_aports.py`.
- [ ] 2.4 Sistemas `n64` e `psp` no catálogo (depende da 1.1): nomes, pastas, extensões (`z64 n64 v64 zip`; `iso cso pbp chd`), cores e alternativo, `screen_aspect` `4:3` no N64, `experimental_archs: ["armv7"]` nos dois; pastas novas no initramfs/boot (`make_folders` pelo catálogo), `LEIA-ME.txt` (en/pt/es), `rootfs/packages.txt`, a classe `heavy` conferida no `ga36.conf`, `tests/cores/load_cores.sh` e `tests/playlists/test_playlists.sh` com os dois sistemas. Verificação: `test_catalog.py`, `test_playlists.sh`, `test_same_cores_on_both_consoles_for_now`.
- [ ] 2.5 Semear os assets do PPSSPP (depende da 2.1): copiar de `/usr/share/lume/bios-seed/PPSSPP/` para `ROMS/bios/PPSSPP/` só o que falta, sem sobrescrever, pelo mecanismo de semeadura de fábrica que já existe. Verificação: teste do shell com uma pasta falsa (cria, não sobrescreve, idempotente).
- [ ] 2.6 Build dos cores nas duas arquiteturas (`lume build --console ga36` e `--console r36s` dos aports das 2.1 a 2.4; RetroArch não muda), com o vigia de temperatura; `tests/cores/load_cores.sh` carrega cada `.so` novo; medir o slot `runtime` contra o teto de 448 MiB (se passar, os cores novos vão para slots `core-*`, P-80). Verificação: builds sem erro, `load_cores.sh` passando, tamanhos anotados aqui.

## 3. Ambiente glibc dos ports (forma 2, D0)

- [ ] 3.1 Construtor da base (`src/lume_tool/glibc_base.py`, D4): `mmdebstrap` do Debian 12 por snapshot numa data fixa, só bibliotecas (`libc6`, `libstdc++6`, `libsdl2-2.0-0`, `libasound2`, `libdrm2`, `libglvnd`), o Mesa compilado na versão do `aports/mesa` só com `lima` (armhf) ou `panfrost` (arm64) e `kmsro`, sem LLVM; `ld.so.cache` gerado para as pastas da base montada em `/opt/lume-glibc`; `VERSION` com a glibc; manifesto de pacotes; squashfs reproduzível (`-mkfs-time 0 -all-time 0`, zstd). Verificação: testes de unidade do construtor (lista de pacotes, sem `libLLVM`, sem shell/Python, `VERSION`, comandos montados) sem rodar o build.
- [x] 3.2 Slot opcional `glibc` (D5): o manifesto `SLOTS` ganha o slot sem montagem no boot, o build o empacota por console (armhf no GA36, aarch64 no R36S), teto de 128 MiB fora dos 448 MiB, o `lume push` o envia como os outros, o init o ignora; `docs/` do formato dos slots. Verificação: testes do `lume_tool` (manifesto, teto, push), `tests/initramfs/test_storage.sh` (o init não monta o slot).
- [ ] 3.3 `lume-glibc` (D6): C estático setuid root no aport `lume-glibc`; `run <pasta do port> -- <comando>`: confere a pasta sob `/storage/roms/ports/`, `unshare(CLONE_NEWNS)` privado, monta o slot (loop, somente leitura) em `/opt/lume-glibc`, liga o carregador em `/lib/ld-linux-*`, o `ld.so.cache` em `/etc/ld.so.cache` e as pastas da base em `/lib/<triplet>` e `/usr/lib/<triplet>`, larga os privilégios para `game` (`setgroups`, `setgid`, `setuid`, `NO_NEW_PRIVS`) e faz `exec`; `runtime <nome>`: monta um runtime da lista fixa só dentro de um namespace aberto por ele; recusas registradas. Verificação: testes no PC com `unshare -rm` (montagens, recusas, queda de privilégios, nada vaza para fora) e `-Wall -Wextra` sem aviso.
- [ ] 3.4 `port-run` e a pasta de controle (depende das 3.2 e 3.3): decisão automática pelo carregador do binário; glibc com a arquitetura certa e o slot presente abre por `lume-glibc run`; sem base ou arquitetura errada, o aviso (textos en/pt/es) e a volta ao launcher; `funcs.txt` troca o `$ESUDO mount` dos runtimes pela chamada `lume-glibc runtime`; `device_info.txt` gerado com `CFW_GLIBC` da `VERSION` da base. Verificação: testes do shell do `port-run` com binários falsos (glibc aarch64/armhf, musl, script) e ajudante falso.
- [ ] 3.5 Build das bases armhf e arm64 (CPU, vigia de temperatura) e do conjunto de slots; prova sem o console: num container Alpine armv7 e aarch64 por qemu-user, com o slot montado como o ajudante monta, o binário do Apotris resolve todas as bibliotecas na base (`LD_TRACE_LOADED_OBJECTS=1`) e o `bash` musl do mesmo namespace roda; tamanhos medidos contra a meta (~25 a 45 MiB) e o teto. Verificação: saída da prova e tamanhos anotados aqui.

## 4. Provas no aparelho

- [ ] 4.1 GA36 no cabo, sem o usuário: build e `lume push`; provas automáticas por `lume dev`: os cores novos carregam no RetroArch do console, jogos de PSP e de N64 do conjunto de teste privado do usuário (copiados para o cartão e apagados das capturas, sem nome nem caminho em nenhum registro) abrem e o FPS vai para as métricas, o Apotris abre pela base armhf (captura de tela sem nome de jogo do usuário), Fn+Start encerra cada um, nenhuma montagem da base sobra depois e o boot não mudou de tempo. Verificação: eventos e capturas anotados aqui.
- [ ] 4.2 J1 no GA36 com o usuário: julgar N64 e PSP como experimentais (5 minutos por jogo do conjunto de teste, CPU, temperatura e `slow` pelas métricas) e o Apotris; decidir se os dois sistemas ficam, saem ou ficam só com alguns jogos; a marca da 1.3 no aparelho. Verificação: decisão do usuário anotada.
- [ ] 4.3 J2 no R36S com o usuário: as mesmas medições como alvo oficial, o Apotris pela base aarch64 e o Starcatcher com o runtime Godot; adotar ou não os pares `_lume` pela medição. Verificação: medições e decisões anotadas.

## Workflow follow-up

- Mover a P-18, a P-56 e a parte da P-88 para "Concluídas" no `docs/PENDENCIAS.md` com o nome da change, ao arquivar.
- Arquivar a change depois das janelas J1 e J2.
