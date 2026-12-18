# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO e MERGE. Nenhum nó TREE.

Estas changes ativas dividem os recursos no mesmo branch (`feature/launcher-adjustments`):
- `overclock-and-factory-settings`: a próxima prova é a 2.8 no R36S, e as janelas podem ser juntadas;
- `launcher-adjustments`, `lume-gpu`, `psp-n64-portmaster`, `battery-tracking` e `r36s-usb-proof`.

**Nós condicionais:** os grupos 4 e 5 dependem do resultado da prova final (3.2 e 3.3), por console.
- grupo 4: troca para o `gcompat`, no console em que ele empatar ou ganhar;
- grupo 5: base glibc no SDL3, no console em que o `gcompat` perder.

Um nó que não se aplicar é marcado `[x]` com "não se aplica: <console e motivo>".

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | R36S | PR | — | 1 |
| 1.2 | — | GA36 | PR | — | 1 |
| 1.3 | 1.1 | R36S | PR | — | 1 |
| 1.5 | — | USUARIO | PR | — | 1 |
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | — | — | AG | sonnet | 1 |
| 2.3 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | opus | 1 |
| 1.4 | 1.3 | — | AG | opus | 2 |
| 1.6 | 1.4 | CPU, GA36, R36S | PR | — | 3 |
| 2.4 | 1.6, 2.1, 2.2, 2.3, 3.1 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 2.5 | 1.2, 1.5, 2.4 | GA36, USUARIO | PR | — | 5 |
| 2.6 | 1.1, 1.5, 2.4 | R36S, USUARIO | PR | — | 5 |
| 3.2 | — | — | — | — | não se aplica (feita em parte no GA36; recusada pelo usuário) |
| 3.3, 3.4, 4.1 a 4.5 | — | — | — | — | não se aplicam (decisão do usuário, 2026-12-17: jogos sempre no glibc) |
| 2.7 | — | — | AG | sonnet | 5 |
| 2.8, 2.9 | — | — | — | — | não se aplicam (decisão do usuário, 2026-12-17: apps escolhidos ficam no compat) |
| 2.10 | 2.1, 2.2 | — | AG | opus | 6 |
| 5.1 | — | — | AG | opus | 6 |
| 5.4 | 3.1 | — | AG | opus | 6 |
| 3.5 | 2.10 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 7 |
| 5.2 | 5.1, 5.4 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 7 |
| 2.11 | 3.5 | GA36, R36S, USUARIO | PR | — | 8 |
| 5.3 | 5.2 | GA36, R36S, USUARIO | PR | — | 8 |
| 7.1 a 7.4 | — | — | — | — | movidas para a `launcher-adjustments` (17.1 a 17.4) em 2026-12-18 |
| 6.1 | 2.5, 2.6, 2.11, 5.3 | — | PR | — | 9 |

Modelos aprovados pelo usuário em 2026-12-17. Mais tarde no mesmo dia, com as revisões do usuário, entraram os nós 2.7 a 2.11 e 3.5 (a escada SDL3 → `sdl2-compat` e o porte do launcher) e o 5.4 (sai o desvio do `gcompat`). A escada de C saiu: jogos sempre no glibc. Os modelos dos nós novos são aprovados antes das ondas 5 e 6.
- opus:
  - 1.4: conserto da contagem de quadros, talvez no kernel;
  - 2.1: listas de pacotes e slots, o pacote proibido;
  - 2.3: as variáveis de ambiente no compat, com caminho incerto;
  - 3.1: o desvio de teste do `gcompat`, no ajudante privilegiado;
  - 4.2: a troca para o `gcompat` (`port-run`, `lume-glibc`, slots, imagem);
  - 5.1: o SDL3 e o compat na base glibc, compilação cruzada e versões fixas.
- sonnet:
  - 2.2: dependências dos três aports, mudança mecânica conferida pelo `test_aports.py`.

```
medida    1.1 (R36S) -- 1.3 (contagem) -- 1.4 (conserto) -- 1.6 (kernel, se preciso) --+
          1.2 (GA36)                                                                    |
          1.5 (tolerância, usuário)                                                     |
musl      2.1 (listas), 2.2 (aports), 2.3 (ambiente) -----------------------------------+
prova     3.1 (desvio gcompat) ---------------------------------------------------------+
                                                                                        v
                                                                              2.4 (builds da imagem)
                                                                                        |
                                    2.5 (GA36), 2.6 (R36S): A/B da imagem no compat
                                                                                        |
escada    2.7 (inventário) -- 2.8 (apps SDL3); 2.10 (lume-ui no SDL3) -- 3.5 (builds) -- 2.9, 2.11 --+
base      5.1 (base glibc no SDL3), 5.4 (sai o desvio gcompat) -- 5.2 (builds da base) -- 5.3 -----+
sobre     7.1 (protótipo, usuário), 7.2 (dados) -- 7.3 (tela, depois da 2.10) -- 7.4 (build e prova) +
                                                                                                 v
                                                                                         6.1 (decisões)
caminho crítico: 2.7 -> 2.8 -> 3.5 -> 2.9 -> 6.1
```

**Ondas:**
- 1: as medidas 1.1, 1.2 e 1.3 (no R36S, a 1.1 antes da 1.3), a tolerância 1.5, e o código 2.1, 2.2, 2.3 e 3.1 em paralelo;
- 2: o conserto 1.4;
- 3: o kernel 1.6, só se a 1.4 mexer nele;
- 4: os builds da imagem, 2.4;
- 5: o A/B da imagem no compat, 2.5 no GA36 e 2.6 no R36S, e o inventário 2.7;
- 6: o código 2.10, 5.1 e 5.4; o protótipo 7.1 e a leitura dos dados 7.2;
- 7: os builds 3.5 e 5.2, na fila de CPU; a tela 7.3;
- 8: as provas 2.11, 5.3 e 7.4, nos dois consoles;
- 9: 6.1.

**Janelas de aparelho:**
- **J1, os dois consoles no cabo (o R36S pode vir junto com a 2.8 da `overclock-and-factory-settings`):** 1.1, 1.2 e 1.3. Automático, exceto conferir a imagem da 1.3.
- **J2, os dois consoles, com o usuário:** 2.5 e 2.6 (launcher, LÖVE, PPSSPP e app do PortMaster no compat).
- **J2b, os dois consoles, com o usuário:** 2.9 e 2.11 (apps e launcher no SDL3 nativo) e 5.3 (a base glibc SDL2 × SDL3).

## 1. Medida de hoje e contagem de quadros

- [x] 1.1 Medir no R36S, com a imagem de hoje (SDL2 2.32.10, ports pelo glibc nativo) e o clock fixo do `bench1200`:
  - o tempo do boot até o launcher aparecer;
  - a memória livre mínima num jogo do PPSSPP;
  - o fps do PPSSPP 1.20.4 (Vulkan e OpenGL);
  - para cada port de prova (em GL, e o GZDoom também em Vulkan): se abre, o fps, a CPU, o RSS e o tempo até o primeiro quadro.

  Verificação: a tabela "hoje (SDL2, nativo)" em `docs/tuning/r36s.md`, sem nome de jogo.
  - 2026-12-17, imagem `20261217-155236`:
    - boot até o launcher: mediana de 24,69 s, com 6,13 s do frontend ao launcher;
    - PPSSPP: 59,0 quadros/s em Vulkan e em OpenGL, na abertura do jogo 1, porque o cartão não tem save state; 439 MB livres no mínimo;
    - os 4 ports de prova abrem (o GZDoom em GL e em Vulkan).

    A tabela está no `docs/tuning/r36s.md`.
- [x] 1.2 A mesma medida no GA36 (PPSSPP e ports só em OpenGL). Verificação: a tabela "hoje (SDL2, nativo)" em `docs/tuning/ga36.md`.
  - 2026-12-17, imagem `20261217-161615`:
    - boot até o launcher: mediana de 25,92 s em 5 boots, com 4,50 s do frontend ao launcher;
    - PPSSPP em OpenGL: 30,0 quadros/s, com 236 MB livres no mínimo;
    - port 1: 55,1 quadros/s, 64% de CPU, 32 MB de RSS e o primeiro quadro em ~3,1 s.
  - O port 2 (runtime `frt`) não abre no GA36: o runtime no cartão é aarch64 (`Exec format error`), sem relação com o SDL. O GZDoom não está no cartão do GA36.
  - A variação do boot entre um boot e outro (≥1 s) passa muito da tolerância de 100 ms: a 2.5 compara medianas de 5 boots.
  - Ferramenta da medida: `cache/tmp/sdl3/sdl_measure.py`, fora do git (`inspect`, `boot`, `ports`, `ppsspp`).
- [x] 1.3 Investigar o `drm-page-flips` zerado com o SDL3 (design D4). No R36S, com o `ppsspp-standalone-next` em `/run/ppsspp-builds/next/`:
  - ler o fdinfo de cada arquivo DRM do processo;
  - acompanhar as chamadas de flip com `strace -e ioctl`;
  - ver quais arquivos o `lume-powerctl` acha.

  Verificação: a causa (hipótese 1, 2 ou 3 do D4) anotada nesta tarefa com a evidência.
  - 2026-12-17, feita no GA36 e não no R36S. O defeito apareceu primeiro no GA36, e o R36S estava fora do cabo. Comparação com o mesmo jogo de PSP, com o `ppsspp-standalone-next` 2.0-r0 (SDL3 3.4.10 próprio, mais a `libfontconfig` do Alpine 3.24) em `/run/ppsspp-builds/next/`, e o `strace` 6.19 do Alpine em `/run`.
  - **Causa: hipótese 1.**

    | Medida | 1.20.4 (SDL2) | 2.0 (SDL3) |
    |---|---|---|
    | Chamada de apresentação em 5 s | 149 `DRM_IOCTL_MODE_PAGE_FLIP` | 149 `DRM_IOCTL_MODE_ATOMIC` |
    | `drm-page-flips` | sobe junto (692 → 1013) | fica em 0 |

  - Os flags do commit atômico do SDL3 valem `0x200` (`DRM_MODE_ATOMIC_NONBLOCK`), sem o `DRM_MODE_PAGE_FLIP_EVENT`: o SDL3 espera o quadro por fence, com `SYNCOBJ_*` a cada quadro. O patch 0036 só conta o commit atômico que pede o evento.
  - Hipótese 2 descartada: o processo tem os arquivos `card0` (um só `drm-client-id`) que o `lume-powerctl` acha pelos links `/dev/dri`.
  - Conserto (1.4): o 0036 passa a contar todo commit atômico real (não `TEST_ONLY`) que troca o framebuffer de um plano primário. Isso mexe no kernel, então a 1.6 se aplica.
- [x] 1.4 Consertar conforme a 1.3:
  - hipótese 1: o patch 0036 também conta os commits atômicos que trocam o framebuffer do plano primário;
  - hipótese 2: a busca de clientes no `lume-powerctl`, com teste de unidade;
  - hipótese 3: nada a consertar, só o registro.

  Verificação: os testes de unidade passando e, no aparelho (na 2.6), o `drm-page-flips` de um app SDL3 dentro de 5% do fps visto.
  - 2026-12-17: hipótese 1 (commit `e49668a`, merge na branch). O patch 0036 conta também o commit atômico real que põe um framebuffer novo num plano primário, uma vez por commit; o flip legado segue contado como antes. A série aplica no 6.18.62. No GA36 (kernel `20261217-210113`), o PPSSPP 1.20.4 sobre o SDL3 dá 30,0 quadros/s contados, o mesmo ritmo do jogo. Falta a mesma conferência no R36S, na 2.6.
- [x] 1.5 (Aprovada pelo usuário em 2026-12-17, sem trocas.) O usuário aprova os números da tolerância do design D9 (fps, abertura do launcher, memória, primeiro quadro). Verificação: o D9 com "aprovado pelo usuário em <data>".
- [x] 1.6 Só se a 1.4 mexeu no kernel: build do kernel dos dois consoles pelo caminho só de kernel, e `push`. Verificação: os dois bootando, e o fdinfo trazendo `drm-page-flips` para o RetroArch como antes.
  - 2026-12-17: o GA36 está feito. O kernel foi no build `20261217-210113` e bootou do 416 ao 421. Falta o R36S.
  - 2026-12-18, R36S: o kernel foi no build `20261217-230858` e bootou do 19 ao 24 (os boots da 2.11, da 5.3 e um reinício). Com um jogo do RetroArch aberto, os três arquivos `rockchip` do processo deram `drm-page-flips` 1387 depois de ~25 s, como antes. Logo na abertura do jogo o contador ainda estava em 0.

## 2. Imagem musl no SDL3

- [x] 2.1 Trocar `sdl2` por `sdl2-compat` e `sdl3` no `rootfs/packages.txt` e no `rootfs/slots.toml` (slot `runtime`). O build falha se o manifesto da imagem trouxer o pacote `sdl2`. O `docs/LAUNCHER.md` passa a dizer o que o sistema usa de fato. Verificação: `test_slots.py`, `test_fragments.py` e `test_fragment_build.py` passando, com um teste novo do pacote proibido.
- [x] 2.2 Nos aports `lume-launcher`, `ppsspp-standalone` e `mupen64plus-standalone-test`:
  - `sdl2-dev` passa a `sdl2-compat-dev`;
  - o `depends="sdl2"` do launcher passa a `sdl2-compat`;
  - o `pkgrel` sobe;
  - os comentários que citam o SDL2 do Alpine são atualizados.

  Verificação: `test_aports.py` passando.
  - 2026-12-17: feita nos três aports; o `lume_cross.py` (sysroot e empacotamento do `lume-ui`) também passou ao `sdl2-compat-dev`/`sdl2-compat`. O `test_manifest_parity` fica vermelho até o build da 2.4, porque os manifestos em `out/` ainda são da imagem com o `sdl2`.
- [x] 2.3 Conferir no código do `sdl2-compat` 2.32.68 (`ctx upstream`) quais variáveis de ambiente do Lume ele traduz para o SDL3 (design D5). Onde não traduz, os runners, o `port-run` e o `control.txt` exportam também o nome do SDL3. Verificação: a tabela variável → tradução no design D5, e o `test_ports_control.py` com os nomes novos.
  - 2026-12-17: as 7 variáveis valem no SDL3 sem nome novo. O compat traduz o `SDL_VIDEODRIVER` e ele mesmo lê o `SDL_RENDER_SCALE_QUALITY`; as outras 5 têm o mesmo nome no SDL3. Nenhum runner muda. No lugar dos "nomes novos", o `test_ports_control.py` ganhou um teste de guarda, que falha se o Lume passar a exportar uma variável `SDL_` que não está na tabela do D5. O efeito do filtro e o casamento da `gamecontrollerdb` ficam para as 2.5 e 2.6.
- [x] 2.4 Build dos pacotes trocados nas duas arquiteturas e das duas imagens (com o desvio da 3.1), e `push`. Verificação:
  - manifestos com `sdl3 3.4.10` e `sdl2-compat 2.32.68`, sem `sdl2` e sem `gcompat`;
  - a soma dos slots abaixo de 448 MiB;
  - os dois consoles bootando até o launcher.
  - 2026-12-18, conferido no build `20261217-230858` (o desvio saiu na 5.4):
    - **manifestos:** os dois trazem `sdl3 3.4.10-r0` e `sdl2-compat 2.32.68-r0`, sem `sdl2` e sem `gcompat`.
    - **slots do R36S:** somam ~351 MiB (base 29, runtime 301, lume 4, modules 16, glibc 18 MB).
    - **boot:** o GA36 bootou do 416 ao 427, e o R36S do 19 ao 24.
- [x] 2.5 A/B da imagem no GA36 contra a 1.2, com a tolerância da 1.5 e o clock fixo, e no empate fica o SDL3:
  - abertura do launcher, memória e fps do PPSSPP em OpenGL;
  - com o usuário: imagem, som e botões no launcher, num jogo LÖVE, no PPSSPP e no app do PortMaster.

  Verificação: a tabela "SDL3" ao lado de "hoje" no `docs/tuning/ga36.md` e a decisão da imagem para o GA36.
  - 2026-12-17, build `20261217-210113`, com o kernel da 1.4 e o degrau `sdl2-compat` da escada:
    - **boot até o launcher:** mediana de 27,21 s em 5 boots (417 a 421), contra 25,92 s; do frontend ao launcher, 5,34 s contra 4,50 s. São ~0,8 s a mais, fora da tolerância. A 2.11 mede o launcher no SDL3 nativo.
    - **PPSSPP em OpenGL:** 30,0 quadros/s nas duas rodadas, igual; EmuThread em 73,0% contra 70,9%; memória livre mínima de 230 MB contra 236 MB (dentro). A imagem foi conferida pela captura, já apagada.
    - **a 1.4 provada no GA36:** o PPSSPP apresenta pelo SDL3, e os 30 quadros/s são contados.
    - **conferência do usuário (2026-12-17):** imagem, som e botões normais no launcher, no LÖVE, no PPSSPP e no app do PortMaster.
    - **Decisão:** o GA36 fica no SDL3, como o usuário pediu ao migrar para o SDL3. O launcher, que ficou fora da tolerância, volta a ser medido na 2.11 com o `lume-ui` no SDL3 nativo. A tabela está no `docs/tuning/ga36.md`.
- [x] 2.6 O mesmo A/B no R36S contra a 1.1 (PPSSPP em Vulkan e OpenGL), mais o controlador por gargalo vendo os quadros (`pacing` diferente de zero). Verificação: a tabela no `docs/tuning/r36s.md` e a decisão da imagem para o R36S.
  - 2026-12-17/18, build `20261217-230858`, clock fixo de CPU 1200 MHz e GPU 400 MHz, a mesma cena da 1.1:
    - **quadros:** 59,0 quadros/s nos dois backends e nas duas rodadas, igual à 1.1.
    - **CPU:** no Vulkan, EmuThread em 43,9 e 43,6% e render em 6,7 e 7,0% (a 1.1 deu 43,8% e 6,3%). No OpenGL, EmuThread em 47,5% e render em 26,5%, contra 47,0% e 18,7%: o render gasta 8 pontos a mais com os mesmos quadros. O R36S usa o Vulkan no PSP.
    - **memória:** a livre mínima ficou em 433,7 MB, contra 439 MB.
    - **kernel:** a contagem pelo `drm-page-flips` prova a 1.4 no R36S.
    - **controlador (2026-12-18):** com um perfil temporário no cartão (`controller=auto` e a GPU travada em 400 MHz, na classe `psp`), o `powerctl.state` deu `fps 59.7`. A linha final contou 2 quedas como `sync` e `pacing=0`, porque nenhum recurso passou de 50%. O controlador lê os quadros do SDL3, e o perfil saiu do cartão.
    - **Decisão:** o R36S fica no SDL3. Os quadros são os mesmos, e o custo de render do OpenGL não pesa, porque o PSP do R36S usa o Vulkan. A tabela está no `docs/tuning/r36s.md`.

- [x] 2.7 Inventário da escada (design D10): para cada app SDL da imagem (LÖVE, PPSSPP, mupen64plus, app do PortMaster), dizer:
  - se o upstream tem uma versão estável que usa o SDL3, e qual;
  - se o código é aberto, com a licença;
  - a versão que o Lume usa hoje.

  Verificação: a tabela no design D10, com a fonte de cada linha.
  - 2026-12-17 (merge do commit 4781c87): só o PPSSPP tem versão SDL3 estável no upstream (2.0 e 2.0.1, sem opção de SDL2). Ficam no `sdl2-compat`, sem pacote de teste:
    - o LÖVE: o 12, já em SDL3, ainda não tem release;
    - o mupen64plus: o SDL3 só existe num PR em rascunho;
    - o app do PortMaster: o PySDL2 0.9.17 não tem versão SDL3.

    A 2.8 se resume a atualizar o `ppsspp-standalone-next` para a 2.0.1.
- [x] 2.8 (Não se aplica: o usuário decidiu em 2026-12-17 não forçar o SDL3 nos apps e emuladores já escolhidos. O que só aceita SDL2 fica no `sdl2-compat`, e o PPSSPP continua no 1.20.4.) Pacotes de teste SDL3 nativo dos apps que a 2.7 aponta, fora da imagem (`_lume_test_only`). O PPSSPP 2.0 (`ppsspp-standalone-next`) já existe. Verificação: `test_aports.py` passando, e nenhuma lista da imagem citando os pacotes.
- [x] 2.9 (Não se aplica, pela mesma decisão da 2.8: os apps escolhidos ficam no `sdl2-compat`, e a 2.5 e a 2.6 já medem esse degrau.) A/B SDL3 nativo × `sdl2-compat` por app, nos dois consoles, com o clock fixo e a conferência do usuário, pela regra do D10. Verificação: as linhas de cada app na tabela da 6.1 e o degrau escolhido.
- [x] 2.10 Porte do `lume-ui` para o SDL3 nativo:
  - o crate `sdl2` 0.37 passa a `sdl3`, em `lume/lume-ui/src/sdl.rs` e `main.rs`;
  - o `lume_cross.py` e o aport `lume-launcher` passam ao `sdl3-dev`/`sdl3` (o `sdl2-compat` sai do `depends` do launcher);
  - as variáveis do D5 que o `lume-ui` usa conferidas nos nomes do SDL3.

  Verificação: os testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto), `cargo test` do workspace, `test_lume_cross.py` e `test_aports.py` passando.
  - 2026-12-17 (commit f34b2d4, merge na branch):
    - **crates:** o `sdl3` 0.23 com ligação dinâmica à `libSDL3.so.0` do sistema; os 51 símbolos que o binário usa existem no SDL3 3.4.10 do Alpine.
    - **o que mudou no código:** o filtro linear passou para cada textura; a lista de renderers começa no GLES2 (o SDL3 não cai sozinho para os outros); a linha de log continua "video KMSDRM, renderer ...", que o self-test da VM procura.
    - **build:** o `lume-launcher` (r31) depende do `sdl3`; o sysroot cruzado tira o `sdl2-dev` e o `sdl2-compat-dev`.
    - **testes:** `cargo test` do workspace com 615 testes passando; o `lume-ui` passou nas duas execuções (81 + 20 + 128); a tela de início é igual pixel a pixel à do SDL2.
    - **para a 2.11:** o vsync (`SDL_SetRenderVSync`, procurar `vsync not set` no log); um renderer que não seja o GLES; a piscada na troca do splash para o launcher; o tempo de abertura.
- [x] 2.11 Build e `push` do launcher portado, e o A/B contra a 2.5 (launcher no compat) e a 1.2 (SDL2): abertura do launcher pela mediana de 5 boots, memória, e imagem, botões e textos conferidos pelo usuário nos dois consoles. Verificação: as linhas do launcher na tabela da 6.1 e a decisão.
  - 2026-12-17, GA36 (build `20261217-215435`, `lume-launcher` r40 no SDL3 nativo):
    - **o que subiu:** o renderer `opengles2`, sem `vsync not set` no log, e só a `libSDL3.so.0.4.10` carregada.
    - **boots 423 a 427:** primeiro quadro do launcher em 30,75 / 25,52 / 24,92 / 26,54 / 25,48 s, mediana de **25,52 s**, contra 25,92 s no SDL2 e 27,21 s no compat. Do frontend ao launcher, mediana de **4,52 s**, contra 4,50 s e 5,34 s: dentro da tolerância. O porte recuperou o que o compat tinha perdido.
    - **conferência do usuário:** "aparentemente está igual".
    - **Decisão do GA36:** o launcher fica no SDL3 nativo. Falta o R36S.
  - 2026-12-17, R36S (build `20261217-230858`):
    - **boot:** mediana de 25,17 s em 5 boots, contra 24,69 s no SDL2. Do frontend ao launcher, 5,59 s contra 6,13 s, um empate.
    - **conferência do usuário (2026-12-18):** "no meu teste jogando o R36S está funcionando tudo ok".
    - **Decisão do R36S:** o launcher fica no SDL3 nativo, como no GA36.

## 3. Prova final: `gcompat` contra o glibc nativo (fechada: jogos sempre no glibc)

- [x] 3.1 O desvio de teste do design D6. Com `/run/lume/port-glibc-gcompat` presente e de dono root, o binário glibc abre pelo carregador do `gcompat` em `/run/lume-gcompat/`, com o mesmo ambiente e sem montar o slot. O preferido é fazer isso no `lume-glibc`, ligando esse carregador em `/lib` no lugar do da base. Sem o arquivo, o caminho é o de hoje.

  Também entra uma receita de desenvolvimento que copia o `gcompat`, o `libucontext` e o `libobstack` do Alpine 3.24 da arquitetura do console para `/run/lume-gcompat/`, conferidos por SHA256. Verificação:
  - os testes de host do `lume-glibc` cobrindo os dois caminhos e o arquivo de dono errado;
  - nenhuma lista da imagem citando o `gcompat`.
  - 2026-12-17: o desvio ficou no `lume-glibc` (r2, código de saída 80 para os arquivos recusados) e a receita é `lume dev gcompat push|on|off|status`. Os testes de host passaram, com `FAILS=0`.
    - Com o desvio ligado, o `VK_DRIVER_FILES` que aponta para a base é apagado, porque a PanVK da base não existe no lado B.
    - **Para a 4.1:** no armv7 o carregador do `gcompat` executa `/lib/ld-musl-arm.so.1`, mas o musl instala `ld-musl-armhf.so.1`. O desvio cria esse link, e a troca definitiva vai precisar do mesmo link na imagem.
    - Só a prova no aparelho mostra o carregador de verdade, o loop e o bind sobre o `/run`: fica para as 3.2 e 3.3.
- [x] 3.4 (Não se aplica: o usuário decidiu em 2026-12-17 que os jogos ficam sempre no glibc.) Aports de teste musl dos ports de prova com fonte aberto que a 2.7 confirmar (Apotris, GZDoom, o runtime `frt` do Godot 3.5), fora da imagem (`_lume_test_only`). Cada um é compilado contra o SDL da imagem: o SDL3 nativo, se o upstream tiver versão SDL3, senão o `sdl2-compat`. Um port sem fonte aberto fica anotado como "sem degrau musl". Verificação: `test_aports.py` passando, e nenhuma lista da imagem citando os pacotes.
- [x] 3.5 Build da 2.10 (o launcher portado) nas duas arquiteturas, na fila de CPU e sob a proteção de calor. Verificação: os pacotes em `out/repo/<arch>/` e o launcher portado num build de fragmento.
  - 2026-12-17: o `lume-launcher` r40 (SDL3 nativo) foi construído para armv7 e aarch64. Ele entrou nos builds de fragmento `20261217-215435` (GA36) e `20261217-230858` (R36S). O log do launcher mostra só a `libSDL3.so.0` carregada.
- [x] 3.2 (Feita em parte e fechada pelo usuário em 2026-12-17: "para games é para sempre usar o glibc".)
  - 2026-12-17, build `20261217-210113`, com o clock fixo: o port 1 pelo nativo (A) abriu a 55,1 quadros/s, com 63,9% de CPU, 33 MB de RSS e o primeiro quadro em 4,8 s. Pelo `gcompat` 1.1.0 (B), o port não abre: `Error relocating Apotris.armhf: fcntl64: symbol not found`. É o único símbolo ausente: o binário glibc armhf compilado com arquivos grandes chama o `fcntl64`, que o `gcompat` não tem. O usuário aceitou a perda: os jogos ficam no glibc nos dois consoles, e o desvio foi desligado.
  - Texto original: prova final no GA36, sobre a imagem da 2.4: os ports de prova pelo nativo (A), pelo `gcompat` (B) e, onde houver, pelo binário musl da 3.4 (M), na ordem A, B, M, A, B, M, ligando e desligando o desvio e trocando o binário sem reboot, com o clock fixo e a conferência do usuário. Vale a regra do D10; entre o `gcompat` e o nativo, no empate fica o `gcompat`. Um port que não abre num degrau conta como "sem compatibilidade" nele. Verificação:
  - a tabela "musl × gcompat × nativo" no `docs/tuning/ga36.md`, com a causa de cada falha (símbolo, `time_t`, biblioteca);
  - a decisão do GA36 anotada no design.
- [x] 3.3 (Não se aplica: decisão do usuário de 2026-12-17, os jogos ficam sempre no glibc.) O mesmo no R36S, em GL e em Vulkan. Verificação: a tabela no `docs/tuning/r36s.md` e a decisão do R36S anotada no design.

## 4. Troca para o `gcompat` (consoles em que ele empatou ou ganhou)

Grupo inteiro **não se aplica**: o usuário decidiu em 2026-12-17 que os jogos ficam sempre no glibc (design D6 e D7).

- [x] 4.1 (Não se aplica.) Fechar o design D7 com o que a prova mostrou (e, para um port que ganhou no musl, a forma de entrega): as bibliotecas musl que faltaram, o caminho do `port-run`, o papel que sobra para o `lume-glibc` e os slots por console. Escrever o delta da spec `glibc-ports` em `specs/glibc-ports/spec.md` (requisitos "Port glibc nunca carrega biblioteca musl" e "Biblioteca ausente vira evento"). Verificação: `openspec validate sdl3-runtime --strict` passando, e o D7 sem "a decidir".
- [x] 4.2 (Não se aplica.) Implementar a troca do D7:
  - o `gcompat` e as bibliotecas musl na lista e no slot `runtime`;
  - o `port-run` abrindo o binário glibc pelo `gcompat`, com EGL e Vulkan da imagem;
  - o `lume-glibc` só com os runtimes (e o modo da base para o console que ficar nela);
  - o slot `glibc` fora dos consoles que adotarem o `gcompat`;
  - o desvio de teste da 3.1 removido;
  - o evento de biblioteca ausente lendo a mensagem do musl.

  Verificação: os testes de unidade e de host do `port-run`, do `lume-glibc`, dos slots e dos ports passando, e o `docs/LAUNCHER.md` com a forma nova dos ports glibc.
- [x] 4.3 (Não se aplica.) Build das duas imagens com a troca, e `push`. Verificação: o manifesto com o `gcompat`, o `SLOTS` sem o slot `glibc` nos consoles que o adotaram, e os dois bootando até o launcher.
- [x] 4.4 (Não se aplica.) Prova no GA36, com o usuário:
  - os ports de prova abrindo pela imagem nova;
  - o Fn+Start encerrando;
  - um port com runtime `.squashfs`, se o GA36 tiver algum;
  - o evento de biblioteca ausente com um binário de teste.

  Verificação: as medidas dentro da tolerância contra a 3.2, e o `events.log` com a linha `ports FAIL` sem nome de jogo.
- [x] 4.5 (Não se aplica.) O mesmo no R36S, com o Starcatcher (runtime `frt`) e o GZDoom em GL e Vulkan. Verificação: as medidas dentro da tolerância contra a 3.3, e o evento como na 4.4.

## 5. Base glibc no SDL3, nos dois consoles (o `gcompat` foi recusado)

- [x] 5.1 No `glibc_base.py` (design D8), mais a troca da base para o Debian 13 (trixie, glibc 2.41), decidida pelo usuário em 2026-12-17: o snapshot logo depois do 13.8, os nomes dos pacotes conferidos no índice do trixie para armhf e arm64 (os `*t64` do armhf) e as dependências de build da Mesa e do SDL3 no trixie:
  - o SDL3 3.4.10 e o `sdl2-compat` 2.32.68, de tarballs com SHA512 fixo;
  - as opções do SDL3 conferidas no `CMakeLists.txt` do 3.4.10;
  - `libsdl3.*` no `FORBIDDEN_PACKAGE_PATTERNS`;
  - o caminho do SDL2 mantido para o A/B e a volta;
  - o teste de versão contra o índice do Alpine.

  O `test_lume_glibc.sh` confere a `libSDL3.so.0` no `ld.so.cache`. Verificação: `test_glibc_base.py` passando, com os testes novos.
  - 2026-12-17 (commit bf6da1c, merge na branch):
    - **base:** Debian 13.8, snapshot `20261122T000000Z`, `debian:trixie-slim`. Os nomes t64 (`libasound2t64`, `libglib2.0-0t64`) valem nas duas arquiteturas; o fecho dá 22 pacotes no armhf e 23 no arm64, nenhum proibido.
    - **SDL:** o SDL3 3.4.10 e o `sdl2-compat` 2.32.68, com os SHA512 iguais aos dos APKBUILDs do Alpine 3.24. Todas as opções foram conferidas no `CMakeLists.txt`; o `SDL_ROCKCHIP`, o `SDL_OPENVR` e o `SDL_LIBURING` ficam desligados, e o `SDL2COMPAT_X11=OFF` é obrigatório.
    - **seleção:** `lume build-glibc --arch <a>` faz o SDL3, e `--sdl sdl2` faz o SDL2 de antes, para o A/B. O manifesto ganhou a linha `sdl=`.
    - **checagens:** `libsdl3.*` entre os proibidos, a `libSDL3.so.0` e a `libSDL2-2.0.so.0` exigidas no `ld.so.cache`, e as versões comparadas com o índice do Alpine.
    - **testes:** `test_glibc_base.py` com 75 passando; o `test_lume_glibc.sh` com `FAILS=0`.
    - **efeito colateral:** o `gpu_shaderdb.py` também passa ao snapshot 13.8, e os testes dele passam.
- [x] 5.2 Build da base SDL3 das duas arquiteturas (armv7 e aarch64), com o `lume-glibc` da 5.4. Verificação: o manifesto com as duas versões e a checagem de programas e bibliotecas proibidas passando.
  - 2026-12-17: as bases armhf e arm64 foram construídas (Debian 13.8, glibc 2.41, SDL3 com o `sdl2-compat`). Os manifestos estão em `rootfs/glibc/manifest-armhf.txt` e `manifest-arm64.txt`, e a checagem de proibidos passou. O GA36 está no slot `glibc-51bd25a96656`, e o R36S no `glibc-23bc0f7386ee` (imagem `20261217-230858`).
- [x] 5.3 A/B da base em cada console (base de hoje: Debian 12 com SDL2; base nova: Debian 13 com SDL3; no GA36, conferir o risco do `time_t` dos pacotes `*t64` com o port de prova): `push` do slot com SDL2 e do slot com SDL3, na ordem A, B, A, B, com os ports de prova e a conferência do usuário. No empate, fica o SDL3. Verificação: a tabela "base SDL2 × base SDL3" no `docs/tuning/<console>.md` e a base decidida no `SLOTS`.
  - 2026-12-17, GA36 (A, B, A, B pelo `SLOTS`):
    - o port 1 abre na base Debian 13 + SDL3, e o `time_t` dos pacotes `*t64` não quebrou o binário armhf;
    - fps igual, CPU +1,5 ponto e RSS +1 a 2 MB;
    - o primeiro quadro fica fora da tolerância: +0,5 s ao reabrir e até +1,8 s depois do boot;
    - **o usuário aceitou o atraso** ("aceito o atraso para ter algo mais novo"): o GA36 fica na base nova (slot `glibc-51bd25a96656`).
    - A tabela está no `docs/tuning/ga36.md`.
    - Conferência do usuário no port pela base nova: "está tudo ok, aparentemente". O GA36 está encerrado.
    - Falta o R36S, que precisa do build da base arm64.
  - 2026-12-18, R36S (A, B, A, B pelo `push`):
    - **imagens:** A é a `20261217-155236`, com Debian 12 e SDL2. B é a `20261217-230858`, com Debian 13 e SDL3.
    - **condições:** os 4 ports de prova, 2 rodadas por boot e o clock fixo.
    - **abertura:** os 4 ports abriram nas 8 rodadas de cada base.
    - **resultado:** o GZDoom empata nos dois backends; o `frt` ganha na base nova (+1,7 quadro/s, −6 pontos de CPU, primeiro quadro ~2 s mais rápido). O port 1 tem os mesmos quadros, a CPU ~5 pontos acima e o primeiro quadro ~0,3 s mais lento.
    - **Decisão pela regra do empate:** a base nova fica, e é a do slot `glibc-23bc0f7386ee` da imagem B, que está no aparelho. A tabela está no `docs/tuning/r36s.md`.
    - **conferência do usuário (2026-12-18):** "no meu teste jogando o R36S está funcionando tudo ok". O R36S está encerrado.
- [x] 5.4 Tirar o desvio de teste do `gcompat` (3.1):
  - o `lume-glibc` volta ao comportamento fixo de antes, sem o arquivo `/run/lume/port-glibc-gcompat` nem o código de saída 80;
  - a receita `lume dev gcompat` e o `src/lume_tool/gcompat_detour.py` saem, com os testes deles;
  - o `pkgrel` do `lume-glibc` sobe, e o README perde a seção do desvio.

  O achado do `fcntl64` fica registrado no design (D6). Verificação: o `test_lume_glibc.sh` com um teste de que o arquivo de dono root é ignorado, a suíte de unidade passando, e nenhuma referência a `port-glibc-gcompat` fora do histórico da change.
  - 2026-12-17 (commit ab30957, merge na branch):
    - o commit da 3.1 foi revertido exatamente, e o `lume-glibc.c` ficou idêntico ao de antes dela;
    - o `lume-glibc` passou ao r3; a receita e os testes do desvio saíram;
    - o `test_lume_glibc.sh` terminou com `FAILS=0`, com o caso novo (o arquivo antigo de dono root é ignorado), e a suíte de unidade passou;
    - só o próprio teste ainda cita o caminho antigo.

## 7. Sobre nas Configurações (P-92, pedido do usuário, 2026-12-17, design D11)

**Grupo movido para a `launcher-adjustments` em 2026-12-18** (decisão do usuário: "o Sobre vai ficar no launcher"): lá são as tarefas 17.1 a 17.4, a D13 e o requisito na spec `game-launcher`. As tarefas abaixo ficam como registro, marcadas por terem saído desta change.

- [x] 7.1 (Movida para a `launcher-adjustments` 17.1.) Protótipo (`docs/lume-launcher/prototipo/`): o item "Sobre" nas Configurações, ao lado de "Sistema", com o sistema (versão, build, data), o console, o kernel, as bibliotecas principais com a versão (SDL3, `sdl2-compat`, Mesa, RetroArch, base Debian e glibc) e a entrada "Todos os pacotes" (lista rolável). Textos en, pt e es, nos 4 temas. Verificação: a régua a 640x480 nos temas e idiomas sem corte, e a aprovação do usuário no navegador, anotada no `design-das-telas.md` com a data.
  - 2026-12-18 (o usuário sentiu falta do "Sobre" no protótipo):
    - **o protótipo:** está em `src/about.js`, com o item logo depois de "Sistema" (telas `?tela=sobre` e `?tela=sobre-lista&pacote=N`).
    - **a prévia:** ao selecionar o item, mostra o sistema, a versão (build e data), o modelo e o kernel. Depois, as bibliotecas: SDL3, sdl2-compat, Mesa, RetroArch, Alpine e a base dos ports (Debian 13.8 com glibc 2.41).
    - **a lista:** A ou ▶ abrem "Todos os pacotes", com os 218 pacotes reais do build `20261218-100415` do R36S. ▲▼ movem e dão a volta, L1/R1 pulam 10, a posição aparece embaixo ("140 de 218") e B volta.
    - **conferido:** o `check-i18n.js` passa, e as duas telas cabem a 640x480 no Chrome. Falta a aprovação do usuário.
- [x] 7.2 (Movida para a `launcher-adjustments` 17.2.) Leitura dos dados no `lume-core`, só ao abrir a tela:
  - o `/etc/os-release`, o `/boot/VERSION` e a versão do kernel;
  - o banco do `apk` (`/lib/apk/db/installed`): nome e versão de cada pacote, mais as principais da D11;
  - a versão da base glibc, num arquivo que o build deixa ao lado do slot `glibc` (decidir onde, sem montar a base; o `glibc_base.py` e o build gravam esse arquivo).

  Verificação: testes de unidade com arquivos falsos (os campos lidos, o arquivo ausente que vira "—", o banco do `apk` grande lido em tempo curto), e o teste do build que confere o arquivo da base.
- [x] 7.3 (Movida para a `launcher-adjustments` 17.3.) A tela no `lume-ui`, como no protótipo aprovado, depois do merge da 2.10 (o `lume-ui` já no SDL3): o `SetRow::About` ao lado do `System`, e a lista rolável de pacotes com a régua do protótipo. Verificação: os testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto), sem corte nos 3 idiomas, e um teste de que nada do Sobre é lido antes de a tela abrir.
- [x] 7.4 (Movida para a `launcher-adjustments` 17.4.) Build e `push` nos dois consoles, juntos com a 2.11 e a 5.2, e a prova com o usuário: as versões batem com o manifesto do build e com o slot `glibc`, a lista rola, e o tempo até o launcher não muda (a mediana de 5 boots da 2.11). Verificação: a nota nesta tarefa e a P-92 movida para "Concluídas".

## 6. Decisões

- [x] 6.1 Registrar no design, por console e com a data:
  - a imagem: SDL3, ou a volta ao SDL2;
  - a base glibc dos ports: SDL3, ou a volta ao SDL2;
  - a tabela completa do D10, por app e por port: cada degrau (SDL3 nativo, `sdl2-compat`; musl, `gcompat`, glibc nativo) com se abre, fps, CPU, memória, primeiro quadro, a conferência do usuário e o degrau escolhido, sem nome de jogo.

  O lado que voltar volta por `git revert` dos commits dele e um novo build.

  Limpeza do cartão do R36S (pedido do usuário em 2026-12-17): depois da 5.3 no R36S e da 3.6 da `psp-n64-portmaster` (a seta do mouse), o GZDoom sai do cartão. Saem os dois scripts (`GZDoom OpenGL.sh`, `GZDoom Vulkan.sh`), a pasta `doomengines`, as entradas da `gamelist.xml` e o `port.json.sdl3-backup`, e o índice é refeito. No GA36 ele já saiu (2026-12-17); lá ele tinha ido por engano.
  - **Feito no R36S em 2026-12-18:**
    - saíram os dois scripts e a pasta `doomengines`, com o `port.json.sdl3-backup` dentro dela;
    - saíram os 2 blocos `<game>` inteiros da `gamelist.xml`, e a cópia ficou em `gamelist.xml.sdl3-backup`;
    - o `lume-index ports` refez o índice, que agora tem 2 ports;
    - o console reiniciou e voltou com o launcher.
  - **Registrado em 2026-12-18:** a seção "Decisões finais (6.1)" do design, com a imagem, o launcher e a base glibc no SDL3 nos dois consoles, e a tabela do D10 por app e por port. O "Sobre" (grupo 7) foi para a `launcher-adjustments`.

    O GZDoom continua só no conjunto de teste (`var/roms_test`).

  Verificação:
  - a imagem e os slots de cada console no estado decidido, com os manifestos conferidos;
  - o `docs/PENDENCIAS.md` com a P-56 e a P-139 atualizadas pela forma nova, e uma pendência para o porte do `lume-ui` ao SDL3, se o usuário quiser.
