# Lume Retro OS

Sistema operacional livre e feito para jogar, para consoles portáteis retrô baratos da
família do **R36S**. É uma distro mínima baseada em **Alpine Linux** (estável), com launcher e
serviços próprios, escrita para que **um único cartão** sirva a vários aparelhos: hoje o
**R36S "V5"** (Rockchip RK3326, aarch64) e o **GA36** (Allwinner A33, armv7, um clone do R36S),
com outras variantes do R36S em teste. `lume` é o nome interno do orquestrador, dos pacotes e
dos serviços.

O Lume Retro OS nasceu por dois motivos: **universalidade** (um sistema para as muitas variantes
de hardware do R36S e de seus clones, com o mesmo cartão iniciando em todas) e **um sistema
realmente otimizado para jogos**, em que qualquer criança consiga jogar. Foi criado por IA
(Claude, da Anthropic) sob a supervisão do desenvolvedor do projeto.

## Princípios

- **Estável, leve e fixado.** A base é sempre o Alpine estável (hoje 3.25, nunca `edge`), e o
  kernel Linux estável (hoje 7.3.9) acompanha o `linux-lts` do Alpine. Mesa, SDL, RetroArch e os
  demais programas fixados também ficam numa versão estável. O upstream (kernel, U-Boot, aports,
  RetroArch) fica **intocado e fixado por versão e sha256**: toda mudança entra como patch
  numerado. Trocar de versão só vale com medição nos consoles.
- **A experiência primeiro.** Nada entra se piorar o jogo no portátil. A imagem é medida no
  aparelho, não só no PC, e uma opção gráfica nunca vale só pelo fps: a imagem também é conferida.
- **Bateria primeiro, desempenho onde precisa.** O clock é o mais baixo que mantém uma boa
  experiência; o *game governor* escolhe o perfil de energia por jogo, e o modo desempenho e o
  overclock (clocks de fábrica) ficam desligados por padrão.
- **Boot rápido.** O tempo de boot é prioridade: nada novo entra no caminho do boot se puder
  rodar sob demanda.
- **O console escolhe o emulador, o jogador escolhe o jogo.** Um emulador por sistema, o que
  roda melhor nos dois consoles (o arcade mantém alternativas, porque algumas placas só abrem em
  certos cores). Um core com patch ou flags de CPU do Lume leva o sufixo `_lume`.
- **O RetroArch é só cola.** As funções ficam no sistema (launcher, serviços e `lume-menu`); o
  RetroArch só roda o core.
- **Autocontido e livre.** O build não depende de nenhum outro projeto de console (veja
  [Agradecimentos](#agradecimentos)), e nenhuma ROM, BIOS ou jogo comercial faz parte do
  repositório.
- **Idiomas.** Código, scripts e logs são em inglês; a interface do usuário vem em en, pt e es; a
  documentação (`docs/` e este arquivo) é em português.

## Consoles e imagens

O build gera duas imagens:

- **`console`**: um único cartão que inicia no GA36 e no R36S, sem regravar. Os dois consoles
  usam a mesma `ROMS` (jogos, saves e configuração), e cada um sobe o próprio sistema (camada de
  hardware);
- **`vm`**: a VM de teste (QEMU/KVM, x86_64), fora do ciclo normal de build: só é gerada
  quando pedida. Não tem bateria nem escala de clock e serve para testar a interface e os
  serviços sem o aparelho.

| Camada | Imagem | Aparelho | SoC | Estado |
|---|---|---|---|---|
| `ga36` | `console` | GA36-MB V1.2 (clone do R36S) | Allwinner A33, armv7 | validado no aparelho ([guia](docs/BRINGUP-GA36.md)) |
| `r36s` | `console` | R36S "V5" | Rockchip RK3326, aarch64 | validado no aparelho ([guia](docs/BRINGUP-R36S.md)) |
| `vm` | `vm` | VM de teste | x86_64 | só quando pedida |

O sistema sobe direto no **lume-launcher** (Dock de consoles, grade de jogos com capas e menu de
cada jogo), sem login, com a raiz somente leitura (`SYSTEM` em squashfs) e uma partição de
jogos `ROMS` em exFAT, criada pelo `lume flash` (ou no primeiro boot, se faltar) e legível em
qualquer PC. O RetroArch continua instalado como provedor dos cores e como frontend de reserva
([docs/FRONTEND.md](docs/FRONTEND.md)). Para outros clones do R36S (RK3326), a `BOOT` traz
cerca de 170 device trees convertidos, com a escolha do hardware feita no boot (veja
[Escolha do device tree](#escolha-do-device-tree)).

## Sistemas e emuladores

O catálogo (`/usr/share/lume/systems.json`, fonte em
`aports/lume-games/files/usr/share/lume/systems.json`, descrito em
[docs/CATALOG.md](docs/CATALOG.md)) é a fonte única dos sistemas. Cada sistema leva um emulador
só, o padrão da imagem:

| Sistemas | Emulador (core libretro, ou app) |
|---|---|
| NES | `fceumm_lume` |
| Super Nintendo | `snes9x2005_plus_lume` |
| Master System, Game Gear, SG-1000, Mega Drive, Sega CD | `genesis_plus_gx_lume` |
| Sega 32X | `picodrive_lume` |
| Game Boy, Game Boy Color | `gambatte_lume` |
| Game Boy Advance | `gpsp_lume` |
| TurboGrafx-16 e TurboGrafx-CD | `mednafen_pce_fast` |
| Atari 2600 | `stella_lume` |
| Arcade, CPS-1, CPS-2, Neo Geo | `fbalpha2012_lume` (alternativas: `mame2003_plus`, `fbneo` e os builds com PGO) |
| CPS-3 | `fbneo` |
| PlayStation | `pcsx_rearmed_lume` |
| Nintendo 64 | `parallel_n64_lume` |
| PSP | PPSSPP standalone (Vulkan no R36S) |
| Doom | `prboom_lto_lume` |
| LÖVE e Ports | runners próprios (`love`, ports do PortMaster com a base glibc isolada) |

Os cores `_lume` são os builds do projeto com flags de CPU por console (e, em alguns,
patches), medidos contra o build original; os que não ganharam ficam como aport fora da imagem.
O console escolhe o core; o jogador só escolhe o jogo, e uma escolha antiga de core que saiu da
imagem cai no core padrão.

## Arquitetura em resumo

```
 PC                                   console (GA36 ou R36S)
 ──────────────────────               ───────────────────────────────────────────────
 uv run lume build / flash / push --> BOOT (FAT32): kernel, DTBs, SYSTEM (squashfs, slots)
 uv run lume dev, bench, gpu ...      initramfs próprio: monta ROMS, escolhe o device tree
                                      OpenRC + serviços lume-* (energia, USB, rede, áudio...)
                                      lume-session --> lume-ui (launcher, Rust + SDL3)
                                                         lume-run abre o jogo (RetroArch + core)
                                                         lume-menu: barra, atalhos Fn, fotos
```

- **Launcher e serviços em Rust** (workspace `lume/`): `lume-ui` (launcher, SDL3), `lume-run`
  (supervisor e abertura de jogos), `lume-menu` (barra de status, menu do Fn e fotos, por cima do
  jogo), `lume-index` (listas de jogos e capas), `lume-link` (jogar com outro console),
  `lume-ctl` (estado e pedidos de todos os serviços) e `lume-core` (a biblioteca comum).
- **Serviços de sistema** em shell e C (`aports/lume-*`): energia e *game governor*
  (`lume-power`, `lume-powerctl`), diagnóstico (`lume-logd`), entrada (`lume-input`, um gamepad
  virtual com os atalhos do Fn), USB (`lume-usb`: MTP, rede e SSH pelo cabo), rede e Bluetooth
  (`lume-net`), áudio, saves, cartão e relógio.
- **Canais padronizados.** Os componentes conversam por `/run/lume/<serviço>/{state,cmd}`, sem
  barramento central nem processo novo sempre ligado; o inventário está em
  [docs/SERVICOS.md](docs/SERVICOS.md) e o `lume-ctl status` mostra o estado de todos.
- **Orquestrador no PC** (`src/lume_tool/`, comando `lume`): build em containers, imagem,
  gravação do cartão, atualização pelo cabo (`push`), testes no aparelho (`dev`), benchmark,
  trabalho de GPU, geração dos cores `_lume` e a VM.

## Jogar com outro console

Dois consoles Lume jogam juntos por um **cabo USB-C para USB-C** (o mesmo procedimento para
quem joga, nos três pares: R36S com GA36, R36S com R36S e GA36 com GA36): pelo menu do jogo
("Jogar com outro console") ou, com o jogo aberto, pelo menu do Fn. Por baixo há dois jeitos de
ligar:

- **Cabo link** dos portáteis (Game Boy, Game Boy Color e Game Boy Advance): cada console roda o
  seu jogo e o seu save, como no cabo de antigamente; no Game Boy Advance, o outro console pode
  até entrar sem o jogo (modo de um cartucho só, com a BIOS no cartão).
- **Controles** dos demais sistemas de dois controles (NES, SNES, Master System, Mega Drive,
  PC Engine, Atari 2600 e arcade, pelo netplay do RetroArch, e Nintendo 64, pelo *lockstep* do
  core): o segundo console mostra o jogo do primeiro, com o jogador 2. No arcade, o core
  `fbalpha2012_lume` leva um patch que deixa o estado igual em 32 e 64 bits, o que permite a
  partida entre o GA36 e o R36S.
- As partidas de **Sega CD, Sega 32X e PlayStation estão pausadas** por ora: o console do
  centro fica abaixo da velocidade cheia.
- O PC pode fazer de proxy no desenvolvimento (`uv run lume link-proxy`). O acesso do PC pelo
  cabo (SSH e MTP) pode ser desligado em Configurações > USB, e o cabo fica só para jogar.

O projeto ainda está **provando** a ligação nos aparelhos; detalhes em
[docs/LUME-LINK.md](docs/LUME-LINK.md) e no manual em `docs/wiki/`.

## Requisitos

- Linux com `podman` (rootless) e [`uv`](https://docs.astral.sh/uv/); Python 3.14 via `uv`;
- para a imagem `console`, `qemu-user` registrado no binfmt para armv7 e aarch64 (os pacotes
  das duas camadas são compilados sob emulação);
- espaço em disco: cerca de 17 GB para o cache em `.cache/` e mais os artefatos em `out/`
  (veja abaixo).

Tudo roda em containers: kernel e U-Boot em cross (Debian), pacotes e rootfs em Alpine.

**Ambiente Python (`.venv/`).** O orquestrador e os testes rodam no venv do repositório,
criado e mantido pelo `uv` a partir do `pyproject.toml` (fora do git pelo `.gitignore`):

```sh
uv sync                 # cria o .venv (Python 3.14) e instala o lume e o pytest
uv run lume --help     # ou .venv/bin/lume
uv run pytest           # testes unitários (tests/unit)
```

Nada usa o Python global da máquina.

**Cache do build (`.cache/`).** Fica na raiz do projeto, ignorado pelo git, e guarda o que
o build baixa e compila entre uma execução e outra: fontes e árvores de build do kernel e do
U-Boot (`src/`, `kbuild/`, `ubuild/`), `ccache/`, `distfiles/`, as chaves de assinatura do
abuild (`abuild/`), as áreas de boot de fábrica (`vendor/`), a imagem descomprimida do
`flash` (`flash/`) e o disco da VM (`vm/`). Cerca de 17 GB com as camadas compiladas;
`uv run lume clean` remove o que um build refaz sozinho.

- No Btrfs, o build cria o `.cache/` como No-COW (`chattr +C`), o que evita a fragmentação
  das árvores de build e do disco da VM. Em ext4, xfs e outros, ele avisa numa linha e segue.
- Para guardar o cache em outro lugar, exporte `LUME_CACHE=/outro/lugar`.
- Uma git worktree (por exemplo, `out/worktrees/<nome>`) usa o `.cache/` do repositório
  principal, sem recompilar o kernel.
- Exclua o `.cache/` (e o `out/`) do file watcher da IDE: são milhões de arquivos.
- **`git clean -fdx` apaga o `.cache/` inteiro**, incluindo as chaves do abuild. Tudo volta
  com um build, mas as chaves novas exigem recompilar os pacotes de `out/repo`. Prefira
  `git clean -fd` (sem `-x`) ou `uv run lume clean`.

**Bootloaders dos aparelhos.** Cada console sobe pelo bootloader do próprio fabricante, que
é binário fechado e não está no repositório:

- GA36: boot0 e U-Boot da Allwinner, nos primeiros 128 MiB do cartão original;
- R36S: `idbloader`, `uboot.img` e `trust.img` da Rockchip, nos primeiros 16 MiB do cartão
  original.

**Imagem pronta × compilar do zero.** O repositório e o build não distribuem esses binários.
A **imagem pronta** publicada nas releases, porém, os inclui (a área de boot, os primeiros
128 MiB do cartão), copiados de firmwares de fábrica distribuídos publicamente. Eles são da
Rockchip e da Allwinner e não fazem parte da GPL do Lume (ver [Licença](#licença)). Quem
prefere não os receber de ninguém compila a imagem e extrai a área de boot do próprio cartão,
como abaixo.

Na primeira vez, faça uma cópia do cartão que veio com cada aparelho e aponte as variáveis
para elas. O build extrai as áreas de boot para o cache (`.cache/vendor/`), confere
o SHA256 e, daí em diante, não precisa mais das variáveis. A cópia do R36S pode ser a
imagem inteira do cartão, crua ou comprimida (`.img.zst`):

```sh
sudo dd if=/dev/sdX of=ga36-boot-area.img bs=1M count=128   # cartão original do GA36
sudo dd if=/dev/sdY of=r36s-card.img bs=1M count=16          # cartão original do R36S
LUME_GA36_FACTORY=ga36-boot-area.img LUME_R36S_FACTORY=r36s-card.img uv run lume build console
```

Só os cartões de fábrica medidos são aceitos (o SHA256 de outro cartão é recusado com uma
mensagem que explica o motivo).

## Gerar tudo do zero

Do clone ao cartão gravado, só com a CLI:

1. **Requisitos** (veja [Requisitos](#requisitos)): `podman` rootless, `qemu-user-static` com
   o binfmt de armv7 e aarch64 e [`uv`](https://docs.astral.sh/uv/). Cerca de 17 GB livres
   para o cache.
2. **Ambiente Python:** `uv sync` na raiz do clone.
3. **Áreas de boot de fábrica, só na primeira vez:** copie os cartões originais do GA36 e do
   R36S e aponte `LUME_GA36_FACTORY` e `LUME_R36S_FACTORY` para as cópias, como em
   [Bootloaders dos aparelhos](#requisitos). O build as extrai para `.cache/vendor/` e, daí
   em diante, não precisa mais das variáveis.
4. **Conferir o PC:** `uv run lume doctor` confere o que o build precisa e diz a correção
   exata de cada item. Cada linha é `OK`, `WARN` ou `FAIL`; só um `FAIL` impede o build
   (código de saída 1).
5. **Gerar e gravar:**

   ```sh
   LUME_GA36_FACTORY=ga36-boot-area.img LUME_R36S_FACTORY=r36s-card.img \
     uv run lume release --flash /dev/sdX --roms var/roms_default   # primeira vez
   uv run lume release --flash /dev/sdX --roms var/roms_default     # depois
   uv run lume release                                              # só o build, sem cartão
   ```

   O `release` roda o `doctor` (e para se algo der `FAIL`), faz o mesmo build do
   `lume build console` e, com `--flash`, grava o cartão inteiro como o
   `lume flash console /dev/sdX --full` (com a mesma confirmação). Com `--roms`, copia a
   pasta de jogos para a `ROMS` do cartão recém-gravado, sem sobrescrever nada. No fim, mostra
   o id do build, se o cartão foi gravado e o tempo.
6. **Primeiro boot:** ponha o cartão no console e ligue. O GA36 e o R36S usam o mesmo cartão
   (um de cada vez); o primeiro boot só confere a `ROMS` que o `flash` já criou. Para mais
   sobre o cartão, veja [Gravar o cartão](#gravar-o-cartão) e [O cartão](#o-cartão).

| Argumento | O que faz |
|---|---|
| `--lang CODE` | idioma de fábrica do menu: `en` (padrão), `pt_BR`, `pt_PT`, `es`, `fr`, `de`, `it` |
| `--clean` | roda todas as etapas do build, mesmo as de entradas inalteradas |
| `--jobs N` | tarefas em paralelo (padrão: `LUME_JOBS`, senão metade dos núcleos) |
| `--flash /dev/sdX` | depois do build, grava o cartão inteiro (`flash console --full`); o disco precisa ser removível |
| `--yes` | com `--flash`: não pede a confirmação do nome do dispositivo |
| `--roms PASTA` | com `--flash`: copia a pasta de jogos (por exemplo `var/roms_default`, com `roms/<sistema>/` e `bios/`) para a `ROMS` do cartão; recusado sem `--flash` |

Variáveis: `LUME_GA36_FACTORY` e `LUME_R36S_FACTORY` (primeira vez), `LUME_CACHE` (cache
em outro disco), `LUME_JOBS`. Para só atualizar um cartão já gravado sem apagar os jogos,
use `uv run lume flash console /dev/sdX --update`.

## Uso rápido

```sh
uv run lume build console         # gera o cartão único do GA36 e do R36S (as duas camadas, uma depois da outra)
uv run lume build console --lang pt_BR   # idioma de fábrica do menu (padrão: en)
uv run lume push                  # envia o build mais recente ao console pelo cabo USB (OTG)

# builds parciais, para `lume push` (só o que mudou), de um console só:
uv run lume build --console r36s retroarch   # um pacote de aports/ (e o que depende dele)
uv run lume build --console ga36 kernel      # só o kernel, os módulos e os DTBs

uv run lume pkg r36s retroarch    # recompila um pacote de aports/ para uma camada (ga36, r36s, vm)

# a VM de teste, fora do ciclo normal: só quando pedida
uv run lume build vm              # gera a imagem da VM
uv run lume vm                    # roda a VM em janela (--headless: serial no terminal)
uv run lume test-vm               # teste de aceitação completo da VM
uv run lume build --all           # vm, test-vm e depois console (só liberada se a vm passar)
```

**Velocidade do build.** O build usa metade dos núcleos por padrão, sob `nice 19` e
`ionice` ocioso, e diz isso na primeira linha (`jobs: N (M cores), priority: ...`). Mude com
`--jobs N` ou `LUME_JOBS=N` (a opção vence a variável). Um build sem mudança leva ~1 min 25 s
(eram 12 min 04 s), porque as etapas cujas entradas não mudaram (DTBs, initramfs, módulos,
rootfs, SYSTEM) são puladas; `--clean` força todas. No fim, o `build summary:` mostra o tempo
de cada etapa, o total e as temperaturas. Detalhes em `docs/BUILD.md`.

```sh
uv run lume build console --jobs 4   # menos tarefas, PC mais frio
uv run lume build console --clean    # roda todas as etapas
```

Idiomas aceitos em `--lang`: `en` (padrão), `pt_BR`, `pt_PT`, `es`, `fr`, `de`, `it`.
O usuário pode trocar o idioma no próprio console, e a escolha é guardada no cartão.

## Versões das imagens

Cada build recebe um timestamp (`AAAAMMDD-HHMMSS`) e é guardado em
`out/images/<imagem>/<timestamp>/`:

```
out/images/console/20261109-214233/
  console-20261109-214233.img.zst  imagem do cartão (zstd)
  manifest-ga36.txt                pacotes e versões de cada sistema
  manifest-r36s.txt                (na vm, um manifest.txt só)
  build.json                       commit, idioma, Alpine, tamanhos, cada camada (kernel,
                                   patches, tamanho do SYSTEM) e os bootloaders de fábrica
  SHA256SUMS
out/images/console/latest -> 20261109-214233
```

O mesmo timestamp está em `BOOT/VERSION` (no PC) e em `/etc/os-release` (`BUILD_ID`) dos dois
sistemas.

## Gravar o cartão

Rode num terminal (a escrita usa `sudo`, que pede a senha):

```sh
uv run lume flash console /dev/sdX --full     # cartão todo (o padrão): imagem + ROMS no resto
uv run lume flash console /dev/sdX            # o mesmo que --full
uv run lume flash console /dev/sdX --update   # atualização: preserva jogos, saves e configurações
uv run lume flash console /dev/sdX --build 20261109-214233   # um build específico
uv run lume eject /dev/sdX                    # ejetar com segurança (sync, desmonta e desliga)
```

- O comando só aceita discos removíveis, desmonta as partições, pede para digitar o nome
  do dispositivo como confirmação e, no fim, lê de volta e confere o SHA256.
- A gravação completa cria também a `ROMS` (exFAT) com todo o espaço que sobra do cartão,
  as pastas padrão (`roms/<sistema>` de cada sistema do catálogo, `bios`, `saves`, `states`,
  `screenshots`, `system`) e a configuração de fábrica do RetroArch, no idioma do build.
  Dá para copiar os jogos logo depois, antes do primeiro boot. No fim, o `fsck.exfat -n`
  confere a partição criada.
- `--update` grava só a área de boot e a partição `BOOT`; a tabela de partições e a `ROMS`
  não são tocadas. Ele recusa cartões com outro layout (por exemplo, um cartão da `vm` ou
  um com o layout antigo, em que a `BOOT` começava em 16 MiB) e pede a gravação completa.
- **Cartão do GA36 gravado antes da imagem `console`:** a `BOOT` dele tem 1 GiB e a da
  `console` tem 2 GiB, então o `--update` recusa e pede a gravação completa, que apaga a
  `ROMS`. Copie `roms/`, `bios/`, `saves/` e `states/` para o PC antes, grave com
  `flash console /dev/sdX` e devolva os arquivos. As atualizações seguintes podem usar
  `--update`.
- O cartão precisa ter pelo menos 4 GB (a `BOOT` ocupa 2 GiB depois dos 128 MiB iniciais).
- Para descobrir o dispositivo: `lsblk -o NAME,SIZE,TRAN,RM,MODEL,LABEL`.
- Rode o `lume flash` como seu usuário, **sem** `sudo` na frente: ele chama o `sudo` só
  para gravar e ler o cartão. Com `sudo` na frente, os arquivos de cache ficam com o root.

## Pelo cabo USB

Ligue o console ao PC pela porta **OTG** (não a de carga), sem adaptador. O console aparece
como "Lume GA36" ou "Lume R36S" e oferece duas coisas:

- **Arquivos (MTP):** a `ROMS` (jogos, BIOS, saves, `logs/`, `system/`) aparece no
  gerenciador de arquivos do PC, com o sistema rodando. A `BOOT` não aparece.
- **Rede USB e root:** cada console tem a sua rede no cabo, um /30 de `10.55.0.0/16` tirado
  do número de série dele, e vários consoles podem ficar no PC ao mesmo tempo. O PC recebe o
  `.2` por DHCP, sem rota nem DNS (a internet do PC não muda), e o console fica no `.1`
  (`ip -br addr | grep 10.55` mostra o `.2`; ex.: PC `10.55.8.214`, console `10.55.8.213`).
  O root entra **sem senha**:

  ```sh
  ssh -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null root@<endereço do console>
  ```

  As duas opções evitam o aviso de chave trocada, porque o console gera uma chave de host
  nova a cada boot. Comandos do dia a dia (bateria, logs, reiniciar o USB, copiar arquivos
  sem MTP) e o que fazer quando o MTP não monta: "Guia rápido pelo cabo" em
  `docs/BRINGUP-GA36.md`. O SSH só escuta na rede do cabo: só quem tem o console e um cabo chega
  a ele, e essa pessoa já pode tirar o cartão.

Com `usb_ssh = false` em `ROMS/system/lume/settings.toml`, os dois acessos saem e o cabo fica só
para ligar um console ao outro (`docs/LUME-LINK.md`).

### Atualizar pelo cabo USB (`lume push`)

Com o console ligado no PC pela porta OTG:

```sh
uv run lume push                          # o build mais recente (out/images/console/latest)
uv run lume push --build 20261114-100000  # um build específico
```

Um build feito com `lume build ... --experiment` não move o `latest`: só vai ao console pelo
`--build <id>`, e um `lume push` comum volta ao `latest` (ver `docs/BUILD.md`).

1. Lê o console: build atual, placa, bateria, espaço livre e espaço perdido na `BOOT`.
2. Separa os arquivos da `BOOT` do build que diferem dos do console.
3. Envia esses arquivos para `/storage/.lume-push/` (na `ROMS`) e confere o SHA256 **no
   próprio console**. Se algum arquivo diferir, a `BOOT` não é tocada.
4. Apaga os `*.old` e `*.new` deixados pelo `push` anterior e troca os arquivos na `BOOT`
   um a um (`.new` e depois renomeia), com o `VERSION` por último. O `SYSTEM` e o `modules`
   do console que está rodando continuam abertos pelo sistema: o antigo é renomeado para
   `<arquivo>.old` em vez de apagado, e fica na `BOOT` até o `push` seguinte. No GA36, grava
   também a imagem de boot do painel 1 no setor 172032, só se ela mudou, e confere lendo
   de volta.
5. Remonta a `BOOT` só leitura, apaga a pasta temporária e reinicia o console.

- Os módulos do kernel de cada console ficam fora do `SYSTEM`, em `ga36/modules` e
  `r36s/modules` na `BOOT`, e o build é reprodutível. Uma mudança só de kernel manda o
  kernel e a imagem de módulos de cada console (`ga36/zImage`, `ga36/modules`, `r36s/Image`,
  `r36s/modules`), a imagem de boot do painel 1 no GA36 e o `VERSION`, sem nenhum `SYSTEM`.
  O `SYSTEM` só volta a ser enviado quando muda um pacote ou o overlay.
- O comando recusa sem espaço livre na `ROMS` ou na `BOOT`. Com a bateria abaixo de 20% ele só avisa
  e segue: deixe o console no carregador até ele reiniciar.
- Um `push` interrompido deixa o `VERSION` antigo, e o próximo `push` reenvia tudo. Se a
  energia cair bem no meio da troca do `SYSTEM` (ou do `modules`), o console sobe com o
  `<arquivo>.old`, o build anterior, e registra uma linha `ERROR` no log de boot. Se o
  console não iniciar, `lume flash --update` pelo leitor continua sendo a recuperação.
- **Clusters perdidos:** quando o espaço usado da `BOOT` passa em mais de 32 MB o que os
  arquivos ocupam, o `push` avisa (`warning: BOOT has <N> MiB in lost clusters`) e segue.
  Isso sobra de cartões atualizados por versões antigas do `push`, que vazavam ~290 MB por
  troca do `SYSTEM`, ou de um corte de energia. Para recuperar, com o cartão no leitor do
  PC: `sudo fsck.vfat -a /dev/sdX1` (a `BOOT` é a partição 1) e apague os `FSCK*.REC` que
  ele cria na raiz da `BOOT`; ou regrave com `lume flash --update`.
- Os arquivos do MTP e o `push` usam o mesmo cabo: dá para ler `logs/` pelo gerenciador de
  arquivos do PC antes e depois.

## O cartão

| Região | Conteúdo |
|---|---|
| início do cartão | bootloaders. Na `console`: os 128 MiB com as cadeias de fábrica dos dois consoles (boot0 do GA36 encolhido para 24 KiB, `idbloader`, `uboot.img` e `trust.img` do R36S, U-Boot do GA36) e o nosso kernel do GA36 no setor 172032. Na `vm`: SYSLINUX nos primeiros 16 MiB |
| `BOOT` (FAT32, 2 GiB na `console`, 1 GiB na `vm`) | `VERSION`. Na `console`, só o que os consoles leem: `boot.ini`, `logo.bmp` e os dois DTBs do RG351 (lidos pelo U-Boot do R36S), `dtbs/a33/` e `dtbs/rk3326/` (os DTBs de cada SoC), `ga36/` (`SYSTEM` e kernel) e `r36s/` (`SYSTEM` e kernel). Na `vm`: `SYSTEM`, kernel, initramfs e `extlinux/` |
| `ROMS` (exFAT, resto do cartão) | `roms/<sistema>/`, `bios/`, `saves/`, `states/`, `system/` (configurações), `logs/`, `LEIA-ME.txt`: a mesma nos dois consoles |

- Os jogos vão em `ROMS/roms/<sistema>/` pelo PC; as listas são geradas no boot.
- **Restaurar a configuração de fábrica:** apagar a pasta `ROMS/system/`.
- **Logs** (sempre em inglês): `ROMS/logs/`. Formato em [docs/LOGS.md](docs/LOGS.md).
- **GA36, painel:** há duas variantes de tela; a imagem usa a 1 (a do firmware de fábrica).
  Para a 2, escreva `ga36-panel2` em `BOOT/dtbs/force` (ver "Escolha do device tree"
  abaixo). A imagem de boot de cada painel também fica na pasta do build
  (`out/images/console/<build>/ga36-android-boot-panel{1,2}.img`), para gravar à mão no
  setor 172032 se preciso (ver `docs/BRINGUP-GA36.md`).
- **Trocar de console:** basta passar o cartão de um aparelho para o outro. Os saves
  (`.srm`) passam entre eles; os *save states* podem não passar, porque o GA36 é armv7 e o
  R36S é aarch64.
- **Leitor de cartão:** o leitor USB `14cd:125d` ("Mass Storage Device") corrompe o cartão em
  gravações pequenas: grava o próprio comando USB (assinatura `USBC`) no lugar dos dados,
  como no primeiro setor da `ROMS` ou no FSINFO da `BOOT`. O `lume flash` avisa quando
  identifica esse leitor, e o boot registra a causa quando acha a `ROMS` com essa
  assinatura. Use outro leitor; um cartão afetado se recupera com `fsck.exfat` ou
  gravando de novo com `--full`.

### Escolha do device tree

O device tree (DTB) diz ao kernel como é o hardware do aparelho: painel, botões, som,
bateria. A `BOOT` traz os de cada SoC em `dtbs/a33/` (GA36: `ga36-panel1`, o padrão, e
`ga36-panel2`) e `dtbs/rk3326/` (R36S: `r36s-v5`, o padrão, mais os convertidos de
`vendor/`, ver abaixo). O bootloader de fábrica sempre inicia com o padrão; logo no começo
do boot o sistema confere se ele serve e, se outro foi escolhido, troca: no R36S o kernel
reinicia com o outro DTB (kexec, poucos segundos a mais), no GA36 a imagem de boot é
regravada com ele e o console reinicia uma vez.

**Sozinho (o normal):** nada a fazer. O sistema lê o ID que o painel responde e:

- usa o DTB cuja regra bate com esse ID (o R36S V5 é reconhecido assim);
- usa o que já aprendeu antes para esse ID;
- se o painel respondeu ao DTB em uso, fica com ele e o aprende;
- se o painel não respondeu (tela preta), testa os outros DTBs do SoC, um por boot, e
  aprende o primeiro com que o painel responde.

**Pelo PC, `BOOT/dtbs/force`:** um arquivo de texto com o nome de um DTB (o `lume,id`,
igual ao nome do arquivo de um convertido, sem `.dtb`), por exemplo `ga36-panel2`. Use
quando a tela fica preta e você sabe qual é a placa, ou para testar um convertido. Ele vale
enquanto o arquivo existir; apague-o para voltar à escolha automática. Um nome inválido é
ignorado e registrado no log.

**Pela lista:** ligue segurando **Vol-**. A tela mostra os DTBs do SoC, os convertidos e
"Automatic", com as marcas `(auto)` (o que seria escolhido sozinho), `(ok)` (já confirmado
neste aparelho) e `(forced)`. Cima/baixo (ou Vol+/Vol-) move, A escolhe; no R36S,
esquerda/L1 e direita/R1 pulam uma página. A escolha fica guardada e vale nos boots
seguintes; "Automatic" apaga a escolha guardada. Sem nenhuma tecla em 60 s, o boot segue
com a escolha automática. (As teclas ainda são provisórias: falta conferir quais o
bootloader de fábrica de cada console usa ao ligar.)

**Confirmação na tela:** no primeiro boot com um DTB que ainda não foi confirmado naquele
aparelho, a tela pergunta "If you can read this, press A to keep it." com uma contagem de
15 s. A mantém o DTB e o aprende para o painel; sem resposta (tela preta ou ninguém na
frente), o console volta sozinho ao DTB anterior e descarta esse naquele aparelho. Se o
kernel novo travar antes da pergunta, desligue e ligue o console: o boot seguinte descarta
esse DTB e volta ao último que funcionou (o reinício sozinho pelo watchdog ainda está em
prova).

**Guardado por aparelho:** a escolha e os descartados ficam em
`ROMS/system/etc/dtb-<soc>-<serial>.conf`, um arquivo por aparelho (pelo número de série do
SoC ou, no R36S, pelo que o U-Boot de fábrica grava no device tree), de modo que o cartão levado a outro console do mesmo modelo não leva a escolha do
primeiro. O aprendido por ID do painel fica em `ROMS/system/etc/dtb-<soc>-learned.conf`.
Para recomeçar do zero, apague esses arquivos pelo PC; para usar de novo um DTB descartado
com o `force`, tire o nome dele da linha `bad=` do arquivo do aparelho.

**No log:** `ROMS/logs/boot/boot-<n>.log`, linhas `lume-bootsel:`; a linha
`selected <id> (reason: ...)` diz qual DTB foi usado e por quê (`default`, `rule`,
`learned`, `auto`, `search`, `manual`, `forced`, `fallback`, `reverted`). No
`ROMS/logs/events.log`, `boot OK device tree selected …`. Detalhes em
[docs/LOGS.md](docs/LOGS.md).

### Clones do R36S: device trees convertidos

Além do R36S V5, a `BOOT` traz em `dtbs/rk3326/vendor/` cerca de 170 device trees de
clones e parentes do R36S (RK3326), convertidos dos DTBs do dArkOSRE e do arkos4clone para
o nosso kernel (`board/r36s/dts-vendor/`, gerados por `lume dtb-import`; a origem de cada
um e os recusados, com o motivo, ficam no `SOURCES.tsv`). Num boot normal eles não são
lidos, e a busca sozinha (tela preta) não os testa: seriam um reinício por placa. Para usar
um:

- **pela lista:** ligar segurando Vol-, rolar até o nome (esquerda/L1 e direita/R1 pulam uma
  página) e confirmar com A;
- **pelo PC:** escrever o nome (o do arquivo, sem `.dtb`) em `BOOT/dtbs/force`.

No primeiro boot com um DTB novo a tela pergunta se ele serve: A em 15 s mantém; sem
resposta (tela preta), o console volta sozinho ao anterior e descarta esse DTB naquele
aparelho. Confirmado, ele é lembrado para o painel do aparelho e escolhido sozinho nos boots
seguintes. São **compatíveis por conversão, sem garantia**: só o R36S V5 foi provado; os
analógicos de outras placas seguem a semântica do ROCKNIX, sem medição, e podem precisar
de remapeamento no RetroArch. O volume do alto-falante é sempre o seguro do R36S V5.
**A alimentação vem da origem:** as tensões dos reguladores do PMIC (RK817) e qual
regulador alimenta cada banco de pinos do SoC são copiadas do DTB de origem, como aquele
sistema já roda naquela placa; um regulador que a origem não declara fica com a tensão que
o bootloader deixou, e nenhum regulador que o R36S V5 mantém ligado é desligado. Para a
família "EE", essa alimentação foi conferida com o device tree do ROCKNIX para essas
placas. No aparelho, só o DTB de fábrica do R36S V5 convertido foi provado até aqui.

**Fora do alcance:** aparelhos com eMMC (o RK3326 inicia pelo eMMC antes do cartão, P-43);
as placas A33/A23 da família do GA36 sem DTB de fábrica (P-16); aparelhos de outro SoC
(RK3128, MediaTek MT6572, HCSEMI E3100: GB350, R36SX, R36HD e parecidos); e as famílias que
o conversor ainda recusa (DTBs de fábrica "EE" com `play_joystick`, RG351 com joypad HID,
PMIC RK809 e outras, P-75).

### Converter os DTBs (o do seu aparelho ou as coleções)

A conversão é automática e roda no PC: `lume dtb-import` lê os DTBs (do kernel 4.4 ou
5.10 da Rockchip, como os do ArkOS, dArkOS e dos cartões de fábrica), gera um device tree
nosso por placa em `board/r36s/dts-vendor/` e anota cada arquivo lido no
`board/r36s/dts-vendor/SOURCES.tsv`: `converted` (com o nome da placa), `refused` (com o
motivo) ou `same` (igual a outro já convertido). O DTB original não é alterado.

**1. Baixar as coleções** (uma vez; ficam em `.cache/upstream/`, fora do git). O comando
exige as três, para que a pasta gerada seja a mesma em qualquer máquina:

```sh
git clone https://github.com/southoz/dArkOSRE-R36.git .cache/upstream/dArkOSRE-R36
git -C .cache/upstream/dArkOSRE-R36 checkout 3f372c85aa53a26b265c3dc0c2661ec0fae5faf0
git clone https://github.com/lcdyk0517/arkos4clone.git .cache/upstream/arkos4clone
git -C .cache/upstream/arkos4clone checkout c570364df5baf417edb7eed6be01bf0bc48a7755
git clone https://github.com/Vi-K36/EE-Clones-DTB.git .cache/upstream/EE-Clones-DTB
git -C .cache/upstream/EE-Clones-DTB checkout 73fb2cf539fde87c32c35304c90e594cf3039cd7
```

**2. (Opcional) O DTB de fábrica do seu aparelho.** Copie da partição `BOOT` do cartão
original o `.dtb` do kernel (por exemplo `rk3326-r35s-linux.dtb`,
`rk3326-evb-lp3-v12-linux.dtb` ou `rf3536k3ka.dtb`; não os `rg351*-uboot.dtb`) para uma
pasta, e passe-a com um nome curto. A cópia do cartão do R36S em `out/r36s-factory/` entra
sozinha quando existe.

**3. Converter:**

```sh
uv run lume dtb-import                      # as coleções (e out/r36s-factory, se houver)
uv run lume dtb-import meu=~/meu-console    # as coleções mais a pasta do seu aparelho
```

Cada execução refaz a pasta inteira a partir das fontes que recebeu, então o DTB do seu
aparelho aparece como mudança local no git e some se o comando rodar de novo sem ele. O
comando mostra quantos foram `converted`, `refused` e `same`. Procure o seu arquivo no
`SOURCES.tsv`: a segunda coluna é o nome da placa convertida (por exemplo `meu-r35s`); se
foi recusado, a última coluna diz o motivo.

**4. Gerar e gravar o cartão** com os DTBs novos: `uv run lume build console` (o build
compila cada DTS e o confere no `dt-validate`; um erro para o build) e depois
`uv run lume flash console <dispositivo> --update` ou `uv run lume push`.

**5. No console:** escreva o nome da placa em `BOOT/dtbs/force` (ou escolha-a na lista com
Vol- segurado ao ligar) e confirme com A quando a tela perguntar. Sem resposta em 15 s, o
console volta sozinho ao DTB anterior.

Ao mudar o conversor (`src/lume_tool/vendor_dtb.py`), rode `uv run lume dtb-import` de novo e
inclua no commit a pasta `board/r36s/dts-vendor/` regenerada; o teste
`tests/unit/test_vendor_dtb.py` acusa quando ela ficou desatualizada.

## Documentação

Uso e manual:

- [docs/wiki/](docs/wiki/Home.md): manual do usuário em português, inglês e espanhol (primeiros
  passos e botões, menu do jogo, menu do Fn, jogar com outro console, Configurações,
  atualização pelo cabo) e o [changelog](docs/wiki/Changelog.md)
- [docs/LAUNCHER.md](docs/LAUNCHER.md): guia do lume-launcher (controles, Fn+Start, listas de
  jogos e como adicionar um emulador pelo cartão); o projeto e os protótipos da interface estão em
  [docs/lume-launcher/](docs/lume-launcher/README.md)
- [docs/LUME-LINK.md](docs/LUME-LINK.md): jogar com outro console (cabo, protocolo da sessão,
  modos por core, provas)

Aparelhos e sistema:

- [docs/BRINGUP-GA36.md](docs/BRINGUP-GA36.md): gravar, subir e conferir o GA36
- [docs/BRINGUP-R36S.md](docs/BRINGUP-R36S.md): cadeia de boot de fábrica, cartão único e conferência do R36S
- [docs/CATALOG.md](docs/CATALOG.md): catálogo de sistemas e cores
- [docs/FRONTEND.md](docs/FRONTEND.md): contrato da sessão, troca de frontend e idioma
- [docs/SERVICOS.md](docs/SERVICOS.md): inventário dos canais entre os componentes e o `lume-ctl`
- [docs/LOGS.md](docs/LOGS.md): logs de diagnóstico
- [docs/BUILD.md](docs/BUILD.md): proteção de calor do build no PC
- [docs/VM.md](docs/VM.md): VM, atalhos de teclado e leitura do teste de aceitação

Medições e planejamento:

- [docs/tuning/](docs/tuning/README.md), [docs/benchmark/](docs/benchmark/README.md) e
  [docs/gpu/](docs/gpu/): ajuste dos cores por console, benchmark e trabalho de GPU
- [docs/PENDENCIAS.md](docs/PENDENCIAS.md): o que falta e exige uma change própria, por tema
- [docs/referencia/](docs/referencia/): medições do GA36 no projeto anterior
- `openspec/`: as changes (proposta, design, specs e tarefas), as specs principais em
  `openspec/specs/` e as changes concluídas em `openspec/changes/archive/`

## Estrutura

```
board/<camada>/   DTS, extlinux.conf, configs do kernel e do U-Boot, serial, pacotes de hardware
kernel/patches/   patches do kernel (bindings, painéis, GPU e drivers dos consoles)
kernel/variants/  kernels de experimento (`lume build kernel --variant`)
aports/           pacotes Alpine locais (RetroArch, cores `_lume`, Mesa, serviços lume-*); mudanças em *.patch
lume/             workspace Rust: lume-ui, lume-run, lume-menu, lume-index, lume-link, lume-ctl, lume-core
rootfs/           lista de pacotes, overlay e configuração do sistema
initramfs/        init próprio (partição de jogos, SYSTEM, overlay, escolha do device tree)
src/lume_tool/    orquestrador (build, imagem, versão, gravação, push, VM, benchmark, testes)
tests/            testes unitários, de integração, suítes em shell e provas no aparelho (tests/device)
tools/            bancos de teste do PC (cabo link, N64, proxy de partida, comparação de cores)
docs/             documentação e manual (docs/wiki)
openspec/         planejamento (proposta, design, specs e tarefas)
out/              artefatos do build: imagens, repositório de pacotes local (fora do git)
.cache/           cache do build: fontes, árvores de build, ccache, chaves do abuild (fora do git)
```

Upstream (kernel, U-Boot, aports, RetroArch) fica intocado e fixado por versão e sha256;
toda mudança entra como patch numerado.

## Estado do projeto

- **Entregue e provado nos dois consoles:** o cartão único para o GA36 e o R36S, o launcher
  próprio com a interface traduzida (en, pt, es), os menus do Fn por cima do jogo (barra de
  status, save states por slot, fotos), os perfis de energia e o *game governor*, a base Alpine
  3.25 com o kernel 7.3.9, o SDL3, o Mesa do projeto (Vulkan no R36S), PSP e Nintendo 64, a
  atualização pelo cabo USB (`lume push`), o acesso do PC pelo cabo (MTP e SSH), a escolha do
  device tree por aparelho e um emulador por sistema.
- **Em prova nos aparelhos:** jogar com outro console pelo cabo USB-C (`lume-link`), os canais
  padronizados entre serviços e o `lume-ctl` (`lume-integration`), os ajustes do launcher
  (`launcher-adjustments`) e o acompanhamento e a proteção de carga da bateria
  (`battery-tracking`). Partidas de Sega CD, Sega 32X e PlayStation estão pausadas.
- **Em aberto:** o que exige uma change própria está em [docs/PENDENCIAS.md](docs/PENDENCIAS.md),
  como acelerar mais o boot, o brilho alto do painel do GA36, outras variantes de hardware do R36S
  e a instalação de pacotes dentro do console.

## Agradecimentos

O Lume Retro OS é autocontido: o build não baixa nem depende de nada destes projetos. Eles
serviram de inspiração e de referência, e o que foi aproveitado está copiado no próprio
repositório, com o crédito no lugar:

- **[goodluckOS](https://github.com/CodeZombie/goodluckOS)** (GPL-2.0): os drivers do painel
  JD9366 e do controle serial do GA36 (`kernel/patches/0005` e `0006`) e a base do device
  tree (`board/ga36/dts/`) são port do trabalho dele.
- **Firmware de fábrica do GA36** (baseado no EmuELEC): medições, ajustes de áudio, bateria
  e cores registrados em `docs/referencia/ga36-emuelec/`, que guiaram decisões como o core
  de SNES e o volume.
- **[Imagem custom para o clone do R36S (r/R36SBrasil)](https://www.reddit.com/r/R36SBrasil/comments/1xr9zfp/lan%C3%A7amento_imagem_custom_para_clone_do_r36s_placa/)**:
  tópico da comunidade usado como referência para configurar o GA36.
- **[dArkOSRE-R36](https://github.com/southoz/dArkOSRE-R36)**: os dados do hardware do R36S
  (Apêndice A do design da change `alpine-retroarch-distro`), base do device tree do R36S, e
  os DTBs das placas R36S, clones e "soysauce" convertidos em `board/r36s/dts-vendor/`.
- **[arkos4clone](https://github.com/lcdyk0517/arkos4clone)** (MIT, lcdyk) e
  **[EE-Clones-DTB](https://github.com/Vi-K36/EE-Clones-DTB)** (DTBs de fábrica reunidos pela
  comunidade): os
  DTBs dos clones convertidos em `board/r36s/dts-vendor/`; de cada um saem só os parâmetros
  de hardware (pinos, timings, sequência do painel), e cada DTS cita a origem e o SHA-256.
- **[ROCKNIX](https://github.com/ROCKNIX/distribution)**: o driver `panel-generic-dsi`
  (GPL-2.0, Danil Zagoskin; port em `kernel/patches/0033`), a lógica de conversão do
  `rocknix_dtbo.py` (`stolen/overlay_server`, MIT) portada para `src/lume_tool/vendor_dtb.py`, e
  o mapeamento dos analógicos do `rocknix-singleadc-joypad` (GPL-2.0).
- **Cartão de fábrica do R36S** (um ArkOS para o "R36S V5"): a cadeia de boot do aparelho
  (`idbloader` e `trust.img` da Rockchip e o U-Boot da linha Hardkernel, que lê o
  `boot.ini`) e o device tree de fábrica, de onde vieram a sequência do painel e os valores
  do PMIC. A cadeia é binário fechado e **não está no repositório**: o build a extrai da cópia
  do cartão do próprio aparelho (`LUME_R36S_FACTORY`). A imagem pronta das releases a inclui
  (ver [Licença](#licença)).
- **Device trees mainline do Odroid Go2/Go3 (Hardkernel) e do GameForce Chi** (Chris
  Morgan): a estrutura do `board/r36s/dts/rk3326-r36s-v5.dts` (mesmo RK3326, analógicos
  sobre `io-channel-mux` e painel ST7703) segue a deles.
- **[Alpine Linux](https://alpinelinux.org/)**, **[RetroArch e libretro](https://www.retroarch.com/)**
  e o **Linux mainline**: a base de tudo; os pacotes locais de `aports/` partem dos APKBUILDs do
  Alpine, e as mudanças no RetroArch e nos cores ficam em patches numerados.
- **FB Alpha 2012** (Final Burn Alpha v0.2.97.29, de Dave e da equipe do FB Alpha): o core
  completo `fbalpha2012` (`libretro/fbalpha2012`) é o core padrão do Arcade, do CPS-1, do
  CPS-2 e do Neo Geo, no build do Lume `fbalpha2012_lume` (com o patch do estado do QSound,
  que deixa o estado igual em 32 e 64 bits e permite a partida entre dois consoles).
- **MAME 2003-Plus** (da equipe do MAME e do mame2003-plus do libretro): o core
  `mame2003_plus` é a alternativa da pasta de arcade, oferecido também como
  `mame2003_plus_pgo_lume`, o mesmo fonte compilado pelo Lume com otimização guiada por perfil.
- **Os demais emuladores e bibliotecas da imagem**, cada um com a licença do seu projeto: os
  cores libretro do catálogo (FCEUmm, Snes9x 2005 Plus, Genesis Plus GX, PicoDrive, Gambatte,
  gpSP, Mednafen PCE Fast, Stella, PCSX ReARMed, ParaLLEl N64, PrBoom e o FBNeo; a DSP-4 do
  SNES é a do Snes9x atual, de Dreamer Nom, John Weidman, Kris Bleakley, Nach e z80 gaiden), o
  **PPSSPP** (PSP), o **LÖVE**, o **PortMaster** (os ports) e as bibliotecas **Mesa** e
  **SDL**. Os builds `_lume` e os patches ficam em `aports/`, com o `APKBUILD` de cada um.

## Licença

O Lume Retro OS é distribuído sob a **GNU General Public License, versão 2** (somente a
versão 2, `GPL-2.0-only`); o texto está em [LICENSE](LICENSE).

- Os drivers do painel JD9366 e do controle do GA36 (`kernel/patches/`) são port do
  goodluckOS (GPL-2.0), e os patches do kernel seguem a GPL-2.0, como o próprio Linux.
- Cada pacote em `aports/` mantém a licença do upstream (o `APKBUILD` declara a de cada
  um); os patches desses pacotes seguem a licença do projeto que modificam.
- Os cores **FB Alpha 2012** (`aports/libretro-fbalpha2012*`: o core completo na imagem; os
  recortes por placa ficam só como aport) têm licença própria, **não
  comercial**: o FB Alpha proíbe a venda e o pedido de doações. Por isso o Lume Retro OS é
  distribuído de graça e **sem doações**, e o texto da licença vai junto com o binário, em
  `/usr/share/licenses/libretro-fbalpha2012*/license.txt`. Quem redistribuir a imagem
  herda a restrição.
- O core **MAME 2003-Plus** (`aports/libretro-mame2003-plus`, alternativa de arcade na imagem;
  o `aports/libretro-mame2000` fica só como aport) segue a licença clássica do MAME, também
  **não comercial** (proíbe a venda; o código-fonte precisa estar disponível); o texto vai em
  `/usr/share/licenses/libretro-mame2003-plus/`.
- Os bootloaders dos fabricantes (boot0 e U-Boot da Allwinner no GA36; `idbloader`,
  `uboot.img` e `trust.img` da Rockchip no R36S) são binários fechados e **não estão sob a
  GPL do Lume**. O repositório e o build não os distribuem: o build os extrai do cartão
  original do próprio aparelho (`LUME_GA36_FACTORY` e `LUME_R36S_FACTORY`). A **imagem pronta**
  das releases, porém, inclui essa área de boot (os primeiros 128 MiB do cartão), copiada de
  firmwares de fábrica distribuídos publicamente. Ela continua sob os direitos da Rockchip e da
  Allwinner, sem licença do Lume, e fica fora da GPL-2.0 do restante da imagem. Quem não quiser
  receber esses binários pode compilar a imagem do zero.
- Nenhuma ROM, BIOS ou jogo comercial faz parte do repositório; as ROMs de teste da VM
  são geradas pelo build.
