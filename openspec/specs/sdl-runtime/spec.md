# sdl-runtime Specification

## Purpose

Define o SDL do sistema: todo app SDL do Lume roda sobre o SDL3, inclusive os ports glibc. Os apps escritos para o SDL2 continuam abrindo pelo `sdl2-compat`, com os quadros contados, os controles do Lume e o desempenho de antes. Os ports glibc rodam sempre pela base glibc nativa, que também passa ao SDL3.

## Requirements

### Requirement: SDL3 por baixo de todo app SDL
Na imagem dos consoles, a `libSDL2-2.0.so.0` MUST ser o `sdl2-compat` sobre o SDL3, e o SDL2 original MUST NOT estar na imagem. O SDL da base glibc MUST ser o mesmo par (SDL3 e `sdl2-compat`), nas mesmas versões da imagem, salvo se o A/B da base fizer voltar ao SDL2. As versões MUST ficar registradas no manifesto.

#### Scenario: Manifesto da imagem
- **WHEN** a imagem `console` é construída
- **THEN** o manifesto lista o `sdl3` e o `sdl2-compat` e não lista o `sdl2`

#### Scenario: Build que puxaria o SDL2 original
- **WHEN** um pacote da imagem depende de `libSDL2-2.0.so.0` e o resolvedor poderia escolher o `sdl2` original
- **THEN** o build instala o `sdl2-compat`, ou falha com a mensagem do pacote proibido, sem gerar a imagem

#### Scenario: Base glibc no SDL3
- **WHEN** a base glibc de um console é construída e o A/B dela não fez voltar ao SDL2
- **THEN** o manifesto da base traz o SDL3 e o `sdl2-compat` nas mesmas versões do manifesto da imagem

### Requirement: Apps SDL2 abrem sem mudança
Todo app SDL2 de terceiros que o sistema entrega MUST abrir e rodar sobre o SDL3 sem mudança no código dele: o LÖVE, o PPSSPP da imagem, o app do PortMaster e os ports glibc. O launcher MUST usar o SDL3 nativo.

#### Scenario: Apps musl da imagem
- **WHEN** o launcher, um jogo LÖVE, um jogo do PPSSPP e o app do PortMaster são abertos no GA36 e no R36S
- **THEN** cada um abre com a imagem certa, som e controle, como antes da troca

#### Scenario: Port com SDL2 próprio
- **WHEN** um port traz a própria `libSDL2` na pasta dele
- **THEN** o port usa a dele, sem passar pelo SDL3 do sistema, e isso fica documentado como limite

### Requirement: Quadros de app SDL contados pelo kernel
Cada quadro que um app SDL mostra na tela MUST entrar na contagem `drm-page-flips` do arquivo DRM do processo dele. É a mesma contagem lida pelo controlador por gargalo, pela barra de status e pelas ferramentas de medição.

#### Scenario: Jogo SDL rodando
- **WHEN** um jogo do PPSSPP ou um port SDL mostra quadros a um ritmo estável
- **THEN** o `drm-page-flips` do processo cresce no mesmo ritmo, dentro de 5%, e o controlador por gargalo vê os quadros

### Requirement: Controles e ajustes do Lume valem no SDL3
A persona do controle do `lume-input` MUST chegar aos apps SDL com o mesmo mapa de botões de antes. Os ajustes que o Lume passa por variável de ambiente (driver de vídeo e de render, banco de controles, eventos do controle em segundo plano, tratamento de sinais) MUST ter o mesmo efeito de antes.

#### Scenario: Botões num app SDL
- **WHEN** o usuário aperta A, B, X, Y, Select, Start e os direcionais num jogo do PPSSPP e num port glibc
- **THEN** cada botão faz a mesma ação de antes da troca, nos dois consoles

#### Scenario: Banco de controles do port
- **WHEN** um port lê o banco de controles indicado pela variável de ambiente do Lume
- **THEN** o controle do console é reconhecido como gamepad com o mapa do Lume

### Requirement: Imagem no SDL3 sem perda medida
A imagem musl no SDL3 MUST ser comparada com a imagem no SDL2, nos dois consoles, pelo tempo até o launcher aparecer, pela memória livre num jogo e pelo fps de um jogo de referência do PPSSPP. Empate ou ganho MUST manter o SDL3. Perda além da tolerância MUST fazer a imagem voltar ao SDL2, com o motivo registrado.

#### Scenario: Empate
- **WHEN** as medidas com o SDL3 ficam dentro da tolerância das do SDL2 nos dois consoles
- **THEN** o SDL3 fica na imagem, e a tabela das medidas fica registrada sem nome de jogo

#### Scenario: Perda medida
- **WHEN** uma das medidas com o SDL3 fica pior que a tolerância em um dos consoles
- **THEN** a imagem volta ao SDL2, e o motivo fica registrado com a medida

### Requirement: Ports glibc sempre pela base glibc nativa
Os ports e jogos glibc MUST rodar pela base glibc nativa em todos os consoles (decisão do usuário, 2026-12-17). O `gcompat` MUST NOT entrar na imagem nem no caminho dos ports. O desvio de teste do `gcompat` MUST sair do `lume-glibc`.

#### Scenario: Port glibc
- **WHEN** um port glibc é aberto, inclusive um que monta um runtime `.squashfs`
- **THEN** ele roda pela base glibc do slot `glibc`, e o Fn+Start o encerra como antes

#### Scenario: Arquivo do desvio de teste
- **WHEN** existe um `/run/lume/port-glibc-gcompat` de dono root
- **THEN** o `lume-glibc` o ignora e abre o port pela base, como sem o arquivo

### Requirement: Escada de SDL por app
Cada app SDL do sistema MUST ser avaliado primeiro no SDL3 nativo, quando o upstream dele tem versão SDL3 ou, no caso do launcher, pelo porte nosso. Só sem compatibilidade ele MUST ir para o `sdl2-compat`. Vale o primeiro degrau que abre e fica dentro da tolerância contra o melhor degrau medido.

#### Scenario: App com versão SDL3 no upstream
- **WHEN** a versão SDL3 do upstream de um app abre e fica dentro da tolerância contra a versão no `sdl2-compat`
- **THEN** aquele app fica no SDL3 nativo, e a tabela registra os dois degraus

### Requirement: Avaliação completa
O resultado da escada de SDL, por app, e o A/B da base glibc MUST ficar numa tabela completa por console, sem nome de jogo, com a causa de cada degrau que não abre.

#### Scenario: Degrau sem compatibilidade
- **WHEN** um degrau não abre, ou perde além da tolerância
- **THEN** o próximo degrau é medido, e a tabela registra a causa da falha

### Requirement: Base glibc passa ao SDL3 sem perda
Nos dois consoles, a base glibc com o SDL3 e o `sdl2-compat` MUST ser comparada com a base com o SDL2, nos mesmos ports e medidas. Empate ou ganho MUST manter o SDL3 na base. Perda além da tolerância MUST fazer a base voltar ao SDL2, com o motivo registrado.

#### Scenario: Base no SDL3 empata
- **WHEN** a base com o SDL3 abre os mesmos ports e as medidas ficam dentro da tolerância
- **THEN** a base daquele console fica no SDL3
