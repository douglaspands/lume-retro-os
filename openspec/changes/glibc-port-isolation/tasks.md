# Tasks

## Grafo de execução

**Recursos exclusivos:**
- `CPU`: um build pesado por vez, sob a proteção de calor.
- `ARCH:armv7` e `ARCH:aarch64`: um build de pacotes por arquitetura.
- `GA36` e `R36S`: o console no cabo.
- `MERGE`: um merge por vez.
- Outras changes ativas no mesmo branch, que dividem esses recursos:
  - `launcher-adjustments`;
  - `lume-gpu`;
  - `psp-n64-portmaster` (fonte do spec `glibc-ports`);
  - `r36s-baseline` (o R36S de madrugada, sem push entre as noites);
  - `lume-shaders`;
  - `r36s-usb-proof`.

| nó | depende de | recursos | executor | modelo | onda |
|----|-----------|----------|----------|--------|------|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | — | — | AG | sonnet | 1 |
| 1.3 | 1.1, 1.2 | MERGE | PR | — | 2 |
| 2.1 | 1.3 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 |
| 2.2 | 2.1 | R36S | PR | — | 4 |
| 2.3 | 2.1 | GA36 | PR | — | 4 |
| 2.4 | 2.2, 2.3 | — | PR | — | 5 |

Modelos aprovados pelo usuário em 2026-12-13 (1.1 opus, 1.2 sonnet).

**Trilhas e caminho crítico:**

```
1.1 (whiteouts + caminho musl) ─┐
                                ├─> 1.3 (merge) ─> 2.1 (builds) ─┬─> 2.2 (prova R36S) ─┐
1.2 (evento no game-end) ───────┘                                └─> 2.3 (prova GA36) ─┴─> 2.4 (docs, P-139)
```

Caminho crítico: 1.1 → 1.3 → 2.1 → 2.2/2.3 → 2.4.

**Ondas:**
- 1: 1.1 e 1.2, em paralelo, cada uma na sua worktree.
- 2: 1.3.
- 3: 2.1.
- 4: 2.2 e 2.3, cada uma com o seu console.
- 5: 2.4.

**Janelas de aparelho:**
- J1 (R36S no cabo, de dia, fora das noites da `r36s-baseline`; o push reinicia o console e
  muda o build, então só antes da primeira noite ou depois da última): 2.2.
- J2 (GA36 no cabo): 2.3, junto com o push pendente do build 20261213-150918, se ainda não foi.

## 1. Código

- [x] 1.1 (opus, faf8d95, merge na sessão principal; `test_lume_glibc.sh` 79/79; pkgrel 1) `lume-glibc run` (design D1 e D2):
  - antes dos overlays, monta por bind e somente leitura `/lib` e `/usr/lib` em `/opt/lume-musl/lib` e `/opt/lume-musl/usr-lib` (pastas vazias que o pacote traz);
  - na camada de cima de `/lib` e `/usr/lib`, cria um whiteout para cada `*.so` e `*.so.*` do Alpine, menos `ld-musl-*.so.1`, `libc.musl-*.so.1` e os links da base;
  - escreve `/etc/ld-musl-<arch>.path` com as duas cópias e as pastas de um `.path` que o Alpine já tenha;
  - sai com o código de falha de montagem se um `mknod` falhar.

  README do `lume-glibc` atualizado. Verificação: `tests/glibc/test_lume_glibc.sh` com casos novos:
  - uma biblioteca falsa do Alpine some do `/usr/lib` do namespace;
  - o loader musl e o `libc.musl` continuam lá;
  - o `.path` tem as cópias;
  - uma subpasta (`dri/`) fica intacta;
  - nada aparece fora do namespace.
- [x] 1.2 (sonnet, 81623f3, com uma correção da sessão principal: `/run/lume` é do root, então a marca foi para a pasta de execução do usuário dos jogos, `$XDG_RUNTIME_DIR/lume-port-glibc`; `test_ports.sh` sem falhas) Evento da biblioteca ausente (design D3):
  - o `port-run` de um port glibc grava em `$XDG_RUNTIME_DIR/lume-port-glibc` o tamanho do log do frontend;
  - o `game-end` acha nas linhas novas a mensagem do loader e grava `ports FAIL glibc library missing: <nome>`, com o nome conferido (`[A-Za-z0-9._+-]`, `.so` ou `.so.N`), e apaga o arquivo.

  Verificação: `tests/ports/test_ports.sh` com um log falso:
  - uma biblioteca ausente dá uma linha;
  - duas dão duas;
  - um nome com `/` ou espaço não entra;
  - sem port glibc, nada;
  - nenhuma linha com o nome do port.
- [x] 1.3 (unidade e `test_ports.sh` verdes depois de cada merge, `test_lume_glibc.sh` 79/79) Merge de 1.1 e 1.2 no branch, um por vez. Verificação: as suítes de unidade e de shell (`tests/unit`, `tests/integration/test_shell_suites.py`) verdes depois de cada merge.

## 2. Builds e provas

- [x] 2.1 (build 20261213-160520, os dois consoles; os slots `glibc-*` sem mudança) Builds de fragmento dos dois consoles com `lume-glibc`, `lume-games` e `lume-saves`. Verificação: `lume build --console ga36 ...` e `--console r36s ...` sem erro, e as bases glibc sem mudança (os mesmos slots `glibc-*`).
- [x] 2.2 (R36S, 2026-12-13, build 20261213-160520, boot 350.
  - `tests/device/scripts/glibc-isolation.toml` 8/8 com o port de teste `tests/device/ports/Glibc Isolation Test.sh`:
    - a `libjq` do Alpine some do `/usr/lib` do namespace e aparece na cópia;
    - o `jq` (musl) roda, e o `.path` é `/opt/lume-musl/lib /opt/lume-musl/usr-lib /usr/local/lib`;
    - o loader glibc não acha a `libjq`;
    - o `gzdoom` sem a pasta `libs` do port sai com "libzmusic.so.1: cannot open shared object file" e `exit=127`, sem SIGSEGV;
    - o evento `ports FAIL glibc library missing: libzmusic.so.1` sai sem nome de jogo.
  - Apotris, Starcatcher (runtime `frt`; o roteiro foi para a posição 5), GZDoom OpenGL e GZDoom Vulkan abrem e fecham.
  - O `lume-glibc run` leva 0,03–0,04 s contra 0,01 s de um `su` simples, e o "display open" do GZDoom fica em 5615–5724 ms, contra 5659–5670 ms antes.
  - O port de teste saiu do cartão depois: ele empurrava as posições do GZDoom que o bench usa.)

  Prova no R36S (J1), depois do push:
  - Apotris, Starcatcher, GZDoom OpenGL e GZDoom Vulkan abrem e fecham (scripts `tests/device/scripts/glibc-port-*.toml`);
  - um port de teste em `tests/device/ports/`, que pede à base uma biblioteca que só o Alpine tem (por exemplo, pelo `LD_PRELOAD` do loader da base), sai com a mensagem "cannot open shared object file" no log do frontend e com a linha `ports FAIL glibc library missing: <nome>` no `events.log`, sem SIGSEGV no dmesg;
  - `jq` e `bash` do Alpine rodam dentro do namespace;
  - o tempo até o primeiro quadro do Apotris não piora mais que o ruído.
- [x] 2.3 (GA36, 2026-12-13, build 20261213-164435, que já estava no console: o push não tinha nada a enviar.
  - O doomengines é só aarch64 e o `port-run` o recusaria no GA36, então o port de teste entrou no `port.json` do Apotris (glibc armhf) durante a prova.
  - `tests/device/scripts/glibc-isolation-ga36.toml` 9/9:
    - o port passa pelo `lume-glibc`;
    - a `libjq` do Alpine some do `/usr/lib` do namespace e aparece na cópia;
    - o `jq` (musl) roda, e o `.path` é `/opt/lume-musl/lib /opt/lume-musl/usr-lib /usr/local/lib`;
    - o loader glibc armhf não acha a `libjq`;
    - sem SIGSEGV e nada do namespace fica montado.
  - Sem a parte da biblioteca que falta: o GA36 não tem gzdoom (só aarch64).
  - `glibc-port-apotris.toml` 8/8: roda como `game`, base só leitura no namespace dele, nada sobra depois do Fn+Start.
  - O port de teste e a entrada no `port.json` do Apotris saíram do cartão depois.)

  Prova no GA36 (J2), depois do push: as mesmas verificações da 2.2 com os ports glibc armhf que ele tem (Apotris) e o port de teste.
- [x] 2.4 (2026-12-13: a P-139 foi para "Concluídas" e o texto original para o registro; a `psp-n64-portmaster` 4.3 fica sem nota, porque nenhum port precisou de biblioteca nova na base nas provas 2.2 e 2.3) Fechamento. Na `docs/PENDENCIAS.md`, a P-139 vai para "Concluídas" com esta change. A `psp-n64-portmaster` 4.3 ganha uma nota se algum port precisou de biblioteca nova na base. Verificação: `openspec validate glibc-port-isolation --strict`.

## Workflow follow-up

- Arquivar depois da `psp-n64-portmaster`: o spec `glibc-ports` nasce nela.
