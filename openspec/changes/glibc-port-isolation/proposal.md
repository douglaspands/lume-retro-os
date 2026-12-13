# Proposal

## Why

Um port glibc do PortMaster pode carregar uma biblioteca musl do Alpine e cair com SIGSEGV
(P-139). O loader glibc, dentro do namespace do `lume-glibc`, procura em `/lib` e `/usr/lib`
quando a biblioteca falta à base, e lá estão as do Alpine. Em 2026-12-13 o GZDoom do port Doom
Engines caiu em 4 s porque o `libfluidsynth` do port pediu a GLib, que a base não tinha, e o
loader carregou a GLib musl no processo glibc. Achar a causa levou uma investigação longa. O
problema volta a cada port novo que pedir algo que a base não tem.

## What Changes

- No namespace de um port glibc, as bibliotecas do Alpine deixam de ser visíveis para o loader
  glibc em `/lib` e `/usr/lib`. Os programas musl do port continuam achando as suas: o shell do
  script, as ferramentas e o runtime `frt`.
- Uma biblioteca que falte à base faz o port sair com a mensagem do loader, que diz qual
  biblioteca não foi achada ("cannot open shared object file"), no log do frontend, em vez de
  um SIGSEGV.
- O `port-run` deixa uma linha de evento quando um port glibc sai por biblioteca ausente, com o
  nome da biblioteca e sem o nome do jogo, para a falha aparecer no `events.log`.
- Nada muda para os ports LÖVE e musl, nem fora do namespace.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `glibc-ports` (criada pela change `psp-n64-portmaster`, ainda não arquivada): um port glibc
  nunca carrega uma biblioteca do sistema musl, e uma biblioteca ausente vira um erro claro.

## Impact

- `aports/lume-glibc/lume-glibc.c`: a montagem do namespace e o caminho de bibliotecas do musl
  dentro dele; testes em `tests/glibc/test_lume_glibc.sh`.
- `aports/lume-games/files/usr/libexec/lume/port-run`: a linha de evento; testes em
  `tests/ports/test_ports.sh`.
- `docs/PENDENCIAS.md` (P-139 vira esta change e, no fim, "Concluídas") e o README do
  `lume-glibc`.
- Builds e provas nos dois consoles. As bases glibc (armhf do GA36, arm64 do R36S) não mudam.
- Depende da `psp-n64-portmaster` (spec `glibc-ports`) e é arquivada depois dela.
