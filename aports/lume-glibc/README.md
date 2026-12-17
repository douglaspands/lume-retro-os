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
  fica **dentro** de `/storage/roms/ports/` (a própria `ports/` é recusada). Só é conferida; nada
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
  `/storage/roms/ports/PortMaster/libs/NOME.squashfs` (o cartão).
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
| 80 | desvio de teste do `gcompat` ligado, mas os arquivos de `/run/lume-gcompat` faltam ou não são seguros (temporário, ver abaixo) |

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

## Desvio de teste do `gcompat` (TEMPORÁRIO: change `sdl3-runtime`, D6, tarefa 3.1)

Só para a prova final "glibc nativo × `gcompat`" (tarefas 3.2 e 3.3). **Sai na tarefa 4.2**,
junto com a troca definitiva.

- **Liga** quando `/run/lume/port-glibc-gcompat` existe como arquivo comum de dono root
  (conferido com `lstat`: link simbólico, pasta ou outro dono não contam, e o `lume-glibc`
  registra que ignorou o arquivo). Em `/run`, some no reboot. Sem o arquivo, o caminho é
  exatamente o de hoje.
- **Arquivos:** `/run/lume-gcompat/` (pasta de root, sem escrita para grupo ou outros) com o
  carregador do `gcompat` (`ld-linux-armhf.so.3` no GA36, `ld-linux-aarch64.so.1` no R36S),
  `libgcompat.so.0`, `libucontext.so.1` e `libobstack.so.1`, todos arquivos comuns de root
  sem escrita para grupo ou outros (nenhum link é seguido). Faltou algum ou algum não é
  seguro: sai com 80 antes de abrir o namespace. Quem os põe lá é
  `lume dev gcompat push` (Alpine 3.24, arquitetura do console, SHA256 conferido).
- **No namespace:** o slot `glibc` não é procurado nem montado. A pasta `/run/lume-gcompat` é
  montada por bind, somente leitura, `nosuid`, `nodev` (com exec, porque o `/run` pode ser
  `noexec`) em `/opt/lume-glibc`. O `/lib` ganha o overlay **sem** whiteouts (o binário glibc
  precisa ver as bibliotecas do Alpine: SDL3 pelo `sdl2-compat`, Mesa, ALSA), com links
  para os quatro arquivos, os links de soname do pacote `gcompat` (`libc.so.6`,
  `libcrypt.so.1`, `libm.so.6`, `libpthread.so.0`, `libresolv.so.2`, `librt.so.1`,
  `libutil.so.1` → `libgcompat.so.0`) e, no armv7, `ld-musl-arm.so.1` →
  `ld-musl-armhf.so.1`: o `gcompat` 1.1.0-r4 do Alpine armv7 executa
  `/lib/ld-musl-arm.so.1`, nome que o musl não instala ali. O `/etc` ganha o overlay só para
  o marcador do namespace. `/usr/lib`, as cópias em `/opt/lume-musl` e o
  `ld-musl-<arch>.path` ficam como estão. Os runtimes (`--runtime`) montam como hoje.
- **Ambiente:** o mesmo, menos o `VK_DRIVER_FILES` quando aponta para dentro de
  `/opt/lume-glibc` (o `port-run` aponta para a PanVK da base no R36S, que não existe no
  desvio): no lado B vale o driver Vulkan da imagem. A limpeza das variáveis do carregador é a
  mesma.
- **Uso na prova:** `lume dev gcompat push`, depois `lume dev gcompat on` (B) e
  `lume dev gcompat off` (A), sem reboot. Cada port aberto pelo desvio escreve
  `lume-glibc: gcompat test detour on ...` no stderr (vai para o log do frontend) e no syslog.

## Layout esperado da base (nó 3.1)

Raiz Debian com `/usr` unificado: `usr/lib/<triplet>/<carregador>` (arquivo),
`usr/lib/<triplet>/` (bibliotecas) e `etc/ld.so.cache`, com o cache apontando para
`/opt/lume-glibc/usr/lib/<triplet>`. Os caminhos estão em `BASE_*` no início do
`lume-glibc.c`; o caminho do slot no BOOT está todo em `glibc_slot_path()`.

## Testes

`bash tests/glibc/test_lume_glibc.sh [PASTA]` no PC, sem root (namespace de usuário). Os
loops e o squashfs de verdade só se provam no console. O desvio do `gcompat` é testado nos
dois caminhos (arquivo de root: `gcompat`, sem slot; sem arquivo, de outro dono, link ou
pasta: o caminho de hoje) e nas recusas (saída 80); o carregador de verdade do `gcompat` só se
prova no console.
