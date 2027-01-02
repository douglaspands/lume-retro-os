# Catálogo de sistemas (`systems.json`)

`/usr/share/lume/systems.json` é a fonte única dos sistemas do Lume Retro OS. Dele
saem as pastas da partição `ROMS`, as listas de jogos do RetroArch, os sistemas e emuladores
do lume-launcher e o `LEIA-ME.txt`. Qualquer frontend deve ler este arquivo em vez de manter
uma lista própria.

Fonte no repositório: `rootfs/overlay/usr/share/lume/systems.json`.
Validação: `lume_tool.catalog.validate()`, chamada no início do build do rootfs (um erro para o
build), com os testes em `tests/unit/test_catalog.py`.

## Esquema (versão 3)

```json
{
  "schema": 3,
  "systems": [ <sistema>, ... ],
  "cores":   { "<core>": { "package": "<pacote apk>", "file": "<core>_libretro.so", "link": [ <modo>, ... ] } }
}
```

`link` é **opcional**: os modos de ligação entre consoles do core (change `lume-link`, D5), o
preferido primeiro. Sem o campo, o core não liga consoles. Cada `<modo>`:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | texto, 1 a 64 de `[A-Za-z0-9._+-]` | nome do modo, único no core; vai no convite (`docs/LUME-LINK.md`) |
| `max` | inteiro de 2 a 16 | máximo de consoles numa partida |
| `how` | `input`, `netpacket` ou `core_options` | como liga: `input` = o netplay do RetroArch manda os botões de cada console (sistemas de dois controles); `netpacket` = pacotes do próprio core pelo RetroArch, até 4 consoles (cabo do GBA no `gpsp`; *lockstep* de entrada do N64 no `parallel_n64`); `core_options` = ligação do próprio core, ligada pelas opções dele (cabo do GB no `gambatte`) |
| `same` | lista de `core_version`, `game` e `arch` | o que tem de ser igual nos consoles; `core_version` sempre; `game` obrigatório no `input`, que roda o mesmo jogo nos dois; `arch` = só consoles da mesma arquitetura de CPU (armv7 com armv7, aarch64 com aarch64), para o core cujo estado ou cuja temporização muda entre as duas (`LinkMode::same_arch()` no `lume-core`) |
| `systems` | lista de sistemas, **opcional** | os sistemas do core que o modo atende; sem o campo, todos. O `genesis_plus_gx_lume` liga o Master System e o Mega Drive, não o Game Gear |
| `retroarch` | objeto `{chave: "valor"}`, **opcional** | configurações do RetroArch só da partida (D6); chaves `[a-z0-9_]+`, valores sem aspas nem fim de linha |
| `core_options` | `{"center": {chave: "valor"}, "member": {chave: "valor"}}`, **obrigatório no `core_options` e proibido nos outros** | opções do core só da partida, por papel: o centro roda o servidor, o membro conecta nele. Chaves e valores como em `retroarch`; um valor pode citar `{server_ip}` (o endereço IPv4 do servidor) ou `{server_ip_digit_1}` a `{server_ip_digit_12}` (um dígito do endereço escrito em quatro octetos de 3 dígitos, a forma do `gambatte`). Um modo `core_options` liga 2 consoles |
| `content` | `all` ou `host`, **opcional** (padrão `all`) | quem precisa do jogo (P-150): `all` = cada console abre o seu jogo; `host` = só o console que hospeda tem o jogo, os outros abrem o core **sem conteúdo** e recebem o programa pela ligação (o modo de um cartucho só do GBA, *multiboot*). Um modo `host` é `netpacket` e não pede o mesmo `game`; `LinkMode::host_only()` no `lume-core`, `catalog.content_host()` no Python |
| `bios` | lista de nomes de arquivo, **só num modo `host`** | os arquivos da pasta `bios` do cartão que o console sem o jogo precisa (o GBA: `gba_bios.bin`, porque a BIOS livre do `gpsp` não tem *multiboot*); sem eles o launcher avisa e o `lume-run` não abre o jogo (`LinkMode::missing_bios()`) |
| `paused` | lista de sistemas do modo | sistemas cuja partida está **pausada**: o modo fica no catálogo, mas nenhum console o oferece (`LinkMode::serves()`, `catalog.link_modes`). Hoje Sega CD e PlayStation, que ainda não chegam à velocidade cheia no centro da partida (lume-link 11.11; o 32X voltou na 11.12), e as partidas novas do Neo Geo Pocket, WonderSwan, MSX e ColecoVision, até a prova nos consoles (`neogeo-pocket-core` 6.2) |
| `game_id` | `content`, **opcional** | o `game` de `same` compara os **bytes** do jogo (CRC-32 e tamanho), e não o código do cabeçalho; um jogo que não se lê nunca é igual. Para o core que roda a máquina inteira em passo |
| `bios_same` | `{"<sistema>": [arquivos]}`, **opcional** | os arquivos da pasta `bios` que têm de ser iguais, ou faltar, nos dois consoles |
| `options_same` | `{opção: "valor de fábrica"}`, **opcional** | as opções do core que têm de ser iguais; a que o arquivo do usuário não tem conta com o valor daqui. Os três campos pedem `game` em `same` e não valem num modo `game` |

**Runner nativo (`runner_links`, lume-link 13.2).** Um emulador ou motor que não é core do RetroArch
declara os modos no topo do catálogo, por id do runner:

```json
"runner_links": { "love": [ {"id": "lan", "max": 4, "how": "game", "same": ["core_version", "game"]} ] }
```

O runner tem de ser nativo e da imagem (`runners.d/`), sem um core de mesmo id. O único `how` é
`game`: o próprio jogo faz a rede e o Lume só lhe diz o papel, o endereço e o nome
(`docs/LUME-LINK.md`, "Partida de jogos LÖVE"); por isso o modo não aceita `retroarch`,
`core_options`, `content` nem `bios`. Na partida, o id do runner faz o papel do core
(`Catalog::link_key()` no `lume-core`). O campo é opcional: sem ele, nenhum runner nativo liga.

O validador recusa o modo que quebrar uma regra, com o core e o modo na mensagem. Os sistemas
de dois controles têm o modo `pads` (`input`, 2 consoles) no core padrão (nos tabuleiros de
arcade, no FinalBurn Neo, uma das alternativas), e o `gambatte_lume` (GB e GBC) tem o modo
`cable` (`core_options`, 2 consoles). O `gpsp_lume` (GBA) tem o modo `cable` (`netpacket`, até 4
consoles) e, depois dele, o `single-pak` (`netpacket`, até 4, `content = "host"`, `bios =
["gba_bios.bin"]`: o outro console entra sem o jogo; `docs/LUME-LINK.md`, "Entrar sem o jogo") e o `parallel_n64_lume` (N64) o modo `pads` (`netpacket`, até 4 consoles, `same` =
`core_version` e `game`: todos rodam o mesmo jogo; o *lockstep* de entrada está no próprio core, sem
configuração do RetroArch além das da sessão, e o `tests/device/link_match.py --system n64` lê o
log `[parallel-n64] link:` e falha com `desync` ou `refused`); a tabela por sistema, com o porquê das configurações e dos
sistemas de fora, está em `docs/LUME-LINK.md`, "Multijogador por netplay" e "Cabo link do GB e
do GBC no `gambatte`". O endereço que preenche `{server_ip}` é, no centro, o dele na ligação (onde
escuta) e, no membro, o endereço pelo qual alcança o centro (o PC, com o `lume link-proxy`):
`catalog.core_option_lines()` no Python e `LinkMode::core_options_cfg()` no `lume-core`.

**Partidas novas (`neogeo-pocket-core` 4.4), ligadas em 2026-12-26 a pedido do usuário** (a prova entre os
consoles é a tarefa 6.2; o modo que falhar nela volta para `paused`):

| Core | Modo | Sistemas | `same` | Como começa |
|---|---|---|---|---|
| `mednafen_ngp_lto_lume` | `cable`, `netpacket`, 2 | `ngp` e `ngpc`, também um com o outro | `core_version` | no jogo aberto e sozinho pelo cabo, como no GBA |
| `mednafen_wswan_lume` | `cable`, `netpacket`, 2 | `wonderswan` | `core_version` | igual |
| `bluemsx_lto_lume` | `pads`, `netpacket`, 2 | `msx`, `msx2` e `colecovision` | `core_version` e `game`, mais `game_id`, `bios_same` e `options_same` | pelo convite; o jogo reabre |

Um modo `netpacket` **com** chaves em `retroarch` nunca começa no jogo aberto, porque o RetroArch só
as lê ao abrir (`LinkMode::in_running_game()`): o jogo reabre para a partida, no ponto em que estava, e
não se liga sozinho pelo cabo.

**Liberar uma partida:** tirar o sistema de `paused` no `systems.json` (no console,
`/usr/share/lume/systems.json`). Tem de ser **nos dois consoles**, porque o `lume-link` do centro também
lê o catálogo, e com o `lume-link` parado (cabo fora): ele lê o arquivo uma vez por sessão.

Cada `<sistema>` tem exatamente estes campos:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | texto `[a-z0-9]+` | pasta em `ROMS/roms/<id>/` e chave estável do sistema |
| `name` | texto, sem `/` | nome no menu; também o nome da lista `<name>.lpl` |
| `abbr` | texto de 1 a 5 caracteres | sigla do tile do sistema no Dock do launcher (ex.: `SNES`, `PS1`) |
| `extensions` | lista de textos | extensões aceitas, minúsculas e sem ponto; o resto é ignorado |
| `core` | nome de core ou `null` | core padrão; `null` num sistema sem core do RetroArch (`love`, `ports`) |
| `core_by_arch` | objeto `{arch: core}` | core padrão numa arquitetura (`x86_64`, `aarch64`, `armv7`) |
| `alt_cores` | lista de cores | cores alternativos instalados; **só o arcade** (`arcade`, `cps1` a `cps3`, `neogeo`) tem alternativos, porque algumas placas só abrem num core. Todo outro sistema tem `[]`: a imagem leva só o core escolhido (decisão do usuário, 2026-12-21). Um arquivo do cartão que ainda nomeie um core que saiu da imagem cai no core padrão (`options::resolve_layers`) |
| `emulators` | lista de `{runner, core?}` | emuladores que não são cores do RetroArch, depois dos cores (ver abaixo) |
| `emulators_by_arch` | objeto `{arch: [emuladores]}`, **opcional** | mais emuladores que não são cores do RetroArch, só na arquitetura citada (o `core_by_arch` dos runners; `saturn-emulator` 3.1). Uma arquitetura citada tem pelo menos um. O campo presente, mesmo `{}`, marca um sistema oferecido console por console ("Sistema oferecido por console", abaixo) |
| `bios` | lista de `{files, required, note, extensions?, set?}` | BIOS aceitas em `ROMS/bios/` (a do Neo Geo, `neogeo.zip`, vai em `roms/neogeo/`, como diz a `note`); `files` são nomes alternativos. `extensions` (opcional; `msx-core` D6): os tipos de jogo que precisam do item, sem `zip` nem `7z` (num pacote vale o arquivo de dentro); sem o campo, nada é conferido antes de abrir. `set` (opcional, só com `extensions`): conjuntos alternativos; os itens do mesmo conjunto são todos necessários e basta um conjunto completo. A lista tem também as **opcionais** (`required: false`), porque é por ela que o launcher escolhe a pasta: ver "BIOS nos dois cartões", abaixo |
| `romset` | texto ou `null` | `null` nos sistemas comuns; nos de arcade, o romset que o core padrão aceita (o `LEIA-ME.txt` o imprime) |
| `scan_depth` | inteiro de 0 a 8, **opcional** | quantos níveis de subpasta o indexador entra abaixo de `roms/<id>/` (0 = só a própria pasta); sem o campo, 8. Só o `ports` usa `0`: os `.sh` auxiliares de cada port e a pasta `PortMaster/` não viram jogos |
| `screen_aspect` | texto `"L:A"` (1 a 100), **opcional** | formato da tela do console, usado para desenhar as imagens que o core grava no tamanho cru (a imagem do save state: 160x228 no Atari 2600); `"4:3"` nos consoles de TV (inclui o `n64`); sem o campo, a imagem mantém o formato do arquivo: portáteis (pixel quadrado, inclui o `psp`), `love`, `ports` e os sistemas de arcade (`arcade`, `cps1` a `cps3`, `neogeo`), porque um jogo vertical não cabe num 4:3 fixo e o arcade horizontal (320x224) fica perto de 4:3 |
| `smooth` | `off` ou `soft`, **opcional** | o padrão de fábrica da suavização da imagem na ampliação para a tela (`picture-smoothing` D5); sem o campo, `off`. `off` deixa os pontos como estão e `soft` (Suave) é o bilinear da GPU. Hoje `soft` em todos os sistemas do RetroArch, menos o `atari2600` e os modelos monocromáticos do `tamagotchi` (usuário, 2026-12-28). A escolha do jogo vence a do console, que vence a do catálogo (campo `smooth` em `ROMS/system/lume/systems/<id>.toml` e `games/<id>.toml`). Um valor inválido recusa o catálogo |
| `smooth_min_size` | bytes, **opcional**, só com `smooth: "soft"` | o `smooth` vale só para o jogo com arquivo deste tamanho ou maior; o menor começa em `off`. Só o `tamagotchi` tem: as ROMs dos modelos monocromáticos vão até 640 KB e as dos coloridos começam em 4 MB (usuário, 2026-12-28: os monocromáticos ficam com os pontos nítidos) |
| `key_map` | `msx` ou `colecovision`, **opcional** | as teclas do sistema: liga a linha "Controles" do menu do Fn, a tecla de cada botão por jogo (`msx-core` 5.3; "Mapa de teclas por jogo", abaixo). Só `msx`, `msx2` (`msx`) e `colecovision` têm; sem o campo, o menu não tem a linha. Outro valor recusa o catálogo |
| `needs_clock` | `true`, **opcional** | os jogos vivem pelo relógio do console: não abrem com a hora nunca acertada ou perdida (`tamagotchi-core` D4). Só o `tamagotchi` tem |
| `turbo_xy` | `true`, **opcional** | Y é o turbo do B e X o turbo do A, nos sistemas cujo controle tem dois botões na frente (pedido do usuário, 2026-12-27; "Turbo no X e no Y", abaixo). Não vale junto com `key_map` |
| `chip_cores` | objeto `{chip: {arch: core}}`, **opcional**, fora do arcade | o core padrão do jogo cujo cartucho declara o chip, só na arquitetura citada (`lume-core`, `cartchip.rs`). O chip vem do cabeçalho do arquivo, nunca do nome do jogo. Só o `megadrive` tem: `svp` no `picodrive_lume` no R36S (exceção aprovada pelo usuário, 2026-12-30), porque o `genesis_plus_gx_lume` fica em 47 dos 59 quadros por segundo com 31 falhas de som em 40 s, e o `picodrive_lume` faz 50 sem falha. O GA36 não foi medido e fica fora. A escolha do jogador vence, e a partida entre consoles continua no `core` |
| `pads` | lista de controles, **opcional** | os controles do console original e os perfis de botões de cada um, o de fábrica primeiro (`controller-profiles` D1; "Controles e perfis de botões", abaixo). Não vale junto com `key_map` |
| `pads_always` | `true` ou ausente, só com `pads` | o emulador recebe o controle e o perfil de fábrica também sem escolha (o Nintendo 64, em que o R2 é Z e os dois lados de uma partida precisam do mesmo `alt-map`) |
| `pad_wires` | objeto `{emulador: {botão original: botão do RetroArch}}`, só e sempre com `pads` | onde cada botão do controle original fica em cada emulador do sistema |
| `screen_type` | objeto `{emulador: {tipo: "opção=valor"}}`, **opcional** | o que cada tipo de tela é na opção do core ("Tipo de tela", abaixo). Não vale junto com `pads` |
| `border` | nome de uma arte, **opcional** | a borda com a aparência do portátil em volta do jogo (pedido do usuário, 2026-12-28; "Bordas dos portáteis", abaixo) |

**BIOS nos dois cartões (`second-card`, D17).** Um core aceita uma pasta de BIOS só. A cada abertura, de um jogo de
qualquer dos cartões, vale a `bios/` do cartão 1; a do cartão 2 entra quando tem tudo o que o jogo exige e o cartão 1 não
tem, ou quando tem mais itens da lista (uma opcional que só está nele). Os conjuntos (`set`) contam como um item só. Com
arquivos divididos entre os cartões, o aviso pede para pôr todos no mesmo. Nenhuma BIOS é copiada de um cartão para o outro.
A `neogeo.zip` fica junto dos jogos, então a de um cartão não serve ao outro, a não ser que esteja em `bios/`. Uma BIOS que
um core aceita e que não está na lista só é achada no cartão 1. O código é o `BiosDirs` (`lume-core/src/catalog.rs`).

Regras:

- Todo core citado em `core`, `core_by_arch` ou `alt_cores` tem entrada em `cores`, e
  o pacote dela está em `rootfs/packages.txt`, ou seja, instalado nos três alvos.
- O core padrão de um sistema na arquitetura `A` é `core_by_arch[A]`, se existir, ou
  `core`.
- `ids` e `names` são únicos.
- Sistema de arcade (com `romset`) não pode ter `core_by_arch`: o cartão único leva a mesma
  pasta de romsets aos dois consoles, e um romset só funciona no core da versão dele. O
  validador recusa o catálogo que quebrar a regra.
- **Por enquanto, os mesmos cores nos dois consoles** (decisão do usuário, 2026-11-19): todo
  `core_by_arch` está vazio, e o GA36 (armv7) e o R36S (aarch64) abrem cada sistema no mesmo
  core. Com a evolução, cada console pode seguir o próprio caminho pelo `core_by_arch`, medido
  no aparelho (P-24). O teste `test_same_cores_on_both_consoles_for_now` guarda a regra até
  essa decisão mudar. Master System, Mega Drive e Sega CD usavam o `picodrive` no armv7 por
  desempenho no A33; agora usam o `genesis_plus_gx_lume` nos dois, sem alternativo: o
  `picodrive` upstream saiu da imagem (2026-12-21; ficou só o `picodrive_lume` do 32X).
- **Um core por sistema, fora o arcade** (decisão do usuário, 2026-12-21: "não quero
  alternativos, quero apenas os cores já selecionados"): `alt_cores` é `[]` em todo sistema
  menos no arcade, e saíram do catálogo e da imagem o `nestopia` (NES), o `picodrive` upstream
  (Master System, Mega Drive, Sega CD, 32X), o `gpsp` (GBA, que fica com o `gpsp_lume`, com o
  cabo link), o `stella` upstream (Atari 2600) e o `mupen64plus_next_lume` (N64, que fica com o
  `parallel_n64_lume`). Os aports upstream continuam em `aports/` como modelo do gerador
  `lume cores-lume`; só saem do `rootfs/packages.txt`.

- **TurboGrafx e CPS-3** (`game-experience-tuning`, D8): `pcengine` ("TurboGrafx-16", `TG16`,
  só `.pce`) e `pcenginecd` ("TurboGrafx-CD", `TGCD`, `.cue`, `.ccd`, `.chd`, `.toc`, `.m3u`) usam
  o `mednafen_pce_fast` nos dois consoles; as extensões vêm do `.info` do core
  (`pce|cue|ccd|chd|toc|m3u`) e o teste confere a divisão. A BIOS `syscard3.pce` (em `bios/`) é
  obrigatória no CD, regra nossa: no `.info` do core todas as BIOS são opcionais. Os ids são os
  do EmulationStation/ArkOS, para quem já tem as pastas. `cps3` ("CPS-3", `CPS3`) usa o `fbneo`
  com o romset do FBNeo, sem `core_by_arch` e sem core alternativo (regra do arcade). O
  Dock mostra a sigla de cada sistema (`abbr`), sem logotipo de fabricante: nenhum ícone novo.
- **Atari 2600** (`game-experience-tuning` 16.3, P-132; decisão do usuário, 2026-11-23):
  `atari2600` ("Atari 2600", `2600`, `.a26`, `.bin`, `.zip`; sem BIOS) usa o `stella_lume` (build
  com as flags de CPU do console) nos dois consoles; o `stella` upstream era o alternativo e
  saiu da imagem em 2026-12-21 (um core por sistema), então só o `libretro-stella-lume` está no
  `rootfs/packages.txt`. `.bin` também é extensão do Mega Drive, mas cada
  sistema lê só a própria pasta. **Controles:** o Stella já mapeia sozinho o Select e o Start do
  RetroPad para o Select e o Reset do console, o direcional para o joystick e o botão `B` do
  RetroPad (o rotulado B no GA36 e no R36S) para o disparo (`A` é o segundo disparo, só do
  controle de Mega Drive); L/R e L2/R2 são as chaves de dificuldade e L3/R3 as de cor e
  preto-e-branco. Nenhuma autoconfiguração nem remapeamento é necessário.
  **Fósforo da TV** (`game-integrity-effects` D3, patch `0001-lume-auto-phosphor`): a opção
  `stella_phosphor` do core já vem em `auto`. O jogo marcado na tabela do Stella tem o efeito desde
  o começo; nos outros, o core o liga sozinho quando a imagem alterna quadro sim, quadro não (sprite
  que troca de lugar ou de desenho, que pisca parado, míssil), e desliga um segundo depois da última
  alternância. `on` e `off` forçam. Ainda escapam da detecção o objeto que pisca enquanto anda (um
  ponto por quadro ou mais), o míssil que reveza três ou quatro lugares e o sprite que aparece um
  quadro em cada três ou quatro no mesmo lugar: nesses jogos, `on`. O efeito não entra no save state
  nem no som. Teste no PC: `tests/stella/run_tests.sh`; falta a prova nos consoles.
- **Nintendo 64 e PSP** (`psp-n64-portmaster` D1 e D2; decisões do usuário, 2026-12-02): `n64`
  ("Nintendo 64", `N64`, `.z64`, `.n64`, `.v64`, `.zip`; `screen_aspect` `4:3`) usa o
  `parallel_n64_lume`, com o renderizador Rice nas opções de fábrica
  (`config/ParaLLEl N64/ParaLLEl N64.opt` do `lume-retroarch-cfg`); `psp` ("PlayStation
  Portable", `PSP`, `.iso`, `.cso`, `.pbp`, `.chd`; portátil, sem `screen_aspect`) usa o
  `ppsspp_lume`. Só o build `_lume` de cada um vai na imagem (`rootfs/packages.txt`), sem core
  alternativo, sem BIOS e sem marca de experimental, nos dois consoles. Os arquivos do PPSSPP
  (fontes e `flash0`) são semeados em `bios/PPSSPP/`. O core `_lume` acha as opções de fábrica
  do upstream: o `corename` do `.info` dele termina em ` (Lume)`, mas o RetroArch guarda as
  opções na pasta do `library_name` que o core informa (o do upstream), e o frontend tira o
  sufixo ao procurar o `.opt`. No GA36, a classe `heavy` do `power/ga36.conf` (piso de
  1008 MHz) vale para `n64` e `psp`.
- **Doom** (`doom-core`; pedido do usuário, 2026-12-13): `doom` ("Doom", `DOOM`, `.wad`;
  `screen_aspect` `4:3`; sem BIOS do usuário) tem **um core só**, o `prboom_lto_lume`: o build
  com as flags de CPU do console e a otimização no link, a partir do aport local
  `aports/libretro-prboom` (upstream, commit fixo). Ele venceu o A/B do GA36 contra o
  `prboom_lume` e o `prboom` (doom-core 4.8, 2026-12-14): velocidade cheia nos quatro jogos,
  com até 9% menos clock. Pedido do usuário: um core só no console, o melhor dos três. Os
  outros dois builds continuam no repositório, fora da imagem. O arquivo do motor, `prboom.wad`,
  vem do próprio código do core: os três builds o instalam em `/usr/share/lume/bios-seed/` e se
  substituem nele (`replaces`, escrito pelo `lume cores-lume`), e o `persist` o copia uma vez
  para `bios/`, sem sobrescrever o do usuário. O core procura o IWAD na pasta do jogo, em `bios/prboom/` e
  em `bios/`; um PWAD solto em `roms/doom/` aparece como jogo e abre com o IWAD que o core
  achar. O GZDoom continua como port (Doom Engines, só no R36S).
  **Idioma** (P-141): o core segue o `LANG` que o `lume-run` põe pelo idioma do launcher; em
  `pt` e `es` as mensagens do jogo e os menus do motor vêm da tradução do pacote
  (`/usr/share/lume/prboom/language.txt`), e um `LANGUAGE` com `[ptb]` ou `[esm]` dentro de um
  WAD vence a tradução do pacote. Os títulos em imagem, a barra de status e a fonte com acentos
  são do WAD (a letra sem acento entra quando a fonte não a tem). **Controle:** o layout
  "Gamepad Modern" de dois analógicos (R1 atira, R2 usa, L1 corre) vem do remap de fábrica
  `remaps/PrBoom/PrBoom.rmp`, semeado uma vez pelo frontend.

- **MSX, MSX2 e ColecoVision** (`msx-core`; pedido do usuário, 2026-12-26): os três usam o core
  `bluemsx_lto_lume` (o build com LTO, o de menor clock no A/B do GA36), do aport local `aports/libretro-bluemsx` (commit fixo), nos dois consoles. O
  build que fica na imagem sai do A/B da change. O que depende dos patches de controle e de BIOS
  (tarefas 1.2 e 1.4) ainda não está pronto nem provado nos consoles.
  - `msx` ("MSX", `MSX`, `4:3`): `.rom`, `.mx1`,
    `.dsk`, `.cas`, `.m3u`, `.zip`, `.7z`. **BIOS:** a original do usuário vale primeiro (a geração
    completa mais nova: MSX2+, MSX2, MSX); sem ela, o cartucho abre com a C-BIOS, livre, que vem na
    imagem. Disquete e fita precisam da original. No `systems.json`: MSX2+ = `MSX2P.rom` e
    `MSX2PEXT.rom` (disquete: também `PANASONICDISK.rom`); MSX2 = `MSX2.rom` e `MSX2EXT.rom`
    (disquete: `PHILIPSDISK.rom`); MSX = `MSX.rom` (disquete: `PHILIPSDISK.rom`);
    `MSX2PMUS.rom` é opcional (som FM). Os arquivos vão soltos em `bios/`.
  - `msx2` ("MSX2", `MSX2`, `4:3`): os jogos de MSX2 e MSX2+, em lista própria (pedido do usuário,
    2026-12-26); `.rom`, `.mx2`, `.dsk`, `.cas`, `.m3u`, `.zip`, `.7z`. Quem define a lista é a pasta; o core
    e a máquina são os mesmos do `msx`. Disquete e fita precisam da BIOS do MSX2+ ou do MSX2: a do
    MSX não abre esses jogos.
  - `colecovision` ("ColecoVision", `COL`, `4:3`): `.col`, `.zip`, `.7z`. **BIOS:** `coleco.rom`,
    solta em `bios/`, obrigatória para todo jogo; não há uma livre.
  - **Nenhuma BIOS proprietária** vai na imagem: o `package()` do aport tem uma lista fechada.

**Tamagotchi** (`tamagotchi-core`): sistema `tamagotchi` (`TAMA`), `.b`, `.bin`, `.rom`, `.u4`, `.u5`, `.zip` e
`.7z`, core `tamagotchi` (várias gerações, escolhida pela ROM: dos clássicos ao Paradise), sem BIOS. Os botões do aparelho, da esquerda para a direita: Y, B e A, ou esquerda,
baixo e direita. No Paradise, o disco gira com o analógico direito rodado em círculo, com L e R ou com o
direcional, e X ou Start o aperta. O bichinho é gravado sozinho e, ao abrir, vive o tempo em que o jogo ficou fechado (opção
`tama_keep_time`: `enabled` ou `disabled`).

**Sega Saturn** (`saturn-emulator`; pedido do usuário, 2026-12-27): sistema `saturn` ("Sega Saturn",
`SAT`, `4:3`), `.chd`, `.cue`, `.ccd`, `.mds` e `.m3u`, com o `.chd` como formato preferido. Jogos de
vários discos usam um `.m3u`; os discos numa subpasta que começa com ponto não entram na lista.

| | R36S | GA36 |
|---|---|---|
| Emulador | Yaba Sanshiro, fora do RetroArch (`yabasanshiro-standalone`, runner `saturn`) | core `yabause` (`libretro-yabause`) |
| No catálogo | `"emulators_by_arch": {"aarch64": [{"runner": "saturn"}]}` | `"core_by_arch": {"armv7": "yabause"}` |
| Pacote | `board/r36s/hw-packages.txt` | `board/ga36/hw-packages.txt` |
| Pulo de desenho | ligado de fábrica, no menu do emulador | ligado de fábrica (`yabause_frameskip`) |
| Saves | `saves/saturn/.yabasanshiro/backup.bin`, um arquivo para todos os jogos | `saves/`, do RetroArch |
| Fn+B | menu do emulador | menu do RetroArch |

- **BIOS:** a original é opcional, em `bios/` (`saturn_bios.bin`, `sega_101.bin` ou `mpr-17933.bin`, nesta
  ordem). Sem ela, os dois usam a BIOS livre embutida. A escolha por jogo é a tarefa 3.2.
- **Pulo de desenho:** só o desenho é pulado, e só com o jogo atrasado; o jogo e o som seguem.
- **Botões, por posição, iguais nos dois:** A, B e C do Saturn são esquerda, baixo e direita; X, Y e Z são L1, cima
  e R1; L e R são L2 e R2. No R36S, o `saturn-run` refaz o mapa a cada abertura, a partir de
  `factory/saturn/es_input.cfg`: um mapa trocado no menu do emulador vale até o jogo fechar.
- **Save state no R36S:** os slots do sistema (Fn+R1, Fn+L1 e o menu Lume), como no PSP.

**Persistência da TV** (pedido do usuário, 2026-12-26; `0008-lume-tv-persistence.patch`): no MSX e no
ColecoVision, cada imagem é metade do quadro anterior, como no fósforo da TV de tubo. Os jogos revezavam
sprites (o chip mostra no máximo 4 por linha) e alternavam quadros para fazer sombras e cores. Ligada de
fábrica; a opção `bluemsx_tv_persistence` do core desliga.

**Botões do MSX** (`msx-core` D3, perfil de fábrica `both`: o mesmo botão aciona o joystick e a
tecla). **A confirmar na prova com o usuário (tarefa 4.2).**

| Botão | Joystick | Tecla do MSX | Para quê |
|---|---|---|---|
| Direção | direção | setas | andar e menus |
| A | botão 1 | espaço | tiro, começar |
| B | botão 2 | — | segunda ação |
| X | — | M | segunda ação nos jogos só de teclado |
| Y | — | N | terceira ação nos jogos só de teclado |
| Start | — | F1 | pausa em muitos jogos |
| L1 | — | F2 | escolher a arma, em muitos jogos |
| R1 | — | F3 | escolher o equipamento, em muitos jogos |
| L2 | — | F4 | rádio e outras telas do jogo |
| R2 | — | F5 | continuar |
| L3 | — | 1 | escolha de menu |
| R3 | — | Enter | confirmar |
| Select | — | — | teclado na tela |

Os outros dois perfis da opção `bluemsx_lume_pad`, escolhidos por jogo: `joystick` (a direção e o
A só no joystick) e `keyboard` (a direção e o A só nas teclas, e o B no Graph).

**Teclado e mouse de verdade** (`msx-core` D12), no MSX, no MSX2 e no Doom, por USB ou Bluetooth. Com esses
cores (`retroarch-core.keys`) nenhuma tecla vale como botão do controle nem como atalho do RetroArch: cada uma é
só a tecla do computador. O controle, o Fn e o menu continuam como sempre. No MSX o mouse entra na porta 1, e a
porta é de quem foi usado por último: o mouse ao mover ou clicar, o controle ao apertar a direção, A ou B. Numa
partida entre consoles, as duas portas são joysticks. No Doom, teclado, mouse e controle valem juntos. O
ColecoVision não é um computador e fica de fora. No GA36, teclado e mouse pedem um hub com fonte própria.

**Botões do ColecoVision** (`msx-core` D10). **A confirmar na prova com o usuário (tarefa 4.2).**

| Botão | ColecoVision |
|---|---|
| Direção | direção |
| A, B | botão 1, botão 2 |
| Start | 1 (começa no primeiro nível) |
| X, Y, L1 | 2, 3, 4 |
| Select | `*` (repetir o jogo, em muitos) |
| R1 | `#` (voltar às opções, em muitos) |
| L2, R2 | 5, 6 |
| Analógico direito: cima, baixo, esquerda, direita | 7, 8, 9, 0 |
| L3, R3 | botões 3 e 4 do Super Action Controller |

**Mapas prontos por jogo** (`msx-core` D11): `/usr/share/lume/bluemsx-keys.txt` traz mapas de jogos
conhecidos de MSX, MSX2 e ColecoVision. Cada entrada tem o título, a fonte pública (manual ou guia),
uma ou mais seções `[sha1:<hash>]` (os hashes vêm das bases de jogos do próprio blueMSX) e linhas
`botão = tecla` só para o que muda em relação ao padrão. Sem linhas, o jogo usa o padrão; sem
fonte, também, e a entrada diz isso. `tests/unit/test_bluemsx_keys.py` valida o formato.

**Mapa de teclas por jogo** (`msx-core` D11, `0011-lume-key-map.patch`), no MSX, no MSX2 e no ColecoVision. O
core decide botão a botão, da camada mais forte para a mais fraca:

| Camada | Arquivo | Lida |
|---|---|---|
| escolha do usuário | `/storage/system/lume/keys/<código>.keys` | ao abrir e, com o jogo aberto, quando muda, aparece ou some (olhada uma vez por segundo) |
| tabela do cartão | `/storage/system/lume/keys/table.txt` | ao abrir o jogo |
| tabela da imagem | `/usr/share/lume/bluemsx-keys.txt` | ao abrir o jogo |
| padrão do sistema | as tabelas de botões acima | — |

Num jogo do cartão 2, os dois arquivos do cartão são os de `/storage2/system/lume/keys/`: o `lume-ui` passa
`LUME_KEYS_DIR` e `LUME_KEYS_CARD_TABLE` ao core, e o `lume-run` usa a mesma pasta na tela Controles.

Nenhum arquivo é obrigatório; sem eles nada muda. Nos testes, `LUME_KEYS_DIR`, `LUME_KEYS_CARD_TABLE` e
`LUME_KEYS_TABLE` trocam os três caminhos.

- **Código do jogo:** CRC-32 dos bytes em 8 dígitos hexadecimais minúsculos, `-` e o tamanho em bytes
  (`cbf43926-9`), o mesmo de `content_id` no `lume-core`. Renomear ou mover o jogo não muda o código. Num
  `.m3u` de um disco, é o do disco; com mais de um, 16 dígitos (FNV-1a dos códigos, na ordem).
  **O `.7z` difere:** o `lume-core` conta os bytes do pacote, e o core, os do jogo que o RetroArch extraiu. Um
  `.zip` cujo primeiro jogo tem uma extensão que o core abre e o sistema não lista também pode diferir.
  A tela Controles usa sempre o código do core: escolhe o jogo do `.zip` pela lista de extensões **do core** e,
  num `.7z`, não mostra a linha, porque não sabe o que há dentro e a escolha se perderia.
- **Tela Controles** (menu do Fn, 5.3; `lume-core/src/keymap.rs` e `keyscreen.rs`): mostra a tecla que vale
  para cada botão e grava só o arquivo do usuário (temporário, `fsync`, renomeação); sem nenhuma troca, o
  arquivo sai. Não aparece numa partida: ali quem desenha o menu é o RetroArch, que não sabe desenhá-la. O
  mapa escolhido antes vale na partida.
- **Arquivo do usuário:** um `botão = tecla` por linha, só os trocados; `#` começa um comentário. Troque o
  arquivo por renomeação, para o core nunca ler um pela metade.
- **Tabelas:** as mesmas linhas sob `[<código>]` ou `[sha1:<40 dígitos hexadecimais minúsculos>]`, mais
  `profile = both|joystick|keyboard`, opcional. Seções em linhas seguidas (pode haver comentário entre elas)
  dividem as linhas que vêm depois; **uma linha vazia encerra o grupo**. Uma seção sem linhas não muda nada: a
  camada de baixo vale. Um `.m3u` de mais de um disco não tem SHA-1.
- **Botões:** `a b x y start l1 r1 l2 r2 l3 r3`; no ColecoVision também `select rs_up rs_down rs_left
  rs_right` (`rs`: analógico direito). A direção não muda, nem o Select do MSX, que abre o teclado.
- **Teclas do MSX:** `none joy1 joy2 joy1+space`, `f1`-`f5`, `0`-`9`, `a`-`z`, `up down left right space enter
  esc tab stop select home ins del bs shift ctrl graph code caps`, `minus equals backslash lbracket rbracket
  semicolon quote backquote comma period slash accent` (pelo lugar no teclado internacional), o teclado
  numérico `num0`-`num9 nummul numadd numdiv numsub numcomma numperiod` e, só dos japoneses, `torikeshi jikkou`.
- **Teclas do ColecoVision:** `none`, `0`-`9`, `star` (`*`), `hash` (`#`), `fire1`-`fire4`.
- **Perfil:** `joystick` ou `keyboard` na opção `bluemsx_lume_pad` vence o da tabela; com `both`, vale o da tabela.
- **Segundo controle no mesmo console:** no ColecoVision usa o mesmo mapa; no MSX continua só o joystick da porta 2.
- **Erros:** uma linha ruim é ignorada, com uma linha no log (`[bluemsx] keys: ...`, até 8 por arquivo). Um
  arquivo ilegível, ou um do usuário com mais de 64 KB, conta como ausente.

- **WonderSwan** (`wonderswan-core`; pedido do usuário, 2026-12-26): `wonderswan` ("WonderSwan",
  `WS`; `.ws`, `.wsc`, `.zip`, `.7z`), um sistema só para o WonderSwan e o WonderSwan Color, nos
  dois consoles, sem `screen_aspect` (é um portátil). Core `mednafen_wswan_lume`, do aport local
  `aports/libretro-mednafen-wswan` (`libretro/beetle-wswan-libretro`, commit fixo); o build que
  fica na imagem sai do A/B da change. **Não precisa de BIOS.** No Dock, a sigla `WS`: o logo é
  marca registrada e não entra no repositório nem na imagem. O aport, os patches de orientação e
  de controle e os builds (tarefas 1.1 a 1.3) e a prova nos consoles vêm depois do catálogo.

**Botões do WonderSwan** (`wonderswan-core` D3, D4). O aparelho tem dois direcionais de quatro
botões (X1 a X4 e Y1 a Y4), A, B e Start, e se joga deitado ou em pé. **A confirmar na prova com
o usuário (tarefa 4.1).**

| Botão | Jogo deitado | Jogo em pé |
|---|---|---|
| Direção | X1 a X4 | direção na imagem (Y1 a Y4) |
| Analógico direito | segundo direcional (Y1 a Y4) | X1 a X4 |
| L1 | Y4 | A |
| R1 | Y2 | B |
| L2 | Y3 | sem função |
| R2 | Y1 | sem função |
| A, B | A, B | X3, X4 |
| X, Y | sem função | X2, X1 |
| Start | Start | Start |
| Select (ao soltar) | gira a tela | gira a tela |

O Select gira ao ser solto, para que um Fn+Select não gire a tela.

- **Neo Geo Pocket** (`neogeo-pocket-core`; pedido do usuário, 2026-12-26): `ngp` ("Neo Geo
  Pocket", `NGP`; `.ngp`, `.zip`, `.7z`) e `ngpc` ("Neo Geo Pocket Color", `NGPC`; `.ngc`, `.ngpc`,
  `.npc`, `.zip`, `.7z`), dois sistemas como o Game Boy e o Game Boy Color, nos dois consoles, sem
  `screen_aspect` (são portáteis). Um `.zip` aparece na lista da pasta em que está. Os dois no core
  `mednafen_ngp_lto_lume`, do aport local `libretro-mednafen-ngp` (`libretro/beetle-ngp-libretro`,
  commit fixo); o build com LTO venceu o A/B nos dois consoles (menor clock, sem falha de som). **Não precisa de BIOS** (o core a
  emula). No Dock, as siglas `NGP` e `NGPC`: o logo é marca registrada e não entra no repositório nem na
  imagem. O aport, o patch do save do cartucho e os builds (tarefas 1.1 a 1.3) e a prova nos
  consoles vêm depois do catálogo. O disco de teste
  da `vm` leva um cartucho gerado pelo próprio projeto (`src/lume_tool/testroms.py`).

**Tela lenta** (pedido do usuário, 2026-12-26; `0003-lume-lcd-ghosting.patch`): no Neo Geo Pocket e no
WonderSwan, cada imagem é metade do quadro anterior, como no GBA. É o que deixa transparentes os sprites que
os jogos desenham quadro sim, quadro não. Ligada de fábrica; nas opções do core, "Persistência da tela LCD"
(`ngp_lcd_ghosting`, `wswan_lcd_ghosting`) desliga. De fábrica, desde 2027-01-02, o valor é `steady`, a
transparência firme; `enabled` (metade do quadro anterior) era o padrão antes.

**Tela lenta do Game Gear** (`game-integrity-effects`; `0004-lume-game-gear-lcd.patch` do Genesis Plus GX):
a opção do core `genesis_plus_gx_lcd_filter` passa a valer **só no Game Gear** (também num jogo de Master
System rodando como Game Gear); no Mega Drive, Sega CD, Master System e SG-1000 ela não muda nada. De
fábrica vem em `steady`, a transparência firme (usuário, 2027-01-02); `blend` (metade do quadro anterior) era
o padrão antes; `enabled` é o filtro que o core já tinha (o ponto que
escurece apaga devagar) e `disabled` desliga. Teste: `tests/gpgx/`.

**Transparência firme** (`game-integrity-effects` 2.4; `lume-steady-transparency.patch`): valor novo, `steady`,
da mesma opção nos quatro cores (Neo Geo Pocket, WonderSwan, Game Gear, e MSX com o ColecoVision). Junta
também o que aparece por dois quadros e some por dois. É o padrão desde 2027-01-02, menos
no MSX e no ColecoVision, onde é só escolha. A regra e os números estão em `docs/tuning/screen-effects.md`. Teste: `tests/flicker/`.

**Botões do Neo Geo Pocket** (`neogeo-pocket-core` D9; mapa lido no `libretro.c` do core).

| Botão | Neo Geo Pocket |
|---|---|
| Direção, analógico esquerdo | direcional, nas oito direções |
| B (o de baixo) | A |
| A (o da direita) | B |
| Start | Option |
| Os demais | sem função |

O analógico esquerdo vale pela opção de fábrica do RetroArch (analógico como direcional). O idioma
do aparelho emulado é o inglês; o japonês fica como opção por jogo (`ngp_language`).

## Emuladores do launcher

A lista de emuladores de um sistema numa arquitetura (`lume_tool.catalog.emulators()`, e a mesma
regra no `lume-core`) tem o primeiro item como padrão:

1. os cores do RetroArch, pelo runner `retroarch`: o core padrão da arquitetura, depois `core`
   e os `alt_cores`, sem repetir;
2. os itens de `emulators`, na ordem, e depois os de `emulators_by_arch` da arquitetura.

Assim os cores ficam num lugar só, e o `lume-playlists` continua lendo `core`. O validador
recusa:

- runner citado que não está em `/usr/share/lume/runners.d/` (o build para);
- o runner `retroarch` dentro de `emulators` (os cores vão em `core` e `alt_cores`);
- `core` num emulador que não é libretro;
- sistema sem `core`, sem `emulators`, sem `core_by_arch` e sem o campo `emulators_by_arch`.

O formato dos runners e a extensão pelo cartão (`ROMS/system/lume/runners.d/` e
`ROMS/system/lume/systems.d/`) estão em `docs/LAUNCHER.md`.

## Bordas dos portáteis

O jogo de um portátil não enche a tela de 640x480. O campo `border` diz a arte que cobre as faixas pretas; a
imagem do jogo não muda de tamanho nem de lugar. A arte fica em `/usr/share/lume/borders/<nome>.png` (e
`<nome>-up.png` para o jogo em pé do WonderSwan), tem 640x480 e é desenhada por
`docs/lume-launcher/prototipo/borders/draw.py`, sem marca de fabricante.

- **Sistemas:** Game Boy, Game Boy Color, GBA, Neo Geo Pocket e Color, WonderSwan, Tamagotchi e PSP. O Game Gear
  não precisa: a imagem dele já é 4:3 e enche a tela.
- **Quem desenha:** o launcher manda `lume_border=<caminho>` e o RetroArch (patch 0034) recorta e desenha só as
  faixas. O menu do RetroArch não leva borda.
- **Outra proporção:** com 4:3, 16:9 ou tela cheia escolhida pelo usuário, a borda não aparece.
- **Pelo cartão:** `border = ""` num `[[system]]` de `systems.d` desliga.
- **PSP:** roda fora do RetroArch, sem este campo: o `ppsspp-run` passa a arte ao PPSSPP (`LUME_BORDER`).
  Uma arte de 640x480 em `ROMS/system/lume/borders/psp.png`, no cartão, vence a da imagem.

## Linhas escuras sobre a imagem

Pedido do usuário (2027-01-02). É enfeite: fica **desligado de fábrica em todos os sistemas** e só aparece por escolha
do usuário (regra do projeto; decisão D24 da `game-integrity-effects`). O launcher manda a chave naquela partida, com
`--lume-set lume_lines=<valor>`, e quem desenha é o RetroArch (patch 0047).

| `lume_lines` | O que desenha |
|---|---|
| vazio (de fábrica) ou valor desconhecido | nada: a imagem é igual, ponto a ponto, à de um RetroArch sem o patch |
| `rows` | uma linha escura entre uma linha do jogo e a seguinte |
| `cols` | uma linha escura entre uma coluna do jogo e a seguinte |
| `grid` | as duas, como a separação entre os pontos da tela de um portátil |

Os três valores valem para todos os sistemas do RetroArch, e é o jogador que escolhe (usuário, 2027-01-02).

- **Segue o aparelho original:** uma linha, de um ponto da tela, para cada linha (ou coluna) da imagem do console
  imitado, em qualquer escala. Num jogo deitado de lado (arcade em pé, WonderSwan em pé), ela acompanha as linhas do jogo.
- **Core que desenha maior:** a conta volta ao tamanho original no Doom (200 linhas), no N64 (240), no PlayStation com a
  resolução melhorada, no Tamagotchi de pontos ampliados e com os filtros NTSC que alargam a imagem
  (`lume_lines_original`, em `gfx/lume_lines.h`). Core novo que amplie a imagem entra ali.
- **Quanto escurece:** na linha fica 26/32 do sinal (`LUME_LINES_DARK`, a força aprovada pelo usuário no R36S em 2027-01-02), e toda
  linha do jogo perde a mesma parte da luz. O que a imagem inteira perde, em luz (e em valor da cor):

  | Imagem do jogo | `rows` | `cols` | `grid` |
  |---|---|---|---|
  | 256x224 | 17% (9%) | 15% (7%) | 25% (12%) |
  | 320x224 | 17% (9%) | 18% (9%) | 27% (14%) |
  | 320x240 | 18% (9%) | 18% (9%) | 28% (14%) |
  | 160x144 (Game Boy) | 11% (6%) | 11% (6%) | 18% (9%) |
  | 160x144 (Game Gear, tela cheia) | 11% (6%) | 9% (5%) | 17% (9%) |
  | 240x160 (GBA) | 14% (7%) | 14% (7%) | 22% (11%) |
  | 224x144 (WonderSwan), deitado | 13% (6%) | 13% (6%) | 21% (11%) |
  | 224x144 (WonderSwan), em pé | 17% (9%) | 17% (9%) | 26% (13%) |

- **Escolha que não mostra nada:** uma direção só recebe linhas quando cada linha (ou coluna) do jogo tem pelo menos 1,8
  ponto da tela. Em 640x480 cheios, são até 266 linhas e até 355 colunas. Fora disso, `rows` ou `cols` não mostra nada e
  `grid` mostra só a outra direção:

  | Caso | Não aparece |
  |---|---|
  | arcade em pé (224 linhas ou mais em 360 pontos de largura) | linhas e colunas |
  | CPS-1, CPS-2 e CPS-3 (384 colunas) | colunas |
  | PlayStation em 368, 384, 512 ou 640 colunas | colunas |
  | Super Nintendo, TurboGrafx-16 e MSX2 nas telas de 512 colunas | colunas, só enquanto a tela dura |
  | Saturn em 640 ou 704 colunas | colunas |
  | qualquer imagem de 448 ou 480 linhas | linhas |
  | jogo europeu de 288 linhas | linhas |
  | Tamagotchi que sai em 192x160 | linhas e colunas: dois modelos, com pontos de tamanho diferente, têm a mesma imagem |
- **Junto com a borda:** o portátil leva as duas coisas de uma vez. Nada aparece sobre o menu, os avisos e o menu do Fn.
- **Custo:** uma imagem feita uma vez, quando a partida abre ou a imagem muda de tamanho ou de lugar; depois só a GPU
  trabalha. A velocidade fica a mesma com a grade nos dois consoles (GBA, SNES, N64; no GA36 também PlayStation e
  Saturn), e a GPU gasta de 2 a 3 ms a mais por quadro.
- **N64 pesado:** no GA36, a grade fez o som falhar de vez em quando no mais pesado de quatro jogos medidos (2 a 7 falhas
  curtas em 15 s, nenhuma sem ela). Nesses jogos, no GA36, usar só `rows` (0 e 1 falha)
  ou nada. No R36S o mesmo jogo já falha um pouco sem as linhas, e a diferença com elas é pequena (média de 2,0 e 3,1).
- **Provas:** `tests/unit/test_retroarch_lines.py` e, com o RetroArch inteiro no PC, `tests/retroarch/lines.py`.
- **PSP, e o Saturn do R36S:** rodam fora do RetroArch e não leem esta chave.

## Turbo no X e no Y

Pedido do usuário (2026-12-27): nos sistemas cujo controle tem só dois botões na frente, segurar o **Y**
repete o **B** e segurar o **X** repete o **A**, 10 vezes por segundo (3 quadros apertado, 3 solto). O
primeiro toque sai na hora, e o A ou o B segurado junto continua apertado. O campo `turbo_xy` do catálogo
liga, o launcher manda `lume_turbo_xy=true` só naquela partida, e quem faz é o RetroArch (patch 0033), de
forma igual em todos os cores.

- **Ligado:** NES, Master System, Game Gear, SG-1000, Game Boy, Game Boy Color, Game Boy Advance, Neo Geo
  Pocket e Color, TurboGrafx-16 e TurboGrafx-CD.
- **Fora:** WonderSwan (X e Y são botões nos jogos em pé), MSX e ColecoVision (X e Y são teclas),
  Tamagotchi e Atari 2600 (um botão).
- **Limite:** um jogo de TurboGrafx feito para o controle de seis botões não recebe o X nem o Y.
- **Partida entre consoles:** a repetição vai no controle enviado ao outro console, igual para os dois.
- **Pelo cartão:** `turbo_xy = false` (ou `true`) num `[[system]]` de `systems.d`.
- **Com um controle escolhido** ("Controles e perfis de botões"): só fica no controle de dois botões.

## Controles e perfis de botões

Change `controller-profiles` (D1 a D5). Têm o campo: `megadrive`, `segacd`, `sega32x`, `saturn`, `pcengine`,
`pcenginecd`, `psx` e `n64`. Código: `lume-core` (`pads.rs`, `options.rs`) e `lume_tool.pads`, com o mesmo resultado.

**`pads`:** cada controle tem:

| Campo | Significado |
|---|---|
| `id`, `name` | `[a-z0-9_]+`, e o nome na tela em `en`, `pt` e `es` |
| `turbo` | `true` ou ausente: Y e X são o turbo do B e do A (controle de dois botões; pede `turbo_xy` no sistema) |
| `use` | `{emulador: {type, options?}}`: o que escolhe o controle em cada emulador. `type` é o número do dispositivo libretro (1 = controle comum) e `options` são opções do core |
| `profiles` | os perfis, o primeiro é o inicial do controle: `id`, `name`, `right_stick` (`true` ou ausente: sem o analógico direito o perfil não é oferecido) e `map` |

O `map` diz o que cada botão do aparelho (`y x b a l1 r1 l2 r2`) ou analógico (`ls rs`) é no controle original, com o
nome que a tela mostra. Botão ausente não faz nada. Direcional, Start e Select não entram.

**Emulador** é o nome do core ou, fora do RetroArch, o id do runner (`saturn`). É por ele que os consoles diferem: o
Saturn é `yabause` no GA36 e `saturn` no R36S. `pad_wires` e `use` têm todos os emuladores do sistema, também os de
`chip_cores`. O validador confere isso, que todo botão citado existe e que nenhum perfil usa X ou Y com o turbo.

### Escolha nas três camadas

`pad` e `profile` (textos com os ids) em `games/<id>.toml` (jogo), depois em `systems/<id>.toml` (console); sem nenhum
dos dois, o primeiro controle e o primeiro perfil do catálogo. Trocar o controle volta ao primeiro perfil dele. Um
controle desconhecido é ignorado com o perfil dele, e um perfil desconhecido vira o primeiro do controle; o arquivo
guarda o que estava escrito. **Sem escolha nenhuma, nenhuma chave é mandada** e o jogo abre como sempre abriu. A
exceção é o sistema com `pads_always` (hoje só o `n64`): sem escolha, vão as chaves do controle e do perfil de fábrica.
Escolher o controle de fábrica conta como escolha quando o console tem outro.

### Formato das chaves (congelado)

`tests/fixtures/pad-keys.txt` tem as chaves de todos os perfis, e os testes dos dois lados leem esse arquivo. O patch
do RetroArch, o `saturn-run` e as telas dependem dele.

```
lume_pad_map = "y:y,x:x,b:b,a:a,l:select,r:r2,l2:r2,r2:l2,select:-,l_x+:r_x+,l_x-:r_x-,..."
lume_pad_type_p1 = "1"
lume_pad_type_p2 = "1"
lume_core_options = "parallel-n64-alt-map=enabled"
```

- **`lume_pad_map`:** pares `de:para` separados por vírgula, sem espaço. `de` é o botão do aparelho e `para` o botão que
  o core recebe, os dois com o nome do RetroArch (`b y select start up down left right a x l r l2 r2 l3 r3`); `-` é
  "não faz nada". Dois botões podem ter o mesmo `para`.
  - Os oito botões aparecem sempre, nesta ordem: `y x b a l r l2 r2`. Depois `select:-`, só quando o Select do core é
    outro botão (o L do Nintendo 64). Por fim os analógicos trocados, em meios eixos (`l_x+ l_x- l_y+ l_y-` e `r_...`).
  - O que não está na lista continua como é. O mapa vale em todas as portas locais. Chave ausente: nada muda.
- **`lume_pad_type_p1`, `lume_pad_type_p2`:** número decimal do dispositivo libretro de cada porta. Vêm sempre com o
  mapa e hoje são iguais.
- **`lume_core_options`:** `nome=valor` separados por `;`, em ordem de nome, só quando o emulador precisa. O nome vai até
  o primeiro `=`; o valor pode ter espaço, e nunca `;`, aspas ou fim de linha.
- **Turbo:** não está nestas chaves. `Effective::turbo_xy` diz se `lume_turbo_xy` continua; com ele, o mapa traz
  `y:y,x:x`, porque o turbo lê o X e o Y depois do mapa.
- **Runner nativo:** os mesmos textos no ambiente, `LUME_PAD_MAP` e `LUME_PAD_TYPE` (o da porta 1). No Saturn os botões
  são A=`y` B=`b` C=`a` X=`l` Y=`x` Z=`r` L=`l2` R=`r2`, e o tipo é 1 (digital) ou 5 (3D), como no `yabause`.
  O `saturn-run` escreve com o mapa um arquivo de botões na memória (`$XDG_RUNTIME_DIR/lume/saturn-pad.cfg`), que o
  emulador lê no lugar do que está no cartão (patch 0015, `LUME_PAD_FILE`). Nesse arquivo um botão do Saturn só pode
  ter um botão do aparelho: um mapa com dois botões para o mesmo destino perderia um deles (nenhum perfil tem isso, e
  `test_saturn_run.py` confere). Sem as variáveis, tudo fica como era.

No RetroArch quem lê as chaves é o patch `0045-lume-the-button-profile-of-a-game`. Ele age depois do `.rmp` e solta esse
arquivo, e não grava nada: nem o mapa, nem o tipo, nem as opções. Um mapa que não se entende é ignorado inteiro. Testes:
`tests/unit/test_retroarch_pads.py` e, com o RetroArch inteiro no PC, `tests/retroarch/pads.py`.

### Trocar o mapa com o jogo aberto

Pela porta de comandos do RetroArch (UDP 55355 em `127.0.0.1`, a mesma do `LUME_MENU`):

```
LUME_PAD_MAP y:l,x:x,b:y,a:b,l:r,r:a,l2:-,r2:-
```

O texto é o de `lume_pad_map`. Vale do quadro seguinte em diante, também em pausa; o tipo de controle, as opções do core
e o turbo ficam como estão. Nada vai para o cartão: quem manda o comando guarda a escolha em `games/<id>.toml`.
Quem manda hoje é a linha "Botões" do menu do Fn (`lume-run`), ao fechar o menu: com ele aberto o RetroArch está parado e
não responde. Ela grava só depois do `OK`.

| Resposta | Significado |
|---|---|
| `LUME_PAD_MAP OK` | o mapa novo vale |
| `LUME_PAD_MAP ERROR map` | o texto não foi entendido; o mapa anterior continua |
| `LUME_PAD_MAP ERROR no-game` | não há jogo aberto |

## Tipo de tela

Change `game-integrity-effects` (D22). Os portáteis que não são Game Boy têm três telas: `steady` ("Transp. firme",
transparência firme; o nome inteiro não cabe ao lado de "Padrão"), a de fábrica desde 2027-01-02, que junta também o que
pisca dois quadros sim, dois não; `less` ("Menos rastro", metade do quadro anterior, o padrão de antes); e `more`
("Mais rastro", a mistura de quatro quadros do core do Game Boy Color, valor `ghost` do `lume-longer-trail.patch`).
Limite do `steady`: uma figura que troca de pose a cada dois quadros pode mostrar a pose antiga por cima da nova. Têm o
campo: `gamegear`,
`wonderswan` (que é também o Color), `ngp` e `ngpc`. Código: `lume-core` (`screentype.rs`, `options.rs`).

- **`screen_types`**, no topo do catálogo: os tipos, o de fábrica primeiro, com `id` e o nome na tela em `en`, `pt` e
  `es`. O primeiro tem de ser o que o core faz sozinho: o valor do arquivo `.opt` de fábrica (`lume-retroarch-cfg`).
- **`screen_type`**, no sistema: para cada emulador, a opção do core de cada tipo, como `nome=valor`. O sistema tem só
  os tipos que cita, sempre com o primeiro. Um tipo de um sistema só entra na lista de cima e no campo dele.
- **Escolha:** `screen` (o id) em `games/<id>.toml`, depois em `systems/<id>.toml`. Sem escolha, nada é mandado. Com
  ela, a opção vai em `lume_core_options` só naquela abertura, sem gravar no cartão. Um id desconhecido é ignorado.
  Como o sistema não tem `pads`, a chave é só desta opção (`Effective::screen_option`).

## Sistema oferecido por console

Um console só mostra o sistema que tem pelo menos um emulador na arquitetura dele
(`lume_tool.catalog.offered()`; no `lume-core`, `Catalog::retain_offered()`, aplicado ao catálogo do
`lume-index` e do `lume-ui`, depois dos arquivos do cartão). Sem emulador, o sistema não é indexado
e não aparece no launcher, nem com jogos na pasta, e não tem lista do RetroArch. A pasta
`roms/<id>/` é criada no boot mesmo assim, porque o cartão é o mesmo nos dois consoles, e o
`LEIA-ME.txt` diz em qual console o sistema ainda não aparece. Um `systems.d` do cartão que dê a
esse sistema um emulador próprio faz o console mostrá-lo.

Hoje só o `saturn` usa isso.

## Contrato de pastas da partição `ROMS`

```
roms/<id>/      jogos de cada sistema (inclui love/ e ports/, sem core do RetroArch)
bios/           BIOS (nomes em systems.json)
saves/<id>/     saves internos dos jogos (o RetroArch cria por sistema)
states/<id>/    save states
screenshots/
system/         configuração persistente (apagar = restaurar a fábrica)
LEIA-ME.txt
```

As pastas são recriadas a cada boot se faltarem, sem apagar nada.
