# Tarefas: upgrade da distro (Alpine 3.25 e kernel 7.3.9)

## Grafo de execução

**Recursos exclusivos:**
- `CPU`: um build pesado por vez, sob a vigia de temperatura do PC.
- `ARCH:armv7` e `ARCH:aarch64`: um build de pacotes por arquitetura.
- `GA36` e `R36S`: os consoles no cabo.
- `USUARIO`: ação física ou olho humano.
- `MERGE`: um merge por vez.

Changes ativas no mesmo branch, que dividem esses recursos: `launcher-adjustments`, `sdl3-runtime`, `overclock-and-factory-settings`, `psp-n64-portmaster`, `lume-gpu`, `battery-tracking` e `r36s-usb-proof`.

Os nós de código (AG) rodam no checkout principal, no branch corrente `feature/launcher-adjustments`, sem worktree nem branch próprio (decisão do usuário, 2026-12-18; design D1). Os builds desta change saem com `--experiment`, fora do `latest`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda | Janela |
|---|---|---|---|---|---|---|
| 1.1 | — | — | AG | sonnet | 1 | |
| 1.2 | — | — | AG | opus | 1 | |
| 1.3 | 1.2 | — | AG | opus | 2 | |
| 2.1 | 1.2 | — | AG | opus | 2 | |
| 2.2 | 2.1, 1.1 | USUARIO | AG | opus | 3 | |
| 2.3 | 2.2 | CPU, GA36, R36S, USUARIO | PR | — | 4 | J1 |
| 3.1 | 1.3, 1.1 | — | AG | opus | 3 | |
| 3.2 | 1.3 | — | AG | opus | 3 | |
| 4.1 | 1.3 | — | AG | opus | 3 | |
| 4.2 | 2.3, 3.1, 3.2, 4.1 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 5 | |
| 5.1 | 4.2 | GA36, R36S, USUARIO | PR | — | 6 | J2 |
| 5.2 | 5.1 | — | AG | sonnet | 7 | |

Modelos: aprovados pelo usuário em 2026-12-18 (a 5.2 nova, sonnet, aprovada na revisão sem A/B do mesmo dia). Onda 2 (1.3 e 2.1, opus, uma de cada vez) aprovada em 2026-12-18. Onda 3 (2.2, 3.1, 3.2 e 4.1, opus) aprovada em 2026-12-18, com a 2.2 em paralelo com a 1.3 a pedido do usuário.

**Trilhas e caminho crítico:**

```
1.2 ─┬─ 2.1 ── 2.2 ── 2.3 (J1: kernel sobe nos dois) ──┐
     │                                                  │
     └─ 1.3 ─┬─ 3.1 (Mesa) ─────────────────────────────┤
             ├─ 3.2 (SDL3 da base glibc) ───────────────┼─ 4.2 (imagem, latest) ── 5.1 (J2: prova nos dois) ── 5.2 (docs, pendência)
             └─ 4.1 (aports, Rust) ─────────────────────┘
1.1 (levantamento) ── entra na 2.2 e na 3.1
```

Caminho crítico: 1.2 → 2.1 → 2.2 → 2.3 → 4.2 → 5.1 → 5.2. A série do kernel é a parte mais longa e a mais arriscada.

Sem A/B nesta change (decisão do usuário, 2026-12-18, design D5): a imagem nova vira o `latest` na 4.2 e é provada na 5.1; as provas que faltam nas outras changes rodam na versão nova.

**Ondas:**
1. 1.1 e 1.2, em paralelo.
2. 1.3 e 2.1.
3. 2.2, 3.1, 3.2 e 4.1. São áreas diferentes da worktree (kernel, Mesa, base glibc, aports), então podem correr juntas.
4. 2.3: só o kernel nos dois consoles.
5. 4.2: as imagens completas e as bases glibc.
6. 5.1: a prova da imagem nova nos dois consoles.
7. 5.2: as versões em `docs/` e a pendência do A/B.

**Janelas de aparelho:**
- **J1 (2.3):** o kernel 7.3.9 sobe no GA36 e no R36S (sem cabo serial: pelo cabo USB), com tela, som, botões, carga e USB conferidos pelo usuário.
- **J2 (5.1):** a imagem nova no GA36 e no R36S, com a conferência do usuário.

Se um console estiver fora do cabo numa janela, perguntar ao usuário se a prova roda no emulador x86. Nesse caso o resultado vale só para a `vm`.

## 1. Preparação

- [x] 1.1 Levantamento, em `docs/referencia/distro-upgrade/levantamento.md`, com a fonte de cada linha (notas do kernel.org, LWN, changelog do Mesa):
  - **kernel 6.19 a 7.3**, só o que toca os nossos chips e drivers: RK3326/PX30 e A33 (clocks, `cpufreq`, térmico, energia, suspensão), `panfrost` e `lima`, o DSI e os painéis, o escalonador, a entrada (`xpad`, `hid`, `adc-joystick`, `gpio-keys`), o ASoC do RK817 e do codec do A33, o MMC e o exFAT, o USB e o `musb`;
  - **Mesa 26.1 a 26.3**: o PanVK, o `panfrost` e o `lima`;
  - **sistema**: o que muda no busybox, no OpenRC, no eudev, no NetworkManager e no BlueZ do 3.25 e toca o boot ou a sessão;
  - **série do kernel**: se o 7.3 tem suporte longo no kernel.org, só como informação.

  Verificação: o arquivo com uma seção por área, cada achado com o link e o que conferir nas provas (2.3 e 5.1).

  Nota (2026-12-18): 64 achados (kernel K-01 a K-39, Mesa M-01 a M-12, sistema S-01 a S-10, série L-01 a L-03), com uma lista do que não se confirmou (o APKBUILD do Mesa do 3.25 não foi lido: o GitLab do Alpine bloqueou). O 7.3 não é longterm no kernel.org. Achados que pedem trabalho fora das tarefas atuais aguardam o usuário: o `bluez-alsa` 5.0.0 (S-07), o LLVM padrão 23 (S-09) e as variantes de preempção do R36S (K-20).
- [x] 1.2 Os builds de experimento (design D1):
  - **sem worktree:** o trabalho fica no branch corrente (decisão do usuário, 2026-12-18);
  - **opção nova:** `lume build ... --experiment` arquiva qualquer build (imagem, fragmento ou kernel) com `latest=False`, como a variante de kernel já faz. O `lume push` comum segue no `latest`, e o `lume push --build <id>` manda o build de experimento;
  - **ajuda e documentação:** o `--help` e o `docs/` dizem isso.

  Verificação: testes do `lume_tool` (o `--experiment` não move o `latest` em nenhum tipo de build; o `push` comum ignora o build de experimento) e a suíte de unidade passando.

  Nota (2026-12-18): `--experiment` no `lume build` (imagem, fragmento, kernel e `--all`), com `"experiment": true` no `build.json` e os comandos de envio e de volta no fim do build; testes em `tests/unit/test_experiment_build.py` (13). Suíte de unidade: 3437 passam, 1 falha alheia (`test_manifest_parity`: o `out/` tem o `lume-games` r32 no GA36 e r33 no R36S, de um build de fragmento de um console só). Documentado em `docs/BUILD.md` e no `README.md`.
- [x] 1.3 Alpine 3.25 no branch corrente (design D4):
  - **versão:** `ALPINE_VERSION = "3.25"`;
  - **cópias do Alpine:** os APKBUILDs de `aports/_upstream` copiados de novo da tag do 3.25, com o diff contra os do 3.24 lido e anotado no commit;
  - **testes:** os que fixam versões do Alpine passam à 3.25;
  - **índice:** o cache do índice do Alpine baixado para o 3.25.

  Verificação: a suíte de unidade passando, e o `test_aports.py` e os testes de versões contra o índice do 3.25 em cache.

  Nota (2026-12-18): `ALPINE_VERSION = "3.25"`; a imagem do builder passou a levar a versão no nome (`localhost/lume-builder:3.25-<arch>`), senão o `ensure_builder()` reaproveitaria a do 3.24; o gcc do distcc fixado no `main/gcc` do 3.25 (15.2.0-r9). As 4 cópias de `aports/_upstream` (fceumm, nestopia, gambatte, gpsp) são iguais às do 3.25 fora o cabeçalho local. Índice do 3.25 (`v3.25.1`) no sysroot do `lume-cross` das duas arquiteturas; as listas de pacotes da imagem não têm nada faltando. O 3.25 ainda traz o `sdl2` 2.32.10 ao lado do `sdl2-compat` 2.32.74 e do `sdl3` 3.4.20: a imagem fica no SDL3 com o compat, e o `sdl2` continua proibido (usuário, 2026-12-18: "manter o sdl3"). Testes: falha esperada do `test_glibc_base` (SDL da base glibc, dona: 3.2), a conhecida do `test_manifest_parity` e uma dependente de carga no `test_lume_input` (passa sozinha). Pendente fora do caminho padrão: o toolchain do distcc e a imagem `lume-distcc` ainda do r5 (refazer antes de usar `LUME_DISTCC`).

## 2. Kernel 7.3.9

- [x] 2.1 Versão e classificação da série (design D2):
  - **versão:** `KERNEL_VERSION = "7.3.9"`, a URL `v7.x` e a soma conferida no kernel.org;
  - **classificação:** o `git am` da série inteira sobre o tarball pristino;
  - **tabela:** em `docs/referencia/distro-upgrade/kernel-patches.md`, uma linha por patch: aplica igual, aplica com contexto, foi incorporado (com o commit do mainline) ou conflita.

  Verificação: a tabela com os 36 patches, e os testes de `kernel.py` e de `kernel_packages.py` passando com a versão nova.

  Nota (2026-12-18): sha256 `0b4e36af…34ae` pelo `sha256sums.asc` do kernel.org, conferida no tarball (assinatura PGP não verificada: chave fora do chaveiro). Série: 10 aplicam iguais, 17 com deslocamento, 6 com fuzz (0007, 0008, 0010, 0013, 0026, 0036), 0 incorporados, 3 conflitam (0005 no `panel/Makefile`, por causa do `FOCALTECH_OTA7290B`; 0032 e 0033 só por dependerem do 0005). Para a 2.2: o build aplica com `git apply`, que não aceita fuzz, então os 6 com fuzz também precisam do contexto regravado; o 0036 usa `drm_atomic_state`, renomeado no 7.3, e precisa ser refeito. Tabela em `docs/referencia/distro-upgrade/kernel-patches.md`. Testes do kernel passando; o `test_version` deixou de preparar a árvore do kernel no `.cache` real (antes da correção ele apagou a árvore `linux-6.18.62`, que se refaz do tarball).
- [x] 2.2 A série refeita e as configurações:
  - **série:** os patches que conflitam são refeitos, com o mesmo número e título e o que mudou no corpo; os incorporados saem; os de diagnóstico seguem a divisão aprovada pelo usuário em 2026-12-18: saem o 0015, o 0016, o 0017 e o 0021; do 0012 e do 0013 sai só o log, e a parte funcional (o FIFO de leitura do DSI no 0012, a tabela do PX30S no 0013) fica num patch próprio; o 0014 (taxa de lane, a tela cinza do R36S) fica;
  - **contexto:** os 6 patches com fuzz (0007, 0008, 0010, 0013, 0026, 0036) têm o contexto regravado, porque o build aplica com `git apply`; o 0036 é refeito para o `drm_atomic_commit` do 7.3;
  - **configuração:** a de cada console passa pelo `olddefconfig`, com as opções novas anotadas na tabela (memória, tamanho do `zImage`/`Image`, boot);
  - **variantes:** as variantes de experimento de `kernel/variants/` são conferidas contra o 7.3.9; as de preempção `none` e `voluntary` do R36S (`10-preempt-voluntary`, `11-preempt-none`) saem ou mudam, porque o arm64 do 7.x só tem `full` e `lazy` (levantamento K-20; aprovado pelo usuário, 2026-12-18).

  Verificação: o kernel dos dois consoles compila (`lume build kernel`, sem `--experiment` por enquanto só para compilar), o `dt-validate` dos DTS passa, os testes do kernel e das variantes passam, e a tabela tem o destino de cada patch.

  Nota (2026-12-18, série pronta, falta compilar): 32 patches, todos aplicando na posição exata com `git apply` sobre o 7.3.9 pristino. O 0005 refeito (`panel/Makefile` depois do `FOCALTECH_OTA7290B`), o 0033 com o `drm_of_get_panel_orientation()` do 7.3, o 0036 com o `drm_atomic_commit`; o 0012 virou "drain the read FIFO before a read" e o 0013 "use the 2.5 GHz settings on PX30S", sem os logs; saíram 0015, 0016, 0017 e 0021 (e o `CONFIG_INPUT_EVLOG` do R36S); o 0014 fica. Variantes do R36S `10-preempt-voluntary` e `11-preempt-none` removidas (a `12-preempt-lazy` já existe); as 5 do GA36 aplicam. `dt-validate` sem erro nos dois consoles. `olddefconfig` dos dois na tabela de `kernel-patches.md`, com as decisões que esperam o usuário (preempção do GA36, ATAGS, HID da Microsoft e da Logitech, plataformas novas do arm64). Testes do kernel e das variantes passando.

  Nota (2026-12-18, compilado): as decisões de configuração aprovadas pelo usuário (GA36 em `PREEMPT_VOLUNTARY` e a variante 10 fora, `HID_MICROSOFT`/`HID_LOGITECH` como módulo, ATAGS fora, plataformas novas do arm64 aceitas) e o `POSIX_MQUEUE` do GA36 (achado na 2.3). Os dois kernels compilaram com `--experiment` (GA36 `20261218-125957`, 20 objetos refeitos depois da correção; R36S `20261218-121411`, 45 min), sem aviso nos drivers do projeto, com o `dt-validate` sem erro nos dois; os testes do kernel, das variantes e da configuração compilada passam (177).
- [x] 2.3 Kernel 7.3.9 sozinho nos consoles (J1):
  - **build:** `lume build kernel --console <c> --experiment` e `lume push --build <id>` em cada console, sob a vigia de temperatura;
  - **GA36:** o boot pelo U-Boot de fábrica e pelo kexec do DTB, acompanhado pelo cabo USB (`lume dev log`). Sem cabo serial (o usuário não tem um, 2026-12-18): se o kernel não subir, a volta é pelo leitor de cartão, com o kernel do `latest` copiado de novo e a sha256 conferida;
  - **prova com o usuário:** tela, brilho, som (alto-falante e fone), botões e analógicos, carga, USB (cabo e OTG), Wi-Fi e Bluetooth com os dongles, e suspender e acordar;
  - **volta:** só se o kernel não subir ou perder um periférico, o `lume push` comum volta ao kernel do `latest` (6.18); com a prova boa, o console fica no 7.3.9 até a 4.2.

  Verificação: a nota nesta tarefa, por console, com os boots, o tamanho do kernel e o resultado de cada item. Uma falha volta à 2.2.

  - **GA36, 2026-12-18, build `20261218-120216` (boot 431):**
    - o build de fragmento do kernel também refez os slots `base` e `runtime` no Alpine 3.25 (o código já está no 3.25); os pacotes do projeto continuam os do 3.24 até a 4.1;
    - `zImage` 8,68 MB contra 8,32 MB do 6.18 (+4%); o boot pelo U-Boot de fábrica e pelo kexec subiu: "kernel OK no error messages", frontend em 14,5 s;
    - **usuário:** tela, som e botões ok;
    - **falha:** o USB não liga. O `umtprd` 1.8.1 do 3.25 abre uma fila de mensagem POSIX (`mq_open error 38`), o kernel do GA36 nunca teve o `POSIX_MQUEUE` (nem no 6.18), e o `lume-usb` não monta o gadget: o cabo não mostra nada e o `push` não volta. Correção: `CONFIG_POSIX_MQUEUE=y` no fragmento do GA36 (commit 65167de); o R36S já a tem pelo defconfig do arm64. O cartão volta pelo leitor (`lume flash --update`) com o kernel refeito;
    - visto no log, sem relação com o 7.3.9: uma trava do RetroArch num jogo de arcade com a recuperação do vblank, a mesma do boot 393 no 6.18.
  - **GA36, 2026-12-18, build `20261218-125957` (boot 432), USB consertado:** o leitor de cartão do PC passou a falhar na leitura do cartão do GA36 (setor 0 incluído, "Unrecovered read error"); no segundo slot do R36S o mesmo cartão leu sem erro, então o defeito é do leitor do PC. Pelo R36S: os saves, os states e o `system` do GA36 salvos no PC (821 arquivos, mesma soma, `var/ga36-card-backup-20261218/`, fora do git); o `ga36/zImage`, o `ga36/SLOTS` e o `VERSION` trocados na BOOT e a imagem do painel gravada no setor 172032, tudo relido com o cache limpo e igual ao build. No boot: `usb OK network: up on usb0`, gadget `configured`, `umtprd` rodando, "kernel OK no error messages", frontend em 14,4 s. **Usuário, 2026-12-18:** "O GA36 está funcionando tudo" (tela, som, botões, carga, suspensão e jogos); o Wi-Fi e o Bluetooth ficam para depois, com o dongle (o Bluetooth já na imagem da 4.2, com o `lume-audio` do bluez-alsa 5.0).
  - **R36S, 2026-12-18, build `20261218-125957` (boot 27):** dois `push` caíram antes de trocar a BOOT (o console suspendeu no meio, e o cartão ficou intacto); o terceiro terminou: `ok: boot 27 completed`, frontend em 15,8 s, kernel `7.3.9-lume` sem erros no `dmesg`, `umtprd` rodando, o console de volta pelo cabo (USB OTG ok). `Image` 50,9 MB contra 49,1 MB do 6.18 (+3,6%). O slot `glibc` do R36S é o `e896e389aeed` do build anterior (Debian 13, SDL3); o do GA36 mudou de `51bd…` para `f8b4…`, a mesma base reempacotada pelo `mksquashfs` do 3.25 (mesmo tamanho). **Usuário, 2026-12-18:** "R36S funcionando tudo". A lentidão para suspender vista antes era do build antigo, com o console suspenso no meio do `push`: `sleep FAIL persist: exit 143` e `sleep FAIL card: /storage not read-only (Resource busy)` (o `push` gravava no cartão), uns 5 s a mais antes de dormir; numa suspensão sem `push` não acontece.
  - **Fechada (2026-12-18):** o kernel sobe nos dois com tela, som, botões, carga, USB e suspensão conferidos pelo usuário. O Wi-Fi e o Bluetooth com os dongles, que o usuário testa depois, passam para a 5.1, que já tem esses itens na imagem completa.

## 3. Mesa e SDL

- [x] 3.1 Mesa 26.3.1 no `aports/mesa` (design D3):
  - **versão:** `pkgver`, a soma e as dependências pelo APKBUILD do Alpine 3.25;
  - **LLVM:** qual `llvmNN` o Mesa do 3.25 usa (o padrão passou ao 23, o `llvm21` continua; levantamento S-09), anotado na tabela;
  - **patches:** os 4 entram na tabela da 2.1 (aplica, incorporado ou refeito); o `lume-gpu-0001` do PanVK é refeito se precisar;
  - **testes:** os testes da `lume-gpu` que rodam no PC passam.

  Verificação: o `test_aports.py` passando, o pacote compilado nas duas arquiteturas e a tabela atualizada.
- [x] 3.2 SDL3 3.4.20 e sdl2-compat 2.32.74 na base glibc dos ports (design D3):
  - **versões e somas:** as dos APKBUILDs do Alpine 3.25 (o SDL3 e o `sdl2-compat` da base glibc seguem sempre os do Alpine estável, como os da imagem; confirmado pelo usuário em 2026-12-18);
  - **patch:** o `rootfs/glibc/patches/sdl3/0001-hide-the-cursor-of-an-idle-mouse.patch` é refeito se não aplicar, com a sha256 nova no `glibc_base.py`;
  - **opções:** as do cmake conferidas no `CMakeLists.txt` do 3.4.20, pela regra do `SDL3_PLAIN_VARIABLES`.

  Verificação: o `test_glibc_base.py` e o `test_ports_control.py` passando, e as bases armhf e arm64 construídas, com o manifesto mostrando as versões novas e o patch.

  Nota (2026-12-18): versões e sha512 dos APKBUILDs do Alpine 3.25 (código no commit edd1793); o patch do cursor aplica sem mudança no 3.4.20; nenhuma opção do cmake mudou. Bases construídas: armhf em ~7 min (pico 75,1 °C), arm64 em ~10 min junto com o build da imagem (pico 74,0 °C); os manifestos mostram glibc 2.41, Mesa 26.3.1 (lima no armhf; panfrost e Vulkan no arm64), SDL3 3.4.20 com o patch e sdl2-compat 2.32.74. O build da base também compila o Mesa, então o tarball do 26.3.1 foi posto no `.cache/distfiles` com a sha512 conferida. Testes: 98 passando, nenhum pulado.

## 4. Aports e imagem

- [x] 4.1 Aports e Rust (design D4):
  - **aports:** o `pkgrel` sobe em todos os que compilam contra a base (cores `_lume` e `-lto-lume`, standalone, `lume-*`, `retroarch`); os perfis PGO são conferidos (aviso de perfil incompatível = refazer o perfil num nó à parte);
  - **Rust:** o workspace `lume/` compila com o Rust 1.100, sem aviso novo do `clippy` silenciado;
  - **bluez-alsa 5.0.0:** `lume-audio` (`need bluealsa` do `lume-btaudio`, o `btaudio`), `lume-net` (`btd`) e `lume-input` (`input.c`) passam aos nomes novos `bluealsad` e `bluealsactl` (e ao serviço OpenRC que o pacote do 3.25 trouxer), com os testes deles (levantamento S-07; aprovado pelo usuário, 2026-12-18).

  - **`timespec` no armv7 (2026-12-19, build da 4.2):** o crate `libc` usado no build do 3.25 tem campos privados na `timespec` do musl de 32 bits (hora de 64 bits), e o `lume-core` a montava campo por campo em dois lugares do `progress.rs`: o `lume-launcher` do GA36 não compilava. Corrigido em 91f4d798, com a estrutura zerada como no `steptimes.rs`. A leitura dos botões (`InputEvent`, campos `c_long`) não muda de tamanho.
  - **Corrida na chave de assinatura (2026-12-19, build da 4.2):** as duas arquiteturas regravam o mesmo `.cache/abuild/abuild.conf` (`_KEY` do `packages.py`), e uma o leu vazio no meio da gravação da outra ("No private key found"). Relançar resolve. A correção (gravar num arquivo temporário e renomear) muda a entrada de **todos** os pacotes, então fica para o próximo build que já recompile tudo.
  - **Perfil PGO (2026-12-18, build da 4.2):** o `fbneo` do armv7 parou a imagem: a função `extract_basename` (`burner/libretro/libretro.cpp`, só trata nome de arquivo) tem outro fluxo no 3.25 e não bate com o perfil. O `cores_lume.py` ganhou `-Wno-error=coverage-mismatch` (c03af5cb): a função sai sem o perfil e o aviso fica no log. Contar os avisos no fim do build: muitos, ou um numa função quente, pedem um treino novo, num nó à parte (design D4).

  - **Testes (2026-12-19):** o `cargo test` do workspace com a Roboto e o `lume-ui` também sem ela, todos passando. `tests/unit` inteiro: 3427 passando, 2 pulados e 2 falhas: o `test_local_sources_are_copied_unchanged[libretro-fbneo-lto-lume]`, por sobras `src` e `tmp` do abuild na pasta do aport, e o `test_no_client_or_one_that_hangs_up_is_not_awaited` do `lume-input`, que falhou uma vez com o `cargo test` ao mesmo tempo e depois passou sozinho e com o arquivo inteiro.

  Verificação: o `cargo test` do workspace, os testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto) e o `test_aports.py` passando.
- [x] 4.2 As imagens completas, num build normal:
  - **build:** `lume build console` (sem `--experiment`, vira o `latest`) nas duas arquiteturas e as duas bases glibc, com a fila de CPU e a vigia de temperatura;
  - **manifestos:** o Alpine 3.25, o kernel 7.3.9, o Mesa 26.3.1, o SDL3 3.4.20 e o sdl2-compat 2.32.74, sem pacote proibido (`sdl2`, `gcompat`);
  - **tamanho:** a soma dos slots de cada console abaixo de 448 MiB.

  - **Feito em 2026-12-19, build `20261219-110613` (`latest`):** pico de 78,9 °C e nenhuma pausa por calor na última rodada. Manifestos dos dois: Alpine 3.25.1, Mesa 26.3.1-r100 (com o `mesa-vulkan-panfrost` no R36S), SDL3 3.4.20, sdl2-compat 2.32.74, RetroArch r126, PPSSPP 1.20.4-r6 e bluez-alsa 5.0.0, sem `sdl2`, `gcompat` nem LLVM; kernel 7.3.9. Slots: GA36 `base` 26,3 + `runtime` 269,6 + `lume` 3,3 MiB; R36S 28,4 + 269,6 + 3,4 MiB e `modules` 18,1 MiB. Os dois ficam perto de 300 a 320 MiB, abaixo de 448. Perfil PGO: só a `extract_basename` do `fbneo` sem o perfil, nenhuma no `mame2003_plus`.

  Verificação: o build no `latest`, e os manifestos e o tamanho anotados nesta tarefa.

## 5. Prova e documentação

- [x] 5.1 Prova da imagem nova nos dois consoles (J2), pelo design D5, sem A/B:
  - **envio:** `lume push` do `latest` no GA36 e no R36S;
  - **boot e periféricos:** o boot até o launcher (tempo anotado), tela e brilho, som (alto-falante e fone), botões e analógicos, carga, USB (cabo e OTG), Wi-Fi e Bluetooth com os dongles, suspender e acordar 3 vezes;
  - **jogos:** o PSP (Vulkan no R36S, OpenGL no GA36), os dois cores de N64, os ports de prova e um jogo leve de cada sistema do conjunto de teste no RetroArch abrem e rodam;
  - **conferência do usuário:** a imagem e o som.

  - **Achado antes do envio (2026-12-18 23:33, R36S, boot 27, build de kernel `20261218-125957`):** o PSP não abre (`game FAIL psp ppsspp exit=sig5 secs=2`); o log do frontend diz "DISPLAY Vulkan couldn't find any displays". Esse build de fragmento refez o slot `runtime` com o Mesa **do Alpine** (`mesa-vulkan-panfrost-26.3.1-r0`, com LLVM), sem o `lume-gpu-0001` (a tela do `VK_KHR_display`); no boot 26, com o Mesa do projeto, o PSP abria. A imagem da 4.2 leva o Mesa do projeto (`r100`, com o patch). **Conferir primeiro na J2:** o manifesto com o `r100` e o PSP em Vulkan abrindo no R36S.
  - **Espaço na BOOT (2026-12-19):** o `push` parou nos dois cartões, que guardam a versão atual e a anterior dos dois consoles. Com o OK do usuário, saíram antes da hora os slots que só o `SLOTS.old` citava: no R36S, os do GA36; no GA36, os dos dois. O cartão do GA36 ainda tem 284 MiB em clusters perdidos, que só saem com o `fsck.vfat` no PC.
  - **R36S, parte automática (2026-12-19, boot 28, build `20261219-110613`):** envio em 6min03s, boot em 51 s, frontend em 15,2 s (15,8 s no boot 27), "kernel OK no error messages", rede pelo cabo de volta. O N64 #1 e o PSP #1 abriram e fecharam com `exit=0`: **o PSP em Vulkan voltou**. Falta a conferência do usuário (tela, brilho, som, botões, jogos, suspensão) e os dongles.
  - **GA36, parte automática (2026-12-19, boot 433, o mesmo build):** envio em 6min39s, boot em 42 s, frontend em 14,6 s (14,4 s no boot 432), "kernel OK no error messages", rede pelo cabo de volta, nenhum serviço caído. O N64 #1 e o PSP #1 (OpenGL) abriram e fecharam, e o `card-readonly-in-game` passou nos 13 passos. Falta a conferência do usuário e os dongles.

  - **Fechada por decisão do usuário (2026-12-19):** "pra mim, pode arquivar o distro-upgrade", depois de receber a lista do que conferir nos dois consoles. Não houve resposta item a item. No GA36 também rodaram GBA, SNES, Mega Drive e NES #1 (o A/B da `lume-gpu` 4.14, 100,4% da velocidade). **Sem registro nesta imagem:** o segundo core de N64, os ports de prova e os demais sistemas, nos dois consoles; no R36S, também os sistemas leves. O Wi-Fi e o Bluetooth com os dongles ficam na P-144.

  Verificação: a nota nesta tarefa, por console, com o resultado de cada item, sem nome de jogo e com as capturas lidas e apagadas. Uma falha volta à tarefa da peça (2.2, 3.1, 3.2 ou 4.1).
- [x] 5.2 Documentação e pendência:
  - **versões:** as citadas em `docs/` (e no `README.md`) passam ao Alpine 3.25, ao kernel 7.3.9, ao Mesa 26.3.1, ao SDL3 3.4.20 e ao sdl2-compat 2.32.74;
  - **pendência:** o A/B adiado (3.24 e 6.18 × 3.25 e 7.3, pelas medidas da `sdl3-runtime` 1.5) entra no `docs/PENDENCIAS.md` com um ID novo, no tema certo.

  - **Feito (2026-12-19):** `docs/LAUNCHER.md` e `docs/LOGS.md` nas versões novas; o A/B adiado é a P-145. As citações antigas que ficam são registros datados (bring-up, medidas, levantamento) ou leituras do código do Mesa 26.1.6 em `docs/gpu/`, que não foram refeitas no 26.3.1.

  Verificação: nenhuma versão antiga citada como atual em `docs/` (`rg` pelas versões de antes), e a pendência com estado e evidência.

## Workflow follow-up

- Arquivar a change depois da 5.2 e das revisões do usuário.
