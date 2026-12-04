# Corpus de shaders (lume-gpu, D4, tarefa 4.2)

O corpus guarda os shaders reais que o Lume compila nos jogos medidos pelo placar. Os
arquivos ficam em `var/lume-gpu/corpus/` do repositório principal (fora do git); o git guarda
só este método e o manifesto `docs/gpu/corpus-manifest.toml`. Código:
`src/lume_tool/gpu_corpus.py` (testes em `tests/unit/test_gpu_corpus.py`) e a chave de
captura no `lume-run` (`lume/lume-run/src/gameenv.rs`).

## Captura no aparelho

- **GLES:** a captura do próprio Mesa. Com `MESA_SHADER_CAPTURE_PATH=<pasta>`, o Mesa grava um
  `<id do programa>[-<n>].shader_test` a cada programa ligado (`src/mesa/main/shaderapi.c` do
  Mesa 26.1.6): uma seção `[require]` (`GLSL ES >= x.yy`) e uma seção `[<estágio> shader]` com
  o fonte de cada shader.
- **Vulkan:** a camada do Fossilize (`VK_LAYER_fossilize`), carregada como camada implícita por
  `FOSSILIZE=1`, grava `<FOSSILIZE_DUMP_PATH>.<hash>.<n>.foz`. **Ainda não há aport do
  Fossilize** (camada e `fossilize-replay`): sem o manifesto da camada instalado em
  `/usr/share/vulkan/implicit_layer.d/` ou `/etc/vulkan/implicit_layer.d/`, o `lume-run` não
  liga nenhuma variável do Vulkan.
- **Chave, só pelo placar:** o `lume bench run` (tarefa 1.5) roda como root, pela SSH,
  `gpu_corpus.capture_on_script()` antes do trecho: cria `/run/lume/gpu-capture.d/gles` e
  `vulkan`, do usuário `game`, e grava a pasta na chave `/run/lume/gpu-capture`. A cada jogo
  aberto, o `lume-run` lê a chave e acrescenta as variáveis só ao ambiente daquele jogo (e
  registra `gpu shader capture on (bench switch)` no log). Depois do trecho, o runner roda
  `capture_off_script()` (apaga a chave) e copia a pasta para o PC. Sem a chave, um jogo nunca
  recebe as variáveis: o `lume-run` as descarta do ambiente herdado e das linhas `env=` dos
  runners. A chave fica em `tmpfs` e some no reboot.

## Importação no PC

```
lume gpu corpus import <pasta> --origin core|ppsspp|port|ui --class <classe> [--core <id do core>]
```

- Classes: as do placar (`2d`, `32x-segacd`, `ps1`, `arcade`, `n64`, `psp`, `ports-3d`,
  `shaders`). O `--core` (id do core do libretro) só vale com `--origin core`.
- Cada arquivo é normalizado e recebe como nome o sha256 do conteúdo normalizado:
  `var/lume-gpu/corpus/gles/<hash>.shader_test` e `var/lume-gpu/corpus/vulkan/<hash>.spv`.
  Um shader que já está no corpus não é gravado de novo; a nova origem ou classe entra na
  lista `uses` da mesma entrada.
- Normalização do `.shader_test` (o fonte vem do jogo e pode trazer nome, autor ou caminho em
  comentário): comentários `//` e `/* */` removidos, diretivas `#line` removidas, espaços
  juntados, linhas vazias e comentários do `[require]` descartados, fim de linha `\n`; ficam só
  `[require]` e as seções de shader. Um arquivo com string entre aspas ou `#include` (por
  exemplo `#pragma` com texto) ou com texto fora do ASCII depois disso é recusado, não gravado.
- Normalização do SPIR-V (`.spv`): sem as instruções de depuração (`OpSource*`, `OpString`,
  `OpName`, `OpMemberName`, `OpLine`, `OpNoLine`, `OpModuleProcessed`, `OpDecorateString`,
  `OpMemberDecorateString`), gravado em little-endian; um módulo com `NonSemantic.*` ou com
  nome de ponto de entrada fora do formato de identificador é recusado.
- Bancos `.foz` do Fossilize são **pulados** por enquanto: o banco guarda o
  `VkApplicationInfo` (nome do programa) e os módulos com depuração, e limpá-lo exige as
  ferramentas do Fossilize, que ainda não têm aport.
- Arquivos pulados ou recusados são listados no terminal; com algum recusado o comando sai
  com 1.

## Manifesto

`docs/gpu/corpus-manifest.toml`, validado por `check_no_names` antes de ser gravado e ao ser
lido:

```toml
schema_version = 1

[[shader]]
hash = "<sha256 do conteúdo normalizado>"
api = "gles"                       # gles ou vulkan
stages = ["vertex", "fragment"]    # vertex, tess-ctrl, tess-eval, geometry, fragment, compute
uses = [{ origin = "core", class = "psp", core = "<id do core>" }]
```

Sem nome de jogo, sem caminho, sem nome de arquivo capturado.
