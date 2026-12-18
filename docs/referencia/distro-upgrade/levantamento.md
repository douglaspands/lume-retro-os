# Levantamento do upgrade da distro: Alpine 3.25, kernel 7.3.9, Mesa 26.3.1

Tarefa 1.1 da change `distro-upgrade`. Lido em 2026-12-18. Serve de entrada para a tabela de patches (2.1, 2.2, 3.1) e diz o que conferir nas provas (2.3 e 5.1).

**Revisão de 2026-12-18:** a change saiu sem A/B (decisão do usuário, design D5). Onde o texto diz "medir no A/B" ou "5.1 e 5.2", leia "conferir na prova da 2.3 (kernel) ou da 5.1 (imagem nos dois consoles)". As medidas com número (fps, bateria, tempo) ficam para o A/B adiado, registrado como pendência na 5.2.

## Como ler

- **Escopo:** só o que toca os nossos chips e drivers: R36S (RK3326/PX30, Mali-G31 com `panfrost`/PanVK, PMIC e codec RK817, DSI com ST7703) e GA36 (A33, Mali-400 com `lima`, DSI com JD9366, PMIC AXP). O que não toca ficou de fora.
- **Rótulos:** cada achado tem um ID (`K-nn` kernel, `M-nn` Mesa, `S-nn` sistema, `L-nn` série), a **fonte** e o que **medir** no A/B. Onde a fonte não foi lida, o texto diz **não confirmado**. Inferência minha vem marcada como **inferência**.
- **Base de comparação do kernel:** o histórico por arquivo do mainline entre `v6.18` e `v7.3` (cgit do kernel.org, links `log ...` no fim). O Lume usa o 6.18.62, que já tem as correções de estável do 6.18.y: o que for só correção pode já estar nele.
- **Versão de cada commit:** o cgit mostra a data do commit, não a série. Ela só aparece onde uma página do kernelnewbies a diz. A data de um commit pode estar uma série antes da que o recebeu. Um commit citado como `abcdef123456` abre em `https://git.kernel.org/torvalds/c/abcdef123456`.
- **Datas de lançamento lidas:** 6.19 em 2026-02-08, 7.0 em 2026-04-12, 7.2 em 2026-08-16 (páginas do kernelnewbies); a página do 7.3 foi atualizada em 2026-10-11 (a data do lançamento não está na página); 7.1 não lida. Mesa 26.2.0 em 2026-08-05, 26.3.0 em 2026-11-09, 26.3.1 em 2026-11-18.
- **Tolerância do A/B (design D5):** fps −3%, launcher +100 ms, memória −10 MB, primeiro quadro do port +200 ms. A imagem, o som e os botões são conferidos pelo usuário.

## Versões do Alpine 3.25 conferidas no índice

Lidas do `APKINDEX` do 3.25 (aarch64, `main` e `community`) em 2026-12-18. O índice do armv7 não foi lido.

| Pacote | 3.25 | Observação |
|---|---|---|
| `linux-lts` | 7.3.9-r0 | também existem `linux-stable` 7.3.8-r0 e `linux-lts6.18` 6.18.68-r0 |
| `mesa` e subpacotes | 26.3.1-r0 | `mesa-vulkan-panfrost`, `mesa-gbm`, `mesa-egl`, `mesa-gles` |
| `busybox` | 1.38.0-r9 | |
| `openrc` | 0.64.3-r1 | |
| `eudev` | 3.2.15-r0 | |
| `networkmanager` | 1.58.1-r1 | |
| `bluez` | 5.88-r0 | |
| `bluez-alsa` (e `-openrc`, `-utils`) | 5.0.0-r0 | renomeia binários (S-07) |
| `sdl3` / `sdl2-compat` | 3.4.20-r0 / 2.32.74-r0 | |
| `exfatprogs` | 1.4.5-r0 | |
| `rust` | 1.100.1-r0 | |
| `llvm` (meta) | 23-r0 | existem `llvm20` 20.1.8, `llvm21` 21.1.8, `llvm22` 22.1.8 e `llvm23` 23.1.6 (ver S-09) |
| `libdrm` / `vulkan-loader` | 2.4.134-r0 / 1.4.360-r0 | |
| `kmod` / `util-linux` / `musl` | 34.4-r0 / 2.42.4-r3 / 1.2.6-r7 | |

Fonte: [índice main aarch64](https://dl-cdn.alpinelinux.org/alpine/v3.25/main/aarch64/APKINDEX.tar.gz) e [índice community aarch64](https://dl-cdn.alpinelinux.org/alpine/v3.25/community/aarch64/APKINDEX.tar.gz).

---

## 1. Kernel 6.19 a 7.3

Fontes gerais: kernelnewbies [6.19](https://kernelnewbies.org/Linux_6.19), [7.0](https://kernelnewbies.org/Linux_7.0), [7.1](https://kernelnewbies.org/Linux_7.1), [7.2](https://kernelnewbies.org/Linux_7.2), [7.3](https://kernelnewbies.org/Linux_7.3); LWN, janelas de merge do [6.19](https://lwn.net/Articles/1048869/) e [parte 2](https://lwn.net/Articles/1049424/), [7.0](https://lwn.net/Articles/1057769/) e [parte 2](https://lwn.net/Articles/1058664/), [7.1](https://lwn.net/Articles/1067250/) e [parte 2](https://lwn.net/Articles/1067785/), [7.2](https://lwn.net/Articles/1078068/) e [parte 2](https://lwn.net/Articles/1078539/), [7.3](https://lwn.net/Articles/1089244/) ("The beginning of the 7.3 merge window") e [parte 2](https://lwn.net/Articles/1089791/) ("The rest of the 7.3 merge window"). Só os dois do 7.3 tiveram o título lido; os outros pares estão na ordem em que o kernelnewbies os lista.

### 1.1 SoCs: clocks, cpufreq, térmico, energia e suspensão

**K-01. O A33 quase não mudou.**
- **Achado:** entre `v6.18` e `v7.3` não há commit em `drivers/clk/sunxi-ng/ccu-sun8i-a23-a33.c`, em `arch/arm/mach-sunxi` (inclui o `platsmp.c` do patch 0027), em `drivers/cpufreq/cpufreq-dt.c` nem em `sun8i-a23-a33.dtsi`. O `sun8i_thermal.c` tem 1 commit (`b08e97bee0e1`, tira `fast_io` do regmap).
- **Fonte:** [log sunxi-ng](#fontes-do-kernel) (0 commits no arquivo do A33), [log platsmp](#fontes-do-kernel), [log sun8i_thermal](#fontes-do-kernel).
- **Esperado/medir (5.1):** o patch 0027 aplica igual. Boot do GA36 e frequências em repouso e em jogo iguais às da imagem de hoje (conferir contra `docs/referencia/a33-clocks.md`).

**K-02. O `sunxi-ng` mudou helpers compartilhados.**
- **Achado:** 12 commits no diretório, nenhum específico do A33, mas `4bcba49984ff` ("mux: fix determine helper rate propagation", 2026-07-24) e `7bbbfcd4e495` ("div: add read-only operation support") mexem em helpers que o CCU do A33 usa.
- **Fonte:** [log sunxi-ng](#fontes-do-kernel).
- **Esperado/medir (5.1):** nenhuma troca de taxa; ler `clk_summary` (CPU, DRAM, GPU, DSI) depois do boot e depois de uma troca de frequência, nas duas imagens.

**K-03. Clocks do RK3326: nada específico, mas o `clk.c` mudou (patch 0025).**
- **Achado:** `drivers/clk/rockchip` teve 23 commits, nenhum no PX30 (são RK3506, RV1126B, RV1103B, RK3588 e RK3576). O `clk.c`, que o patch 0025 altera, ganhou `826eaa8f5bac` (`rockchip_clk_register_armclk_multi_pll`) e os auxiliares de GRF `32d1d88c4165` e `28820fc7983b`, mais a conversão `kmalloc_obj` (K-35). O `rockchip_thermal.c` só perdeu uma mensagem de erro (`55c16e15ff9f`).
- **Fonte:** [log clk rockchip](#fontes-do-kernel), [log clk.c](#fontes-do-kernel), [log rockchip_thermal](#fontes-do-kernel).
- **Esperado/medir (5.2):** o 0025 deve aplicar com ajuste de contexto. Conferir no `clk_summary` que o divisor fracionário continua com a entrada em 600 MHz ou menos (DSI e I2S).

**K-04. Domínios de energia do Rockchip (`pmdomain`).**
- **Achado:** 8 commits de correção: `861d21c43c98` (init do genpd como ligado antes do regulador pronto), `8d2cacb20eb1` (erro de regulador em `-EPROBE_DEFER` fica quieto), e, já no fim, `4c0d69d677cf`, `d8b384777066` e `4c66c423593e` (propaga erro de subdomínio, vaza clock, erros de clock na attach). O PX30 tem domínios de GPU e de vídeo.
- **Fonte:** [log pmdomain rockchip](#fontes-do-kernel).
- **Esperado/medir (5.2):** ordem de probe na `dmesg`, GPU ligando e desligando, bateria em repouso por 30 min e suspender e acordar 3 vezes sem erro de domínio.

**K-05. `cpufreq`: padrões de min/max e governadores.**
- **Achado:** no núcleo, `743a3cddb1f0` (valores padrão de `policy->min/max` para todos os drivers) e `8c83947c5dbb` (min/max inicial vira pedido de QoS), `9801be8bef65` (evita chamadas redundantes a `target()` se os limites não mudaram), `a9029dd55696` (corrida entre hotplug e suspensão no reboot), `6db0f533d320` (tabela ordenada preservada na suspensão). No schedutil: `3bff8f8e95fd` (estouro do rate limit), `f0a3f042293a`, `9ef450ca74e4`. Nos governadores clássicos (o GA36 liga `ondemand`, `conservative` e `userspace`): `91f5d698478f` e `24fc5870808d` (corridas e salto de `nice`), `6a28fb8cb28b` (conservative zera `requested_freq` quando os limites mudam). Em `cpufreq-dt-platdev.c` só entraram listas de outras plataformas.
- **Fonte:** [log cpufreq.c](#fontes-do-kernel), [log schedutil](#fontes-do-kernel), [log cpufreq_governor](#fontes-do-kernel), [log cpufreq-dt-platdev](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** o mecanismo do projeto que fixa o clock (`scaling_min_freq`, `scaling_max_freq`) deve seguir valendo, inclusive depois de suspender. Comparar a residência por frequência no launcher e num jogo, e a bateria em repouso.

**K-06. Núcleo térmico.**
- **Achado:** `d33e89d12295` ("Suspend thermal zones later and resume them earlier"), `45b859b07282` (corridas entre remoção de zona e resume), reforma do registro de cooling devices (`298a2d461f1f`, `876bb45f3693`, `27559121b2e3`, junho de 2026), duas reversões de agosto (`aa4174127fe6`, `1087c29d9c5f`, a alocação dinâmica da classe térmica) e `ec0d89150a93` (step_wise, 2026-09-22). O `thermal_of.c` ganhou ID de cooling device no `cooling-spec`.
- **Fonte:** [log thermal_core](#fontes-do-kernel), [log thermal_of](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** a temperatura no jogo pesado igual (tolerância do D5), os trip points e os cooling maps dos DTS dos dois consoles no mesmo efeito (ler `thermal_zone*/trip_point_*` e `cooling_device*/cur_state`), e a ordem na suspensão.

**K-07. Suspensão e PM do núcleo.**
- **Achado:** `4fb352df14de` (a fila do runtime PM deixa de ser congelável), `bf8867eae17f` (acordar durante o sync de arquivos na suspensão), `eef1d74bf88f` (`runtime_error` só se o callback de suspend falhar), `cb258d651d74` (desbloqueia o runtime PM se o prepare falha), watchdog do DPM (`3edbf62df6c2` sysctl, `dca82e209e5c` pode vir desligado, `058c1ac0e6f6` renomeia o prefixo dos parâmetros de módulo para `pm`).
- **Fonte:** [log drivers/base/power](#fontes-do-kernel), [log kernel/power](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** suspender e acordar 3 vezes sem travar e com o tempo de volta igual. Conferir se a `cmdline` do projeto usa algum parâmetro `dpm_watchdog*` (o prefixo mudou; **não confirmado** se usa).

**K-08. `cpuidle` e QoS de acordar.**
- **Achado:** reforma dos governadores `teo` e `menu` (`a971f984b845`, `f36de72673ad`, `e57c2bf2e89d`, `106a2662e655`), `e5c9ffc6ae1b` (pula o governador se só há um estado de idle), `68ff4a3ccda9` (latência de saída pode passar da residência-alvo) e o limite de QoS de acordar do sistema (`a4e6512a79d8`, `2b8d59474239`, `99b42445f4a4`).
- **Fonte:** [log cpuidle](#fontes-do-kernel), [log kernel/power](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** bateria em repouso por 30 min e latência de volta do suspend (primeiro quadro depois do wake). Quais estados de idle os dois SoCs expõem: **não confirmado**.

**K-09. GPIO e pinctrl do Rockchip (botões, amplificador, fone).**
- **Achado:** `7ca497be0016` ("gpio: rockchip: Stop calling pinctrl for set_direction") muda quem configura o mux ao definir a direção do pino; `45fe45924543` (pino adiado) e as demais entradas do `pinctrl-rockchip.c` são de outros SoCs.
- **Fonte:** [log pinctrl-rockchip](#fontes-do-kernel).
- **Esperado/medir (5.2):** botões, detecção do fone, amplificador do alto-falante e backlight funcionando depois do boot (conferência do usuário).

**K-10. PMIC do A33 (AXP): desligar.**
- **Achado:** `3756bf05c963` ("mfd: axp20x: Preserve other control bits when powering off", 2026-07-30) muda o registrador de desligamento. `axp20x-regulator.c` sem mudança; o `axp20x_battery.c` só teve a troca de exports do IIO (K-25).
- **Fonte:** [log axp20x](#fontes-do-kernel).
- **Esperado/medir (5.1):** `poweroff` e `reboot` do GA36 (a nota do projeto sobre o desligamento esporádico no reboot continua valendo): repetir pelo menos 10 reboots e 3 desligamentos.

**K-11. DTS upstream do PX30 e do A33.**
- **Achado:** só placas de terceiros (Ringneck, Cobra, Engicam) e a correção `f45385c51114` no `rk3326-odroid-go3.dts`, que trocou `pinctrl = <&mux_en_pins>` por `pinctrl-0` e `pinctrl-names`. O DTS do R36S do projeto não tem esse padrão (busca por `pinctrl = <` nos DTS do repositório sem resultado). Em `Documentation/devicetree/bindings`, `arm/rockchip.yaml`, `arm/sunxi.yaml` e `vendor-prefixes.yaml` mudaram muito (89 commits no último), então os patches 0001, 0002, 0007 e 0008 devem precisar de ajuste de contexto, não de reescrita.
- **Fonte:** [log DTS rockchip](#fontes-do-kernel), [log vendor-prefixes](#fontes-do-kernel), diff do `rk3326-odroid-go3.dts` entre `v6.18` e `v7.3`.
- **Esperado/medir:** `dt-validate` dos DTS dos dois consoles (task 2.2).

### 1.2 `panfrost`, `lima` e o núcleo do DRM

**K-12. `panfrost` (kernel): UAPI nova e correções.**
- **Achado:** 41 commits. Contextos de job (`6aa8bc58ac88`, `a017f7b86051`), versão do driver sobe para 1.6 (`0823bd894278`), ioctl `PANFROST_SYNC_BO` (`7be45f548976`), consulta de flags do BO (`d17592e61fa8`), mapeamento cacheável write-back (`62eedf1ccba5`), `dma_buf` próprio (`3ae6637378e6`), coerência exposta ao userspace (`2396d65d94fc`), huge tmpfs opcional (`c12e9fcb5a5a`, o `panfrost_transparent_hugepage`), vazamento de página com THP (`b49c35ba0ce1`), `wait_bo` (`459d75523b71`), erros de submit e de probe (`616c5b6fe3ad`, `16dd7e030501`), reset sem religar IRQ de job (`42e7ab3bace0`). Os commits de RZ/G2L e RZ/G3 são de outros SoCs.
- **Fonte:** [log panfrost](#fontes-do-kernel), [kernelnewbies 6.19](https://kernelnewbies.org/Linux_6.19) (seção `panfrost`, "Introduce panfrost jm contexts").
- **Esperado/medir (5.2):** o Mesa 26.3 pode usar `SYNC_BO` e os mapas write-back no G31, o que muda o custo de CPU em uploads. Medir PSP (Vulkan e OpenGL), N64 e um port pesado: fps, CPU e RSS. Conferir `drm_version` e erros de GPU na `dmesg`.

**K-13. Escalonador do DRM (`drm_sched`): política `fair` entrou e foi revertida como padrão.**
- **Achado:** em abril de 2026 entraram a política `fair` e a fila única (`2fa4d8e2c109`, `45c211ddf92a` troca o padrão, `77a6809f1dc3` tira FIFO e RR, `2833a0512b4c`/`285eab7f55ae`/`098fe077ec02` tiram `num_rqs` do `panfrost` e do `lima`). Em 2026-08-11 vieram as reversões (`2bbea6b819be`, `9e9da8625427`, `67cf83ac8316`, `c41282f9ca22`, `b9f3f3f00bc8` no `lima`, `c9126bf8fcb5` no `panfrost`) e `9a11db688720` ("Mark fair policy as experimental"). Depois, `2ab510e63197` (2026-09-16, corrida do tempo virtual) e `a58f317c1ca0` ("Free all finished jobs at once"). Pelos títulos, a política padrão voltou ao que era antes; **não confirmado** no 7.3.9 (li só os títulos).
- **Fonte:** [log drm scheduler](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** a latência de submissão de job no `lima` e no `panfrost` igual; olhar quadros perdidos e o pior quadro em jogo.

**K-14. `lima` (kernel) e o patch 0035.**
- **Achado:** só 7 commits no driver, nenhum funcional além de `3b3bce4a692a` ("call drm_mm_init() with a valid allocation range", 2026-06-30). Os outros são a conversão `kmalloc_obj` (K-35), `drm_print.h` e o par `num_rqs` com a reversão (K-13). O 0035 mexe em `lima_drv.c/.h`, `lima_gem.c`, `lima_sched.c/.h`, exatamente os 4 arquivos tocados pela conversão `kmalloc_obj`.
- **Fonte:** [log lima](#fontes-do-kernel).
- **Esperado/medir (5.1):** o 0035 aplica com contexto ajustado. A saída de `fdinfo` (tempo de GPU e memória por cliente) tem de seguir igual, porque o HUD do projeto lê esses campos.

**K-15. Núcleo do DRM e o patch 0036 (`fdinfo` de page flips).**
- **Achado:** o 0036 mexe em `drm_file.c`, `drm_file.h`, `drm_gem.h`, `drm_plane.c`, `drm_atomic_uapi.c` e `drm_gem_dma_helper.h`. Todos mudaram: `drm_atomic_uapi.c` (27 commits: colorop e pipeline de cor, `5164f7e7ff8e` renomeia `drm_atomic_state` para `drm_atomic_commit` em 2026-05-04, `4d4be202165e` e `9eb1a393c89a` corrigem vazamentos no caminho de `PAGE_FLIP_EVENT`), `drm_file.h` (`fec2c3c01f1c` troca o idr de syncobj por xarray), `drm_gem.h` (helpers de huge tmpfs `6e0b1b82017b`, lock do LRU no `drm_device` `379e8f1ca5e9`), `drm_file.c` (uma correção e a reversão dela). Só o `drm_gem_dma_helper.h` ficou igual.
- **Fonte:** [log drm_atomic_uapi](#fontes-do-kernel), [log drm_file.c](#fontes-do-kernel), [log drm_file.h](#fontes-do-kernel), [log drm_gem.h](#fontes-do-kernel), [log drm_plane.c](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** o 0036 tem a maior chance de precisar ser refeito entre os patches do DRM. Depois: contador de page flips por cliente em `fdinfo` coerente com 60 Hz num jogo.

### 1.3 DSI e painéis

**K-16. Ponte `dw-mipi-dsi`, cola do Rockchip e PHY: patches 0011 a 0020.**
- **Achado:**
  - `dw-mipi-dsi.c` (patches 0012, 0015, 0017, 0020): 5 commits, incluindo `5164f7e7ff8e` (renomeia `drm_atomic_state`), `846f26c36da0` (`atomic_create_state`) e `be19b43f92fa` (vazamento de ponte se o attach falha).
  - `dw-mipi-dsi-rockchip.c` (0014, 0019): `6dd6949c76af` (suporte ao RK3368) e `cabeacc7eadc` (RK3506) mexem nas tabelas por SoC onde o 0019 põe a taxa de lane e os tempos de transição; `640c55fc147f` tira a dependência dos simple helpers. O YAML `rockchip,dw-mipi-dsi.yaml` ganhou RK3368 e RK3506 (`2b756d321bf9`, `3af0f4d5d433`).
  - `phy-rockchip-inno-dsidphy.c` (0011, 0013, 0014): 1 commit, `785a9d5bb145` (RK3506); o YAML `rockchip,px30-dsi-dphy.yaml` também (`323c5c05a0a0`).
- **Fonte:** [log dw-mipi-dsi](#fontes-do-kernel), [log dw-mipi-dsi-rockchip](#fontes-do-kernel), [log inno-dsidphy](#fontes-do-kernel).
- **Esperado/medir (5.2, na janela J1):** a série 0010 a 0020 é a mais sensível do R36S. Esperar conflito de contexto nos 0014 e 0019 e nos YAML. A prova é a tela: imagem estável, sem piscar, sem erro de DSI na `dmesg`, também depois de suspender e acordar. A conferência é do usuário.

**K-17. ST7703 e o painel do R36S V5: patches 0010, 0012, 0016, 0018, 0031.**
- **Achado:** 3 commits em `panel-sitronix-st7703.c`: `4c0fe6422f3a` (novo painel inferior do AYANEO Pocket DS, 2026-07-27, na mesma tabela onde o 0010 inclui o R36S V5), `b5a8b1f2a973` (`drm_of_get_panel_orientation`) e `995832b2cebe` (cabeçalhos de device-id). O YAML `rocktech,jh057n00900.yaml` do 0009 também mudou (`9836f0236b43`).
- **Fonte:** [log st7703](#fontes-do-kernel).
- **Esperado/medir (5.2):** conflito de contexto na tabela de painéis; mesma prova de tela do K-16.
**K-18. API do DRM mudou em volta dos painéis novos (patches 0005 e 0033).**
- **Achado:** os dois patches adicionam arquivos novos (`panel-ga36mb-jd9366.c`, `panel-generic-dsi.c`) que compilam contra a API do 7.3. O que mudou na API: `5164f7e7ff8e` (`drm_atomic_state` vira `drm_atomic_commit`), "Switch to atomic_create_state" (Maxime Ripard, junho de 2026, vários drivers), `b71a623598d3` (`of_drm_find_panel()` devolve referência contada, 2026-07-20), `ac7e1a9819d6` (`mipi_dsi_shutdown_peripheral_multi`). `panel/Kconfig` teve 40 commits e `panel/Makefile` 22 (drivers novos), então o contexto de inclusão dos dois patches muda. Que os dois arquivos compilam sem edição no 7.3: **não confirmado** (é o que a task 2.2 verifica).
- **Fonte:** [log panel/Kconfig](#fontes-do-kernel), [log drm_mipi_dsi.c](#fontes-do-kernel), [log drm_atomic_uapi](#fontes-do-kernel).
- **Esperado/medir (5.1):** compila; o painel do GA36 acende nos dois modelos (`panel1` e `panel2`).

**K-19. DRM do Allwinner (`sun4i`, tela do GA36).**
- **Achado:** 67 commits, a maioria de H6/DE3 (série do Jernej Skrabec). Os que tocam o caminho do A33 (backend, TCON e DSI): `25e90f486f5b` (backend e mixer viram o dispositivo de DMA), `79ac1c945ab8` (`drm_fb_dma_get_gem_addr()` nas camadas), `2d5e8c2167ab` (`normalize_zpos` no framebuffer, 2026-08-06), `9c90199b3963` ("tcon: Set output mux for DSI and LVDS", `sun4i_tcon.c`), `06277983eca4` e `127367ad2e0f` (ponteiro de erro e vazamentos), `34d85c43b6cb` e `b71a623598d3` no `sun6i_mipi_dsi.c`.
- **Fonte:** [log sun4i](#fontes-do-kernel).
- **Esperado/medir (5.1):** a imagem do GA36 sem artefato, 60 quadros por segundo estáveis, uso de CMA igual. O `9c90199b3963` mexe no mux do TCON: conferir que o A33 continua com a saída certa (é do `sun4i_tcon.c`, que o A33 usa).

### 1.4 Escalonador

**K-20. Modelos de preempção: no arm64 só sobram `full` e `lazy`.**
- **Achado:** o 7.0 reduz os modelos de preempção a `full` e `lazy` nas arquiteturas modernas (arm64, loongarch, powerpc, riscv, s390, x86). O arm32 do GA36 não está na lista. O repositório tem as variantes `kernel/variants/r36s/10-preempt-voluntary` e `11-preempt-none`, que deixam de ser opções válidas no R36S (a `12-preempt-lazy` segue). O GA36 mantém `10-preempt-voluntary` e `11-preempt-full`.
- **Fonte:** [kernelnewbies 7.0, seção 1.8](https://kernelnewbies.org/Linux_7.0) (a página recomenda dois artigos do LWN, "Revisiting the kernel's preemption models", partes 1 e 2; não abertos).
- **Esperado/medir (5.2):** a imagem de hoje escolhe um modelo que o 7.3 não oferece no arm64; o `olddefconfig` vai trocar. Anotar qual (task 2.2) e medir latência de quadro (PSP e N64) com `lazy` contra a imagem de hoje.

**K-21. EEVDF e balanceamento (6.19 a 7.2).**
- **Achado:** o 6.19 reintroduz `NEXT_BUDDY` no EEVDF e traz "proportional newidle balance"; o 7.1 refina (`more complex proportional newidle balance`, "clearing buddies for preempt_short", "preventing negative lag increase during delayed dequeue", "skipping SCHED_IDLE runqueues for SCHED_IDLE tasks"); o 7.2 traz "cache-aware scheduling" (co-localizar tarefas que compartilham o último nível de cache) e "SMT awareness for SD_ASYM_CPUCAPACITY". Nenhum dos dois SoCs é assimétrico nem tem SMT; o efeito do cache-aware em 4 núcleos com um único LLC: **inferência**, sem efeito.
- **Fonte:** kernelnewbies [6.19](https://kernelnewbies.org/Linux_6.19), [7.1](https://kernelnewbies.org/Linux_7.1) e [7.2](https://kernelnewbies.org/Linux_7.2), seções "Task scheduler".
- **Esperado/medir (5.1 e 5.2):** tempo de quadro no jogo (pior quadro e desvio), CPU do launcher; o limite de 3% de fps do D5 cobre a variação.

**K-22. cgroup: o 7.3 muda como o tempo de CPU é dividido entre cgroups.**
- **Achado:** o 7.3 reforma o escalonamento de cgroup ("flatten the pick"): novo parâmetro `cgroup_mode` com `up`, `max`, `concur` e `tasks`, padrão `concur`, e fila de execução única; o LWN diz que o comportamento antigo volta com uma configuração (`smp`, o rótulo exato **não conferido**; a mensagem do commit chama o comportamento tradicional de "smp"). Também melhora a latência de tarefas de fatia curta e corrige o escalonamento de cluster em capacidade assimétrica. O projeto usa cgroup v2 unificado, com um cgroup por jogo (`lume-run/src/proc.rs`, `rootfs/configure.sh`, `lume-power`).
- **Fonte:** [kernelnewbies 7.3, seções 1.3 e "Task scheduler"](https://kernelnewbies.org/Linux_7.3), [LWN, início da janela do 7.3](https://lwn.net/Articles/1089244/), [log kernel/sched, busca por `cgroup_mode`](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/kernel/sched?h=v7.3&qt=grep&q=cgroup_mode).
- **Esperado/medir (5.1 e 5.2):** o jogo no seu cgroup com o resto do sistema fora dele: conferir a fração de CPU que o jogo recebe (`cpu.stat`), o controlador de prioridade do `lume-power` (nice e `uclamp` por thread) e o ciclo de vida do cgroup (`cgroup.kill`). Se algo se comportar diferente, testar o modo antigo antes de culpar a imagem.

### 1.5 Entrada

**K-23. `xpad`.**
- **Achado:** 17 commits, quase todos IDs de controles novos (Razer, GameSir, 8BitDo Pro 2 `41363c27b850`, ZENAIM e outros) mais `6cdc46b38cf1` ("fix out-of-bounds access for Share button") e `7bc369cb3d3f` (PDP Marvel Xbox 360).
- **Fonte:** [log xpad](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** controle USB Xbox do usuário: reconhece e mapeia como antes.

**K-24. `hid`.**
- **Achado:** `be978be17296` e `2636afdf4a46` ("automatically initialize generic FF if no other FF is present"): controles HID sem driver próprio passam a ganhar force-feedback genérico (vibração). Na bateria de dispositivos HID: `7a3ac62473f2`, `4a58ae85c3f9` (várias baterias por dispositivo) e `d07644524b65`. Várias correções de segurança no `hid-core.c` (`a13cdb19fcb2`, `af1a9b65ebe8`, `a4bc41504690`, `28abce951343`).
- **Fonte:** [log hid-core](#fontes-do-kernel), [log hid-input](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** com um controle HID/Bluetooth: capacidades de FF em `evtest`, vibração em jogo, nível de bateria que o launcher mostra.

**K-25. `adc-joystick`, IIO e o núcleo de entrada (patches 0021 e 0022).**
- **Achado:** `ebf1d03dab96` ("iio: inkern: Use namespaced exports", 2026-07-05) toca `adc-joystick.c`, o arquivo do patch 0022 (e o `axp20x_battery.c`); `bb21ee31f575` corrige `iio_multiply_value` em `iio_read_channel_processed_scale`. No `input.c` (patch 0021): `35f0a0dceddc`, `876848ad2203`, `ceda733d49b8`, `34135f0540b4` (agosto de 2026: handler só inicia quando o dispositivo abre, eventos só com o dispositivo pronto), `ef166ce08801`. O driver do GA36 (0006) não usa IIO.
- **Fonte:** [log adc-joystick](#fontes-do-kernel), [log input.c](#fontes-do-kernel), [log iio/inkern.c](#fontes-do-kernel).
- **Esperado/medir (5.2):** extremos, centro e zona morta dos analógicos (`evtest`) iguais; o 0021 (diagnóstico) é candidato a sair com a aprovação do usuário (design D2.4).

**K-26. `gpio-keys` e o LRADC do A33.**
- **Achado:** `ed8a4ef29da3` (interrupção sem GPIO volta a usar `platform_get_irq()`) e `0b333ae1a530` (gpiolib legado opcional); `sun4i-lradc-keys.c` tem 0 commits (patch 0034 aplica igual); `drivers/input/joystick/Kconfig` e `Makefile` também 0 (patch 0006 aplica igual).
- **Fonte:** [log gpio_keys](#fontes-do-kernel), [log sun4i-lradc-keys](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** todos os botões respondem; no GA36, o botão segurado durante o boot continua sendo visto (patch 0034).

### 1.6 Áudio

**K-27. RK817: codec, I2S, MFD, regulador e carregador (patches 0024 e 0037).**
- **Achado:**
  - `rk817_codec.c` tem 0 commits: o 0024 aplica igual.
  - `drivers/power/supply/rk817_charger.c` só teve `6d5c18483f0c` (mensagens de erro), então o 0037 deve aplicar com pouco ajuste.
  - Em `rk8xx-core.c`, `rk8xx-i2c.c` e `rk808-regulator.c` entrou o RK801 (`156442eb6e44`, `3e10bbd9c8a6`) e `65290b24d8a5`.
  - O I2S do Rockchip mudou: `4263ed78c527` (nova ordem de enable dos clocks), `2d90ecdfa326` (hclk gerenciado e runtime PM), `be4f82d15235` (`-EPROBE_DEFER` do pinctrl), `1a3c8e289597` (reverte mudanças com `guard()` problemáticas).
- **Fonte:** [log rk817_codec](#fontes-do-kernel), [log rk817_charger](#fontes-do-kernel), [log rk8xx-core](#fontes-do-kernel), [log sound/soc/rockchip](#fontes-do-kernel).
- **Esperado/medir (5.2):** som no alto-falante e no fone sem estalo no início e depois de suspender (conferência do usuário), limite de carga (0037) acessível, carga só pelo conector DC como hoje.

**K-28. Codec do A33 e DMA `sun6i`.**
- **Achado:** `sound/soc/sunxi` tem 20 commits, quase todos mensagens de probe e conversões `dapm`. O que importa é o DMA que o áudio usa: `7178c3586ab4` ("Choose appropriate burst length under maxburst", 2025-12-23), `ab1150115e68` (descritores ao terminar o DMA), `c90b6973daa3` e `9096bdc8d930` (2026-09-10, leitura não atômica da posição e comportamento indefinido em `tx_status`, correções de última hora).
- **Fonte:** [log sound/soc/sunxi](#fontes-do-kernel), [log sun6i-dma](#fontes-do-kernel).
- **Esperado/medir (5.1):** sem xruns em jogo (contar `snd_pcm_*` underruns no log do RetroArch e do mixer), posição de reprodução estável, latência de áudio igual.

### 1.7 MMC e exFAT

**K-29. `dw_mmc` (cartão e eMMC do R36S): refatoração grande.**
- **Achado:** em 2026-02-23 entraram mais de 25 commits do Shawn Lin (remove `dw_mci_slot` e `dw_mci_board`, `dw_mci_alloc_host()`, PM no núcleo, `8ea84b50a95f` remove o alias `mshc`). Depois: `cc1060a18e04` e `0d944576c99e` (mapa de fase de clock), `6465a8bbb0f6` (runtime PM da fase interna), `ff6f0286c896` (auto-gating do clock de memória), `cb3fcb8d118b` (DMA em `STATE_DATA_BUSY`, 2026-07-06), `4bac6b89e3cc` (limiar de DMA configurável). O DTS do R36S usa os aliases `mmc0` e `mmc1`, não `mshc`.
- **Fonte:** [log dw_mmc](#fontes-do-kernel), [log dw_mmc-rockchip](#fontes-do-kernel).
- **Esperado/medir (5.2):** o cartão sobe na velocidade de hoje (`/sys/kernel/debug/mmc0/ios`), leitura e escrita sequenciais em MB/s, tempo de boot, e nenhum erro de CRC ou timeout na `dmesg` durante um PSP e um N64 (o cartão é o gargalo). A verificação de sha256 depois de copiar para o cartão segue obrigatória (notas do projeto sobre o leitor USB e sobre leituras instáveis).

**K-30. Núcleo do MMC e `sunxi-mmc` (GA36).**
- **Achado:** `sunxi-mmc.c` só teve `995832b2cebe`. No `drivers/mmc/core`: `c2afdd73e5ba` ("Skip to set the default 200mA SD current limit"), `e98f926e5a2d` (valida timings UHS/DDR/HS200 com barramento de 1 bit), `c7c6d4f51038` (reescrita com bloco único no retry), `263ff314cc56` e `3e487a634bc0` (data de fabricação).
- **Fonte:** [log mmc core](#fontes-do-kernel), [log sunxi-mmc](#fontes-do-kernel).
- **Esperado/medir (5.1):** modo e clock do cartão do GA36 iguais aos de hoje; leitura sequencial igual.

**K-31. exFAT: reforma grande (iomap).**
- **Achado:** 78 commits. Em fevereiro e março de 2026: alocação e mapeamento de vários clusters (`256694b22d01`, `286ae368871d`), `0914882bdda6` (menos escritas em mmap), `bf1797960c20` (fallocate). Em junho de 2026: E/S com buffer e direta via iomap (`82a81a7352bc`, `867b9c96dc83`), `b4b7fe2c7cbf` (`SEEK_HOLE`/`SEEK_DATA`), `03a43677ca91` (swap), `c7034e0bcb08` (serializa truncate com DIO). Correções que valem para o disco real: `4e163c39dd4e` (zera página pós-EOF), `866cba367541` (valida o bitmap de clusters de diretório), `1135704ed22f` (`valid_size` com mapeamento compartilhado, 2026-07-25), `942296784b2a` (preserva entradas secundárias no rename), `490529f66801` (troca `truncate_lock` por `inode_lock`, 2026-08-17). O kernelnewbies registra o mesmo para o [7.0](https://kernelnewbies.org/Linux_7.0) ("multi-cluster fetching"), o [7.1](https://kernelnewbies.org/Linux_7.1) e o [7.2](https://kernelnewbies.org/Linux_7.2) (iomap).
- **Fonte:** [log exfat](#fontes-do-kernel).
- **Esperado/medir (5.1 e 5.2):** o cartão do Lume é exFAT. Medir tempo de carga de ROM grande (ISO e CHD do PSP, N64), listagem de pastas grandes no launcher e leitura com `mmap`. Confirmar que o `fsck.exfat` do `exfatprogs` 1.4.5 não acusa erro num cartão que a imagem nova escreveu e a antiga lê (e o inverso). Uma regressão de dados aqui é grave: fica no limite da regra "perda grave bloqueia a troca".

### 1.8 USB

**K-32. `dwc2` e `phy-rockchip-inno-usb2` (OTG do R36S: patches 0029 e 0030).**
- **Achado:** `phy-rockchip-inno-usb2.c` teve 7 commits, e dois mexem no modo gadget, o mesmo caminho do 0030 (OTG sem sensor de VBUS): `028e8ca7b20f` ("fix disconnection in gadget mode") e `7d8f725b79e3` ("fix communication disruption in gadget mode", 2025-12-23); também `be29cd958f53` (simplifica o tratamento de `rockchip,usbgrf`), `2775541de058` e `864b3617df82`. O binding ganhou RK3528 (`c430f042f4ba`). No `dwc2`: `2b94b054ac49` e `b6ebcfdcac40` (travas na suspensão e no desligamento em modo periférico), `a52e4f2dff41` (resume em modo host), `bf1e90189a98` (sai do power down parcial ao trocar o pull-up).
- **Fonte:** [log inno-usb2](#fontes-do-kernel), [log dwc2](#fontes-do-kernel).
- **Esperado/medir (5.2, J1):** o 0030 pode ter parte do efeito já feita por `028e8ca7b20f`/`7d8f725b79e3`; classificar na 2.1. Provar OTG como dispositivo (cabo ao PC), como host (dongles Wi-Fi e Bluetooth) e a suspensão com o cabo ligado.

**K-33. `musb` do A33 e o núcleo do gadget (patch 0028).**
- **Achado:** `drivers/usb/musb` teve 12 commits, nenhum em `musb_gadget.c` nem em `sunxi.c`: o mais próximo é `3a3a48487344` ("host: clear stale RX interrupt on three-strikes error", lado host). No núcleo do UDC: `62911bc82b03` ("skip pullup() if already connected") e `67e511d2989e`.
- **Fonte:** [log musb](#fontes-do-kernel), [log udc/core.c](#fontes-do-kernel).
- **Esperado/medir (5.1):** o 0028 aplica igual; o gadget (cabo ao PC) enumera e transfere como hoje.

### 1.9 Arquitetura, configuração e build

**K-34. ARM de 32 bits: o A33 não está entre as plataformas obsoletas.**
- **Achado:** o 7.3 marca como obsoletas várias plataformas e recursos ARM de 32 bits (mv78xx0, axxia, Cortex-M, footbridge, RiscPC, sa1100, orion5x, PXA, dove, IWMMXT, BE8, ARM1136r0) e nada foi removido; o `mach-sunxi` não aparece. O LWN diz que ficam suportados "for at least the 7.3 release". Mudanças de padrão no mesmo conjunto: `db75f1637808` (`CONFIG_ATAGS` desligado por padrão), `30b1c4a34089` (`CONFIG_AEABI` por padrão) e `25900bd99d4d` (OABI só em StrongARM).
- **Fonte:** [log arch/arm](#fontes-do-kernel) (commits "mark ... as deprecated", julho de 2026), [LWN, início da janela do 7.3](https://lwn.net/Articles/1089244/).
- **Esperado/medir (5.1):** o `olddefconfig` do GA36 não perde nada de que ele dependa; conferir `ATAGS` (o U-Boot de fábrica entrega o DTB). Sem medida de desempenho.

**K-35. Conversão `kmalloc_obj` em todo o kernel: fonte provável dos conflitos mecânicos.**
- **Achado:** o 7.0 introduz `kmalloc_obj()` e família, e `69050f8d6d07` e `bf4afc53b77a` (2026-02-21) reescrevem as alocações do kernel inteiro, inclusive em `lima`, `drm_file.c`, `dw-mipi-dsi.c`, `clk/rockchip/clk.c`, `input.c`, `xpad.c`, `dw_mmc*.c`, `drivers/usb/musb`. Todo patch nosso que passa por uma linha de alocação nesses arquivos precisa de ajuste de contexto; os patches que só adicionam arquivos novos compilam, porque `kmalloc`/`kzalloc` seguem existindo (**inferência**; a 2.2 confirma compilando).
- **Fonte:** [kernelnewbies 7.0, seção 1.11](https://kernelnewbies.org/Linux_7.0) (recomenda o artigo do LWN "A safer kmalloc() for 7.0", não aberto); datas e hashes no cgit (links `log` no fim).
- **Esperado/medir:** nada em tempo de execução; é só trabalho de refazer contexto.

**K-36. `CONFIG_COMPAT_32BIT_TIME` no vDSO (7.3).**
- **Achado:** o 7.3 passa a oferecer as funções de tempo de 32 bits do vDSO só com `CONFIG_COMPAT_32BIT_TIME`. O efeito num kernel arm32 puro (GA36) e em ports armhf antigos com `time_t` de 32 bits: **não confirmado**.
- **Fonte:** [kernelnewbies 7.3, seção "Core (various)", item "VDSO"](https://kernelnewbies.org/Linux_7.3).
- **Esperado/medir (5.1):** depois do `olddefconfig`, ler no `config.gz` se a opção está ligada; abrir um port armhf da base glibc (que usa `time64` desde o Debian 13, **inferência**) e conferir o relógio.

**K-37. Requisitos mínimos de build do 7.3.**
- **Achado:** `Documentation/process/changes.rst` entre `v6.18` e `v7.3`: `pahole` mínimo vai de 1.16 para **1.26** (1.22 para BTF de módulos), Clang opcional de 15.0.0 para 17.0.1, Rust opcional de 1.78.0 para 1.85.0, `bindgen` de 0.65.1 para 0.71.1. GCC segue em 8.1.
- **Fonte:** [`changes.rst` em v7.3](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/tree/Documentation/process/changes.rst?h=v7.3), diferença contra `v6.18`.
- **Esperado/medir:** se o `.config` liga BTF (`DEBUG_INFO_BTF`), o container de build precisa de `pahole` 1.26 ou mais (**não confirmado** o que o container tem). Só a task 2.2 mostra.

**K-38. Memória: slab, zram.**
- **Achado:** 7.0: "Replace cpu (partial) slabs with sheaves" e "zram: Introduce compressed data writeback"; 7.1: "zram: Optimize lz4 dictionary compression performance", "zram: Recompression cleanups and tweaks". Os dois consoles usam zram com `lz4` (`CONFIG_ZRAM_DEF_COMP_LZ4`), e o repositório tem variantes `30-zram-zstd` e `31-zram-lzo-rle`.
- **Fonte:** [kernelnewbies 7.0](https://kernelnewbies.org/Linux_7.0) (seção "Memory management"), [kernelnewbies 7.1](https://kernelnewbies.org/Linux_7.1).
- **Esperado/medir (5.1 e 5.2):** memória livre (`MemAvailable`) depois do boot e em jogo pesado dentro da tolerância de −10 MB; swap em zram sem queda de quadros.

**K-39. Threads do kernel num `nullfs` e PID 1 com `fs_struct` próprio (7.3).**
- **Achado:** depois que o kernel inicia o PID 1, as kthreads deixam de dividir o estado do sistema de arquivos com ele (cada uma com raiz em `nullfs`). O `pivot_root()` do init deixa de reescrever o estado das kthreads.
- **Fonte:** [kernelnewbies 7.3, seção 1.8](https://kernelnewbies.org/Linux_7.3).
- **Esperado/medir (5.1 e 5.2):** o initramfs do Lume (`switch_root`) segue montando o rootfs e a sequência de boot igual; cuidado com qualquer script que leia `/proc/2/root`. Medir o boot (mediana de 5).

---

## 2. Mesa 26.1 a 26.3

Fontes: notas de lançamento [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html) (2026-08-05), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html) (2026-11-09) e [26.3.1](https://docs.mesa3d.org/relnotes/26.3.1.html) (2026-11-18), com os changelogs de commit que elas trazem. O APKBUILD do Mesa do Alpine 3.25 **não foi lido** (o GitLab do Alpine devolveu página de bloqueio), então as opções de build e os patches do Alpine são **não confirmado**.

**M-01. Versões.**
- **Achado:** o salto é 26.1.6 para 26.3.1, passando pelo 26.2.0 inteiro e pelo 26.3.0. O Mesa 26.3.2 e o 26.2.8 já saíram, mas o Alpine 3.25 tem o 26.3.1.
- **Fonte:** [lista de notas](https://docs.mesa3d.org/relnotes.html), [índice community/main do 3.25](https://dl-cdn.alpinelinux.org/alpine/v3.25/main/aarch64/APKINDEX.tar.gz).
- **Medir:** fixar `pkgver=26.3.1` e a soma conferida: SHA256 do tarball `4e4e438eac7b840a9383988cbb7c08dad8041da544b9319fc26d319fa7348961` (nota do 26.3.1).

**M-02. PanVK no G31 (Bifrost v7): Vulkan 1.3 e extensões novas.**
- **Achado:** o 26.3 traz "Vulkan 1.3 on panvk/v6-7" e, para v6 e v7, as extensões `maintenance4`, `5`, `6`, `7` e `8`, `shader_float_controls2`, `shader_subgroup_extended_types`, `subgroup_size_control`, `spirv_1_4` e `ARM_shader_core_*`. Commits: `panvk: enable Vulkan 1.1 and subgroups on Bifrost`, `panvk: expose vulkan 1.3 on bifrost`, `panvk: enable VK_EXT_astc_decode_mode on Bifrost (v7)`, `panvk/v6-7: Increase maxBoundDescriptorSets to 7`. O 26.2 já trouxe para PanVK (algumas só nas gerações novas, como a `conservative_rasterization` na v11 em diante): `extended_dynamic_state3`, `dynamic_rendering_unused_attachments`, `rasterization_order_attachment_access` (com "Disable FPK and force late ZS"), `image_sliced_view_of_3d` (Bifrost e Valhall), `shader_tile_image`, `shader_fma`, `compute_shader_derivatives`, `workgroup_memory_explicit_layout`, `device_address_binding_report`. O relato de bug do 26.3.0 "Need to mention ..._I_WANT_A_BROKEN_VULKAN_DRIVER=1 to enable PanVK for GPUs that aren't conformant" e o commit `docs/panfrost: document PAN_I_WANT_A_BROKEN_VULKAN_DRIVER` indicam que o G31 segue pedindo a variável de ambiente (o título do relato está assim nas notas).
- **Fonte:** [26.2.0, "New features" e changelog](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0, "New features" e changelog](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir (5.2):** o PPSSPP em Vulkan pode escolher outro caminho com as extensões novas: comparar fps, tempo de quadro e a **imagem** (conferida pelo usuário), com o clock fixo e a mesma cena. Conferir que o ICD do PanVK ainda enumera o G31 e com qual variável de ambiente.

**M-03. PanVK, parte `jm` (a que o G31 usa): refatoração e correções.**
- **Achado:** no 26.2: `panvk/jm: Fix tls_size overwrite in indirect draws`, `panvk/jm: De-duplicate most of cmd_draw[_indirect]`, "Re-group setting desc tables and SSBOs", `panvk: Bounds-check SSBO accesses for robust storage buffer access` (custo possível em shaders com SSBO), "Apply sample mask in single-sample mode". No 26.3: `panvk/jm: Always emit vertex attribute descriptors`, `panvk/jm: switch indirect varying bufs to poly_heap`, `panvk/jm: Fix unbound attribute reads`. No 26.3.1: `panvk: restore zero-value for flush_id after copy_fbd`, `panvk: add missing flush after copy_fbd`, `panvk: Correct maxUniformBufferRange for older archs`, `panvk: fix null pointer dereference in shader variant helpers`, `panfrost: handle a NULL batch in the remaining callers`.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html), [26.3.1](https://docs.mesa3d.org/relnotes/26.3.1.html).
- **Esperado/medir (5.2):** as correções do 26.3.1 sugerem regressões reais no 26.3.0 em arquiteturas antigas: usar o 26.3.1, nunca o 26.3.0. Medir PSP (Vulkan) e verificar a imagem.

**M-04. Vulkan direto no display (`VK_KHR_display`) e o patch `lume-gpu-0001`.**
- **Achado:** o `lume-gpu-0001` mexe em `panvk_physical_device.h` e em `panvk_wsi.c`. No mesmo código e no WSI de display entraram, no 26.2: `panvk: Advertise VK_GOOGLE_display_timing` (lista de extensões do dispositivo), `wsi/display: Add workaround for all-zero valued pageflip events`, `wsi/display: Expose VK_FORMAT_B8G8R8A8_UNORM before VK_FORMAT_B8G8R8A8_SRGB`, `Improve connector->last_nsec timestamping` e `Deal with vblank-less systems`; no 26.3: `panvk: Enable AFBC for WSI images by default` (com `Query modifier capabilities for format property advertisement` e `report DRM format modifiers through List2EXT`), `wsi/display: fix a memleak when swapchain creation failed`. Se o VOP do PX30 aceita AFBC no scanout: **não confirmado**.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir (5.2):** o patch pode conflitar na tabela de extensões. A ordem dos formatos (`UNORM` antes de `SRGB`) pode mudar o formato que o SDL3 escolhe e portanto a cor e o gama; AFBC por padrão pode quebrar o scanout. É o caso da lição do `SkipBufferEffects`: **conferir a imagem** (cores, quebra, tela preta), nunca só os quadros.

**M-05. Gallium `panfrost` (OpenGL ES no G31): compilador e blitter.**
- **Achado:** o 26.2 e o 26.3 reescrevem boa parte do compilador de Bifrost/Valhall: `nir,panfrost: remove 8-bit and 16-bit booleans`, `pan/bi: Lower VS inputs in NIR`, `pan/nir: Lower texturing ops in NIR on Bifrost`, `pan/bi: Lower image load/store/lea in NIR`, `pan/bifrost: Re-vectorize loads in the compiler`, `pan/compiler: Lower mediump varying floats to 16-bits early`, `pan/compiler: Rework scratch memory strategy`. O blitter passa a usar `util_blitter_generate_mipmap()` e `util_blitter_copy_texture()` (26.3). Mexem no CRC: `pan/crc: ... Enable CRC for multiple RTs on v6`, `Disable CRC on v4`. Correções: `panfrost: Fix tiler_desc assignment`, `Avoid race between bo import and unref`, `wait for in-flight jobs on JM context teardown without a kernel context` (usa os contextos JM do kernel, K-12). Entra o ASTC decode mode no Bifrost (26.3). Também há um compilador novo opcional em Rust (Kraid, `PAN_USE_KRAID`): não vem ligado por padrão pelo que li (**não confirmado**; M-12).
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir (5.2):** compilador novo significa shaders de outro desempenho e risco de regressão visual: RetroArch com shaders GLES, SDL3 no launcher, PPSSPP em OpenGL e N64 (parallel_n64, mupen64plus). O **cache de shaders** do projeto (`lume-run/src/shadercache.rs`, `docs/gpu/shader-cache.md`) tem de ser refeito: medir o primeiro quadro e o "primeiro uso" com o cache vazio e com o cache quente, nas duas imagens.

**M-06. `lima` (Mali-400, GA36).**
- **Achado:** quase nada no driver. No 26.2: `lima: support nir_op_fmad` e `lima: rename ppir_op_ffma to ppir_op_fmad` (instrução de multiplicação e soma fundida no PP do Mali-400), `CODEOWNERS: add lima maintainers`. No 26.3: `lima: advertise device type`, `lima: close the screen fd on destroy and on failed creation`, `lima/drm-shim: fix BO refcount leak`. A infraestrutura comum do Gallium muda mais que o driver.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir (5.1):** o `fmad` pode mudar a precisão numérica e o desempenho dos shaders de fragmento: RetroArch com shaders no GA36 (conferir a imagem) e o fps de um jogo leve de cada sistema do conjunto de teste.

**M-07. Núcleo do Mesa (`st`/`mesa`) que atinge os dois drivers.**
- **Achado:** no 26.3: `mesa: relax GLES2 NPOT texturing requirements`, `relax OpenGL 2.0 NPOT texturing requirements`, `st/mesa: relax TexSubImage and ReadPixels fast path NPOT requirements`; e, no 26.3.1, `gallium: Add pipe_caps.needs_split_planar_samplers` com `mesa/st: Lower YUV only when the driver needs split samplers` (só o freedreno liga a cap; o que isso muda para `panfrost` e `lima` na amostragem de YUV: **não confirmado**, e o caso de uso seria vídeo em um port).
- **Fonte:** [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html), [26.3.1](https://docs.mesa3d.org/relnotes/26.3.1.html).
- **Esperado/medir (5.1 e 5.2):** o NPOT afrouxado vale principalmente para o `lima` (Mali-400 tem restrições com NPOT): conferir texturas de tamanho não potência de dois no launcher e nos cores.

**M-08. `kmsro`, `pipe-loader` e o patch `23575` (Rockchip EBC).**
- **Achado:** no 26.2 foi revertido `pipe-loader: fallback to zink instead of kmsro for render nodes`; o caminho de GBM e EGL com render node separado do display (R36S: `rockchip` mais `panfrost`; GA36: `sun4i` mais `lima`) fica no `kmsro`. No 26.3.1: `loader: fix drm device memory management issues`. O patch `23575` ("dri: Add Rockchip EBC to kmsro drivers", `dril_target.c`) **não aparece** nas notas do 26.2, do 26.3.0 e do 26.3.1: provavelmente continua necessário (a 3.1 confirma tentando aplicar).
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.1](https://docs.mesa3d.org/relnotes/26.3.1.html), `aports/mesa/23575.patch`.
- **Esperado/medir (5.1 e 5.2):** o launcher (SDL3 sobre KMSDRM/GBM) cria o contexto GL no primeiro boot, nos dois consoles.

**M-09. Patches `llvm22-armhf` e `riscv64-tls`, e o LLVM 23.**
- **Achado:** o `llvm22-armhf.patch` é "gallivm: Fix armhf build against LLVM 22" (Alessandro Astone) e o changelog do 26.2.0 lista o mesmo título: provável que já esteja incorporado (a 3.1 confirma pelo `diff`). Outro relato: "26.2.x build fails with armhf", dado como corrigido no 26.3.0. O `riscv64-tls.patch` só vale para riscv64, que não é alvo do projeto; nas notas não aparece o equivalente. O 26.3 trata o LLVM 23 (`gallivm: adapt for JITLink in LLVM 23`, `ac/llvm: fix build with LLVM 23`, relato "LLVM 23, riscv64, compile error ..."): o `llvm` do Alpine 3.25 é o 23 (ver S-09).
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html), `aports/mesa/llvm22-armhf.patch`, `aports/mesa/riscv64-tls.patch`.
- **Esperado/medir:** sem medida de execução; o build do armv7 (GA36) e do aarch64 compila com o LLVM que o `aports/mesa` escolher.

**M-10. Dependências de build novas.**
- **Achado:** 26.2: Rust mínimo 1.85.0 (`meson: Bump the minimum rust version to 1.85.0`), `bindgen` 0.72.0 fora de uso. 26.3: Meson mínimo 1.5 (`meson: bump required meson version to 1.5`), `wayland-protocols` 1.49 (`meson: require wayland-protocols 1.49`), `cbindgen` 0.28.0 (`meson,ci: Bump the minimum cbindgen version to 0.28.0`), `bindgen` 0.73.0 e 0.73.1 marcados como ruins. `libdrm` 2.4.133 só para o AMDGPU. O 3.25 tem `libdrm` 2.4.134 e `rust` 1.100.1.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir:** a lista de `makedepends` do `aports/mesa` precisa de `cbindgen`, `bindgen` e `rust` se o build do Alpine liga qualquer parte em Rust (**não confirmado**; ler o APKBUILD do 3.25 na 3.1).

**M-11. Teto de memória do heap (`heap_memory_percent`).**
- **Achado:** o 26.2 acrescenta a opção `heap_memory_percent` no `driconf` (util, PanVK, panfrost, outros), e no 26.3 `panvk: Revisit the heap selection logic` e `panvk: track heap budget across instances`.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir (5.2):** o que a memória do heap Vulkan reportada ao PPSSPP vira (depende do padrão, **não confirmado**); medir o RSS e o primeiro quadro do PSP, que usa muita memória num aparelho de 1 GiB.

**M-12. Rust no Mesa e o compilador Kraid.**
- **Achado:** o 26.2 traz `panfrost: Initial rust build system support` e `panfrost: Add the basis for the new Kraid compiler`; o 26.3 acrescenta `meson,panfrost: Allow kraid for tools-only builds` e `pan: Rework PAN_USE_KRAID`. Fica por conta da variável de ambiente `PAN_USE_KRAID`. Se o Mesa 26.3.1 do Alpine liga o Kraid por padrão ou o compila: **não confirmado**.
- **Fonte:** [26.2.0](https://docs.mesa3d.org/relnotes/26.2.0.html), [26.3.0](https://docs.mesa3d.org/relnotes/26.3.0.html).
- **Esperado/medir:** só conferir que o compilador de shaders usado no G31 é o de sempre (sem `PAN_USE_KRAID`).

---

## 3. Sistema (Alpine 3.25)

Fontes gerais: [notas do Alpine 3.25.0](https://wiki.alpinelinux.org/wiki/Release_Notes_for_Alpine_3.25.0) e os índices de pacotes acima. As notas do Alpine citam como destaques busybox 1.38, Linux 7.3, LLVM 23 e Rust 1.100, e **não citam** mudança de OpenRC, eudev, NetworkManager nem BlueZ; esses vêm dos changelogs de cada projeto.

**S-01. busybox 1.37.0 para 1.38.0 (lançado em 2026-05-13): shell e init.**
- **Achado:** o `ash` (shell dos scripts do OpenRC e do projeto) mudou bastante: `ash: remove non-standard chdir builtin`, `ash: command -v CMD must skip (go to next path) when CMD exists, but is not executable`, `ash: parser: Invalid redirections are run-time, not syntax errors`, `ash: reject unknown long options`, `ash,hush: allow 0x in arith`, `ash: implement <<<here_string syntax`, `ash: eval: Add vfork support`, `ash: cache more of uid/gid syscalls`, `ash: unset traps before entering NOEXEC programs after [v]fork`, `ash: Block signals during tcsetpgrp`, `ash: redir: Retry open on EINTR`. No `init`: "improve log message when a process exits: show exit code". Em `libbb`: `much faster concat_path_file()`, `make read_cmdline() replace chars 1..31 with '?'` (afeta `pgrep`, `pidof`, `ps` quando a linha de comando tem caractere de controle).
- **Fonte:** [busybox.net/news.html](https://busybox.net/news.html) ("13 May 2026 -- BusyBox 1.38.0").
- **Esperado/medir (5.1 e 5.2):** a mediana de 5 boots até o primeiro quadro do launcher (o `ash` mais rápido pode encurtar o boot) e a suíte de sessão e de selftest dos scripts (`tests/session`, `tests/selftest`) passando sem mudar nada nos scripts. Quem procura processos por `pgrep -f` ou `pidof` com linha de comando com caractere de controle: **inferência**, conferir.

**S-02. busybox: comandos que os scripts do projeto chamam.**
- **Achado:** `ls: implement -q, fix -w0, reduce startup time`, `ls: fix -Q to match GNU`, `cut: disallow -f '' and -f '-'` e várias outras do `cut` (a lista de correções do `cut` é grande), `pgrep/pkill: fix -x to also match comm field`, `cp: fix 'cp -aT' overwriting symlink to directories`, `tar: strip unsafe hardlink components`, `archival: disallow path traversals (CVE-2023-39810)`, `udhcpd: send DHCPOFFERs as unicast`, `ntpd: ... MAXDIST to 3s`, `syslogd: Fix OPT_locallog regression`, `top: show RSS instead of VIRT`, `lsblk` novo, `sha384sum` novo, `volume_id: volume_id_get_buffer with small FSes` (aparece no `blkid`/montagem de dispositivos pequenos).
- **Fonte:** [busybox.net/news.html](https://busybox.net/news.html).
- **Esperado/medir (5.1 e 5.2):** `lume-saves` (cópias de saves), montagem de pendrive e cartão (`lume-usb`) e `cut`/`ls` nos scripts de diagnóstico e de HUD: rodar os testes de unidade e de shell sobre a imagem nova.

**S-03. OpenRC 0.63.2 para 0.64.3.**
- **Achado:** o `NEWS.md` lista só o 0.64 acima do 0.62: `rc_runlevel_get()` devolve `NULL` sem runlevel (antes caía em `sysinit`), `rc-update` sem runlevel passa a mexer no runlevel `default` se nenhum estiver definido (um chroot, por exemplo), `rc-status -r` imprime linha vazia sem runlevel, `RC_DEFAULTLEVEL` respeita `rc_default_runlevel` do `rc.conf`, e o OpenRC passa a procurar scripts e configuração em `RC_PATH`, de modo que serviços de usuário deixam de ler o `/etc/rc.conf` do sistema.
- **Fonte:** [OpenRC NEWS.md](https://github.com/OpenRC/openrc/blob/master/NEWS.md).
- **Esperado/medir (5.1 e 5.2):** `rootfs/configure.sh` chama `rc-update add ... <runlevel>` (sempre com runlevel explícito, então o efeito deve ser nenhum) dentro do chroot da construção: conferir os runlevels do rootfs. Conferir o `rc_cgroup_mode="unified"` e o serviço `cgroups` no `sysinit` (K-22), e que o `rc-status` do `lume-core` e de `lume-diag` seguem dando a mesma saída.

**S-04. eudev: 3.2.15 (o 3.25 tem essa).**
- **Achado:** o 3.2.14 é de 2023-10-05 e o 3.2.15 de 2026-09-27; a versão que o Alpine 3.24 traz **não foi lida**. O 3.2.15 sincroniza regras e hwdb com o systemd-udev v262 e avisa antes de atualizar: `/dev/dri/renderD*`, `kfd` e `accel` passam ao grupo `render` em vez de `video` (modo `0666` como antes); regras locais ficam mais estritas (`RUN` é expandido no processamento, `ENV{}` em propriedades do kernel e do udevd é recusado, `SYMLINK` inválido é rejeitado, `IMPORT{cmdline}` casa palavra inteira); ATA ganha links `by-path`; chave nova `hwdb_format` no `udev.conf`. Já existem o 3.3.0 (2026-11-03), o 3.3.1 e o 3.3.2 (dezembro de 2026), mas o Alpine 3.25 tem o 3.2.15.
- **Fonte:** [eudev releases](https://github.com/eudev-project/eudev/releases) (corpo do 3.2.15 e do 3.3.0).
- **Esperado/medir (5.1 e 5.2):** o usuário `game` está nos grupos `video`, `input` e `audio` (`rootfs/configure.sh`), sem o grupo `render`: como o modo do render node é `0666`, o acesso deve seguir (**inferência**); `ls -l /dev/dri` na imagem nova. Auditar as 5 regras do projeto (`61-lume-input.rules`, `90-lume-backlight.rules`, `90-lume-gpu-profiling.rules`, `90-lume-readahead.rules`, `90-lume-usb-storage.rules`) contra o parser mais estrito: backlight, perfil de GPU, readahead e USB têm de seguir aplicados (comparar `udevadm info` e `/sys` de cada alvo).

**S-05. NetworkManager 1.52.2 para 1.58.1.**
- **Achado:** 1.58: "Drop support for dhclient as a DHCP backend" (obsoleto desde o 1.50), "Wireless Extensions" desligado por padrão, a verificação de conectividade usa os DNS do mesmo link, ping interno no lugar do binário `ping` (`connection.gateway-ping-timeout`, `connection.ip-ping-addresses`), perfis com IP manual e gateway fora das rotas diretas geram aviso, "powersave" passa a funcionar com o backend `iwd`, `band` aceita `6GHz`, SAE (WPA3) com senha errada pede de novo, `nmtui` com "Rescan Wi-Fi". 1.56 e 1.54: nada de Wi-Fi relevante (WireGuard, SR-IOV, MPTCP, IPv6 PD). O 1.60 (dev) não entra.
- **Fonte:** [NetworkManager NEWS](https://github.com/NetworkManager/NetworkManager/blob/main/NEWS).
- **Esperado/medir (5.1 e 5.2):** o `lume.conf` do projeto (`aports/lume-net/files/etc/NetworkManager/conf.d/lume.conf`) e o menu de Wi-Fi do RetroArch (`nmcli`) com os dongles: conectar a uma rede WPA2, reconectar depois de suspender; o ping do teste de conectividade vem agora do interno (rede sem acesso a internet).

**S-06. BlueZ 5.86 para 5.88.**
- **Achado:** 5.87: correções em GATT ("out of sync errors"), BASS, BAP, AVRCP, PBAP, MCP. 5.88: filtro de UUID na descoberta, MAP, AVRCP `ListPlayerAttributes`, e suporte novo para "Shorter Connection Interval", "Connection Subrating" e interfaces de "Channel Sounding".
- **Fonte:** [ChangeLog do BlueZ](https://git.kernel.org/pub/scm/bluetooth/bluez.git/tree/ChangeLog).
- **Esperado/medir (5.1 e 5.2):** parear e reconectar um controle Bluetooth (latência de entrada, reconexão depois de suspender) e um fone (S-07), com o dongle do projeto.

**S-07. bluez-alsa 5.0.0 renomeia os binários.**
- **Achado:** o Alpine 3.25 traz o `bluez-alsa` 5.0.0, e as notas do Alpine avisam de "compatibility warning on components renaming". O `NEWS.md` do 5.0.0 (2026-08-27): `bluealsa` vira `bluealsad`, `bluealsa.conf` vira `org.bluealsa.conf` e `bluealsa-cli` vira `bluealsactl`, tudo "no backward compatibility". O projeto depende do nome antigo: `aports/lume-audio/files/etc/init.d/lume-btaudio` faz `need bluealsa`, e `lume-audio/.../btaudio`, `lume-net/.../btd` e `lume-input/input.c` citam `bluealsa`/`bluealsa-cli`. Se o init script do pacote `bluez-alsa-openrc` também mudou de nome: **não confirmado**.
- **Fonte:** [NEWS.md do bluez-alsa v5.0.0](https://github.com/arkq/bluez-alsa/blob/v5.0.0/NEWS.md), [notas do Alpine 3.25](https://wiki.alpinelinux.org/wiki/Release_Notes_for_Alpine_3.25.0).
- **Esperado/medir (5.1 e 5.2):** este é o achado do sistema com maior chance de quebrar uma função: o áudio por fone Bluetooth. Atualizar os scripts do projeto, o arquivo de política do D-Bus e a seleção do serviço, e provar: parear o fone, tocar som, volume e reconexão depois de suspender (conferência do usuário).

**S-08. `mdev`, `kmod`, `util-linux` e `musl`.**
- **Achado:** só versões lidas no índice (`kmod` 34.4, `util-linux` 2.42.4, `musl` 1.2.6, `mdev-conf` 4.11.1). Mudanças desses projetos entre o 3.24 e o 3.25: **não lidas**.
- **Fonte:** [índice main aarch64](https://dl-cdn.alpinelinux.org/alpine/v3.25/main/aarch64/APKINDEX.tar.gz).
- **Medir:** nada específico; o boot e a montagem do cartão e dos pendrives cobrem.

**S-09. LLVM: as notas do Alpine dizem 23; a proposta diz que o 21.1.8 não muda.**
- **Achado:** as notas do Alpine 3.25 listam "LLVM 23" entre as atualizações de destaque, e o índice tem `llvm` (meta) 23-r0 e `llvm23` 23.1.6, mantendo `llvm21` 21.1.8-r1, `llvm22` 22.1.8-r1 e `llvm20` 20.1.8-r1. O trecho da `proposal.md` ("LLVM (21.1.8) não mudam") bate com o pacote versionado `llvm21`, não com o `llvm` padrão. Qual `llvmNN` o `aports/mesa` e o resto da imagem usam no 3.25: **não confirmado**.
- **Fonte:** [notas do Alpine 3.25.0](https://wiki.alpinelinux.org/wiki/Release_Notes_for_Alpine_3.25.0), [índice main aarch64](https://dl-cdn.alpinelinux.org/alpine/v3.25/main/aarch64/APKINDEX.tar.gz).
- **Esperado/medir:** acertar a frase da proposta (e o LLVM do `aports/mesa`) na 1.3 e na 3.1; tamanho dos slots (448 MiB) se uma libLLVM nova entrar.

**S-10. Notas do Alpine que não tocam o Lume.**
- **Achado:** o `cdn.alpinelinux.org` é o espelho padrão das imagens geradas (o `dl-cdn.alpinelinux.org/alpine/` segue valendo); o iptables legado foi desligado em kernels do Alpine (o Lume compila o próprio kernel); mudanças de PipeWire, Python, PostgreSQL, Docker e GRUB não tocam o rootfs do Lume.
- **Fonte:** [notas do Alpine 3.25.0](https://wiki.alpinelinux.org/wiki/Release_Notes_for_Alpine_3.25.0).
- **Medir:** nada.

---

## 4. Série do kernel (só informação)

**L-01. O 7.3 não é série de suporte longo (até 2026-12-14).**
- **Achado:** o `releases.json` do kernel.org lista o 7.3.9 (2026-12-14) como `stable`, não `longterm`. A página de lançamentos lista como `longterm` só 6.18, 6.12, 6.6 e 6.1 e não cita o 7.3. O mainline é o 7.4-rc7 (2026-12-13).
- **Fonte:** [releases.json](https://www.kernel.org/releases.json), [releases do kernel.org](https://www.kernel.org/category/releases.html).
- **Medir:** nada. O requisito do `device-support` não exige LTS.

**L-02. O 6.18 é a série de suporte longo mais próxima, e o Alpine a mantém.**
- **Achado:** 6.18, lançado em 2025-11-30, tem fim de vida projetado em "Dec, 2028"; o último é o 6.18.68 (2026-12-14). O Alpine 3.25 inclui o pacote `linux-lts6.18` (6.18.68-r0), que, segundo as notas do Alpine, "will be kept up to date with 6.18 longterm until Alpine 3.26.0". Isso sustenta o plano de volta da proposta (base 3.24, kernel 6.18.68).
- **Fonte:** [releases do kernel.org](https://www.kernel.org/category/releases.html), [notas do Alpine 3.25.0](https://wiki.alpinelinux.org/wiki/Release_Notes_for_Alpine_3.25.0).
- **Medir:** nada.

**L-03. O que esperar do ritmo do 7.3.**
- **Achado:** pela prática do kernel.org, uma série não longterm deixa de receber correções algumas semanas depois da seguinte; o 7.4 é esperado logo (o rc7 saiu em 2026-12-13). A data de fim do 7.3: **não confirmada** (sem fonte). Uma reportagem do Phoronix, vista só no resumo de uma busca (a página devolveu 403), diz que as plataformas ARM antigas marcadas como obsoletas no 7.3 seriam removidas no 7.4 ou 7.5, conforme o 7.4 vire ou não o LTS do ano: **não confirmado**. Só como fato: o Alpine 3.25 já chama o 7.3 de `linux-lts` e mantém o 6.18 em `linux-lts6.18`.
- **Fonte:** [releases.json](https://www.kernel.org/releases.json), [LWN, início da janela do 7.3](https://lwn.net/Articles/1089244/).
- **Medir:** nada; vira pendência de ritmo de atualização do kernel depois da decisão (5.3).

---

## Resumo por tarefa

- **2.1 e 2.2 (patches do kernel):** conflito de contexto provável nos patches 0010, 0011, 0012, 0013, 0014, 0015, 0016, 0017, 0018, 0019, 0020, 0021, 0022, 0025, 0035, 0036 e 0037; reescrita provável do 0036; sobreposição possível do 0030 com `028e8ca7b20f` e `7d8f725b79e3`; aplicam sem mudança de código os que mexem em arquivos sem commit no intervalo (0006, 0024, 0027, 0028, 0034). Os bindings (0001 a 0004, 0007 a 0009, 0026 e 0029) só pedem contexto de YAML. Os arquivos novos (0005, 0033) só se confirmam compilando.
- **2.2 (config):** as variantes `10-preempt-voluntary` e `11-preempt-none` do R36S deixam de valer (K-20); `olddefconfig` e `pahole` 1.26 (K-37); `COMPAT_32BIT_TIME` e `ATAGS` (K-34, K-36).
- **3.1 (Mesa):** `23575` e `lume-gpu-0001` a refazer ou reaplicar, `llvm22-armhf` provavelmente incorporado, `riscv64-tls` sem uso no projeto; dependências novas (M-09, M-10); ler o APKBUILD do 3.25.
- **Sistema (1.3, 4.1):** `bluez-alsa` renomeado (S-07) é o único achado que exige mudar scripts do projeto antes do A/B; auditar as regras do udev (S-04); frase do LLVM na proposta (S-09).

## Não confirmado, em um lugar

- APKBUILD do Mesa 26.3.1 do Alpine 3.25 (opções, patches, `makedepends`) e se o Kraid é compilado: o GitLab do Alpine devolveu bloqueio.
- Versão do eudev, do busybox e dos demais no Alpine 3.24 (só li as do 3.25); índice do armv7 do 3.25.
- Release 7.1 do kernel (data) e título das páginas do LWN dos 6.19, 7.0, 7.1 e 7.2 (só os do 7.3 foram lidos).
- Política padrão do `drm_sched` no 7.3.9 (K-13), rótulo exato do modo antigo do cgroup (K-22), efeito do `COMPAT_32BIT_TIME` no arm32 (K-36), estados de idle dos dois SoCs (K-08), se a `cmdline` usa `dpm_watchdog*` (K-07), e se o container de build tem `pahole` 1.26 (K-37).
- Se o VOP do PX30 aceita AFBC no scanout (M-04), efeito da cap de YUV no `panfrost` e no `lima` (M-07), padrão do `heap_memory_percent` (M-11).
- Nome do serviço OpenRC do `bluez-alsa-openrc` 5.0.0 (S-07).
- Data e plano de fim do 7.3 e da remoção das plataformas ARM obsoletas (L-03).

## Fontes do kernel

Todos os `log ...` abaixo são o histórico do cgit do kernel.org entre `v6.18` e `v7.3`, no formato `https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/<caminho>?h=v7.3&qt=range&q=v6.18..v7.3`.

- log sunxi-ng: [drivers/clk/sunxi-ng](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/clk/sunxi-ng?h=v7.3&qt=range&q=v6.18..v7.3), [ccu-sun8i-a23-a33.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/clk/sunxi-ng/ccu-sun8i-a23-a33.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log platsmp: [arch/arm/mach-sunxi](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/arch/arm/mach-sunxi?h=v7.3&qt=range&q=v6.18..v7.3)
- log sun8i_thermal: [drivers/thermal/sun8i_thermal.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/thermal/sun8i_thermal.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log clk rockchip: [drivers/clk/rockchip](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/clk/rockchip?h=v7.3&qt=range&q=v6.18..v7.3); log clk.c: [drivers/clk/rockchip/clk.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/clk/rockchip/clk.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log rockchip_thermal: [drivers/thermal/rockchip_thermal.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/thermal/rockchip_thermal.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log pmdomain rockchip: [drivers/pmdomain/rockchip](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/pmdomain/rockchip?h=v7.3&qt=range&q=v6.18..v7.3)
- log cpufreq.c: [drivers/cpufreq/cpufreq.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/cpufreq/cpufreq.c?h=v7.3&qt=range&q=v6.18..v7.3); log schedutil: [kernel/sched/cpufreq_schedutil.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/kernel/sched/cpufreq_schedutil.c?h=v7.3&qt=range&q=v6.18..v7.3); log cpufreq_governor: [drivers/cpufreq/cpufreq_governor.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/cpufreq/cpufreq_governor.c?h=v7.3&qt=range&q=v6.18..v7.3); log cpufreq-dt-platdev: [drivers/cpufreq/cpufreq-dt-platdev.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/cpufreq/cpufreq-dt-platdev.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log thermal_core: [drivers/thermal/thermal_core.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/thermal/thermal_core.c?h=v7.3&qt=range&q=v6.18..v7.3); log thermal_of: [drivers/thermal/thermal_of.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/thermal/thermal_of.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log drivers/base/power: [drivers/base/power](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/base/power?h=v7.3&qt=range&q=v6.18..v7.3); log kernel/power: [kernel/power](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/kernel/power?h=v7.3&qt=range&q=v6.18..v7.3); log cpuidle: [drivers/cpuidle](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/cpuidle?h=v7.3&qt=range&q=v6.18..v7.3)
- log pinctrl-rockchip: [drivers/pinctrl/pinctrl-rockchip.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/pinctrl/pinctrl-rockchip.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log axp20x: [drivers/mfd/axp20x.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mfd/axp20x.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log DTS rockchip: [arch/arm64/boot/dts/rockchip](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/arch/arm64/boot/dts/rockchip?h=v7.3&qt=range&q=v6.18..v7.3); log vendor-prefixes: [Documentation/devicetree/bindings/vendor-prefixes.yaml](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/Documentation/devicetree/bindings/vendor-prefixes.yaml?h=v7.3&qt=range&q=v6.18..v7.3)
- log panfrost: [drivers/gpu/drm/panfrost](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/panfrost?h=v7.3&qt=range&q=v6.18..v7.3); log lima: [drivers/gpu/drm/lima](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/lima?h=v7.3&qt=range&q=v6.18..v7.3); log drm scheduler: [drivers/gpu/drm/scheduler](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/scheduler?h=v7.3&qt=range&q=v6.18..v7.3)
- log drm_atomic_uapi: [drivers/gpu/drm/drm_atomic_uapi.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/drm_atomic_uapi.c?h=v7.3&qt=range&q=v6.18..v7.3); log drm_file.c: [drivers/gpu/drm/drm_file.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/drm_file.c?h=v7.3&qt=range&q=v6.18..v7.3); log drm_file.h: [include/drm/drm_file.h](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/include/drm/drm_file.h?h=v7.3&qt=range&q=v6.18..v7.3); log drm_gem.h: [include/drm/drm_gem.h](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/include/drm/drm_gem.h?h=v7.3&qt=range&q=v6.18..v7.3); log drm_plane.c: [drivers/gpu/drm/drm_plane.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/drm_plane.c?h=v7.3&qt=range&q=v6.18..v7.3); log drm_mipi_dsi.c: [drivers/gpu/drm/drm_mipi_dsi.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/drm_mipi_dsi.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log dw-mipi-dsi: [drivers/gpu/drm/bridge/synopsys/dw-mipi-dsi.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/bridge/synopsys/dw-mipi-dsi.c?h=v7.3&qt=range&q=v6.18..v7.3); log dw-mipi-dsi-rockchip: [drivers/gpu/drm/rockchip/dw-mipi-dsi-rockchip.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/rockchip/dw-mipi-dsi-rockchip.c?h=v7.3&qt=range&q=v6.18..v7.3); log inno-dsidphy: [drivers/phy/rockchip/phy-rockchip-inno-dsidphy.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/phy/rockchip/phy-rockchip-inno-dsidphy.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log st7703: [drivers/gpu/drm/panel/panel-sitronix-st7703.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/panel/panel-sitronix-st7703.c?h=v7.3&qt=range&q=v6.18..v7.3); log panel/Kconfig: [drivers/gpu/drm/panel/Kconfig](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/panel/Kconfig?h=v7.3&qt=range&q=v6.18..v7.3)
- log sun4i: [drivers/gpu/drm/sun4i](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/gpu/drm/sun4i?h=v7.3&qt=range&q=v6.18..v7.3)
- log xpad: [drivers/input/joystick/xpad.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/input/joystick/xpad.c?h=v7.3&qt=range&q=v6.18..v7.3); log hid-core: [drivers/hid/hid-core.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/hid/hid-core.c?h=v7.3&qt=range&q=v6.18..v7.3); log hid-input: [drivers/hid/hid-input.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/hid/hid-input.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log adc-joystick: [drivers/input/joystick/adc-joystick.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/input/joystick/adc-joystick.c?h=v7.3&qt=range&q=v6.18..v7.3); log input.c: [drivers/input/input.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/input/input.c?h=v7.3&qt=range&q=v6.18..v7.3); log iio/inkern.c: [drivers/iio/inkern.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/iio/inkern.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log gpio_keys: [drivers/input/keyboard/gpio_keys.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/input/keyboard/gpio_keys.c?h=v7.3&qt=range&q=v6.18..v7.3); log sun4i-lradc-keys: [drivers/input/keyboard/sun4i-lradc-keys.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/input/keyboard/sun4i-lradc-keys.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log rk817_codec: [sound/soc/codecs/rk817_codec.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/sound/soc/codecs/rk817_codec.c?h=v7.3&qt=range&q=v6.18..v7.3); log sound/soc/rockchip: [sound/soc/rockchip](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/sound/soc/rockchip?h=v7.3&qt=range&q=v6.18..v7.3); log rk817_charger: [drivers/power/supply/rk817_charger.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/power/supply/rk817_charger.c?h=v7.3&qt=range&q=v6.18..v7.3); log rk8xx-core: [drivers/mfd/rk8xx-core.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mfd/rk8xx-core.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log sound/soc/sunxi: [sound/soc/sunxi](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/sound/soc/sunxi?h=v7.3&qt=range&q=v6.18..v7.3); log sun6i-dma: [drivers/dma/sun6i-dma.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/dma/sun6i-dma.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log dw_mmc: [drivers/mmc/host/dw_mmc.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mmc/host/dw_mmc.c?h=v7.3&qt=range&q=v6.18..v7.3); log dw_mmc-rockchip: [drivers/mmc/host/dw_mmc-rockchip.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mmc/host/dw_mmc-rockchip.c?h=v7.3&qt=range&q=v6.18..v7.3); log mmc core: [drivers/mmc/core](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mmc/core?h=v7.3&qt=range&q=v6.18..v7.3); log sunxi-mmc: [drivers/mmc/host/sunxi-mmc.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/mmc/host/sunxi-mmc.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log exfat: [fs/exfat](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/fs/exfat?h=v7.3&qt=range&q=v6.18..v7.3)
- log dwc2: [drivers/usb/dwc2](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/usb/dwc2?h=v7.3&qt=range&q=v6.18..v7.3); log inno-usb2: [drivers/phy/rockchip/phy-rockchip-inno-usb2.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/phy/rockchip/phy-rockchip-inno-usb2.c?h=v7.3&qt=range&q=v6.18..v7.3); log musb: [drivers/usb/musb](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/usb/musb?h=v7.3&qt=range&q=v6.18..v7.3); log udc/core.c: [drivers/usb/gadget/udc/core.c](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/drivers/usb/gadget/udc/core.c?h=v7.3&qt=range&q=v6.18..v7.3)
- log arch/arm: [arch/arm](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/log/arch/arm?h=v7.3&qt=range&q=v6.18..v7.3) (commits "mark ... as deprecated", julho de 2026)
