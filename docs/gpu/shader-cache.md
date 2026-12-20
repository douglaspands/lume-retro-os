# Cache de shaders persistente (lume-gpu D14, tarefa 4.12)

O Mesa do projeto já é compilado com `-Dshader-cache=enabled`. O cache padrão dele fica em
`$HOME/.cache/mesa_shader_cache`, e o `HOME` dos processos é `/root` ou `/home/game`, ambos no
overlay da raiz (a camada de escrita está em RAM, `/rw/upper`): o cache se perdia a cada boot e
todo jogo recompilava os shaders no primeiro uso. Agora ele fica no cartão.

## Onde mora

- **Cópia guardada:** `/storage/.cache/mesa` (no PC, `ROMS/.cache/mesa`; é a partição exFAT,
  montada com `uid=1000`, então o usuário `game` escreve nela). O `lume-run` cria a pasta no
  primeiro jogo; nada é criado no boot.
- **Cache vivo, na RAM (tarefa 4.20, 2026-12-16):** o Mesa deixa os arquivos do cache abertos
  para escrita enquanto o processo gráfico vive, em qualquer modo: o banco e o índice dele
  (`fopen r+`), e o `index` de tamanho mapeado com escrita compartilhada (lido no fonte do Mesa
  26.1.6, `disk_cache_os.c`, `mesa_cache_db.c`). Com o cache no cartão, o `lume-ui` o segurava o
  tempo todo e o `/storage` não voltava a só leitura na suspensão (`sleep FAIL card: /storage not
  read-only (Resource busy)`). Por isso nenhum processo abre a pasta do cartão:
  - **interface e ajudantes do `lume-run`:** `$XDG_RUNTIME_DIR/lume/mesa-ui`, só na RAM e nunca
    guardado, como antes da 4.12 (a interface compila poucos shaders);
  - **jogos:** `$XDG_RUNTIME_DIR/lume/mesa`. Antes do primeiro jogo, o `lume-run` copia a pasta
    do cartão para lá. Depois de cada jogo, com o cgroup dele vazio, grava de volta no cartão só
    os arquivos que mudaram, cada um por um arquivo temporário, `fsync` e `rename`
    (`lume/lume-run/src/shadercache.rs`). O `index` de tamanho do Mesa (2 MB, sem uso para o teto
    no modo banco) não é copiado;
  - **o cartão ganha:** se a pasta do cartão mudou por outro caminho desde a última cópia (a
    pré-compilação, uma limpeza à mão, a medida fria do `shader_cache_ttff.py`), as mudanças da
    RAM são descartadas e o próximo jogo copia do cartão de novo;
  - **RetroArch como frontend reserva:** sem o `lume-run`, o cache fica só na RAM
    (`frontends/retroarch`).
  Um jogo suspenso só segura a RAM, e o cartão volta a só leitura. Se a energia cair no meio do
  jogo, perdem-se só os shaders novos daquela partida.
- Variáveis, exportadas **num só lugar**, o `lume-session`
  (`aports/lume-core/files/usr/libexec/lume/session`): ele é o ancestral da interface, do
  `lume-run` e de todo jogo (RetroArch, PPSSPP, ports musl e ports glibc; o `lume-glibc` só
  limpa a lista insegura da glibc e os `LD_*`, os `MESA_*` passam). São só `export`: nenhum
  processo nem acesso ao cartão no caminho do boot (P-58).

| Variável | Valor | Por quê |
|---|---|---|
| `MESA_SHADER_CACHE_DIR` | `/storage/.cache/mesa` | a cópia no cartão, que sobrevive ao boot e às atualizações; o `lume-run` troca pela pasta na RAM antes de iniciar a interface e cada jogo |
| `MESA_DISK_CACHE_DATABASE` | `1` | modo banco: um arquivo de dados e um índice, em vez de um arquivo por shader |
| `MESA_DISK_CACHE_DATABASE_NUM_PARTS` | `1` | o padrão do modo banco são 50 partes, cada uma aberta e consultada num miss; num cartão SD seriam até 100 arquivos abertos |
| `MESA_SHADER_CACHE_MAX_SIZE` | `16M` | ver abaixo |

## Modo do cache e exFAT

O Mesa 26.1 tem três modos: vários arquivos (padrão, um arquivo por shader em 256 subpastas),
arquivo único Fossilize (`MESA_DISK_CACHE_SINGLE_FILE`) e banco (`MESA_DISK_CACHE_DATABASE`).
Escolhido o banco com uma parte:

- No modo de vários arquivos cada shader vira um arquivo; no exFAT o cluster do cartão costuma
  ser de 32 KiB ou mais, então shaders de poucos KB desperdiçam espaço e cada gravação cria
  entradas de diretório e faz `rename` (o `disk_cache_put` escreve num arquivo temporário com
  `flock` e renomeia). O banco faz só `pwrite` em dois arquivos.
- O banco usa `flock` (feito pelo VFS do kernel, não pelo exFAT, então funciona) e `ftruncate`,
  que o exFAT aceita. Só um jogo roda por vez, a contenção é a da interface com o jogo.
- Cuidado: quando o banco enche, o Mesa o **compacta** (reescreve o arquivo sem as entradas
  menos usadas), o que grava até o teto no cartão. Por isso o teto é pequeno.
- Isto não foi medido no aparelho. A prova está na tarefa 4.12 (depois da 3.3): a pasta enche no
  primeiro jogo, nenhum shader é recompilado no segundo lançamento depois do reboot, e o tempo até
  o primeiro quadro frio contra quente. Se o banco der problema no exFAT, o recuo é tirar
  `MESA_DISK_CACHE_DATABASE` e `..._NUM_PARTS` do `session` (volta ao modo de vários arquivos,
  que o Mesa também grava em `mesa_shader_cache` na mesma pasta).

## Teto de 16 MiB

Um shader GLES do Mali-400 ou um pipeline do Mali-G31 tem de poucos KB a algumas dezenas de KB.
O PPSSPP em Vulkan (R36S) é o que mais enche. Medida real no GA36, em 2026-12-16: 1,3 MB para
todos os jogos de teste (N64, PSP e RetroArch). Desde a 4.20 o cache vivo fica na RAM, e o GA36
tem 490 MB, então o teto caiu de 64 para 16 MiB: ainda é mais de 10 vezes o uso medido. A RAM do
tmpfs pode ir para o zram quando a memória aperta. O padrão do Mesa seria 1 GiB.
Mude `MESA_SHADER_CACHE_MAX_SIZE` no `session` se a medida pedir outro valor (aceita `K`, `M`, `G`).

## Invalidação nas atualizações do Mesa

O Mesa põe na chave de cada entrada o identificador do build do driver (build-id da biblioteca)
e a versão do formato do cache: um Mesa novo (ou um build novo do patch `lume-gpu-*`) não
encontra as entradas antigas e recompila. As antigas ficam sem uso e saem pela política de
menos usado quando o teto aperta; para recuperar o espaço já, limpe a pasta. Os dois consoles
dividem o cartão e a pasta: as chaves incluem o nome da GPU e a arquitetura do ponteiro, então
as entradas do Mali-400 e do Mali-G31 não se misturam (só dividem o teto).

## Como limpar

- No PC, com o cartão: apague `ROMS/.cache/mesa`.
- No aparelho (SSH): `rm -rf /storage/.cache/mesa`. O `lume-run` vê a mudança, esvazia a cópia
  na RAM e recria a pasta no próximo jogo.
- Nada mais depende dela: sem o cache o jogo só recompila.

## Pré-compilação (tarefa 4.13, teste)

Ainda fora da imagem: `lume gpu precompile` reexecuta no aparelho o corpus capturado (GLES pelo
`gles-shader-replay`, Vulkan do R36S pelo `fossilize-replay`) com este mesmo ambiente, lido do
`session`, para o cache já ter os shaders antes do jogo. Sob demanda, pelo PC:

    lume pkg r36s gles-shader-replay          # uma vez por console (ga36: armv7)
    lume gpu precompile install
    lume gpu precompile run [--class psp]     # progresso; Ctrl-C cancela entre passos
    lume gpu precompile status | cancel

Nunca no boot; recusa com um jogo aberto e para sozinho se um jogo abrir. Detalhes no D14 do
`openspec/changes/archive/2026-12-20-lume-gpu/design.md` (adendo da 4.13). Apagar o cache (acima) desfaz tudo.

## Caches próprios dos emuladores

- **PPSSPP:** o `PPSSPPSDL` não recebe pasta de cache (a `NativeInit` do SDL passa `nullptr`),
  então `DIRECTORY_APP_CACHE` cai em `<memstick>/PSP/SYSTEM/CACHE`. O `ppsspp-run` põe o memory
  stick em `XDG_CONFIG_HOME=/storage/saves/psp`, logo os `.glshadercache` / `.vkshadercache` por
  disco ficam em `ROMS/saves/psp/ppsspp/PSP/SYSTEM/CACHE/`: no cartão, fora da imagem, e
  sobrevivem às atualizações. Nada a corrigir.
- **RetroArch e cores:** usam só o cache do Mesa (os cores GLES). Os cores de software não têm
  cache de shader.
