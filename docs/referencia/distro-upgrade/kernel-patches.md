# Série de patches do kernel no 7.3.9 (distro-upgrade, tarefa 2.1)

Classificação da série `kernel/patches/` (36 patches, 0001 a 0037, sem o 0023) sobre o
`linux-7.3.9` pristino, como manda o design D2. Feita em 2026-12-18.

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

## Patches do Mesa (tarefa 3.1)

Esta seção é preenchida pela tarefa 3.1 (os 4 patches de `aports/mesa` contra o Mesa
26.3.1: `23575`, `llvm22-armhf`, `riscv64-tls` e `lume-gpu-0001`), com as mesmas classes e
colunas da tabela acima.

| Patch | Título | O que toca | Resultado | Evidência | Destino proposto |
|---|---|---|---|---|---|
| (3.1) | | | | | |
