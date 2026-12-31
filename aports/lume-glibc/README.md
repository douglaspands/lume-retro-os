# lume-glibc

Ajudante setuid root, estático, de comportamento fixo, que abre o ambiente glibc de um port do
PortMaster (change `psp-n64-portmaster`, D6). Instalado em `/usr/libexec/lume/lume-glibc`
(modo 4755); o pacote também traz a pasta vazia `/opt/lume-glibc`, ponto de montagem da base,
e as pastas vazias `/opt/lume-musl/lib` e `/opt/lume-musl/usr-lib`, pontos de montagem das
cópias do `/lib` e do `/usr/lib` do Alpine (ver abaixo).
Só `armv7` e `aarch64`: a `vm` não tem a base.

## Contrato da linha de comando (para o `port-run` e o `funcs.txt`, nó 3.4)

```
lume-glibc run [--runtime NOME]... PASTA_DO_PORT -- COMANDO [ARG]...
lume-glibc runtime NOME
```

`run`, chamado pelo `port-run` como `game`:

- `PASTA_DO_PORT`: caminho absoluto, sem componente `.` ou `..`, que resolvido (links seguidos)
  fica **dentro** de `/storage/roms/ports/` ou de `/storage2/roms/ports/`, o cartão 2 (a própria `ports/` é recusada). Só é conferida; nada
  é montado nela e o diretório atual não muda.
- Abre um namespace de montagem privado e nele: a base (slot `glibc` do
  `BOOT/<console>/SLOTS`, ou do `SLOTS.old` quando o `SLOTS` não tem uma linha `glibc` válida)
  somente leitura, `nosuid`, `nodev` em `/opt/lume-glibc`; o carregador em
  `/lib/ld-linux-armhf.so.3` (armv7) ou `/lib/ld-linux-aarch64.so.1` (aarch64); o
  `ld.so.cache` da base em `/etc/ld.so.cache`; a pasta de bibliotecas da base em
  `/lib/<triplet>` e `/usr/lib/<triplet>` (`arm-linux-gnueabihf` ou `aarch64-linux-gnu`).
- `--runtime NOME` (até 3): monta também o runtime antes de largar o root (ver abaixo).
- Larga o root para sempre (grupos, gid e uid de `game`, sem capacidades, `NO_NEW_PRIVS`) e
  faz `execvp` de `COMANDO` (busca no `PATH` já como `game`) no mesmo processo: mesmo pid,
  mesmo cgroup do jogo (Fn+Start), mesmo diretório, mesmo ambiente menos as variáveis do
  carregador (`LD_*` e a lista insegura da glibc, como `GCONV_PATH`, `LOCPATH`,
  `GLIBC_TUNABLES`).

`runtime NOME`, chamado pelo `funcs.txt` no lugar do `$ESUDO mount` dos scripts:

- `NOME` de uma lista fixa no código (hoje só `frt_3.5.2`, montado em `/home/game/godot`, onde
  os scripts Godot do PortMaster o procuram).
- Arquivo: `/usr/share/lume/ports/control/libs/NOME.squashfs`, senão
  `PortMaster/libs/NOME.squashfs` na pasta `ports/` do cartão do port, senão na do cartão 1.
- Dentro do port (sem root, por causa do `NO_NEW_PRIVS`): sai com 0 se o runtime já está
  montado (pelo `run --runtime`), senão 79. Com root (setuid valendo) dentro de um namespace
  aberto pelo `run`: monta e sai com 0. Fora de um namespace do `run`: 76.

**Consequência para o 3.4:** com o `NO_NEW_PRIVS` da D6 o bit setuid não vale dentro do port,
então o runtime precisa ser montado pelo `port-run` com `run --runtime NOME` (o `port.json`
declara o runtime); a chamada `lume-glibc runtime NOME` no `funcs.txt` só confirma.

## Códigos de saída

| código | motivo |
|---|---|
| 0 | feito |
| 64 | uso errado |
| 65 | não está como root (setuid ignorado: `nosuid`, `NO_NEW_PRIVS` ou instalado sem setuid) |
| 66 | quem chamou não é `game` nem root |
| 67 | usuário `game` desconhecido |
| 68 | pasta do port recusada |
| 69 | já dentro de um namespace do `lume-glibc` |
| 70 | sem slot `glibc` no manifesto (ou arquivo ausente, de outro tamanho, não squashfs) |
| 71 | falha ao montar o namespace (inclui o bind das cópias musl e os whiteouts) |
| 72 | base incompleta (sem carregador, `ld.so.cache` ou pasta de bibliotecas) |
| 73 | falha ao largar os privilégios |
| 74 | falha no `exec` do comando |
| 75 | runtime fora da lista |
| 76 | runtime pedido fora de um namespace do `lume-glibc` |
| 77 | arquivo do runtime ausente |
| 78 | ponto de montagem do runtime recusado (link, dono errado) ou já montado |
| 79 | runtime não montado (chamada sem root) |

Cada recusa escreve uma linha em inglês no stderr (`lume-glibc: ...`) e no syslog (tag
`lume-glibc`). Nenhum nome de port, jogo ou comando vai para o log.

## Como as pastas aparecem sem mexer na raiz

`/lib`, `/usr/lib` e `/etc` do Alpine não têm os nomes do Debian, e a raiz é compartilhada com
o sistema todo. Dentro do namespace, cada uma dessas pastas ganha um overlay cuja camada de
baixo é a própria pasta e a de cima um tmpfs pequeno; os nomes novos são links simbólicos
criados nessa camada de cima, apontando para a base em `/opt/lume-glibc`. Montagens abaixo
dessas pastas (o slot de módulos em `/lib/modules`) são movidas para o lado antes do overlay e
devolvidas por cima dele. O tmpfs de trabalho é montado em `/opt/lume-glibc`, solto (detach)
quando os overlays já o seguram, e a base é montada ali. Tudo some com o último processo do
namespace; os loops são `autoclear`.

## Bibliotecas do Alpine escondidas do loader glibc (change `glibc-port-isolation`, D1 e D2)

O loader glibc do Debian procura nas pastas padrão compiladas nele (`/lib` e `/usr/lib`) uma
biblioteca que não está no `ld.so.cache` da base, e ali acharia a biblioteca musl do Alpine de
mesmo nome (SIGSEGV, P-139). Por isso, dentro do namespace:

- **Antes** dos overlays, o `/lib` e o `/usr/lib` originais são montados por bind, somente
  leitura, `nosuid`, `nodev`, em `/opt/lume-musl/lib` e `/opt/lume-musl/usr-lib`.
- Na camada de cima dos overlays de `/lib` e `/usr/lib` entra um whiteout do overlayfs
  (dispositivo de caractere 0/0) para cada arquivo ou link do primeiro nível da pasta do
  Alpine com nome `*.so` ou `*.so.*`, menos o loader musl (`ld-musl-*.so.1`, o intérprete dos
  programas musl), o link `libc.musl-*.so.1` e os nomes dos links da base. As subpastas
  (`dri/`, `libretro/`, ...) não mudam. Se um `mknod` falhar, sai com 71.
- Os programas musl do port (o shell, as ferramentas) acham as bibliotecas pelo
  `/etc/ld-musl-<arch>.path` (`aarch64` ou `armhf`), escrito na camada de cima do `/etc`: as
  duas cópias primeiro, depois as pastas do `.path` que o Alpine já tenha (ou do padrão do musl,
  `/lib:/usr/local/lib:/usr/lib`, quando não há um), com `/lib` e `/usr/lib` trocados pelas
  cópias e sem repetição.

Fora do namespace nada muda.

## Layout esperado da base (nó 3.1)

Raiz Debian com `/usr` unificado: `usr/lib/<triplet>/<carregador>` (arquivo),
`usr/lib/<triplet>/` (bibliotecas) e `etc/ld.so.cache`, com o cache apontando para
`/opt/lume-glibc/usr/lib/<triplet>`. Os caminhos estão em `BASE_*` no início do
`lume-glibc.c`; o caminho do slot no BOOT está todo em `glibc_slot_path()`.

## Testes

`bash tests/glibc/test_lume_glibc.sh [PASTA]` no PC, sem root (namespace de usuário). Os
loops e o squashfs de verdade só se provam no console.
