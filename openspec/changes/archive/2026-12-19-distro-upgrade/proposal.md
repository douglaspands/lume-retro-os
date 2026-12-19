# Proposta: upgrade da distro (Alpine 3.25 e kernel 7.3.9)

## Por quê

O Lume usa sempre o mais novo que seja estável, com o Fedora como referência. Hoje a base é o Alpine 3.24, e o kernel é o 6.18.62, compilado pelo projeto a partir do mainline. O Alpine 3.25 estável já saiu (lido do índice de pacotes em 2026-12-18), e o pacote `linux-lts` dele é o 7.3.9, o mesmo do Fedora 45.

O usuário pediu (2026-12-18) o upgrade numa change só, para usufruir dos avanços para jogos. As peças que mais pesam no jogo mudam no 3.25:

| Peça | Alpine 3.24 | Alpine 3.25 |
|---|---|---|
| kernel (`linux-lts`) | 6.18.68 (o Lume usa o 6.18.62) | 7.3.9 |
| Mesa | 26.1.6 | 26.3.1 |
| SDL3 / sdl2-compat | 3.4.10 / 2.32.68 | 3.4.20 / 2.32.74 |
| busybox | 1.37.0 | 1.38.0 |
| OpenRC | 0.63.2 | 0.64.3 |
| BlueZ / NetworkManager | 5.86 / 1.52.2 | 5.88 / 1.58.1 |
| Rust (para o `lume-ui` e os outros crates) | 1.96.1 | 1.100.1 |
| exfatprogs | 1.4.1 | 1.4.5 |

RetroArch (1.22.2), LÖVE (11.5) e Python (3.14.11) não mudam. O LLVM padrão do Alpine passa ao 23; o `llvm21` (21.1.8) continua no 3.25 (levantamento S-09), e a 3.1 confere qual o Mesa usa.

Também muda, e quebra o áudio por Bluetooth se nada for feito: o `bluez-alsa` 5.0.0 renomeia `bluealsa` para `bluealsad` e `bluealsa-cli` para `bluealsactl` (levantamento S-07).

## O que muda

- **Base Alpine 3.24 → 3.25** nos três sistemas (GA36, R36S e VM). Isso inclui:
  - os aports do projeto, reconstruídos contra as bibliotecas novas;
  - os cores `_lume` e os standalone (PPSSPP, mupen64plus);
  - o `lume-launcher` com o Rust novo.
- **Kernel 6.18.62 → 7.3.9**. A série de patches de `kernel/patches/` (36 patches) é refeita sobre o 7.3.9:
  - os patches que o mainline já incorporou saem;
  - os que conflitam são refeitos.

  Os device trees e a configuração dos dois consoles passam a ser os do kernel novo.
- **Mesa 26.1.6 → 26.3.1** no aport do projeto. A série é refeita sobre o 26.3.1: o patch `lume-gpu-0001` do PanVK e os que vêm do Alpine. O que o Mesa novo já traz sai.
- **SDL3 3.4.10 → 3.4.20 e sdl2-compat 2.32.68 → 2.32.74** na base glibc dos ports, que segue as versões do Alpine. O patch do cursor parado (`rootfs/glibc/patches/sdl3/0001`) é refeito sobre o 3.4.20.
- **Troca direta no branch corrente:** o 3.25 e o 7.3.9 passam a ser o padrão do branch. Só a primeira subida do kernel 7.3.9 sai como build fora do `latest` (`--experiment`, o GA36 com o cabo serial), para um `lume push` comum voltar se ele não subir; depois, o build normal vira o `latest`.
- **Prova nos dois consoles, sem A/B** (decisão do usuário, 2026-12-18: "não precisa de A/B para a atualização de distro nesse momento"):
  - **o que se confere:** boot, tela, som, botões, carga, USB, Wi-Fi/Bluetooth, suspensão, e que o PSP, o N64, os ports e o RetroArch abrem e rodam, com o usuário conferindo a imagem e o som;
  - **falha:** volta à correção (série do kernel, Mesa, aports), não à base antiga;
  - **A/B:** fica para depois, como pendência.

## Capacidades

### Novas capacidades

Nenhuma.

### Capacidades modificadas

- `device-support`: o requisito "Kernel mainline" deixa de exigir a série LTS (decisão do usuário, 2026-12-18: "não é regra ter kernel LTS"). Basta uma série estável do kernel.org, de suporte longo ou não. A troca de série só acontece por uma change, com o kernel novo provado nos dois consoles.
- `system-image`: requisito novo sobre a versão da base Alpine. Ela é a estável mais nova, a mesma nos três sistemas. A troca de versão vem numa change própria, provada nos dois consoles antes de virar o `latest`.

## Impacto

- **Código do build:** `src/lume_tool/container.py` (`ALPINE_VERSION`), `src/lume_tool/kernel.py` (`KERNEL_VERSION`, a URL `v7.x` e a soma), `src/lume_tool/glibc_base.py` (as versões do SDL3 e do sdl2-compat, conferidas contra o índice do Alpine) e os testes que fixam essas versões.
- **Kernel:** `kernel/patches/` (36 patches), as configurações de cada console, os DTS de `kernel/` e as variantes de experimento.
- **aports:** `aports/mesa` (versão e série de patches), os aports `_upstream` que copiam APKBUILDs do Alpine, e o `pkgrel` de todos os aports que compilam contra a base.
- **Base glibc dos ports:** as versões do SDL e o patch do cursor.
- **Consoles:** o GA36 com o U-Boot de fábrica, o kexec do DTB e o boot0 encolhido; o R36S com o painel, a suspensão, a carga e o USB OTG. Todos passam pelas provas de novo.
- **Documentação:** `docs/LAUNCHER.md`, as versões citadas em `docs/` e a pendência do A/B adiado em `docs/PENDENCIAS.md`.
- **Changes abertas:** todas ficam no mesmo branch, e os builds desta change usam os recursos `CPU`, `ARCH:armv7` e `ARCH:aarch64`, e os consoles. As provas no aparelho que faltam nas outras changes (`launcher-adjustments`, `overclock-and-factory-settings`, `sdl3-runtime` e as demais) rodam na versão nova (decisão do usuário, 2026-12-18).
