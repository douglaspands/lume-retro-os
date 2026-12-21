# Banco de testes do multijogador do N64 no PC

`n64link_harness.c` é um frontend libretro mínimo que roda um host e até três clientes do
`parallel_n64` com o patch do *lockstep* (`aports/_lume_patches/libretro-parallel-n64/`), cada um
num processo com a sua cópia do core, ligados por pares de sockets no lugar do netpacket do
RetroArch. Cada processo aperta os próprios botões, por um roteiro fixo diferente para cada
jogador; o core grava um hash da máquina por quadro (`LUME_N64_LINK_TRACE`) e o `compare.py`
confere, quadro a quadro, que todos ficaram iguais ao host. Serve para provar o *lockstep* a
cada atualização do core, sem os consoles.

## Compilar

O core: a fonte do `parallel_n64` no commit fixado, com o patch aplicado, compilada para o PC
sem recompilador (o x86_64 dele pede `nasm`) e com o renderizador por software disponível:

```
make FORCE_GLES=1 HAVE_PARALLEL=0 HAVE_PARALLEL_RSP=0 WITH_DYNAREC= GIT_VERSION=" <commit>"
gcc -O2 -Wall -o cache/tmp/n64link_harness tools/n64-link-harness/n64link_harness.c \
    -I<fonte do parallel-n64>/libretro-common/include -ldl
```

## Rodar

```
n64link_harness <core.so> <rom> <pasta> <quadros> <entrada do cliente 2> [<cliente 3> <cliente 4>] \
    -o parallel-n64-gfxplugin=angrylion -o parallel-n64-rspplugin=hle \
    -o parallel-n64-cpucore=cached_interpreter -o parallel-n64-angrylion-multithread=off
uv run python tools/n64-link-harness/compare.py <pasta>
```

- Cada número depois de `<quadros>` é um cliente, que entra na sessão naquele quadro da sua
  própria execução (antes disso roda sozinho, com outra história). Cada entrada refaz a sessão
  de todos.
- Os clientes enchem a memória de save com outros bytes antes de entrar: a sessão tem de levar
  a do host.
- `-o chave=valor`: opção do core, igual em todos. O renderizador por software (`angrylion`)
  dispensa OpenGL; com `multithread=off` ele escreve na RDRAM no mesmo instante em todos.
- `-e NOME=valor`: variável de ambiente para todos. `LUME_N64_LINK_TRACE_STATE=1` troca o hash
  da RDRAM pelo hash do save state inteiro; `LUME_N64_LINK_TEST_POKE=<quadro>` troca um byte da
  RDRAM dos clientes naquele quadro, para ver a dessincronia detectada e a sessão refeita.
- O log do *lockstep* (`[parallel-n64] link: ...`) sai no stderr. Os traços e as pastas de save
  ficam na `<pasta>`; ROMs e pastas com nome de jogo ficam em `cache/`, fora do repositório.
