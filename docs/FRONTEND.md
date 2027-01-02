# Trocar de frontend

O Lume Retro OS sobe o frontend por um serviço de sessão genérico. O frontend padrão é o
**lume-launcher** (`FRONTEND="lume"`, guia em [LAUNCHER.md](LAUNCHER.md)). O RetroArch
continua instalado: ele é o provedor dos cores, aberto pelo launcher com cada jogo, e
também o **frontend de reserva** (`FRONTEND="retroarch"`, o menu do RetroArch no boot).
Outro frontend pode tomar o lugar dos dois sem mexer na distro nem no contrato de jogos.

## O que um frontend recebe

| Item | Onde |
|---|---|
| Jogos | `/storage/roms/<id>/` (os `id` estão no catálogo) |
| BIOS | `/storage/bios/` |
| Saves e save states | `/storage/saves/<id>/` e `/storage/states/<id>/` |
| Capturas | `/storage/screenshots/` |
| Catálogo de sistemas e cores | `/usr/share/lume/systems.json` ([CATALOG.md](CATALOG.md)) |
| Cores libretro | `/usr/lib/libretro/<core>_libretro.so` |
| Listas de jogos do RetroArch | `lume-playlists` (opcional) |
| Listas de jogos no formato do EmulationStation | `roms/<id>/gamelist.xml`, mantidas pelo `lume-index` ([LAUNCHER.md](LAUNCHER.md)) |
| Cgroup v2 delegado ao usuário `game` | `/sys/fs/cgroup/lume/` (o frontend roda em `lume/session/`) |

## Contrato da sessão

1. O frontend é um executável em `/usr/libexec/lume/frontends/<nome>`, instalado por
   um pacote apk.
2. `/etc/conf.d/frontend` escolhe qual roda: `FRONTEND="<nome>"`.
3. O `lume-session` roda esse executável no `tty1`, como o usuário `game` (grupos
   `video`, `input`, `audio`), sem login e sem X11/Wayland. `HOME=/home/game` e
   `XDG_RUNTIME_DIR=/run/user/1000`.
4. Com cgroup v2 (`rc_cgroup_mode="unified"`), a sessão cria `/sys/fs/cgroup/lume/`, passa o
   diretório ao `game` e põe o frontend em `lume/session/` antes do `exec`. Assim o frontend
   pode criar um cgroup por jogo dentro de `lume/` e encerrar o jogo inteiro (`cgroup.kill`).
   Sem cgroup v2, a sessão registra o fato e o motivo (`no cgroup v2 for the games (...)` no
   log do kernel) e o frontend roda como antes. Quem monta o v2 é o serviço `cgroups` do
   OpenRC, que precisa estar no runlevel `sysinit` junto com o `sysfs`: sem o `sysfs` na
   mesma lista, o `cgroups` roda antes de `/sys` existir, não monta nada e ainda assim fica
   `started`.
5. Código de saída:
   - **0**: o usuário escolheu desligar (no launcher, o item Desligar das Configurações; no
     RetroArch de reserva, o item "Desligar"). A sessão grava o pendente
     (`/usr/libexec/lume/persist flush`), salva o relógio (`lume-clock save`), deixa o cartão
     limpo (para o `lume-logd` e remonta `/storage` só leitura) e desliga o aparelho. O botão
     de energia segurado (SIGUSR1 do `lume-sleep`) encerra o frontend e segue o mesmo caminho.
   - **66**: o usuário escolheu reiniciar (no launcher, Reiniciar no menu do sistema). A
     sessão faz os mesmos passos do desligar e chama `reboot` no lugar do `poweroff`; o
     `events.log` registra `frontend OK <frontend> closed by user: rebooting`. Se o botão de
     energia foi segurado enquanto isso, ele vence e o aparelho desliga.
   - **outro valor**: falha. A sessão reinicia o frontend; na 3ª falha em 60 s, ela
     para e deixa na tela o erro e o caminho do log (`ROMS/logs/frontend/boot-<n>.log`;
     só sem partição de jogos, `BOOT/logs/frontend-error.log`).
   - O fim de um jogo aberto pelo launcher nunca chega à sessão: quem roda o jogo é o
     supervisor do launcher (`lume-run`), que reabre a interface.
6. A saída padrão e de erro vão para `/var/log/frontend.log`, copiado em lote para
   `ROMS/logs/frontend/boot-<n>.log` (ver [LOGS.md](LOGS.md)). A sessão registra em
   `ROMS/logs/events.log` cada início, saída e falha do frontend. O `events.pending` é
   gravável pelo `game`, para o frontend registrar os jogos: o arquivo tem modo 666 e a pasta
   (`/run/lume/logs`) tem o grupo `game` e o sticky bit, porque cada flush move o arquivo
   para o cartão e o `game` precisa poder criá-lo de novo.
7. Configurações do frontend que devem sobreviver ao reboot precisam ir para
   `/storage/system/<frontend>/` com escrita atômica (temporário + `fsync` + `rename`).
   Só `~/.config/retroarch` é persistido automaticamente pelo `lume-persist`; o
   lume-launcher grava em `/storage/system/lume/`.
8. Assets de fábrica dos cores (psp-n64-portmaster D3): um pacote de core instala em
   `/usr/share/lume/bios-seed/<pasta>/` os arquivos que o core procura em
   `<system_directory>/<pasta>` (hoje só o `PPSSPP/`: `flash0`, fontes, `lang`, `compat.ini`).
   O daemon do `lume-persist` (`persist watch`, em segundo plano, fora do caminho do boot)
   copia para `ROMS/bios/` só os arquivos que faltam, um a um com escrita atômica, sem nunca
   sobrescrever um arquivo do cartão; um arquivo apagado volta no boot seguinte. Sem nada
   faltando o custo é um `find` na pasta de fábrica e um `stat` por arquivo. Log:
   `bios: <n> factory files copied to /storage/bios`. No cartão 2 só o blueMSX precisa deles (`Machines/`): o script do
   RetroArch copia os que faltam quando abre um jogo com a BIOS de lá (`card2_bios`).

## lume-launcher (padrão)

`/usr/libexec/lume/frontends/lume` é uma linha: `exec /usr/bin/lume-run`. O `lume-run` roda a
interface (`lume-ui`) e, quando ela pede, o jogo, sempre como `game`:

| Saída do `lume-ui` | O que o `lume-run` faz |
|---|---|
| 0 (Desligar) | sai com 0: a sessão desliga |
| 64 | roda o jogo pedido em `$XDG_RUNTIME_DIR/lume/launch` e reabre a interface |
| 65 | abre o menu do RetroArch sem jogo e reabre a interface ao sair dele |
| 66 (Reiniciar) | sai com 66: a sessão reinicia o aparelho |
| outro | sai com 1: falha do frontend |

Contrato de sessão do `lume-run` (congelado): sai com **0** para desligar, **66** para
reiniciar e qualquer outro valor é falha. As constantes 64, 65 e 66 existem nos dois lados
(`lume-ui` e `lume-run`); `tests/unit/test_session_exit_codes.py` confere.

Durante o jogo, só o `lume-run` e o daemon de entrada (`lume-input`) ficam na memória.
**Fn+Start** encerra o jogo e volta ao launcher. Sair pelo menu do RetroArch também volta ao
launcher; com o launcher, o item do menu se chama "Sair", não "Desligar".

Atalhos do jogo (lume-hud-actions): o Fn nunca chega ao programa. O `lume-input` manda ao
`lume-run` o gesto (`fn_tap`, `fn_hold`, `fn_release`) ou a ação do acorde (`app_menu`,
`save_state`, `load_state`, `screenshot`, `hud`, `quit`), e o `lume-run` a executa pelo runner
(tabela em `docs/LAUNCHER.md`). Com o **Menu completo** ligado, o menu do RetroArch abre
por **Fn+B** ou pelo item do menu do Lume (toque no Fn); Start + Select é do jogo. Num controle externo com botão central (Xbox,
Home, PS), esse botão é o Fn daquele controle, com os mesmos gestos e atalhos (P-120; ver
`docs/LAUNCHER.md`, "Controle externo"). Como frontend de reserva (`FRONTEND="retroarch"`,
sem `lume-run`), o script do frontend devolve o Start + Select ao menu, o único caminho até ele
dentro de um jogo.

## RetroArch (reserva)

Com `FRONTEND="retroarch"`, o boot cai direto no menu do RetroArch, como antes do launcher. O
item "Desligar" do menu desliga o console (com confirmação). O mesmo script
(`frontends/retroarch`) é o runner `retroarch` do launcher: ele grava as chaves fixas antes de
cada execução e, quando o launcher pede, as chaves de uma execução só (aspecto,
suavização, slot).

**Caminhos com `:/` no `retroarch.cfg`:** para o RetroArch, `:` é a pasta do programa. Num teste que monta outro binário
por cima de `/usr/bin/retroarch` e o desmonta com o programa aberto (`umount -l`), essa pasta vira `/`, e ele gravava todo
caminho como `:/home/...`; na abertura seguinte nenhuma opção nem remapeamento era lido. Desde o patch 0046 ele não grava
mais assim, e um arquivo já estragado é lido certo e corrigido na próxima gravação (o `:/...` não leva a nada e o mesmo
caminho sem os dois-pontos existe). Teste no PC: `tests/retroarch/app_dir.py`.

Padrões de fábrica em cartões existentes (`game-experience-tuning`, D3): o RetroArch grava
todas as chaves no `retroarch.cfg` ao sair (e todas as opções do core no `.opt` dele), então
"acrescentar só o que falta" nunca traria um padrão novo. O script registra em
`ROMS/system/lume/factory-applied` cada chave do `factory/retroarch/retroarch.cfg` (a cada
início) e cada opção do `factory/retroarch/config/<corename>/<corename>.opt` (num jogo daquele
core), uma linha `<arquivo> <chave>=<valor>` por padrão (`retroarch.cfg` ou `opt:<corename>`;
gravação atômica, só quando há linha nova), e aplica **uma única vez**, por cima do valor do
cartão, a linha de fábrica que ainda não está no registro.

- **Primeira vez** (o registro não tem nenhuma linha daquele arquivo: cartão de antes do
  registro, ou `.opt` que o usuário já tinha): o cartão fica com todos os valores dele; cada
  linha de fábrica só é registrada, menos as listadas em `/usr/share/lume/factory/new-defaults`
  (uma `<arquivo> <chave>` por linha), que são aplicadas. Hoje a lista tem só o
  `input_player1..4_analog_dpad_mode` (D4). A lista fica fora de `factory/retroarch/` porque o
  `lume-persist` copia essa pasta para um cartão novo.
- **Depois**: o valor do cartão é do usuário e não muda mais; só volta o valor de fábrica de uma
  chave que sumiu do arquivo. Uma linha de fábrica que não está no registro (um valor que mudou
  ou uma chave nova numa imagem seguinte) é aplicada uma vez, sem precisar da lista. Exceção
  (2026-12-30): se a chave está na lista e o cartão tem um valor que nenhuma linha de fábrica deu,
  foi o jogador quem o escolheu; a linha nova só é registrada. Uma linha da lista pode trazer o valor
  antigo (`<arquivo> <chave>=<valor>`, 2027-01-01): é o que o core gravava sozinho, sem arquivo de
  fábrica, e então a escolha do jogador fica também num cartão de antes do registro.
- **Cartão novo** (arquivo nascido da cópia de fábrica): todos registrados como aplicados.

O `user_language` fica de fora: só entra quando falta, para o idioma do build nunca trocar o
escolhido; quem o acerta é a reconciliação com o idioma do launcher (ver Idioma). As chaves fixas entram depois, então uma chave da placa que também é
padrão de fábrica (`video_threaded`) fica sempre com o valor da placa. Sem cartão gravável,
nada é aplicado. Custo por início: uma leitura do registro num `awk` por par de arquivos, nada
gravado quando não há linha nova.

## Menu do RetroArch num jogo e Modo avançado

Num jogo aberto pelo launcher, o menu do RetroArch fica **escondido** (usuário, 2026-12-28): sem o Menu
completo ligado, o launcher não entrega a ação `app_menu` ao `lume-run`, e o Fn+B, o item do menu do Lume e
a linha da dica somem juntos. A exceção é o jogo aberto por uma lista de discos (`.m3u`), porque a troca de
disco só existe ali. O menu é o `rgui`, com as cores do Lume (`rgui-lume.cfg`).

Onde ele abre, fica **preso ao Menu rápido** (device-fixes 9.9): a `lume_menu_lock` do `retroarch-lume.cfg` (patch 0013 do RetroArch) faz o B na raiz do
Menu rápido voltar ao jogo e nunca deixa a tela principal aparecer, e as linhas `lock` do
`retroarch-core.keys` escondem, só durante o jogo, os itens da tela principal e as abas da barra
lateral (valores de uma execução só, devolvidos ao fim dela). Os avisos do próprio RetroArch
ficam desligados (device-fixes 9.8). O atualizador de cores fica sempre escondido (os cores dele
são para glibc).

O Modo avançado, que na tela é a linha **Menu completo** de Configurações → Games
(launcher-adjustments 8.2 e 8.4, P-101), é o
`advanced_mode = true` do `ROMS/system/lume/settings.toml`. O script do frontend o lê a cada
início (sem processo extra), então vale a partir do próximo jogo e sobrevive ao reboot. Ligado:

- o `retroarch-lume-advanced.cfg` entra depois das chaves fixas e das da placa:
  `lume_menu_lock = "false"` e os avisos do RetroArch ligados (controle encontrado, falha de
  autoconfiguração, cheats e patch aplicados, remap e override carregados, disco, captura de
  tela); o de save state continua desligado (o Lume mostra o seu, launcher-adjustments 12.3), e
  também avanço rápido, taxa de atualização e netplay;
- as linhas `lock` do `retroarch-core.keys` ficam de fora: a tela principal mostra os itens
  de novo (com os valores do usuário);
- o item **RetroArch** volta às Configurações do launcher (o menu do RetroArch sem jogo, saída 65
  do `lume-ui`).

Desligado (ou sem o arquivo), as chaves fixas trazem a trava e os avisos desligados de volta no
próximo início. O item de idioma do RetroArch fica escondido nos dois casos (ver Idioma).

## Idioma

**O idioma vem do Lume.** O idioma que manda é o do launcher, o `language` de
`ROMS/system/lume/settings.toml` (en, pt ou es), escolhido em Configurações → Idioma. O RetroArch
sempre segue: o `user_language` do `retroarch.cfg` do usuário (persistido em
`ROMS/system/retroarch/retroarch.cfg`) é regravado, com a mesma escrita atômica e uma linha no
log, quando não corresponde ao idioma do launcher (en → 0, es → 3, pt → 7):

- na troca em Configurações → Idioma;
- ao subir o launcher (`lume-ui`);
- antes de cada execução do RetroArch aberta pelo launcher (jogo ou menu, pelo `lume-run`).

Isso cobre o `retroarch.cfg` restaurado de fábrica (`user_language = "0"`), o cartão vindo de
outro console e uma troca feita fora do Lume. Aberto pelo launcher, o RetroArch nem mostra o item
de idioma (Configurações → Interface do usuário → Idioma): o script do frontend liga a
`lume_language_from_launcher` (patch 0021 do RetroArch), também no Modo avançado e nos padrões
do "Restaurar configuração padrão" (tarefa 9.1 (b)); se uma troca chegar por outro caminho, a
reconciliação a desfaz no jogo seguinte.
Já igual, nada é gravado. Sem `retroarch.cfg` ainda, nada é criado: o script do frontend faz o
arquivo a partir da cópia de fábrica. No RetroArch de reserva (sem o launcher) não há
reconciliação: o script desliga a `lume_language_from_launcher`, o item de idioma volta, e o
idioma escolhido no menu dele vale até o launcher voltar.

Sem `language` no `settings.toml` (cartão novo), o idioma do launcher é o do build: o `--lang`
(`lume build <alvo> --lang pt_BR`; sem ele, inglês) fica no `user_language` da configuração de
fábrica do usuário, não no `retroarch-lume.cfg`, e chega a cartões novos (sem
`ROMS/system/retroarch/`) por essa cópia; o launcher lê o mesmo valor (7 e 8 → pt, 3 → es, os
outros → en). O idioma escolhido no launcher nunca é sobrescrito,
nem por um build com outro idioma.

As mensagens do sistema para o usuário (como a tela de falha do frontend) seguem o idioma do
launcher, da mesma fonte e com o mesmo padrão (`ui_lang` em `lib.sh`, que lê o
`settings.toml` e não o `user_language`), com texto em inglês, português e espanhol. Os logs
são sempre em inglês ([LOGS.md](LOGS.md)). Um frontend alternativo que tenha um idioma próprio
não muda as mensagens do sistema.

## Exemplo

```sh
# /usr/libexec/lume/frontends/meufrontend
#!/bin/sh
exec /usr/bin/meufrontend --roms /storage/roms --catalog /usr/share/lume/systems.json
```

```
# /etc/conf.d/frontend
FRONTEND="meufrontend"
```

Como o sistema é imutável, `/etc/conf.d/frontend` muda numa nova imagem (pacote do
frontend + `rootfs/overlay/etc/conf.d/frontend`), não no aparelho.

O self-test da VM verifica a troca: instala um frontend falso, aponta o
`/etc/conf.d/frontend` para ele e confere que ele sobe como `game` no lugar do
frontend padrão (`frontend-swap`).
