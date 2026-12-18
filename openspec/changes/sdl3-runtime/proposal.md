# Proposta

## Por quê

O Lume segue a última versão de tudo: Alpine 3.24, Mesa e kernel atuais. O SDL é a exceção. A imagem leva o SDL2 2.32.10, e a base glibc dos ports compila o mesmo SDL2. O SDL2 está em manutenção, e o desenvolvimento do SDL agora acontece no SDL3. O Alpine 3.24 já traz:
- o `sdl3` 3.4.10;
- o `sdl2-compat` 2.32.68, que fornece a `libSDL2-2.0.so.0` e roda o SDL3 por baixo;
- o `gcompat` 1.1.0, que roda binários glibc sobre o musl.

Decisões do usuário em 2026-12-17:
- **migrar para o SDL3**: todo app SDL roda sobre o SDL3, inclusive os ports glibc, e os apps SDL2 passam pelo `sdl2-compat`;
- **prova final dos ports:** os ports glibc rodando pelo `gcompat` sobre o musl, com o SDL3 e a Mesa da imagem, contra o glibc nativo como está hoje (a base Debian com o SDL2). **Se o desempenho for igual ou maior, os ports passam a usar o `gcompat`**, e a troca é feita nesta change. A D0 da `psp-n64-portmaster` tinha recusado o `gcompat` sem medir;
- só no console em que o `gcompat` perder a base glibc fica, e ela ganha o SDL3 com o compat; no empate, fica o SDL3;
- o trabalho fica na branch atual (`feature/launcher-adjustments`), junto das outras changes ativas.

Decisões do usuário, mais tarde no mesmo dia (2026-12-17):
- **escada de SDL:** os testes usam primeiro o SDL3 nativo, onde o upstream do app já tem versão SDL3; sem compatibilidade, o `sdl2-compat`;
- **escada de C:** cada port de prova roda primeiro no musl, compilado por nós do fonte quando ele é aberto; depois no `gcompat`; depois no glibc nativo;
- **avaliação completa:** uma tabela por app e por port, com cada degrau medido;
- **o `lume-launcher` é portado para o SDL3:** o `lume-ui` passa ao crate `sdl3`.

## O que muda

- **Imagem musl:** o `sdl2` sai e entram o `sdl2-compat` e o `sdl3` do Alpine. O `sdl2` fica proibido nos slots. O `sdl2_ttf`, `sdl2_image`, `sdl2_mixer` e `sdl2_gfx` continuam, sobre o compat. Os aports que compilam contra o SDL2 (`lume-launcher`, `ppsspp-standalone` 1.20.4 e `mupen64plus-standalone-test`) passam ao `sdl2-compat-dev`, e o código Rust do `lume-ui` não muda.
- **Contagem de quadros:** o PPSSPP 2.0 com SDL3 deu zero no `drm-page-flips` (tarefa 4.4 da `overclock-and-factory-settings`). Uma investigação abre a change e define o conserto. Sem a contagem, o controlador por gargalo, a barra de status e as ferramentas de medição ficam cegos em todo app SDL.
- **Prova final, `gcompat` contra o glibc nativo**, nos dois consoles, sobre a imagem já no SDL3. Um desvio de teste, ligado só por um arquivo em `/run`, faz os mesmos ports rodarem pelo `gcompat`. A medida segue a ordem A, B, A, B, por port: se abre, fps, CPU, memória e tempo até o primeiro quadro, mais a conferência do usuário.
- **Se o `gcompat` empatar ou ganhar num console**, a troca é feita para ele:
  - o `port-run` abre os binários glibc pelo `gcompat`;
  - o `gcompat` e as bibliotecas musl que a base Debian supria entram na imagem;
  - o slot `glibc` sai daquele console;
  - o `lume-glibc` fica só com a montagem dos runtimes `.squashfs` do PortMaster.
- **Se o `gcompat` perder num console**, a base glibc daquele console troca o SDL2 pelo SDL3 3.4.10 com o `sdl2-compat` 2.32.68 (as mesmas versões da imagem) e passa por um A/B próprio contra o SDL2. No empate, fica o SDL3.
- **Prova nos dois consoles** da imagem musl: abertura do launcher, LÖVE, PPSSPP, o app do PortMaster, controles pela persona do `lume-input`, memória e fps.
- **Escadas e avaliação completa:** pacotes de teste SDL3 nativo dos apps cujo upstream já tem versão SDL3, e aports de teste musl dos ports de prova com fonte aberto (Apotris, GZDoom, o runtime `frt` do Godot), fora da imagem. A prova final de cada port passa a ter três degraus: musl, `gcompat` e glibc nativo.
- **Launcher no SDL3:** o `lume-ui` é portado do crate `sdl2` para o `sdl3`, e o `lume-launcher` passa a depender do `sdl3` em vez do `sdl2-compat`. O A/B mede a abertura do launcher, a memória, a imagem, os botões e os textos.
- **Documentação:** o `docs/LAUNCHER.md` passa a dizer o que o sistema usa de fato (hoje ele diz que o `sdl2` do Alpine 3.24 já é o compat, e não é). A documentação dos ports glibc é atualizada conforme a forma escolhida.

Fora do escopo:
- portar código de terceiros para a API do SDL3: o que não tem versão SDL3 no upstream fica no `sdl2-compat`;
- ports que trazem a própria `libSDL2` na pasta deles: eles não passam pelo SDL3 do sistema, e isso fica registrado como limite.

## Capacidades

### Novas capacidades

- `sdl-runtime`: o SDL do sistema. Todo app SDL roda sobre o SDL3, com uma versão só, sem recompilar os apps SDL2, com os quadros contados pelo kernel e os controles e as variáveis de ambiente do Lume valendo. Inclui a forma dos ports glibc, decidida pela prova final.

### Capacidades modificadas

- `glibc-ports`, **só nos consoles em que o `gcompat` ganhar a prova final**. O requisito "Port glibc nunca carrega biblioteca musl" passa a valer só para a base nativa, e nesses consoles o port glibc passa a carregar as bibliotecas musl da imagem pelo `gcompat`. O requisito "Biblioteca ausente vira evento" continua, com a mensagem do carregador do musl. O delta é escrito depois da prova (tarefa 4.1), com o que ela mostrar.

## Impacto

- `rootfs/packages.txt`, `rootfs/slots.toml` e os testes de slots e fragmentos.
- `aports/lume-launcher`, `aports/ppsspp-standalone`, `aports/mupen64plus-standalone-test` e o `test_aports.py`.
- `lume/lume-ui` (o porte para o crate `sdl3`) e o `src/lume_tool/lume_cross.py`.
- Aports de teste novos: os apps no SDL3 nativo, conforme o inventário, e os ports de prova em musl.
- `aports/lume-games/files/usr/libexec/lume/port-run`, `aports/lume-glibc` (o desvio de teste e, se o `gcompat` ganhar, a redução ao papel dos runtimes) e os testes dos ports.
- Se o `gcompat` perder em algum console: `src/lume_tool/glibc_base.py`, `tests/unit/test_glibc_base.py`, `tests/glibc/test_lume_glibc.sh` e `rootfs/glibc/manifest-*.txt`.
- Talvez `kernel/patches/0036-*` ou o `lume-powerctl`, conforme a investigação da contagem.
- Builds: as duas imagens, mais o kernel e as bases glibc só se forem precisos. Provas no GA36 e no R36S, divididas em janelas com a `overclock-and-factory-settings`.
- Espaço: o `sdl3` (~0,97 MB) e o `sdl2-compat` (~0,12 MB) entram no lugar do `sdl2` (~0,59 MB). Com o `gcompat`, o slot `glibc` sai, e com ele ~25 a 45 MiB por console.
