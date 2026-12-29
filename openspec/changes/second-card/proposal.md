# Proposal

## Why

O GA36 e o R36S têm dois slots de cartão, mas o Lume só usa o primeiro: quem enche o cartão não tem como aumentar a
biblioteca, e não há como copiar, mover ou apagar jogos, saves e states no próprio console. Pedido do usuário
(2026-12-28, P-119): o segundo cartão só acrescenta, nunca remove nem muda, e um app do Lume cuida dos arquivos.

## What Changes

- **Cartão 2 somado ao cartão 1:** com o mesmo padrão de pastas (`roms/`, capas, `saves/`, `states/`), os jogos dele
  entram na mesma lista. As configurações do aparelho e os logs continuam só no cartão 1.
- **Configurações e mapeamentos dos jogos no cartão 2** (usuário, 2026-12-29): opções de cada jogo, opções dos cores e
  botões mapeados viajam com ele, junto das miniaturas.
- **BIOS também no cartão 2** (usuário, 2026-12-29, no lugar da decisão de 2026-11-22): o que falta em `bios/` do cartão 1
  pode vir do cartão 2, para um cartão levar a coleção inteira. O cartão 1 vale primeiro.
- **Cópia da coleção pelo PC:** o `lume dev roms push`, que já copia jogos, capas e BIOS com conferência, aceita o cartão 2.
- **Jogo repetido aparece duas vezes**, com o sufixo SD1 e SD2, cada um com o seu save e os seus states. Sem repetição,
  sem sufixo.
- **Cada jogo grava no seu cartão.** Sem o cartão 2, os jogos dele saem da lista e nada é apagado.
- **Pôr e tirar com o console ligado**, "Remover cartão 2 com segurança" e a proteção da suspensão nos dois cartões.
- **App novo no Dock** para copiar, mover e remover jogos, saves e states, nos dois sentidos e no mesmo cartão. Copiar e
  mover um jogo levam tudo; se o destino já o tem, entra uma cópia numerada ("Jogo X 2") e nada é substituído.
- **Listas de jogos protegidas:** o `gamelist.xml` ganha a versão anterior e volta dela quando está corrompido.
- **"Formatar cartão 2"** (pedido do usuário, 2026-12-29), em Configurações > Cartão: apaga tudo e deixa o cartão vazio,
  só para jogos, com o espaço todo. "Instalar no cartão 2", que põe o Lume nele, continua à parte. As duas pedem
  confirmação, são as únicas que formatam e funcionam com o cartão 2 em uso.

### Pendências que esta change puxa

| Pendência | O que entra aqui | O que continua nela |
|---|---|---|
| P-119 | tudo | nada |
| P-16 | o segundo slot | as outras placas e revisões |
| P-109 | cartão tirado, posto ou trocado, ligado ou suspenso, no slot 2 | o que faltar do cartão do sistema |
| P-111 | a versão anterior do `gamelist.xml`, a volta automática, e a recuperação das listas danificadas em 2026-11-19 | nada |
| P-64 | verificação do cartão 2 ao montar, só quando ele está sujo | o resto da saúde do cartão |
| P-47 | item 9.2: um save feito num console aparece no outro, provado com os dois cartões | 9.3, 9.4 e 6.8 |
| P-128 | item (c), no cartão 2: criar as pastas que faltam sem mudar o resto | a prova do primeiro uso (a) |

### Pendências que ganham, mas ficam fora

- **P-135** (imagem pequena com a `ROMS` dentro): o cartão do sistema pode ser pequeno, com a biblioteca no cartão 2.
- **P-156** (mapas, manual e anotações): o app já leva os arquivos que acompanham um jogo; a pasta dela entra nessa lista.
- **P-88** (jogos do PortMaster): os ports, que são grandes, passam a caber no cartão 2.

## Capabilities

### New Capabilities
- `second-card`: reconhecer o cartão do slot 2, somar a biblioteca dele à do cartão 1 e tirá-lo com segurança.
- `library-manager`: o app que copia, move e remove jogos, saves e states.

### Modified Capabilities
- `game-library`: saves e states no cartão do jogo; versão anterior do `gamelist.xml`.
- `game-launcher`: o Dock ganha o item do app.
- `card-maintenance`: "Formatar cartão 2", e "Instalar no cartão 2" com o cartão em uso.
- `system-sleep`: a proteção da suspensão vale para o cartão 2.
- `usb-otg`: o cartão 2 aparece para o PC.

## Impact

- **Código:** `lume-core` (raízes, saves, states), `lume-index`, `lume-ui`, `lume-run`, `aports/lume-saves`
  (`lume-card`, `card2`, `savesync`), `aports/lume-power` (`lume-sleep`), `aports/lume-cardid`, `aports/lume-usb`,
  `aports/lume-games` (`ppsspp-run`, `saturn-run`, `port-run`) e `aports/lume-core` (`session`).
- **Sem mudança** no kernel, no device tree e no initramfs: os dois consoles já veem o `mmcblk1`.
- **Documentação:** `docs/LAUNCHER.md`, `docs/SERVICOS.md`, `docs/LOGS.md`, `docs/lume-launcher/design-das-telas.md` e a wiki.
- **Boot:** nada novo antes da primeira tela.
