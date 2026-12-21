# Banco de testes do cabo link do GBA no PC

`linkhost.c` é um frontend libretro mínimo: roda **um** GBA (o `gpsp` com o patch do cabo) como
host ou como cliente de uma sessão netpacket por TCP no próprio PC, com botões vindos de um roteiro e
capturas PNG. Dois processos, um de cada papel, formam um cabo entre dois GBAs, como os dois
consoles fazem pela rede, e o mesmo código do core roda nos dois lugares. Serve para depurar a
ligação de um jogo sem os consoles e de forma repetível.

## Compilar

```
gcc -O2 -Wall -o cache/tmp/linkhost tools/gba-link-harness/linkhost.c \
    -I<fonte do gpsp>/libretro/libretro-common/include -ldl
```

O core: a fonte do gpsp no commit fixado com `aports/_lume_patches/libretro-gpsp/*.patch`,
compilada para o PC sem o recompilador (`make HAVE_DYNAREC=0`). Com `-DLINK_TRACE` nas
`CFLAGS`, cada transferência sai no log (`P seq=...` no pai, `C seq=...` no filho).

## Rodar

```
linkhost <core.so> <rom.gba> host|client <porta> <quadros> <roteiro> <pasta>
```

- Rode o `host` e o `client` ao mesmo tempo, com a mesma porta.
- `LINKHOST_FAST=1`: sem o ritmo de 60 Hz, o mais rápido possível.
- `LINKHOST_LOG=<arquivo>`: o stderr (o log do cabo, `[gpSP] link: ...`) vai para o arquivo.
- A `<pasta>` é a pasta de sistema e de saves do core: ponha nela o `gba_bios.bin` original. A
  BIOS livre embutida no gpsp trava alguns jogos antes do título.
- Roteiro, uma linha por evento: `<quadro> <botão> [quadros apertado]` (botões `a b start select
  up down left right l r`) ou `<quadro> shot` (captura `host-<quadro>.png` ou
  `client-<quadro>.png` na pasta). Os roteiros citam jogos e telas: ficam em `cache/`, fora do
  repositório.
