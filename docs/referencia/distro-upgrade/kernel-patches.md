# Série de patches do kernel no 7.3.9 (distro-upgrade, tarefas 2.1 e 2.2)

Classificação da série `kernel/patches/` (36 patches, 0001 a 0037, sem o 0023) sobre o
`linux-7.3.9` pristino, como manda o design D2. Feita em 2026-12-18. O destino final de
cada patch, a configuração (`olddefconfig`), as variantes e o `dt-validate` da tarefa 2.2
estão em [Resultado da 2.2](#resultado-da-22), depois da tabela da 2.1.

## Como foi feito

- **Tarball:** `linux-7.3.9.tar.xz` do `cdn.kernel.org/pub/linux/kernel/v7.x/`, sha256
  `0b4e36affa68dcfe85fee4575e1760060fbf5d47b1794d63f9509c1a5dcc34ae`, igual à linha do
  `sha256sums.asc` do mesmo diretório (assinado pela chave `B8868C80BA62A1FFFAF5FDA9632D3A06589DA6B1`;
  a chave não estava no chaveiro local, então a assinatura não foi verificada, só a soma).
  O `Makefile` do tarball diz `7.3.9` e tem data 2026-12-14.
- **Aplicação:** árvore extraída num repositório git de rascunho, os patches na ordem dos nomes.
  Cada um passou primeiro por `patch -p1 --dry-run -F0` (sem fuzz); se falhou, por
  `patch -p1 --dry-run` (fuzz padrão, 2). O que aplicou entrou de verdade e virou commit,
  para os seguintes verem o contexto certo. O que falhou ficou de fora e passou também por
  um `--dry-run -R` (um reverso limpo indicaria que a mudança já está no upstream).
- **Conferência do fuzz:** todo hunk aplicado com fuzz foi lido no commit de rascunho; todos
  caíram no lugar certo (entradas em ordem alfabética nos YAML, tabela de painéis do ST7703,
  `drm_gem.h` e `phy-rockchip-inno-dsidphy.c`).
- **Classes:** *aplica igual* (sem fuzz nem deslocamento); *aplica com contexto*
  (deslocamento de linhas ou fuzz); *incorporado* (só com o commit do mainline que fez a
  mesma coisa); *conflita* (hunk que não aplica).
- "Aplica" aqui é só texto. Se compila contra a API do 7.3 é a tarefa 2.2 que confirma; os
  riscos de compilação vistos na leitura estão na coluna de evidência.

## Resumo

| Classe | Quantos | Patches |
|---|---|---|
| Aplica igual | 10 | 0003, 0004, 0006, 0021, 0022, 0024, 0025, 0027, 0034, 0037 |
| Aplica com contexto (deslocamento) | 17 | 0001, 0002, 0009, 0011, 0012, 0014, 0015, 0016, 0017, 0018, 0019, 0020, 0028, 0029, 0030, 0031, 0035 |
| Aplica com contexto (fuzz) | 6 | 0007, 0008, 0010, 0013, 0026, 0036 |
| Incorporado no mainline | 0 | nenhum |
| Conflita | 3 | 0005 (próprio), 0032 e 0033 (por dependência do 0005) |
| **Total** | **36** | |

O 0036 aplica como texto, mas usa um tipo que o 7.3 renomeou (ver a tabela): na prática é
um conflito de API e entra na lista de refazer.

Nenhum patch foi incorporado: nenhum reverso aplicou limpo, e as buscas no 7.3.9 pelos
nomes que a série introduz (`r36s`, `ga36mb`, `lume`, `vbus-always-on`, `txclkesc`, PX30S)
não acharam nada no upstream. O levantamento (K-32) apontava sobreposição possível do 0030
com `028e8ca7b20f` e `7d8f725b79e3`; lidos os dois, eles mexem só em
`rockchip_chg_detect_work()` (não desligar o PHY nem trocar o `opmode` com VBUS presente) e o
0030 mexe em `rockchip_usb2phy_otg_sm_work()` e no init da porta (porta sem sensor de VBUS);
o efeito é outro, então o 0030 não está incorporado.

A previsão do levantamento (conflito de contexto em 0010 a 0022, 0025, 0035 a 0037) se
confirmou só como deslocamento e fuzz: a conversão `kmalloc_obj` (K-35) não passou pelas
linhas que a série toca.

## Tabela

Destino proposto para a 2.2: **manter** (entra como está, o `patch` resolve o contexto; a 2.2
pode regravar o patch com o contexto novo), **refazer** (conflito ou API mudada),
**sair (incorporado)**, **candidato a sair (diagnóstico)** (design D2.4; só sai com a
aprovação do usuário).

| Nº | Título | O que toca | Resultado | Evidência | Destino proposto |
|---|---|---|---|---|---|
| 0001 | dt-bindings: vendor-prefixes: add ga36mb | `vendor-prefixes.yaml` | aplica com contexto | hunk 1 com deslocamento de 48 linhas | manter |
| 0002 | dt-bindings: arm: sunxi: add GA36-MB V1.2 | `arm/sunxi.yaml` | aplica com contexto | deslocamento de 6 linhas | manter |
| 0003 | dt-bindings: display: panel: add ga36mb-jd9366 | YAML novo `ga36mb,jd9366.yaml` | aplica igual | arquivo novo | manter |
| 0004 | dt-bindings: input: add ga36mb ga36-gamepad | YAML novo `ga36mb,ga36-gamepad.yaml` | aplica igual | arquivo novo | manter |
| 0005 | drm/panel: add GA36-MB JD9366 panels | `panel/Kconfig`, `panel/Makefile`, `panel-ga36mb-jd9366.c` (novo) | **conflita** | hunk 1 do `panel/Makefile` falha: o 7.3 pôs `obj-$(CONFIG_DRM_PANEL_FOCALTECH_OTA7290B)` entre `FEIYANG` e `HIMAX_HX8279`, bem onde o patch insere a linha (`07853e954248`, "drm/panel: add driver for Waveshare 8.8" DSI TOUCH-A panel", 2026-04-17). O hunk do `Kconfig` aplica com fuzz 2 (depois do bloco `FOCALTECH_OTA7290B`). Prova: com a linha do Makefile posta depois da `FOCALTECH`, o resto aplica e 0032 e 0033 passam a aplicar. Compilação contra a API do 7.3 (K-18): só na 2.2 | refazer (só o contexto do Makefile e do Kconfig) |
| 0006 | Input: add GA36-MB built-in gamepad | `joystick/Kconfig`, `Makefile`, `ga36mb-gamepad.c` e `-proto.h` (novos) | aplica igual | — | manter |
| 0007 | dt-bindings: vendor-prefixes: add r36s | `vendor-prefixes.yaml` | aplica com contexto | fuzz 1, deslocamento de 94; entra entre `quanta` e `radxa` | manter |
| 0008 | dt-bindings: arm: rockchip: add R36S V5 | `arm/rockchip.yaml` | aplica com contexto | fuzz 2, deslocamento de 99; entra entre `qnap` e `radxa,cm3` | manter |
| 0009 | dt-bindings: display: panel: add R36S V5 panel | `rocktech,jh057n00900.yaml` | aplica com contexto | deslocamento de 2 | manter |
| 0010 | drm/panel: sitronix-st7703: add R36S V5 panel | `panel-sitronix-st7703.c` | aplica com contexto | hunk 2 com fuzz 1 (o painel `ayaneo_pocket_ds_lower` do `4c0fe6422f3a` antes do ponto de inserção), demais com deslocamento de 95 | manter |
| 0011 | phy: rockchip: inno-dsidphy: optional non-inverted escape clock | `px30-dsi-dphy.yaml`, `phy-rockchip-inno-dsidphy.c` | aplica com contexto | deslocamentos de 1 a 82 | manter |
| 0012 | drm/panel: sitronix-st7703: log the panel state read back over DSI | `panel-sitronix-st7703.c`, `dw-mipi-dsi.c` | aplica com contexto | deslocamentos de 1 a 95 | candidato a sair (diagnóstico). Atenção: traz também uma correção funcional no `dw-mipi-dsi.c` (FIFO de leitura com resposta atrasada), da qual a leitura do ID do 0031 pode depender; separar antes de tirar |
| 0013 | phy: rockchip: inno-dsidphy: detect PX30S and log the lane rate | `phy-rockchip-inno-dsidphy.c` | aplica com contexto | hunk 3 com fuzz 1 (a tabela de plataforma mudou com `785a9d5bb145`, RK3506), demais com deslocamento | candidato a sair (diagnóstico). Atenção: a detecção do PX30S troca a tabela de 2,5 GHz e o clock de escape, o que é funcional; só o log é diagnóstico |
| 0014 | drm/rockchip: dsi: time the lines with the lane rate the PHY runs at | `dw-mipi-dsi-rockchip.c`, `phy-rockchip-inno-dsidphy.c` | aplica com contexto | deslocamentos de 10 e 73 | candidato a sair (diagnóstico) pelo D2.4, mas é a correção da taxa de lane (tela cinza do R36S V5): a proposta é manter |
| 0015 | drm/bridge: dw-mipi-dsi: log the error status once video runs | `dw-mipi-dsi.c` | aplica com contexto | deslocamento de 4 | candidato a sair (diagnóstico) |
| 0016 | drm/panel: sitronix-st7703: read the panel back while video runs | `panel-sitronix-st7703.c` | aplica com contexto | deslocamento de 95 | candidato a sair (diagnóstico) |
| 0017 | drm/bridge: dw-mipi-dsi: log the PX30 display registers once video runs | `dw-mipi-dsi.c` | aplica com contexto | deslocamento de 4 | candidato a sair (diagnóstico) |
| 0018 | drm/panel: sitronix-st7703: R36S V5 waits 250 ms after exit sleep | `panel-sitronix-st7703.c` | aplica com contexto | deslocamentos de 1 e 95 | manter |
| 0019 | drm/rockchip: dsi: board lane rate and transition times for an external PHY | `rockchip,dw-mipi-dsi.yaml`, `dw-mipi-dsi-rockchip.c` | aplica com contexto | deslocamentos de 2 a 16 (a previsão de conflito do K-16 nas tabelas por SoC não se confirmou) | manter |
| 0020 | drm/bridge: dw-mipi-dsi: keep the clock lane in LP for LP commands | `dw-mipi-dsi.c` | aplica com contexto | deslocamento de 4 | manter |
| 0021 | Input: log every key and axis event for board bring-up | `input/Kconfig`, `input.c` | aplica igual | o próprio patch diz "BRING-UP ONLY, not for a product" | candidato a sair (diagnóstico) |
| 0022 | Input: adc-joystick: invert with the range of the axis code | `adc-joystick.c` | aplica igual | — | manter |
| 0024 | ASoC: rk817: drive the speaker path with the vendor values | `rk817_codec.c` | aplica igual | — | manter |
| 0025 | clk: rockchip: keep the fractional divider input at 600 MHz or less | `clk/rockchip/clk.c` | aplica igual | — | manter |
| 0026 | dt-bindings: add the Lume device tree selection node | `misc/lume-select.yaml` (novo), `vendor-prefixes.yaml` | aplica com contexto | fuzz 1, deslocamento de 78; entra entre `luckfox` e `lunzn` | manter |
| 0027 | ARM: sunxi: sun8i: add CPU hotplug so kexec can run | `mach-sunxi/platsmp.c` | aplica igual | — | manter |
| 0028 | usb: musb: gadget: keep an Rx packet that arrived before the request | `musb_core.h`, `musb_gadget.c` | aplica com contexto | deslocamento de −2 | manter |
| 0029 | dt-bindings: phy: rockchip-inno-usb2: add rockchip,vbus-always-on | `rockchip,inno-usb2phy.yaml` | aplica com contexto | deslocamento de 8 | manter |
| 0030 | phy: rockchip: inno-usb2: keep an OTG port without VBUS sensing powered | `phy-rockchip-inno-usb2.c` | aplica com contexto | deslocamentos de 2 a 14; não incorporado (ver o resumo: `028e8ca7b20f` e `7d8f725b79e3` tratam outro caminho) | manter |
| 0031 | drm/panel: sitronix-st7703: show the display ID of the panel | `panel-sitronix-st7703.c` | aplica com contexto | deslocamentos de 1 a 96 | manter |
| 0032 | drm/panel: ga36mb-jd9366: show the display ID in sysfs | `panel-ga36mb-jd9366.c` | **conflita** (por dependência) | o arquivo vem do 0005, que não aplicou. Com o 0005 refeito, aplica igual (sem fuzz) | manter (reaplica depois do 0005 refeito) |
| 0033 | drm/panel: add a generic MIPI-DSI panel described in the device tree | `rocknix,generic-dsi.yaml` (novo), `vendor-prefixes.yaml`, `panel/Kconfig`, `panel/Makefile`, `panel-generic-dsi.c` (novo) | **conflita** (por dependência) | hunks do `panel/Kconfig` e do `panel/Makefile` falham porque o contexto deles é a entrada `GA36MB_JD9366` do 0005. Com o 0005 refeito, aplica com fuzz 2 no Kconfig e no Makefile (posição certa, conferida) e fuzz 1 no `vendor-prefixes.yaml`. Compilação contra a API do 7.3 (K-18): só na 2.2 | refazer (só o contexto, depois do 0005) |
| 0034 | Input: sun4i-lradc-keys: report a key held before the LRADC is enabled | `sun4i-lradc-keys.c` | aplica igual | — | manter |
| 0035 | drm/lima: report the GPU time and memory of each client in fdinfo | `lima_drv.c/.h`, `lima_gem.c`, `lima_sched.c/.h` | aplica com contexto | deslocamento de 2 | manter |
| 0036 | drm: count the page flips of each client in fdinfo | `drm_atomic_uapi.c`, `drm_file.c`, `drm_plane.c`, `drm_file.h`, `drm_gem.h`, `drm_gem_dma_helper.h` | aplica com contexto, **mas não deve compilar** | `drm_gem.h` com fuzz 1, demais com deslocamento (até 219 linhas). A função nova `commit_flips_primary_plane(struct drm_atomic_state *state)` usa um tipo que não existe mais no 7.3.9: `5164f7e7ff8e` renomeou `drm_atomic_state` para `drm_atomic_commit` (no 7.3.9, `git grep "struct drm_atomic_state"` em `include/drm/drm_atomic.h` e `drm_atomic_uapi.c` não acha nada; a vizinha `set_async_flip()` já recebe `struct drm_atomic_commit *`) | refazer (trocar o tipo; conferir o resto na compilação) |
| 0037 | power: supply: rk817: let user space cap the charge | `rk817_charger.c` | aplica igual | — | manter |

## Para a 2.2

- **Refazer:** 0005 (contexto do `panel/Makefile` e do `Kconfig`), 0033 (contexto, depois do
  0005) e 0036 (tipo `drm_atomic_commit`). O 0032 volta sozinho com o 0005.
- **Regravar o contexto (obrigatório para os de fuzz):** o `lume build` aplica a série com
  `git apply --cached` (`kernel._series_commit`), que aceita deslocamento mas **não aceita
  fuzz**. Os 6 que só aplicam com fuzz (0007, 0008, 0010, 0013, 0026, 0036) falham no build
  como estão e têm de ser regravados com o contexto do 7.3.9 (um `git format-patch` da série
  aplicada); os 17 com deslocamento passam, mas podem ser regravados junto. O texto da
  mudança não muda. Confirmado na 2.1: com a versão nova, o primeiro `source_tree()` parou
  no 0005 com `git apply` acusando o `Kconfig:145` e o `Makefile:17`; e, na árvore de
  rascunho, `git apply --check` recusa o 0007 (fuzz) e aceita o 0009 (só deslocamento).
- **Rascunho:** a árvore com a série aplicada está em `cache/tmp/distro-upgrade-2.1/linux-7.3.9`
  (branch `main`: um commit por patch que aplicou; branch `probe-0005`: o 0005 com a linha do
  Makefile no lugar novo, mais o 0032 e o 0033 por cima). Serve de ponto de partida para a 2.2.
- **Diagnóstico (D2.4):** 0012, 0013, 0015, 0016, 0017 e 0021 são candidatos a sair; o
  0014 é do mesmo grupo no design, mas é a correção da taxa de lane, e a proposta é mantê-lo.
  O 0012 e o 0013 têm partes funcionais (FIFO de leitura do DSI; tabela do PX30S) que
  precisam ficar, separadas do log, se o usuário aprovar tirar o resto. A decisão é do usuário.
- **Compilação:** os arquivos novos (0005, 0006, 0033) e os patches de DRM (K-18: `of_drm_find_panel()`
  com referência contada, `atomic_create_state`) só se confirmam compilando.

## Resultado da 2.2

Feita em 2026-12-18, com as decisões aprovadas pelo usuário no mesmo dia (divisão dos
patches de diagnóstico, saída das variantes de preempção do R36S). A série nova fica em
`kernel/patches/` com **32 patches**: cada um foi gerado de um commit da árvore de rascunho
(`cache/tmp/distro-upgrade-2.1/linux-7.3.9`, branch `v2`, um commit por patch sobre o
`linux-7.3.9` pristino), com o cabeçalho e o corpo do patch do 6.18.

**Prova da aplicação:** a série inteira, na ordem dos nomes, aplicada como o build faz
(`git apply --cached`, índice de rascunho, sobre a árvore pristina): os 32 aplicam, todos
na posição exata (nenhum deslocamento, nenhum fuzz), e a árvore resultante é idêntica à do
branch `v2`. Não compilado: a compilação (`lume build kernel`) fica com o coordenador, depois
da 1.3, sob a vigia de temperatura.

### Destino final de cada patch

| Nº | Destino | O que mudou em relação ao patch do 6.18 |
|---|---|---|
| 0001 a 0004 | mantido | contexto regravado (0001 e 0002 tinham deslocamento) |
| 0005 | **refeito** | a linha do `panel/Makefile` depois da nova `FOCALTECH_OTA7290B`, a entrada do `Kconfig` depois do bloco dela; o driver `panel-ga36mb-jd9366.c` não muda: todas as chamadas de painel e MIPI-DSI que ele faz existem no 7.3.9 com a mesma assinatura (ver abaixo). O corpo diz o que mudou |
| 0006 | mantido | igual |
| 0007, 0008 | mantido | contexto regravado (tinham fuzz) |
| 0009 | mantido | contexto regravado (deslocamento) |
| 0010 | mantido | contexto regravado (tinha fuzz) |
| 0011 | mantido | contexto regravado (deslocamento) |
| 0012 | **dividido**: fica só a parte funcional | novo título "drm/bridge: dw-mipi-dsi: drain the read FIFO before a read", nome de arquivo novo, mesmo número. Sai o log do estado do painel (`log_state`, `st7703_state_regs`, `st7703_log_state()`) do `panel-sitronix-st7703.c`; fica o esvaziamento do FIFO de leitura do `dw-mipi-dsi.c` (com o seu `dev_warn` quando descarta palavras), de que a leitura do ID do 0031 depende |
| 0013 | **dividido**: fica só a parte funcional | novo título "phy: rockchip: inno-dsidphy: use the 2.5 GHz settings on PX30S", nome de arquivo novo, mesmo número. Sai o log da taxa de lane e da linha de tempos; a linha da revisão do SoC passa a `dev_dbg`; fica a detecção do PX30S, a tabela de 2,5 GHz e o clock de escape não invertido. Contexto regravado (tinha fuzz, tabela do RK3506) |
| 0014 | mantido | contexto regravado (deslocamento); o `DRM_DEV_INFO` da taxa de lane fica, como aprovado |
| 0015 | **saiu** (diagnóstico, aprovado) | — |
| 0016 | **saiu** (diagnóstico, aprovado) | — |
| 0017 | **saiu** (diagnóstico, aprovado) | — |
| 0018 | mantido | só contexto: o campo `log_state` e a linha dele na descrição do R36S V5 saíram com o 0012; o corpo diz isso |
| 0019, 0020 | mantido | contexto regravado (deslocamento; o 0020 sem o 0015 e o 0017 por perto) |
| 0021 | **saiu** (diagnóstico, aprovado) | junto saiu `CONFIG_INPUT_EVLOG=y` de `board/r36s/kernel.config` (a opção só existia com o patch) |
| 0022, 0024, 0025 | mantido | igual |
| 0026 | mantido | contexto regravado (tinha fuzz) |
| 0027 | mantido | igual |
| 0028 a 0030 | mantido | contexto regravado (deslocamento) |
| 0031 | mantido | só contexto: a leitura do ID não fica mais ao lado do `log_state` do 0012; o corpo diz isso |
| 0032 | mantido | volta a aplicar com o 0005 refeito, sem mudança |
| 0033 | **refeito** | `of_drm_get_panel_orientation()` virou `drm_of_get_panel_orientation()` em `<drm/drm_of.h>` (`b5a8b1f2a973`): troca da chamada e `#include <drm/drm_of.h>`; contexto do `Kconfig`, do `Makefile` e do `vendor-prefixes.yaml` regravado depois do 0005. O corpo diz o que mudou |
| 0034 | mantido | igual |
| 0035 | mantido | contexto regravado (deslocamento) |
| 0036 | **refeito** | `commit_flips_primary_plane()` recebe `struct drm_atomic_commit *` (antes `drm_atomic_state`, renomeado em `5164f7e7ff8e`); `for_each_oldnew_plane_in_state()`, `drm_atomic_commit()`, `drm_atomic_nonblocking_commit()`, `drm_show_fdinfo()` e os campos de `drm_file` usados existem iguais no 7.3.9; contexto do `drm_gem.h` regravado (tinha fuzz). O corpo diz o que mudou |
| 0037 | mantido | igual |

**API dos drivers de painel novos (K-18), conferida nos cabeçalhos do 7.3.9:**

- `panel-ga36mb-jd9366.c` (0005, 0032): `devm_drm_panel_alloc`, `drm_panel_add/remove`,
  `prepare_prev_first`, `mipi_dsi_dcs_write_buffer`, `mipi_dsi_dcs_read`,
  `mipi_dsi_dcs_set_display_off`, `mipi_dsi_dcs_enter_sleep_mode`, `mipi_dsi_attach/detach`,
  `mipi_dsi_get/set_drvdata`, `drm_connector_helper_get_modes_fixed`, `devm_of_find_backlight`
  e `of_device_get_match_data`: todos presentes, mesma assinatura. As funções DCS sem `_multi`
  continuam no 7.3.9 (não foram removidas). Sem mudança no código.
- `panel-generic-dsi.c` (0033): só a orientação mudou de nome (acima). O resto
  (`drm_panel_of_backlight`, `drm_panel_disable/unprepare`, `get_orientation`,
  `drm_mode_create`, `drm_mode_probed_add`, `drm_connector_set_panel_orientation`,
  `mipi_dsi_dcs_write`, `<linux/hex.h>`) existe igual.
- Nenhum dos dois chama `of_drm_find_panel()` (referência contada, `b71a623598d3`) nem
  implementa estado atômico de ponte (`atomic_create_state`), então essas mudanças não os
  atingem. Que compilam sem aviso só a compilação confirma (os dois estão em
  `OWN_DRIVER_FILES`: qualquer aviso falha o build).

**Outras referências aos patches que saíram:** os testes de `tests/unit/test_r36s_dts.py` e
`tests/unit/test_r36s_panel.py` que liam o 0015, 0016, 0017, 0021 e o log do 0012/0013 foram
trocados por testes de que eles saíram e de que a parte funcional ficou. Ficam como estão,
sem efeito no build: `board/r36s/diag/regdiff.py` (compara despejos de registradores e cita
o formato do 0017) e os arquivos de `docs/` que contam o bring-up.

### Configuração: `olddefconfig` do 7.3.9

Feito na árvore de rascunho com a série nova, na imagem `localhost/lume-cross` (só
`make <defconfig>`, `merge_config.sh` do fragmento e `make olddefconfig`, sem compilar
nada do kernel), igual ao script do `kernel.py`, e comparado com o `.config` do último
build 6.18.62 de cada console (`.cache/kbuild/<arch>/.config`, só lido). Nos dois consoles
**todas as opções dos fragmentos ficam com o valor pedido** (a mesma checagem do build:
nenhuma falta, nenhuma "is not set" ligada). Sem `DEBUG_INFO_BTF` nos dois, então o
`pahole` 1.26 do K-37 não é exigido.

O tamanho do `zImage`/`Image` não foi medido (exige compilar): fica para a 2.3.

| Console | Opção (6.18 → 7.3.9) | Toca | Proposta (decisão do usuário) |
|---|---|---|---|
| GA36 | `PREEMPT_NONE=y` → `PREEMPT_VOLUNTARY=y` | latência e vazão; o modelo de preempção do kernel padrão muda | No 7.3.9 `PREEMPT_NONE` só existe com `ARCH_NO_PREEMPT`, e o arm32 não tem `lazy`: sobram `voluntary` e `full`, e o `olddefconfig` escolhe `voluntary`. O K-20 previa isso só no arm64; vale também para o GA36. Proposta: aceitar `voluntary` como novo padrão (o mais perto do `none`); a variante `ga36/10-preempt-voluntary` passa a ser igual ao padrão (proposta: sair) e a `11-preempt-full` deve desligar `PREEMPT_VOLUNTARY` em vez de `PREEMPT_NONE` (e o `DEFAULT_CHOICE` do teste muda junto). Não alterado nesta tarefa |
| GA36 | `ATAGS=y`, `ATAGS_PROC=y` → ausentes (agora dependem de `EXPERT`, `db75f1637808`) | boot | O GA36 sobe com DTB anexado ao `zImage` e `ARM_ATAG_DTB_COMPAT=y` (que continua ligado): o descompressor passa a memória dos ATAGs para o DTB, e o kernel sempre recebe um DTB. `/proc/atags` some; nada no repositório o lê (o kexec usa `--dtb`). Proposta: aceitar e conferir no serial na 2.3 (boot pelo U-Boot de fábrica e pelo kexec) |
| GA36 | `RTC_HCTOSYS_TIME32_LIMIT=y` (nova, só 32 bits) | boot (relógio) | Recusa datas do RTC depois de 2038 ao acertar o relógio no boot. Proposta: aceitar |
| GA36 e R36S | `COMPAT_32BIT_TIME=y` | ports armhf (K-36) | Continua ligada: o vDSO de 32 bits segue disponível. Nada a fazer |
| GA36 e R36S | `SCHED_CACHE=y` (nova, padrão `y`) | escalonador, pouco código | Balanceamento por cache (K-21); nos dois SoCs há um só último nível de cache, efeito esperado nenhum (inferência). Proposta: manter o padrão e olhar o tempo de quadro na 5.x |
| GA36 e R36S | `DRIVER_DEFERRED_PROBE_TIMEOUT=10` (nova) | boot | Só vira Kconfig o padrão que já valia (10 s com módulos). Nada muda. Proposta: aceitar |
| GA36 e R36S | `HID_A4TECH`, `APPLE`, `BELKIN`, `CHERRY`, `CHICONY`, `CYPRESS`, `EZKEY`, `ITE`, `KENSINGTON`, `MICROSOFT`, `MONTEREY`, `REDRAGON` (y), `HID_LOGITECH` (m) → desligadas | tamanho (menor); controles e teclados | Deixaram de ser ligadas por padrão. Perde as correções desses teclados e, para controles, o `hid-microsoft` (Xbox sem fio por Bluetooth, vibração) e o `hid-logitech` (controles Logitech com vibração). Proposta: pôr `CONFIG_HID_MICROSOFT=m` e `CONFIG_HID_LOGITECH=m` nos dois fragmentos (módulo, carregado pelo udev, sem custo no boot); o resto fica desligado |
| GA36 e R36S | `GPIO_CDEV_V1=y` → desligada | tamanho | ABI antiga de GPIO; nada no repositório a usa. Proposta: aceitar |
| GA36 e R36S | `SND_SUPPORT_OLD_API=y` → desligada | tamanho | Proposta: aceitar |
| GA36 e R36S | `PROC_MEM_ALWAYS_FORCE` → `PROC_MEM_FORCE_PTRACE` | segurança | Escrever em `/proc/<pid>/mem` só com ptrace. Proposta: aceitar |
| GA36 e R36S | `SLUB_CPU_PARTIAL` ausente (slab com "sheaves", K-38) | memória | Muda como o slab guarda objetos por CPU. Proposta: aceitar e medir a memória livre na 5.x |
| GA36 e R36S | `PROC_SYSCTL` ausente | — | O símbolo saiu; `/proc/sys` vem com `SYSCTL=y` (`fs/proc/Makefile`). Nada muda |
| GA36 e R36S | `CRYPTO_DRBG`, `CRYPTO_JITTERENTROPY` (R36S: y; GA36: m) → desligadas | boot (um pouco menos), tamanho | O RNG da API de criptografia saiu do padrão. Proposta: aceitar |
| GA36 e R36S | `CRYPTO_LIB_AES_*`, `CRYPTO_LIB_GF128HASH`, `IO_URING_BPF`, `NET_DEVLINK`, `SKB_EXTENSIONS`, peças de NFS (`NFS_V4_0`, `PNFS_*`, `SUNRPC_BACKCHANNEL`) (novas, y) | tamanho (maior) | Reorganização das bibliotecas de criptografia e padrões novos de rede e NFS. Proposta: aceitar na 2.3 com o tamanho medido; um corte de tamanho (NFS, io_uring BPF) seria uma change própria |
| R36S | dezenas de plataformas e drivers novos do `defconfig` do arm64 embutidos (`ARCH_ASPEED`, `ARCH_BST`, `ARCH_R9A08G046`, `ARCH_TEGRA_238_SOC`, Apple, relógios e pinctrl de Qualcomm, PCIe da Xilinx, PolarFire, `DRM_INNO_HDMI`, `DRM_DW_DP`...) | tamanho do `Image` (maior) e initcalls no boot | Vêm do `defconfig` genérico do arm64, que o fragmento usa como base. Proposta: aceitar na 2.3 com o tamanho e o tempo de boot medidos; cortar as plataformas que não são Rockchip é uma change própria (toca o P-58, velocidade de boot) |
| R36S | vários drivers de rede de placa de servidor `y` → `m`; `IPV6` `m` → `y` | tamanho do `Image` (os de rede saem dele, o IPv6 entra) | Mudança do `defconfig` do arm64. Proposta: aceitar |
| R36S | `DMABUF_HEAPS=y`, heaps `CMA` e `SYSTEM` como módulo | memória (só se usado) | Cria `/dev/dma_heap` quando o módulo carrega. Proposta: aceitar (pode servir à `lume-gpu` depois) |
| R36S | `SWIOTLB_DEFAULT_SIZE_MB=64` (nova) | memória | O mesmo 64 MB que já era fixo no código; com 1 GB de RAM dentro do limite de DMA o swiotlb não deve ser alocado (inferência). Proposta: aceitar e conferir `dmesg` na 2.3 |
| R36S | `PT_RECLAIM=y` (nova) | memória (ganho) | Devolve tabelas de página vazias. Proposta: aceitar |
| R36S | `PREEMPT=y` (full) | latência | Continua `full`, o padrão do `defconfig`; `lazy` segue disponível na variante `12-preempt-lazy` |

### Variantes de `kernel/variants/`

- **Patches:** as 5 variantes do GA36 com patch (`e4-slow`, `e4-nonburst`, `e4-eotp`, `60hz`,
  `60hz-porch`) aplicam com `git apply --check` sobre a série nova (`panel-ga36mb-jd9366.c`
  e `sun6i_mipi_dsi.c`). As de `board.dtsi` (`ga36/e1`, `r36s/cpu-oc-test`) não dependem da
  série.
- **Fragmentos:** os de HZ, zram (`ZRAM_BACKEND_ZSTD`, `ZRAM_BACKEND_LZO`) e mitigações
  (`EXPERT`, `UNMAP_KERNEL_AT_EL0`, `MITIGATE_SPECTRE_BRANCH_HISTORY`,
  `HARDEN_BRANCH_PREDICTOR`, `HARDEN_BRANCH_HISTORY`) continuam com os mesmos símbolos no 7.3.9.
- **R36S, preempção (aprovado, K-20):** saíram `r36s/10-preempt-voluntary` e
  `r36s/11-preempt-none` (no arm64 o `voluntary` depende de `!ARCH_HAS_PREEMPT_LAZY` e o
  `none` de `ARCH_NO_PREEMPT`: nenhum dos dois existe). Nenhuma virou `lazy`, porque a
  `12-preempt-lazy` já existe. O teste `tests/unit/test_kernel_variants.py` foi ajustado.
- **GA36, preempção:** ver a primeira linha da tabela de configuração. As duas variantes
  ainda são válidas para o build (a checagem do fragmento passa), mas a `10-preempt-voluntary`
  vira igual ao padrão. Fica para a decisão do usuário.

### `dt-validate`

Rodado como o `build_dtbs` do `kernel.py` (o mesmo `cpp`, `dtc` com as mesmas opções,
`dt-mk-schema` dos bindings da árvore com a série nova e um `dt-validate` para todos), na
imagem `localhost/lume-cross`, sobre `board/<console>/dts` (e `board/r36s/dts-vendor`):

- **GA36:** 2 DTBs, `dt-validate: no errors`.
- **R36S:** 1 DTB de `board/r36s/dts` e 169 de `board/r36s/dts-vendor`, `dt-validate: no errors`.

Para repetir: `cache/tmp/distro-upgrade-2.2/dtbs.sh` (o `_DTBS_SCRIPT` com os valores do
console) rodado na `localhost/lume-cross` com a árvore em `/linux`, os DTS em `/dts` e
`/vendor` e a saída em `/out`; o `lume build kernel` refaz o mesmo passo no build.

## Patches do Mesa (tarefa 3.1)

Os 4 patches de `aports/mesa` (`23575`, `riscv64-tls`, `llvm22-armhf` e `lume-gpu-0001`)
contra o Mesa 26.3.1, feito em 2026-12-18, com as mesmas classes da tabela acima.

### Como foi feito

- **Tarball:** `mesa-26.3.1.tar.xz` de `archive.mesa3d.org`, sha512
  `9d56fe98a0b3199f…26272`, igual à linha do `sha512sums` do APKBUILD do Alpine 3.25
  (`main/mesa`, ramo `3.25-stable`, lido do GitLab do Alpine no mesmo dia). Os dois patches
  do Alpine que o projeto carrega (`23575` e `riscv64-tls`) são idênticos aos do 3.25 (mesma
  sha512).
- **Aplicação:** a árvore extraída num repositório git de rascunho, cada patch passando por
  `git apply --check` (sem fuzz) e por `patch -p1 --dry-run -F0`, que é como o
  `default_prepare` do abuild (`patch -p1 -i`) e o `glibc_base.py` (`patch -p1 -i`, a mesma
  série) aplicam. O que falhou passou por `git apply --check -R` (um reverso limpo indica
  que a mudança já está no upstream).

### Tabela

| Patch | Título | O que toca | Resultado | Evidência | Destino |
|---|---|---|---|---|---|
| `23575` | dri: Add Rockchip EBC to kmsro drivers (MR 23575, Alpine) | `dril_target.c`, `dril/meson.build` | Aplica com contexto (deslocamento de 76 linhas no `dril_target.c`; o `meson.build` igual) | `git apply --check` e `patch -F0` limpos; o MR não aparece nas notas do 26.2.0, 26.3.0 e 26.3.1, e o Alpine 3.25 o mantém | Fica (Alpine) |
| `riscv64-tls` | meson: sem probe de TLS no riscv64 (issue 11729, Alpine) | `meson.build` | Aplica com contexto (deslocamento de 144 linhas) | `git apply --check` e `patch -F0` limpos; o Alpine 3.25 o mantém. Só vale para riscv64, que não é alvo, mas fica para a série seguir a do Alpine | Fica (Alpine) |
| `llvm22-armhf` | gallivm: Fix armhf build against LLVM 22 | `lp_bld_misc.cpp` | Incorporado | `git apply --check` falha e o `-R` aplica limpo (o 26.3.1 já tem `for (auto f = features.begin();`, linha 333); `docs/relnotes/26.2.0.rst`, linha 378: "gallivm: Fix armhf build against LLVM 22"; o Alpine 3.25 tirou o patch | Sai |
| `lume-gpu-0001` | panvk: give VK_KHR_display the KMS device of the display | `panvk_physical_device.h`, `panvk_wsi.c` | Refeito (conflito de contexto) | O hunk do `panvk_wsi_init()` não aplicava: o 26.3.1 passa `&instance->drirc.options` no lugar de `&instance->dri_options`. Refeito só com o contexto novo e o cabeçalho do `.h` na linha 58; a lógica é a mesma. `wsi_device_init()` mantém o parâmetro `int display_fd`, o PanVK do 26.3.1 ainda passa `-1` e não procura o dispositivo de display por conta própria; `panvk_wsi_init()`/`panvk_wsi_finish()` continuam chamados uma vez cada no `panvk_physical_device.c`. O patch novo passa no `git apply --check` e no `patch -F0` sem deslocamento | Fica, refeito (sha512 nova no APKBUILD) |

### LLVM

- **Escolha:** `llvm23`, a mesma do APKBUILD do Mesa do Alpine 3.25 (`_llvmver=23`). O
  `_llvmver=22` do `aports/mesa` só seguia o Alpine 3.24, sem fixação de propósito. O
  `llvm21` (21.1.8) continua no 3.25, mas o Mesa do Alpine não o usa.
- **Onde entra:** só no build: no x86_64 (vm) o llvmpipe linka a `libLLVM` 23; no aarch64
  ela só serve aos programas de build (`mesa_clc`, `vtn_bindgen2`, `panfrost_compile`); no
  armv7 nada de LLVM. Os consoles continuam sem nenhuma `libLLVM` instalada. O `libclc-dev`
  passa a `libclc-dev~23`, como no Alpine, para casar com o LLVM.
- O 26.3 já trata o LLVM 23 (`gallivm: adapt for JITLink in LLVM 23`, levantamento M-09).

### Risco para a prova no aparelho (M-04)

O 26.3 liga AFBC por padrão nas imagens de WSI do PanVK (`panvk: Enable AFBC for WSI images
by default`). Com o `lume-gpu-0001`, o Vulkan do R36S apresenta direto no display
(`VK_KHR_display`) pelo VOP do PX30, e não está confirmado que esse VOP aceita AFBC no
scanout. A prova da 5.2 tem de conferir **a imagem** do PSP em Vulkan (tela preta, quebra,
cores, gama pela ordem nova `UNORM` antes de `SRGB`), nunca só os quadros. O 26.3.1 tem um
interruptor para o teste: `PANVK_DEBUG=wsi_no_afbc` (`panvk_instance.c`, linha 50; usado no
`panvk_physical_device.c`, linha 1142) tira o AFBC só das imagens de WSI. Se a imagem
quebrar e o interruptor resolver, o caminho é fixar isso no projeto (ambiente do PPSSPP ou
um `lume-gpu-0002`), não voltar o Mesa.
