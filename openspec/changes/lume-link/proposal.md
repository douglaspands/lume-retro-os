# Proposal

## Why

Dois consoles com o Lume não conseguem jogar juntos: nada no sistema liga um ao outro, e os jogos portáteis de cabo link só funcionam sozinhos. O usuário pediu (2026-12-20) o jogo a dois pelo cabo USB-C, a começar pelo GBA, num componente próprio que sirva depois a qualquer sistema e a mais de dois consoles. A base já existe em partes: a porta OTG troca de papel, cada console tem um endereço de rede USB só dele e o RetroArch tem o modo de rede que os cores de cabo link usam.

## What Changes

- **Componente novo `lume-link`**: acha outro Lume na ponta do cabo, forma a sessão (um centro e os membros), combina o jogo e abre e encerra a partida nos consoles. O protocolo e os formatos aceitam mais de dois membros desde o início; esta change entrega e prova **dois**.
- **Ligação pelo cabo nos três pares**: R36S com GA36, R36S com R36S e GA36 com GA36. Como o GA36 não fornece 5 V, um GA36 no papel host usa uma fonte externa (hub alimentado). Um estudo tenta dispensar a fonte entre dois consoles, que têm bateria própria.
- **"Jogar com outro console"** no menu do jogo, só quando há um console ligado e o jogo tem um modo de ligação. O outro console recebe o convite e aceita ou recusa.
- **Opção USB** nas Configurações: liga e desliga o acesso de um PC pelo cabo (SSH, cópia de arquivos e MTP). Desligada, o cabo serve só para jogar entre consoles. Ligada de fábrica, como hoje.
- **GBA**: atualização do core `gpsp`, que hoje só simula o adaptador sem fio, para a versão que também simula o cabo dos jogos de troca e batalha; a versão nova só entra se não ficar mais lenta nos dois consoles. *(Revisado em 2026-12-21: o `gpsp` novo foi descartado; o cabo do GBA é o patch do `gpsp_lume` no commit fixado, tarefa 10.3.)*
- **GB e GBC**: o cabo link por rede do core `gambatte`, ligado e desligado pela partida.
- **Saves protegidos**: cópia do save de cada console antes da partida, porque uma troca cortada no meio pode estragar os dois.
- **Durante a partida**: o menu do Lume não pausa o jogo, carregar save state e avanço rápido ficam fora, e o console não suspende por falta de uso.
- **`lume link-proxy` no PC**, só para desenvolvimento: com os dois consoles ligados ao PC, repassa a conexão de um ao outro, com atraso e cortes simulados. Não vai na imagem.
- **Estudo do cabo link geral do GBA** (jogos que o core não cobre, como o jogo de corrida pedido pelo usuário): medir e escolher entre o cabo de verdade pelo USB e a emulação dos dois GBAs em cada console, ou concluir que não dá. A implementação fica para outra change.

**Fora desta change**, usando depois a mesma ligação: o netplay dos sistemas de dois controles (NES, SNES, Mega Drive, arcade), o ad hoc do PSP, PS1 e N64, a partida com três ou mais consoles e o Wi-Fi Direct (a outra parte do P-65).

## Capabilities

### New Capabilities

- `lume-link`: ligação entre consoles Lume e partida por cima dela: descoberta, papéis, pares de consoles e energia, convite, compatibilidade, proteção dos saves, queda do cabo e exposição da rede.

### Modified Capabilities

- `usb-otg`: o SSH, a cópia de arquivos e o MTP pelo cabo passam a depender da opção USB.
- `game-launcher`: o menu do jogo ganha "Jogar com outro console" quando a ligação e o jogo permitem, e as Configurações ganham o item USB.
- `game-actions`: o menu do Lume não pausa uma partida ligada, e carregar save state fica fora durante ela.

## Impact

- **Novo:** `aports/lume-link` e o programa dele no workspace `lume/` (Rust); a lista de modos de ligação por core no catálogo (`aports/lume-games`).
- **Kernel do GA36:** driver de rede USB do lado host (`cdc_ncm`), como módulo; talvez um patch do papel host sem 5 V, conforme o estudo. O R36S já tem o driver.
- **`aports/lume-usb`:** avisa o `lume-link` da troca de papel da porta e da rede, e obedece à opção USB. O `lume push` e o `lume dev` ganham uma mensagem clara para quando ela está desligada.
- **`lume-run`, `lume-ui`, `lume-core`:** abrir a partida, o menu do jogo, o convite e os textos em en, pt e es. Telas novas passam pelo protótipo e pela aprovação do usuário.
- **Cores:** `libretro-gpsp-lume` (commit novo, A/B nos dois consoles) e `libretro-gambatte-lume` (conferir o suporte a rede nos dois builds).
- **Boot:** nada novo no caminho do boot; o `lume-link` só roda com um console ligado.
- **Acessórios:** um adaptador OTG e um cabo USB-A para USB-C; para o par GA36 com GA36, um hub alimentado, se o estudo não o dispensar.
- **Testes:** há um console de cada modelo. Os pares iguais são provados por papel, e a prova com dois aparelhos iguais depende de o usuário consegui-los.
