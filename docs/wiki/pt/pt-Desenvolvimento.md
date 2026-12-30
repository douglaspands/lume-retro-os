# Desenvolvimento

Esta parte é para quem quer gerar a imagem, mudar o sistema ou testar nos consoles. A documentação completa (em português) está no repositório: `README.md`, `docs/BUILD.md`, `docs/LAUNCHER.md`, `docs/LOGS.md`, `docs/LUME-LINK.md`, `docs/SERVICOS.md` e as changes em `openspec/`.

> **Feito por IA, com supervisão humana.** O Lume Retro OS foi criado por inteligência artificial (Claude, da Anthropic), sob a supervisão do desenvolvedor Douglas Panhota. O código, os patches, os testes e esta documentação foram escritos pelo Claude; cada mudança foi pedida, decidida, revisada e provada nos consoles pelo desenvolvedor, com um plano em `openspec/` para cada uma.

## Gerar a imagem

Requisitos: Linux com `podman` (sem root), o [`uv`](https://docs.astral.sh/uv/), o `qemu-user` registrado no binfmt para armv7 e aarch64, e cerca de 17 GB livres para o cache (`.cache/`). Tudo compila em containers.

```sh
uv sync                                   # cria o .venv com o comando lume
uv run lume doctor                        # confere o PC e diz como corrigir o que falta
uv run lume build console                 # o cartão único do GA36 e do R36S
uv run lume flash console /dev/sdX        # grava o cartão inteiro (pede confirmação)
```

- **Primeira vez:** cada console sobe pelo bootloader do fabricante, que não está no repositório. Copie o início do cartão original de cada um e aponte `LUME_GA36_FACTORY` e `LUME_R36S_FACTORY` para as cópias (detalhes no `README.md`).
- **Tudo de uma vez:** `uv run lume release --flash /dev/sdX --roms var/roms_default` confere o PC, gera e grava, com os jogos livres de exemplo.
- **Build por partes (fragmentos):** `uv run lume build lume-core` recompila só esse pacote (e o que depende dele) e arquiva um build sem imagem, pronto para `lume push`. `uv run lume build --console r36s kernel` refaz só o kernel de um console.
- **Um pacote:** `uv run lume pkg r36s retroarch` recompila um pacote de `aports/` para uma camada (`ga36`, `r36s`, `vm`).
- **Mandar ao console pelo cabo:** `uv run lume push` (ver [Atualizar pelo cabo do PC](pt-Atualizar-pelo-cabo-do-PC)); `lume push --hot lume-core` troca um fragmento na RAM, sem reiniciar.
- **A VM x86:** `uv run lume build vm`, `uv run lume vm` (janela; `--ssh` para os comandos `lume dev`) e `uv run lume test-vm` (teste de aceitação).
- **Experimentos:** `--experiment` arquiva um build sem mover o `latest`; `--variant NOME` gera um kernel de experimento.
- O build usa metade dos núcleos, com prioridade baixa, e pula as etapas cujas entradas não mudaram; `--clean` força todas e `--jobs N` muda o paralelismo.

## O que a imagem contém

Um cartão, duas camadas de hardware: cada console sobe o seu próprio sistema, e os dois usam a mesma partição de jogos `ROMS` (exFAT, legível em qualquer PC).

| Peça | O que é |
|---|---|
| Base | **Alpine Linux estável** (a raiz é somente leitura, em squashfs) |
| Kernel | Linux da linha `linux-lts` do Alpine estável, compilado pelo projeto, com patches numerados por console |
| Vídeo | Mesa do projeto: `lima` no GA36 (Allwinner A33), `panfrost` e Vulkan (PanVK) no R36S (Rockchip RK3326) |
| SDL | SDL3, com o `sdl2-compat` para os programas do SDL2 |
| Emuladores | RetroArch com cores libretro: **um emulador por sistema**, escolhido para rodar bem nos dois consoles (os arcades mantêm alternativas, e o Nintendo 64 tem dois); PPSSPP para o PSP; LÖVE |
| Ports | a base glibc do PortMaster, isolada do sistema |
| Bootloaders | os de fábrica de cada console, no começo do cartão |

### Os serviços e pacotes `lume-*`

| Pacote | O que faz |
|---|---|
| `lume-launcher` | o launcher: a interface (`lume-ui`, em Rust e SDL3), as listas de jogos e o supervisor que abre cada jogo (`lume-run`) e desenha o menu do Fn (`lume-menu`); e o `lume-ctl`, que mostra o estado dos serviços, segue os eventos e manda pedidos, só quando chamado |
| `lume-launcher-data` | traduções, temas e o modelo de tema |
| `lume-games` | o catálogo de jogos: os sistemas, os runners, as listas e o serviço do índice do launcher (`lume-index`) |
| `lume-core` | os scripts e as configurações centrais: logs, sessão, serviço do frontend |
| `lume-input` | os controles do console: um gamepad virtual, o Fn e os atalhos, o volume |
| `lume-audio` | o som: mixer, saída de fone, teste de áudio |
| `lume-power` | energia e memória: perfis, suspensão, swap em ZRAM, brilho |
| `lume-powerctl` | os clocks da CPU e da GPU conforme a carga e o gargalo do jogo |
| `lume-saves` | a persistência dos saves e das configurações, e os pedidos de manutenção do cartão (`lume-card`) |
| `lume-usb` | a porta OTG: arquivos (MTP), rede USB, o jogo com outro console (`lume-link`) |
| `lume-net` | Wi-Fi e Bluetooth (`lume-netd`, `lume-btd`) e o SSH pela Wi-Fi |
| `lume-retroarch-cfg` | as configurações do RetroArch: por console, de fábrica, e o autoconfig dos controles |
| `lume-bootsel` | o logo do boot com a barra e a escolha do device tree (DTB) no initramfs |
| `lume-initramfs-static` | as ferramentas do cartão no initramfs (partições, exFAT, verificação, expansão) |
| `lume-logd` | a coleta dos logs de diagnóstico |
| `lume-diag` | o autoteste, as informações do hardware e o resumo do hardware |
| `lume-glibc` | roda um port glibc do PortMaster no seu próprio espaço, isolado |
| `lume-cardid` | a identidade do cartão (para saber se ele trocou de console) |
| `lume-devmem` | lê ou escreve um registrador do hardware (diagnóstico) |

## Todos os comandos `lume`

Rode com `uv run lume <comando>` (ou `.venv/bin/lume`). Cada um tem `--help`.

### Build

| Comando | O que faz |
|---|---|
| `lume doctor` | confere o que um build precisa (podman, binfmt, uv, disco, áreas de boot de fábrica, git) e como corrigir |
| `lume build console\|vm` | gera a imagem; `--all` faz a vm, testa e depois o console; `--lang`, `--clean`, `--jobs`, `--experiment` |
| `lume build <fragmentos>` | recompila só esses pacotes e os que dependem deles, para o `lume push` (`--console` limita a um console) |
| `lume build kernel --console <c>` | só o kernel, os módulos e os DTBs de um console; `--variant NOME` para um kernel de experimento |
| `lume release` | `doctor`, `build console` e, com `--flash`, grava o cartão; `--roms` copia uma pasta de jogos |
| `lume pkg <camada> <nomes>` | compila pacotes de `aports/` para `ga36`, `r36s` ou `vm`; `--checksum` só atualiza os sha512 |
| `lume cores-lume` | gera os APKBUILD dos cores `_lume` (compilados com as flags da CPU) a partir dos do upstream |
| `lume build-glibc --arch armhf\|arm64` | gera a base glibc dos ports do PortMaster |
| `lume dtb-import` | converte device trees de fábrica do RK3326 para o kernel do projeto |
| `lume gpu corpus\|conformance\|shaderdb\|shaderdb-diff\|precompile` | trabalho no driver de vídeo: o corpus de shaders, a conformidade (dEQP, VK-CTS), as estatísticas do compilador, a pré-compilação |

### Instalar e atualizar

| Comando | O que faz |
|---|---|
| `lume flash console\|vm <disco>` | grava a imagem no cartão; `--full` (padrão) com a `ROMS`, `--update` só o sistema, preservando os jogos; `--build`, `--eject` |
| `lume push` | atualiza o console pelo cabo; `--build`, `--dry-run`, `--hot <fragmento>`, `--console`, `--own-only`, `--ga36-boot`, `--no-wait` |
| `lume eject <disco>` | grava o pendente, desmonta e desliga o cartão com segurança |
| `lume vm` | roda a imagem da vm no QEMU/KVM; `--headless`, `--gamepad`, `--share`, `--roms`, `--ssh` |
| `lume discs chd` | converte imagens de disco (ISO, CSO, CUE/BIN, GDI) para CHD com zstd, conferindo cada uma |
| `lume profile-check` | lista as funções que perderam o perfil gravado (PGO) num build, de um pacote ou de `--log ARQUIVO` |

### Ferramentas do console pelo cabo (`lume dev`)

Todos aceitam `--host` (o endereço do console; `127.0.0.1:PORTA` para a vm) e a maioria `--console ga36|r36s|vm` (recusa se o console no cabo for outro).

| Comando | O que faz |
|---|---|
| `lume dev wait` | espera o console responder pelo cabo |
| `lume dev sh <comando>` | roda um comando no console como root |
| `lume dev ctl <args>` | roda o `lume-ctl` do console: `status` (o estado de cada serviço, ou "not running"), `watch` (as mudanças e os eventos, na hora), `list` e `<serviço> <pedido>` (por exemplo `power reload`); detalhes em `docs/SERVICOS.md` |
| `lume dev shot [arquivo]` | salva um PNG da tela; `--compare`/`--update` comparam com a referência |
| `lume dev keys <sequência>` | aperta botões, por exemplo `a,down*3,fn+start` |
| `lume dev log` | mostra o log do boot atual |
| `lume dev check` | roda o autoteste do console |
| `lume dev replay record\|stop\|play` | grava e toca um replay do RetroArch |
| `lume dev record` / `lume dev play` | grava os botões apertados no console e os toca de novo, medindo o atraso |
| `lume dev run <roteiro>` | roda um roteiro de prova (`tests/device/scripts/`) |
| `lume dev roms push <pasta>` | copia os jogos de teste que faltam para o cartão, conferindo o SHA256 |
| `lume dev watch <fragmento>` | a cada arquivo salvo: build do fragmento e `push --hot` |

### Testes e medições

| Comando | O que faz |
|---|---|
| `lume test-vm` | teste de aceitação automático da vm (`--keep` guarda o disco) |
| `lume power report` | resume as métricas de energia do cartão por cenário e sistema (sem nomes de jogos) |
| `lume bench run\|report\|dynarec\|threads\|import` | os testes de desempenho nos consoles e os relatórios em `docs/benchmark/` |
| `uv run pytest` | os testes do PC (`tests/unit` e outros) |

### Jogo com outro console

| Comando | O que faz |
|---|---|
| `lume link-proxy --center <console>` | repassa uma partida entre consoles ligados aos cabos do PC; `--port`, `--delay`, `--loss`, `--cut-after` simulam falhas |
| `uv run python tests/device/link_match.py` | abre e confere uma partida nos dois consoles pelo PC |

### Limpeza

| Comando | O que faz |
|---|---|
| `lume clean` | lista (e com `--yes` apaga) as sobras de build: imagens antigas, árvores de kernel velhas, rascunhos de `cache/tmp` |

## Os serviços do console e os testes automáticos

### `lume-ctl`: ver e mexer nos serviços

O `lume-ctl` (pacote `lume-launcher`) mostra o estado dos serviços do console, segue os eventos e manda pedidos. **Nada o inicia e nada dele fica rodando:** cada chamada lê os arquivos de `/run/lume` e termina. Roda como root (por SSH, ou do PC com `lume dev ctl`). A saída é em inglês e nunca traz nome de jogo nem o conteúdo de um pedido.

| No console | O que faz |
|---|---|
| `lume-ctl status [<serviço>...]` | um bloco por serviço: o estado, ou `not running` (parado), ou `unavailable` (há estado, mas de uma versão que este build não lê) |
| `lume-ctl watch [<serviço>...]` | os blocos e, depois, cada mudança e cada evento novo do `events.log`, na hora; Ctrl-C termina |
| `lume-ctl list` | os serviços e os pedidos que cada um aceita |
| `lume-ctl <serviço>` | o bloco de um serviço e os pedidos dele |
| `lume-ctl <serviço> <pedido...>` | manda o pedido (por exemplo `power reload`) e diz onde ver o resultado |

- **Serviços:** `power`, `sleep`, `link`, `bt`, `net`, `card`, `clock`, `audio` e `progress`.
- **Códigos de saída:** `0` feito; `1` recusado ou serviço ocupado; `2` pedido que o serviço não aceita (nada é mandado); `3` serviço parado.
- **No PC:** `uv run lume dev ctl status`, `uv run lume dev ctl --console r36s watch power`, `uv run lume dev ctl power reload`. É o mesmo programa, com a saída e o código de saída dele.

### O contrato dos serviços

Cada serviço mora em `/run/lume/<serviço>/` e tem dois canais: o **`state`**, um arquivo de linhas `chave valor` com a versão na primeira linha (`version 1`), trocado inteiro, que só o serviço escreve; e o **`cmd`**, uma FIFO em que qualquer cliente escreve um pedido por linha, sem esperar resposta (o resultado aparece no `state` ou no `events.log`). Quem lê confere a versão e trata uma versão que não conhece como serviço indisponível; um `state` deixado por um serviço que morreu (o `pid` dele não existe mais) conta como "não roda". Os canais, quem escreve e quem lê cada um, os formatos e as versões estão no inventário de `docs/SERVICOS.md` (a seção 19 tem o contrato e a 21 o `lume-ctl`).

### Testes do jogo com outro console

- **No PC, sem aparelho:** `cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e` (uns 15 s; roda em todo merge). Dois consoles simulados no loopback, cada um com o `lume-link` e o `lume-run` reais e o launcher, o RetroArch, o menu e o serviço de energia falsos: convite, partida automática do GBA, cabo do GB, um cartucho só com e sem BIOS, modo desempenho, queda e versão diferente.
- **Nos consoles, sem ninguém nos controles:** `tests/device/link_suite.py`, com os dois consoles nos cabos do PC (a partida passa pelo `lume link-proxy`). Uma partida por sistema com modo de ligação no catálogo; antes de cada uma, os dois voltam à tela inicial, e saves e configurações são devolvidos no fim.

  ```sh
  uv run python tests/device/link_suite.py list --config <suite.toml>
  uv run python tests/device/link_suite.py run --config <suite.toml> [--only <sistema>]... [--report <arquivo>]
  uv run python tests/device/link_suite.py record --config <suite.toml> --system <sistema> --console r36s|ga36
  ```

  `list` mostra os sistemas com modo de ligação e se a configuração tem cada um. `run` faz as partidas e imprime a tabela de conferências (partida abre, conexão, dados nos dois sentidos, dessincronia, modo desempenho nos dois, velocidade, corte da ligação com cada jogo seguindo sozinho em velocidade normal), sem nome de jogo, e a guarda em `cache/tmp/link-suite/`; sai com 1 se algum sistema falhar. `record` grava, com uma pessoa no console, os botões até a sala de ligação dos jogos que só usam o cabo ali (GBA, GB/GBC e N64).
- **A configuração fica fora do git** (em `cache/` ou `var/`), porque diz quais jogos usar: um TOML com o centro, o tempo de partida e, por sistema e console, o texto do nome do jogo. Nada dela entra no repositório. Formato e conferências: `docs/LUME-LINK.md`.

## Drivers de vídeo: o mínimo para um console novo

Para levar o Lume a outro console, o driver de vídeo dele precisa ter pelo menos as mecânicas que já existem no GA36 e no R36S. A página [Drivers de vídeo](pt-Drivers-de-video) traz cada uma, com o que se mediu, como conferir num driver novo, o passo a passo e o que não deu certo.

## A pasta `tools/`

| Pasta | O que é |
|---|---|
| `tools/link-proxy` | o repasse de partidas pelo PC (`lume link-proxy`), um projeto independente |
| `tools/gba-link-harness` | banco de prova do cabo link do GBA no PC |
| `tools/n64-link-harness` | banco de prova do multijogador do N64 no PC |
| `tools/core-ab-harness` | compara dois builds de um core lado a lado |
| `tools/wiki-shots` | gera as imagens deste manual a partir do protótipo das telas |

## Como o projeto trabalha

- Cada mudança é uma change do OpenSpec (`openspec/changes/`), com proposta, design, specs e tarefas, e provas nos consoles anotadas em `docs/BRINGUP-*.md`.
- O upstream (kernel, U-Boot, aports, RetroArch) fica intocado e fixado; as mudanças são patches numerados.
- Sempre a versão estável: a base, o kernel, o Mesa, o SDL e o RetroArch seguem o Alpine estável.
- Pendências que pedem uma change própria ficam em `docs/PENDENCIAS.md`.
