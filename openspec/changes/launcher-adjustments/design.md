# Design

## Context

Motivação em `proposal.md`; requisitos nos deltas `specs/game-launcher` e
`specs/frontend-session`.

Estado atual que o desenho reaproveita:

- **Eventos do Fn**: a change `lume-hud-actions` (D13) faz o `lume-input` decidir os gestos e
  mandar `fn_tap`, `fn_hold <tabela>` e `fn_release` a todos os clientes de
  `/run/lume/input.sock`. Com o launcher na tela, o `lume-ui` recebe e ignora esses eventos;
  esta change passa a usá-los. **Pré-requisito:** a `lume-hud-actions` mesclada.
- **Socket no `lume-ui`**: `lume/lume-ui/src/input.rs:293-340` já mantém uma thread que lê o
  socket (`volume`, `brightness`) e manda eventos ao laço principal (`Ev::Volume`,
  `Ev::Brightness`, `main.rs:120`).
- **Folhas**: `draw_sheet` (`app.rs:1961`) desenha as folhas do protótipo (menu do jogo, opções
  do console, Desligar com Cancelar primeiro). Um só campo `overlay: Option<Overlay>`
  (`app.rs:156`) guarda a folha aberta: `Menu`, `Slots`, `Keyboard`, `Confirm`.
- **Desligar hoje**: `SetRow::Power` na lista das Configurações (`app.rs:1067`, `1318`) abre
  `Overlay::Confirm`; confirmado, o `lume-ui` sai com 0 (`main.rs:214`, `_exit` por causa do
  P-71), o `lume-run` sai com 0 (`lume-run/src/main.rs:5`), e o `session`
  (`aports/lume-core/files/usr/libexec/lume/session:139-145`) grava (`persist flush`, `sync`)
  e chama `poweroff`. Códigos 64 e 65 são do `lume-run` (abrir jogo, menu do RetroArch);
  qualquer outro código conta como falha no `session`.
- **Ícones do Dock**: `app.rs:1570` pinta o tile com `icon_bg`/`icon_fg` (ou `icon_sel_*` no
  foco); o conteúdo é o logo do cartão lido como máscara (`themes/<id>/icons/<sistema>.png`,
  `docs/lume-launcher/formato-de-tema.md:39-53`) ou a sigla.
- **Protótipo e régua**: toda tela nova entra primeiro no protótipo
  (`docs/lume-launcher/prototipo/`) e é medida a 640x480; as medidas viram as constantes e os
  testes de tela (`tests/ui.rs`).

## Goals / Non-Goals

**Goals:**
- O Fn com o mesmo significado dentro e fora do jogo: toque abre o menu de quem está na tela
  (Lume no jogo, sistema no launcher), segurar mostra os atalhos.
- Desligar e Reiniciar num só lugar, por um caminho do contrato de sessão que serve a qualquer
  frontend.
- Cores por console sem trazer logotipo de fabricante na imagem.

**Non-Goals:**
- Mudar os gestos do Fn ou o `lume-input` (são da `lume-hud-actions`).
- Um menu do sistema dentro do jogo (é o menu do Lume, da `lume-hud-actions`).
- Wi-Fi, Bluetooth, tema Lume novo, miniaturas e wallpaper (P-66, P-67, P-13, P-17).

## Decisions

> **2026-11-18 (decisão do usuário):** D1 a D4 passaram para a change `device-fixes` (D19 de
> lá), com o Suspender no menu do sistema e o RetroArch fora das Configurações. Ficam aqui só
> como histórico; esta change implementa D5 (só o Dock com as cores), D6, D7 e D8, e, desde
> 2026-11-30, D9 (splash, P-12) e D10 (slots e avisos, P-121).

### D1. Menu do sistema como camada própria no `lume-ui`

Um campo novo, `system: Option<SystemMenu>`, separado do `overlay`. Ele é desenhado depois de
tudo (por cima de qualquer tela ou folha) e recebe a entrada antes do resto. Assim o menu abre
sobre a grade, a busca, as Configurações ou uma folha já aberta, e ao fechar a tela de baixo
continua exatamente como estava, sem salvar e restaurar estado.

```
 Ev::FnTap --> system == None ? abre (foco em Desligar... ver D2) : fecha
 Ev::FnHold(tabela) --> system == None ? mostra a dica (D4) : ignora
 Ev::FnRelease --> esconde a dica
 com system aberto:  cima/baixo foco, A escolhe, B fecha
   Desligar  --> confirmação (Cancelar em foco) --> Sim: exit(0)
   Reiniciar --> confirmação (Cancelar em foco) --> Sim: exit(66)
   Configurações --> fecha o menu, abre as Configurações lembrando a tela de origem;
                     B nas Configurações volta a ela
```

O desenho é uma folha (`draw_sheet`) com título "Sistema", na família do Desligar de hoje, com
a capa sem imagem (`Cover::None`) e as medidas da régua (D5).

*Alternativa descartada:* uma pilha de `Overlay`. Mexeria em todos os pontos que hoje casam
com `self.overlay`, para ganhar só o caso "folha sobre folha", que o campo separado já resolve.

### D2. Itens e foco do menu

Ordem: Desligar, Reiniciar, Configurações. O foco começa em **Configurações** (o item sem
risco), e Desligar e Reiniciar sempre passam pela confirmação com Cancelar em foco; nenhum
toque de A por engano desliga o console.

### D3. Reiniciar pelo contrato de sessão: código de saída 66

O `lume-ui` sai com **66** para reiniciar. O `lume-run` repassa o 66 como repassa o 0 (hoje só
trata 64 e 65). O `session` ganha um ramo ao lado do `rc -eq 0`:

```
 rc 0  --> "closed by user: shutting down"   --> persist flush, sync, poweroff
 rc 66 --> "closed by user: rebooting"        --> persist flush, sync, reboot
 outro --> falha (como hoje)
```

O código entra no `docs/FRONTEND.md` como parte do contrato: um frontend que nunca sai com 66
continua igual (o RetroArch como frontend não muda). O evento no `events.log` é `frontend OK`,
não `FAIL`, e o boot seguinte registra `shutdown OK previous clean` como no desligar.

*Alternativa descartada:* o frontend gravar um arquivo em `/run` pedindo o reinício e sair com
0. Precisa de permissão do usuário `game` num diretório do sistema e pode deixar um pedido
velho se o processo cair entre a gravação e a saída; o código de saída é atômico.

### D4. Dica dos atalhos no launcher

O `fn_hold` traz a tabela do perfil (`B=app_menu R1=save_state ... Vol=brightness`). No
launcher valem só os acordes que o launcher trata; nesta versão, `Vol=brightness`. A dica
lista sempre "Fn (toque): Menu do sistema" e, da tabela, os acordes que o launcher reconhece,
com o glifo do botão e o nome no idioma do usuário. É um painel pequeno no centro, nas cores
de folha do tema, que não recebe entrada; some no `fn_release` ou quando chega o evento de um
acorde (`brightness`).

### D5. Protótipo antes do código

Três telas novas no protótipo, medidas a 640x480 nos temas do protótipo e nos três idiomas,
com a aprovação do usuário anotada em `docs/lume-launcher/design-das-telas.md`: o menu do
sistema (e as duas confirmações), a dica no launcher e o Dock com as cores por console. O
rodapé do Dock ganha a dica do Fn (glifo + "Menu"), medida na mesma régua. As medidas viram os
testes de tela do `lume-ui`.

### D6. Cores por console: tokens por sistema (opção "a")

O `theme.toml` aceita uma tabela por sistema com os quatro tokens do ícone:

```toml
[systems.snes]
icon_bg = "#4f43ae"
icon_fg = "#ffffff"
icon_sel_bg = "#ffffff"
icon_sel_fg = "#4f43ae"
```

- Resolução de cada token do item do Dock: `systems.<id>.<token>` do tema, depois de cada tema
  da cadeia `extends`, depois o `<token>` geral, que já tem a cadeia até o `base.toml`. Uma
  chave por vez: um tema pode mudar só o `icon_bg` de um sistema.
- A máscara (logo do cartão) e a sigla usam o `icon_fg`/`icon_sel_fg` resolvido do sistema.
- Validação no carregamento: sistema que não está no catálogo vira aviso no log (o tema pode
  ser de outra versão); cor inválida vira erro no log e o token cai para o herdado; chave
  fora dos quatro tokens vira aviso.
- O tema **Lume** da imagem ganha a tabela com as cores oficiais dos logos dos sistemas do
  catálogo. Cada cor tem a fonte anotada num comentário (guia de marca ou o logo oficial
  publicado), e o contraste entre `icon_fg` e `icon_bg` de cada sistema é de pelo menos 3:1
  (teste). Os temas Material não ganham a tabela e continuam com uma cor só.

### D7. Logo colorido só de tema do cartão (opção "b")

Um arquivo `icons/<sistema>.color.png` (RGBA) num tema do cartão é desenhado como imagem, com
as cores dele, no lugar da máscara; tem prioridade sobre o `icons/<sistema>.png` do mesmo
tema, e a busca segue a mesma ordem da máscara (tema, cadeia `extends`, tema padrão). O tile
continua com o `icon_bg`/`icon_sel_bg` do sistema, e o logo cabe nos mesmos 78% x 56%. Os
temas da imagem não trazem `.color.png`: um teste do pacote recusa qualquer PNG dentro de
`themes/` da imagem, mantendo a regra da `frontend-session` sobre logotipos.

A decodificação é a mesma das máscaras (já no cache de ícones), mas guardando os quatro
canais; o teto de memória do cache de ícones vale para os dois tipos.

*Alternativa descartada:* uma chave `icons = "color"` no `[theme]` valendo para todos os
logos. Um tema do cartão costuma misturar logos de uma cor e coloridos; o sufixo por arquivo
resolve sem configuração.

### D8. Conferência no aparelho

As provas da P-70 e da P-71 viram as janelas desta change, com o build que já tem tudo dela:

- **J1, GA36**: as telas contra o protótipo (Dock com as cores, grade, busca, menu do jogo,
  opções do console, Configurações sem Desligar, Sistema com a temperatura, menu do sistema,
  dica), capturas pelo `lume-shot`; Fn+Vol (teto no nível 7, linha branca à esquerda); a
  linha de volume e brilho sobre um jogo do RetroArch; tempo até o primeiro quadro de um jogo;
  Desligar (fecha a P-71 no GA36) e Reiniciar, com o `shutdown OK previous clean` no boot
  seguinte.
- **J2, R36S, o mesmo cartão**: as mesmas telas e o menu do sistema; as medições da 9.6 da
  `lume-launcher` (CPU e memória parados, tempo do jogo até a grade, boot), o nome do sensor
  de temperatura, o Fn+Vol sem teto (anotar se a luz pisca como no GA36), Desligar e
  Reiniciar; observar a mancha clara nas bordas (P-70).

O que falhar vira tarefa desta change; o que exigir change própria vira P-NN.

### D9. Splash de boot com saída pelo R2 (P-12, 2026-11-30)

- O kernel deixa de escrever no painel (console quieto na tela); o log continua no buffer, na
  serial e no arquivo do boot. Antes do initramfs (U-Boot e kernel, ~1,5 s) a tela fica sem
  texto.
- A tela de inicialização da 5.1 é o splash. Ele começa no initramfs, o primeiro ponto em que a
  imagem desenha, e fica até o launcher desenhar (passagem sem piscar, como na 5.3). A barra
  usa as etapas que o boot já registra (5.2): nada novo no caminho do boot (P-58).
- O splash lê o R2 pelo evdev, **em qualquer momento** (decisão do usuário, 2026-11-30). No R2,
  ou numa falha (etapa com erro, shell de emergência), o splash sai e o console mostra o log
  desde o começo, relido do `/dev/kmsg` e do log do boot, e continua mostrando as mensagens até
  o launcher. Só esse boot fica no console; o seguinte volta ao splash.
- A dica "R2: console" na tela (mostrar ou não) se decide no protótipo (11.1).

```
 initramfs --> splash (etapas da 5.2) --+-- fim do boot --> launcher (sem piscar)
                                        |
             R2 | etapa com erro | shell de emergência
                                        v
                 console: log desde o começo, mensagens até o launcher
```

### D10. Slots de save state e avisos no jogo (P-121, 2026-11-30)

- O Fn+R1 e o Fn+L1 já gravam e carregam (o `lume-run` manda `SAVE_STATE` e `LOAD_STATE` ao
  RetroArch). Depois de cada ação o `lume-run` confere o arquivo do slot (gravado: o arquivo
  mudou; carregar: o arquivo existe) e passa o resultado ao `lume-menu`, que desenha o aviso
  curto na camada do menu do Lume (a mesma família da P-99), nos três idiomas.
- A troca de slot durante o jogo ganha um atalho do Fn (proposta: Fn+direcional), na tabela do
  `lume-input`, decidido no protótipo; o slot vai ao RetroArch pelo comando de rede
  (`STATE_SLOT_PLUS`/`MINUS` ou equivalente, conferidos no RetroArch fixado).
- O menu do jogo mostra mais slots, com a imagem, a data e a hora do arquivo, dentro do registro
  de core (D7 da `lume-launcher`). Decisão do usuário (2026-12-01): **lista rolável, sem
  máximo**, com "Novo slot" (a lista do protótipo 12.1; a grade fixa saiu dele na revisão d–f).
- Todas as opções de save state ficam à mão (usuário, 2026-12-01), não só pelos atalhos:
  - o menu do Lume no jogo (`lume-run/src/menu.rs`, desenhado pelo `lume-menu`) ganha
    **Gravar estado**, **Carregar estado** e a **escolha do slot atual** (◀ Slot N ▶), com os
    mesmos avisos dos atalhos; a ação fecha o menu e volta ao jogo antes de gravar, para a
    imagem do slot ser a do jogo e não a do menu;
  - a lista de slots do launcher (`lume-ui`) **apaga um slot**, com a confirmação de sempre
    ("Sim" em cima, "Não" embaixo com o foco); o Auto também pode ser apagado; a imagem e o
    arquivo do estado saem juntos;
  - o menu reserva do RetroArch (`LUME_MENU`, patch 0012) não ganha esses itens: ele só existe
    quando o `lume-menu` falha, e o caminho dele continua curto.
- Runner sem save state: nenhum aviso e nenhum dos itens de estado no menu.

### D11. A dica do Fn no meio da barra de baixo (P-106, 2026-12-01)

- Nos dois consoles o botão Fn fica no meio, embaixo da tela; a dica dele passa ao centro da
  barra de dicas da tela principal (a lista de consoles), com o centro em x = 320, e as outras
  dicas dos lados. A barra de dicas do `lume-ui` ganha um lugar fixo no centro, em vez de só
  empilhar da esquerda para a direita.
- O protótipo (13.1) decide se a regra vale também na grade de jogos e nas Configurações; o
  texto mais longo dos três idiomas não pode encostar na dica do centro.

### D12. Cores dos demais consoles e o tema "Lume Marcas" (2026-12-01)

- O tema Lume passa a ter cor para todo o catálogo: os sistemas com marca (Game Boy, Game Boy
  Color, GBA, PC Engine e CD, Atari 2600) na cor dela, com a fonte anotada como na 1.4; Arcade e
  Ports, que não têm marca, com uma cor própria do Lume.
- Tema novo **"Lume Marcas"** (`lume-marcas`) na imagem, herdando do Lume, que continua o
  padrão: tiles no azul geral do Lume e o símbolo do console na cor da marca. Decisão do usuário:
  os logos reais vêm **só do cartão** (`ROMS/themes/lume-marcas/icons/<sistema>.color.png`,
  colocados pelo usuário); sem logo, o tile mostra a sigla na cor da marca. A regra da D7 e da
  `frontend-session` continua: nenhum logotipo de fabricante no repositório nem na imagem.

### D13. Sobre nas Configurações (P-92; movida da `sdl3-runtime`, D11, em 2026-12-18)

Pedido do usuário em 2026-12-17: mostrar a versão e as bibliotecas do sistema a quem quiser explorá-lo. Nasceu na `sdl3-runtime` e passou para esta change em 2026-12-18 ("o Sobre vai ficar no launcher"), porque é uma tela do launcher; as versões que ela mostra mudam com a `distro-upgrade`.
- **Lugar:** um item "Sobre" (en "About", es "Acerca de") nas Configurações, logo depois de "Sistema". O Sistema continua com os dados ao vivo do aparelho; o Sobre traz o que muda só com um build.
- **Conteúdo, nesta ordem:**
  - o sistema: o nome, a versão (`/etc/os-release`), o build e a data (`/boot/VERSION`);
  - o console e o kernel (a versão do `uname`);
  - as bibliotecas principais, com a versão: SDL3, `sdl2-compat`, Mesa, RetroArch, o Alpine e a base dos jogos (Debian e glibc);
  - "Todos os pacotes": uma lista rolável com o nome e a versão de cada pacote instalado.
- **De onde vêm os dados:** lidos ao abrir a tela, nunca no boot (P-58):
  - os pacotes, do banco do `apk` (`/lib/apk/db/installed`), lido e analisado só nessa hora;
  - a base glibc, de um arquivo de versão que o build deixa ao lado do slot. A base só é montada dentro do namespace de um port, então a 17.2 decide onde esse arquivo fica, sem montar a base para ler.
- **Custo:** nenhum processo novo e nenhuma leitura fora da tela. A lista de pacotes só existe na memória enquanto a tela está aberta.
- **Textos:** en, pt e es. Os nomes e as versões dos pacotes ficam como estão, sem tradução.
- **Fora:** o changelog (P-90).

### D14. Cores da tela na saída de vídeo (2026-12-27)
A cor é ajustada no último passo antes do painel, no chip de vídeo, e não em cada programa. Assim vale igual para
o launcher, os jogos, os menus e os avisos, e não usa CPU nem GPU.

- **R36S (RK3326):** o bloco BCSH da saída (brilho, contraste, saturação e matiz). O kernel tem os endereços dele
  (`PX30_BCSH_*`) e não os usa.
- **GA36 (A33):** a correção de cor da saída do *backend*, uma matriz 3x3 com constantes (`SUN4I_BACKEND_OC*`).
  O kernel também só tem os endereços.
- **Interface:** a propriedade `CTM` padrão do DRM nos dois, num patch de kernel por driver. O BCSH não é uma
  matriz livre: a 23.1 decide quais ajustes cabem nos dois, e só eles entram na tela.
- **Custo zero, condição da tarefa** (usuário, 2026-12-27: "me garanta que o custo seja zero, pois não quero filtros,
  eu quero ajuste de cor do lcd mesmo"): registradores do chip de vídeo, escritos quando a escolha muda, ao ligar e
  ao voltar da suspensão; nada por quadro, nem na CPU nem na GPU. O ajuste que um console não fizer assim não
  aparece nele; não há versão por software.
- **O que cada chip faz** (23.3, lido no código dos fabricantes; falta ver nos consoles):

  | Ajuste | GA36 (`CTM`) | R36S |
  |---|---|---|
  | Saturação | sim, passo de 1/1024 | `CTM`, de 0 a 4 vezes, passo de 1/256 |
  | Temperatura (ganho de R, G e B) | sim | `GAMMA_LUT`, 8 bits por canal |
  | Contraste | só como ganho a partir do preto | `GAMMA_LUT`, qualquer curva |
  | Brilho somado a todos os pontos | não: a `CTM` não tem constante | `GAMMA_LUT` |

  No R36S a `CTM` aceita só uma matriz de saturação BT.709 (erro de até 1/256) e recusa o resto com `EINVAL`, em
  vez de aproximar. Saturação e temperatura cabem nos dois; contraste em volta do cinza médio, só no R36S.
- **Quem escreve (para a 23.4):** só o programa que é dono da tela (*DRM master*) pode mudar as propriedades. O valor
  fica no CRTC quando o dono muda, então basta escrever uma vez ao ligar. Uma troca com um jogo aberto usa a cópia
  do arquivo do dono, como o `lume-menu` já faz. A chamada antiga de gama do DRM apaga a `CTM`: falta conferir se
  algum emulador a usa.
- **A tela** (protótipo aprovado pelo usuário, 2026-12-27): Padrão, Vívido, Filme, Aquarela, Gelo, Noir e
  Personalizado (saturação, contraste e temperatura, de −10 a +10, a partir do zero). Passar pela lista já aplica a
  cor e B mantém a escolhida; "Voltar ao padrão" não pede confirmação. O GA36 não mostra o contraste, que o chip
  dele não faz.
- **De fábrica:** Padrão, a imagem de hoje, sem nada escrito no hardware.
- **Não se mistura** com os efeitos dos jogos nem com a Suavização: esses ficam no emulador.

*Alternativa recusada:* um filtro em cada emulador e no launcher. Custa GPU em cada quadro, não pega os programas
fora do RetroArch e deixaria menus e jogos com cores diferentes.

### D15. O core do jogo de arcade que o padrão não conhece (2026-12-29)

- **A regra:** o core padrão só dá lugar a outro quando o jogo **não está** na lista dele. Vale então o primeiro core do catálogo que tem o jogo. Se nenhum tem, fica o padrão.
- **Estar na lista não é funcionar:** um core que marca o jogo como não funcional na própria lista (`NW`, `X` e `D` no
  FB Alpha, `preliminary` no MAME e no FBNeo) não conta para ele, nem o padrão. Se todos os que o têm marcam assim, vale a
  lista inteira. A tabela já sai com isso resolvido.
- **A escolha do jogador vem antes**, a do jogo e a da pasta. Nada é gravado no cartão: o menu mostra "Padrão (core)" com o core que vai abrir.
- **Um lugar só decide:** o sistema que o launcher monta para cada jogo (`system_for`), de onde saem a abertura, o menu, os save states e o core da partida entre dois consoles. O `lume-run` recebe o core já escolhido.
- **Os dados:** as listas dos próprios cores fixados. Com a mesma imagem e o mesmo arquivo, dois consoles chegam ao mesmo core. Um core que estraga um jogo que diz conhecer não é visto por esta regra.
- **Custo:** o arquivo de 160 KB é lido quando o primeiro jogo de arcade pede. Nada no boot nem na indexação.
- *Recusado:* gravar o core no índice (outro formato, e um índice antigo ficaria com a resposta velha) e tentar os cores um a um ao abrir (o jogador esperaria cada falha).

## Risks / Trade-offs

- [A `lume-hud-actions` atrasa e os eventos do Fn não existem] → Esta change não começa o
  código do menu antes do merge dela; o protótipo e as cores por console (D5, D6, D7) não
  dependem dela e podem andar antes.
- [Desligar some das Configurações e o usuário não acha] → A dica do Fn no rodapé do Dock e o
  `docs/LAUNCHER.md`; as Configurações continuam acessíveis pelo Dock e pelo menu.
- [Reinício que desliga em vez de voltar (o GA36 já desligou uma vez num reboot, boot 43→44)]
  → Prova repetida três vezes em cada console na janela; se repetir, vira P-NN com o log.
- [Código 66 confundido com uma falha por um `session` antigo] → O `session` e o `lume-run`
  vão no mesmo build; um `lume-ui` novo com um `session` velho reabre o frontend (falha
  contada), sem desligar nem perder dados.
- [Cor oficial com pouco contraste no foco] → O teste de contraste por sistema no tema Lume; o
  `icon_sel_*` pode inverter as cores do sistema.
- [O splash esconde um problema do boot] → R2 a qualquer momento e a troca automática para o
  console numa falha; o log do boot fica igual com e sem splash (teste).
- [O splash atrasa o boot] → Só as etapas já registradas; tempo de boot medido antes e depois
  na J1 e na J2.
- [Aviso de estado gravado sem o estado no cartão] → O aviso sai da conferência do arquivo do
  slot, não do envio do comando.
- [Logo colorido grande estoura a memória do cache] → Mesmo teto em bytes do cache de ícones;
  o logo é reduzido ao tamanho do tile na decodificação.

## Migration Plan

1. Temas do cartão sem `[systems.*]` e sem `.color.png` continuam iguais.
2. As configurações gravadas não mudam (o Desligar não era uma preferência).
3. Voltar à versão anterior pelo `push` traz o Desligar de volta às Configurações.

## Open Questions

- Lista exata de sistemas com cor no tema Lume: decide a ordem do trabalho da tabela, não o
  formato (todos do catálogo com logo oficial conhecido).
