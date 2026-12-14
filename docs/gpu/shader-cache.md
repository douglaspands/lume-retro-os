# Cache de shaders persistente (lume-gpu D14, tarefa 4.12)

O Mesa do projeto já é compilado com `-Dshader-cache=enabled`. O cache padrão dele fica em
`$HOME/.cache/mesa_shader_cache`, e o `HOME` dos processos é `/root` ou `/home/game`, ambos no
overlay da raiz (a camada de escrita está em RAM, `/rw/upper`): o cache se perdia a cada boot e
todo jogo recompilava os shaders no primeiro uso. Agora ele fica no cartão.

## Onde mora

- Pasta: `/storage/.cache/mesa` (no PC, `ROMS/.cache/mesa`; é a partição exFAT, montada com
  `uid=1000`, então o usuário `game` escreve nela). O Mesa cria sozinho só o último componente
  do caminho (`mesa_shader_cache_db`), por isso o `lume-run` cria `/storage/.cache/mesa` no
  primeiro jogo (`gameenv::ensure_shader_cache_dir`). Nada é criado no boot: depois do primeiro
  jogo a pasta existe e os próximos lançamentos não escrevem nada para criá-la. A interface
  (`lume-ui`) usa o cache a partir do segundo boot com a pasta já criada.
- Variáveis, exportadas **num só lugar**, o `lume-session`
  (`aports/lume-core/files/usr/libexec/lume/session`): ele é o ancestral da interface, do
  `lume-run` e de todo jogo (RetroArch, PPSSPP, ports musl e ports glibc; o `lume-glibc` só
  limpa a lista insegura da glibc e os `LD_*`, os `MESA_*` passam). São só `export`: nenhum
  processo nem acesso ao cartão no caminho do boot (P-58).

| Variável | Valor | Por quê |
|---|---|---|
| `MESA_SHADER_CACHE_DIR` | `/storage/.cache/mesa` | cartão, sobrevive ao boot e às atualizações da imagem |
| `MESA_DISK_CACHE_DATABASE` | `1` | modo banco: um arquivo de dados e um índice, em vez de um arquivo por shader |
| `MESA_DISK_CACHE_DATABASE_NUM_PARTS` | `1` | o padrão do modo banco são 50 partes, cada uma aberta e consultada num miss; num cartão SD seriam até 100 arquivos abertos |
| `MESA_SHADER_CACHE_MAX_SIZE` | `64M` | ver abaixo |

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

## Teto de 64 MiB

Um shader GLES do Mali-400 ou um pipeline do Mali-G31 tem de poucos KB a algumas dezenas de KB;
um jogo usa de centenas a poucos milhares de shaders, ou seja alguns MB. O PPSSPP em Vulkan
(R36S) é o que mais enche. 64 MiB guarda dezenas de jogos, limita o que a compactação reescreve
e é uma fração de um cartão. O padrão do Mesa seria 1 GiB, grande demais para reescrever num SD.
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
- No aparelho (SSH): `rm -rf /storage/.cache/mesa`. O `lume-run` recria a pasta no próximo jogo.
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
`openspec/changes/lume-gpu/design.md` (adendo da 4.13). Apagar o cache (acima) desfaz tudo.

## Caches próprios dos emuladores

- **PPSSPP:** o `PPSSPPSDL` não recebe pasta de cache (a `NativeInit` do SDL passa `nullptr`),
  então `DIRECTORY_APP_CACHE` cai em `<memstick>/PSP/SYSTEM/CACHE`. O `ppsspp-run` põe o memory
  stick em `XDG_CONFIG_HOME=/storage/saves/psp`, logo os `.glshadercache` / `.vkshadercache` por
  disco ficam em `ROMS/saves/psp/ppsspp/PSP/SYSTEM/CACHE/`: no cartão, fora da imagem, e
  sobrevivem às atualizações. Nada a corrigir.
- **RetroArch e cores:** usam só o cache do Mesa (os cores GLES). Os cores de software não têm
  cache de shader.
