# Shader-db no PC (lume-gpu D3, tarefa 4.1)

`lume gpu shaderdb` compila o corpus GLES (ver `corpus.md`) para a GPU do console no PC, sem
aparelho, e grava as estatísticas de cada shader. Código em `src/lume_tool/gpu_shaderdb.py`,
imagem em `containers/shaderdb.Containerfile`.

## Como funciona

1. **Imagem** `localhost/lume-shaderdb:<hash>` (Debian trixie pelo mesmo snapshot do
   `glibc_base`): dependências de build do Mesa (LLVM só para o `mesa_clc` e os shaders
   pré-compilados do `panfrost`), o shader-db do Mesa (`run`) e o Fossilize
   (`fossilize-replay`, `fossilize-disasm`), ambos fixados por commit. A etiqueta muda com o
   Containerfile ou com qualquer entrada fixada.
2. **Mesa do PC**: o tarball e a série de patches de `aports/mesa` (a mesma árvore das imagens),
   configurado com `-Dgallium-drivers=lima,panfrost`, `-Dvulkan-drivers=panfrost`,
   `-Dtools=drm-shim`, sem cache de shader e com as asserções ligadas. Fica no cache
   (`.cache/lume-gpu/shaderdb-mesa/<chave>/`); a chave muda com a versão, os patches, as opções e
   a imagem, então um patch novo refaz só o Mesa, não a imagem.
3. **Execução**: o `run` do shader-db com o `drm-shim` do driver em `LD_PRELOAD`. O driver
   manda as estatísticas pelo GL_KHR_debug, e o `run` as imprime por arquivo.

## A GPU fingida

| Console | Driver | Shim | Variável |
|---|---|---|---|
| R36S, Mali-G31 (Bifrost v7) | `panfrost` | `libpanfrost_noop_drm_shim.so` | `PAN_GPU_ID=7093` |
| GA36, Mali-400 | `lima` | `liblima_noop_drm_shim.so` | nenhuma |

- **G31:** o shim devolve `PAN_GPU_ID` (hexadecimal) como o `GPU_PROD_ID`; o Mesa monta
  `gpu_id = prod_id << 16 | revisão` e decodifica arquitetura 7.0, produto 3, que é a entrada
  `G31` de `src/panfrost/model/pan_model.c` (Mesa 26.1.6). Sem a variável o shim finge uma G52.
- **Mali-400:** o shim do `lima` é fixo numa Mali-450 (sem variável), mas os compiladores `gpir`
  e `ppir` não olham o tipo da GPU (só o job e o tamanho do PLB olham), então as estatísticas são
  as da Mali-400.
- **Variável de depuração:** as estatísticas chegam pelo GL_KHR_debug nos dois drivers; o
  `BIFROST_MESA_DEBUG=shaderdb` (não `PAN_MESA_DEBUG`) só repete a mesma linha no stderr.

## PanVK no shim (Vulkan)

Lendo o Mesa 26.1.6: o shim do `panfrost` responde à enumeração de dispositivos do libdrm
(`/dev/dri` e o `subsystem` falsos) e aos ioctls que o PanVK usa na versão 1.1 do driver; o PanVK
só aceita uma GPU v7 com `PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1`
(`src/panfrost/vulkan/panvk_physical_device.c`). Deve subir, mas falta a prova:
`lume gpu shaderdb --console r36s --vulkan-probe` roda o `vulkaninfo` no shim. Reexecutar
pipelines Vulkan exige os `.foz` do Fossilize, que o corpus ainda não guarda (tarefa 4.11);
por isso o comando compila só o GLES.

**Plano B:** o `bifrost_compiler` do Mesa 26.1.6 (`src/panfrost/compiler/bifrost/cmdline.c`)
só desmonta binários; não compila SPIR-V. Se o PanVK não subir no shim, o caminho é converter os
SPIR-V em GLSL (o `fossilize-disasm` usa o SPIRV-Cross) e passá-los pelo `panfrost` do GLES,
sabendo que o lowering do PanVK é outro.

## Comandos

```sh
lume gpu shaderdb --console r36s --build-only        # imagem e Mesa do PC (pesado: fila de CPU)
lume gpu shaderdb --console r36s --mesa-sample       # amostra do shader-db (shaders/glmark)
lume gpu shaderdb --console ga36 --mesa-sample
lume gpu shaderdb --console r36s                     # o corpus de var/lume-gpu/corpus/
lume gpu shaderdb --console r36s --vulkan-probe      # o PanVK sobe no shim?
lume gpu shaderdb-diff antes.json depois.json        # bloco shaderdb do registro da 1.1
```

## Registro (JSON)

Gravado em `var/lume-gpu/shaderdb/<console>-<chave>.json` (fora do git). Campos:
`schema_version` (1), `console`, `driver`, `gpu`, `mesa` (`version`, `patches`, `build_key`),
`shaders` (um por hash e estágio: `hash`, `stage`, `stats`) e `failed` (hashes do corpus sem
estatísticas). Estágios: `vertex`, `fragment`, `compute` e os do `panfrost`: `position` e
`varying` (as duas metades do IDVS) e `blend`. As estatísticas seguem os nomes do Mesa em
minúsculas com `_` (Bifrost: `instrs`, `tuples`, `clauses`, `cycles`, `arith`, `t`, `ldst`,
`v`, `preloads`, `threads`, `code_size`, `loops`, `spills`, `fills`, `spill_cost`,
`registers_used`, `uniforms_used`; `lima`: `inst`, `loops`, `spills`, `fills`). Nenhum nome de
jogo ou caminho entra no registro (`check_no_names`).

`shaderdb-diff` compara dois registros e devolve o bloco `shaderdb` do registro de patch da 1.1
(`improved`, `worsened`, `unchanged`, `mean_delta_pct`), pela estatística `cycles` no R36S e
`inst` no GA36 (ou `--metric`).
