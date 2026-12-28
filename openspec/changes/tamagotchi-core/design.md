# Design

## Context

Lido no código em 2026-12-26; **nada foi compilado nem medido**.

**TamaLIBretro** (`celerizer/tamalibretro`, `ea8dd612eaab375a04f976149dc693cb5d208b27`, com os submódulos
`tamalib` `96e31ace1d6f942a1ac8c76cf20e1f92c56b7251` e `libretro-common`
`68d02c1b94c7e72c4207693c9861ace966c790db`)
- Extensões `b`, `bin` e `rom`; sem BIOS. Botões: Y = A (Selecionar), B = B (Executar), A = C (Cancelar).
- Tem save state, mas nenhuma memória de save: `retro_get_memory_data` só dá a RAM. Nada é gravado ao fechar.
- Nenhuma leitura da hora do console: com o jogo fechado, o tempo para (o patch da D4 muda isso).

**tamagotchi-libretro** (`TryTheSauceBoss/tamagotchi-libretro`, `7a67191`)
- Escolhe o emulador pelo tamanho e conteúdo da ROM. Os clássicos usam a mesma TamaLIB do outro core.
- Paradise, My Lab e Pix vêm de uma biblioteca em Rust (Capybara); o resto é C.
- Grava sozinho na pasta de saves: clássicos, Tama-Go e Connection a cada minuto e ao fechar; os coloridos,
  quando o jogo grava.
- Save state só nos clássicos, no Tama-Go e no Connection.
- Uma opção faz o tempo correr com o jogo fechado, **ligada de fábrica**.
- Paradise e My Lab pedem uma chave que o core procura na primeira vez: "alguns minutos num celular", segundo o
  autor. No GA36 deve demorar bem mais.
- **Risco:** projeto recente, de um só autor, com muito código escrito em poucas semanas com ajuda de IA. O
  que o README diz que foi testado não foi conferido aqui.

## Goals / Non-Goals

**Goals:** um core na imagem; o bichinho sempre salvo; os modelos aprovados em velocidade cheia nos dois
consoles; uma lista honesta do que funciona.

**Non-Goals:** ligar dois consoles, consertar a emulação de um modelo que falhe e distribuir ROMs.

## Decisions

### D1. Medir os dois e ficar com um
Em 2026-12-27 o usuário chegou a limitar a change ao P1 e voltou atrás no mesmo dia: quer os dois comparados e, no
fim, **um só** na imagem. As ROMs das outras gerações ele procura depois; até lá esses modelos ficam como "não
testado".

O TamaLIBretro já está na imagem e é a referência. O segundo core só o substitui se fizer tudo o que já foi combinado:
- voltar do ponto em que parou, também depois de a bateria acabar;
- viver o tempo fora pelo relógio do console, com a etapa na tela de abertura;
- não abrir com a hora errada, com o aviso, e não estragar o bichinho por causa dela;
- velocidade cheia, som e imagem sem defeito nos dois consoles.

O que faltar nele e couber num patch pequeno entra como patch. A 3.3 leva a tabela ao usuário, que escolhe.

### D2. Um sistema só, `tamagotchi`
Extensões `b`, `bin`, `rom`, `zip` e `7z`; `u4` e `u5` só se o segundo core for escolhido. O nome no launcher
é "Tamagotchi". O logo é marca registrada: fica só no cartão; sem ele, o Dock mostra a sigla `TAMA`.

### D3. O bichinho não se perde
- **TamaLIBretro:** patch `0001-lume-keep-the-pet.patch`. O core passa a oferecer o próprio estado como memória
  de save, com marca e versão, e o RetroArch grava esse save como o de um cartucho: de tempo em tempo e ao
  fechar. Ao abrir, o core volta desse ponto. Um save de outra versão ou estragado é recusado, e o jogo começa
  do zero sem apagar o arquivo.
- **tamagotchi-libretro:** já grava sozinho. A 4.1 confere se uma queda de energia no meio da gravação estraga
  o save e, se estragar, troca para arquivo temporário com troca de nome.

**No RetroArch** (vale para todos os sistemas): a gravação periódica do save vem desligada em ARM, e um save
só ia para o cartão ao fechar o jogo; a bateria que acabava levava o progresso. Agora `autosave_interval` é 10 s
(só grava o que mudou), e o arquivo é trocado inteiro (`0031-sram-files-are-replaced-whole.patch`): antes ele era
esvaziado e reescrito no lugar.

Recusado: ligar o save state automático do RetroArch só neste sistema. Mexeria no slot do usuário e não
cobriria a bateria que acaba.

### D4. O bichinho vive pelo relógio do console
Decisão do usuário, 2026-12-27, no lugar da primeira ideia (o tempo parar com o jogo fechado): quem sai do
jogo e volta uma hora depois encontra o bichinho com uma hora a mais de vida, com tudo o que ela traz.

- **Ao abrir**, o core processa o tempo em que ficou fechado antes do primeiro quadro, na velocidade máxima.
  É a quarta etapa da tela de abertura (usuário, 2026-12-27), "Passando o tempo fora", com a barra no
  tempo que o core mediu no próprio console. Limite de 40 s; o resto segue com o jogo aberto.
- **Com o jogo aberto** (menu do Fn, suspensão, hora acertada), o que faltou é vivido em 10 ms de cada quadro,
  sem som e sem botões. O que falta fica no save, se o jogo for fechado no meio.
- **Custo por hora ausente:** 1,5 s no R36S e 2,1 s no GA36, medido nos consoles em 2026-12-27; uma noite de 8 horas
  leva 12 s e 17 s. O programa do P1 nunca espera parado (5.800 instruções por segundo de vida, com contadores
  36 vezes por segundo), então nada pode ser pulado: o `0002-lume-catch-up-fast.patch` tira os registros que
  ninguém lia e roda o programa já decodificado, num laço só, com o estado igual ao do caminho normal
  (`tests/tamagotchi/fast_test.c`).
- **O Connection V3** (2026-12-27): o GA36 levava 57 s por hora ausente, e uma noite passaria de 7 minutos. O
  `src/lume_conn.h` (patch 0002) roda as mesmas instruções com menos trabalho em volta de cada uma e anota o que
  cada trecho entre duas esperas do programa fez; quando ele recomeça igual, o resultado é aplicado de uma vez. No
  PC, 1 hora foi de 2,6 s para 0,3 s, e 8 horas levam 1,1 s. O estado é idêntico ao do caminho normal
  (`tests/tamagotchi/conn_test.c`). Nos consoles (2026-12-27): 1 hora leva 4,9 s no R36S e 6,4 s no GA36, e 8
  horas levam 18 s e 27 s.
- **O Paradise mostra a hora do console** (usuário, 2026-12-27). O programa soma um contador de segundos ao dia e
  à hora guardados no save, que o jogador acertou à mão. Ao abrir, o core vive a ausência pelo contador e muda o
  que está no save para a soma dar a hora local do console; o contador, que é a idade de tudo no jogo, não
  volta. Num jogo novo, a tela da data já abre com a hora do console. As regras do relógio errado são as da
  lista abaixo, com a ausência falsa desfeita. Uma hora que volta com o jogo aberto vale na próxima abertura.
- **O Paradise reabre no bichinho:** reaberto antes do despertador que o programa tinha armado (perto de um
  minuto), ele achava que a pilha tinha sido trocada, pedia a data e oferecia um jogo novo. Agora ele sempre
  acorda como quem dormia, e um save que já ficou com essa marca volta ao normal.
- **O som do Paradise depois de dormir:** ao acordar, o contador de ciclos volta a zero, e o do som não voltava:
  ficava mudo por tanto tempo quanto já tinha rodado. No PC, depois de 5 minutos: nenhuma nota antes, 47 depois.
  No R36S, no que chega à placa de som depois de o programa dormir: 7 notas em 12 s de botões.
- **No menu, também um jogo com um arquivo por idioma** (`NOME/pt/NOME.bin`, saves em `NOME [pt]`): o
  `lume-pet-live` procura o bichinho em cada idioma.
- **A tela de abertura fica até o primeiro quadro do jogo:** o RetroArch põe uma imagem preta antes de o core viver
  o tempo fora, e a tela saía ali, com até 40 s de tela preta (2026-12-27).
- **Ausência de mais de dois dias:** vale um dia inteiro mais o resto do último. A hora na tela do bichinho
  fica certa, e ele já ficou sozinho por mais tempo do que aguenta.
- **Opção** `tamalibretro_clock`: `follow` (de fábrica) ou `stop`, o tempo parado.

**O relógio que se perde.** Os dois consoles têm RTC, mas ele recomeça quando a bateria acaba. O `lume-clock`
volta então à última hora gravada no cartão, anterior ao save do bichinho, até o Wi-Fi, o PC ou o usuário
acertarem. Duas camadas:

1. **O jogo não abre com a hora errada** (usuário, 2026-12-27). O `lume-clock restore` deixa a marca
   `ROMS/system/clock-lost` quando nem o RTC nem o sistema chegam à hora já gravada (folga de 60 s), e toda
   fonte real a apaga. O campo `needs_clock` do catálogo liga a conferência: sem a marca `clock-set`, ou
   com a `clock-lost`, o launcher mostra o aviso no lugar do jogo, com "Acertar a hora" (abre o item das
   Configurações, já nos campos) e "Agora não". É o painel da BIOS que falta (`msx-core` D6).
2. **O core não confia no relógio às cegas**, para a hora que muda com o jogo aberto. Ele guarda a hora real
   até onde o bichinho viveu e a do console. Relógio que anda para a frente: vale quanto andou. Que volta: o
   bichinho segue de onde estava. Acertado por alguém (a marca `clock-set` mudou): vale a diferença para a
   hora do bichinho, então nada é vivido duas vezes. Uma hora acertada errada no futuro e corrigida depois: a
   ausência falsa de uma hora ou mais é desfeita, com o bichinho de antes dela.

### D5. Controle
Y, B e A como nos dois cores: esquerda, meio e direita. O direcional esquerdo, baixo e direito fazem o mesmo,
como no segundo core. Os modelos com disco ou toque usam o mapa do autor, anotado em `docs/CATALOG.md`.

**O disco do Paradise gira no analógico direito** (pedido do usuário, 2026-12-27; `src/lume_dial.h`, patch 0004).
O analógico é rodado em círculo, como o disco do aparelho: sentido horário para a direita, um passo a cada doze
avos de volta. Perto do centro nada gira, e o disco para com a mão: o que passa do ritmo que a máquina aceita (80
ms por passo) é descartado. O número de passos por volta é uma escolha a ajustar com o usuário, não uma medida do
aparelho. L, R e o direcional continuam girando o disco.

**Os ícones do Connection V3** (patch 0004). O core mostrava só um ponto na borda para o ícone escolhido. A
primeira e a última linha da memória da tela não são pontos do visor: são os fios dos ícones, um por coluna. O
programa acende as colunas 7 a 11 da primeira linha e 12 a 15 da última conforme a posição do menu (`$70`, de 2 a
10), e a 16 da última quando o bichinho chama (bit 3 de `$6D`). Os dez são desenhados para este core, na ordem do
aparelho, com o aceso escuro e os outros claros, como nos primeiros modelos. O quadro passou a 240x240, metade
exata da altura do painel.

### D6. Rust sem rede no build
A parte em Rust é compilada com as dependências já baixadas e conferidas, como o launcher. Se ela não
compilar para armv7 ou custar demais, o segundo core pode entrar **sem** Paradise, My Lab e Pix.

### D7. Prova
O roteiro abre os modelos pela posição na lista. Os documentos registram o resultado por **modelo de aparelho**,
sem dizer de onde vieram as ROMs nem quantas havia. Os testes no PC usam ROMs geradas pelo próprio teste. Um
modelo que ninguém pôde testar aparece como "não testado", nunca como aprovado.

### D8. O Paradise em velocidade cheia: código nativo
O processador do Paradise é interpretado instrução por instrução, e a cena mais pesada redesenha a tela sem
parar: 575 mil instruções por quadro. O `0003-lume-speed.patch` faz três coisas, sem mudar a máquina emulada:

1. soma de uma vez as voltas do laço que só espera a tela (`cpu/idle.rs`);
2. decodifica uma vez as instruções comuns (`cpu/fast.rs`);
3. traduz os trechos mais usados para instruções do próprio console, como o dynarec do gpSP (`cpu/jit`, com
   `a64.rs` para o R36S e `a32.rs` para o GA36). O que o tradutor não conhece volta para o item 2.

| Cena mais pesada, por quadro | Sem o item 3 | Com ele | Um quadro dura |
|---|---|---|---|
| R36S | 42,6 ms | 11,3 ms | 16,7 ms |
| GA36 | 44,8 ms | 15,6 ms | 16,7 ms |

**Prova de que é a mesma máquina** (`tests/tamagotchi/build_native_test.sh`, nos dois tipos de processador): 3000
programas aleatórios deixam os mesmos registradores, flags, ciclos e memória; e um programa inteiro, comparado com o
interpretador original, tem estado, imagem e som iguais em todos os quadros conferidos.

**Os 5% que faltavam no GA36.** Dentro do RetroArch, com os botões apertados, os Paradise ficavam em 57,5 de 60 quadros
no GA36, com o clock no máximo. O perfil mostrou só 39% do tempo no código nativo, por duas causas:

- o item 1 desistia dos laços de espera: o código nativo não grava as flags que ninguém lê, e a comparação incluía
  essas flags velhas. Agora, se só elas diferem, a observação recomeça dali;
- os periféricos eram atendidos a cada 256 ciclos. Agora são atendidos quando um deles tem algo a dizer
  (`next_event`), ou antes de o programa falar com um.

O quadro caiu de 15,7 para 9,1 ms no GA36 (teste isolado, mesma cena). O modo exato, usado na prova, continua igual ao
interpretador. No modo do jogador, os periféricos podem ser atendidos alguns microssegundos depois: no processador
do R36S, 1793 de 1800 quadros têm a mesma imagem do interpretador, e as diferenças não se acumulam. No armv7 o
resultado é o mesmo, e com o aparelho dormindo e acordando são 3587 de 3600 nos dois.

Medido nos consoles em 2026-12-27 (`tests/device/tama_speed.py`, builds `20261227-182223` e `20261227-182644`),
com os botões apertados e com o aparelho parado: de 60,0 a 60,4 quadros por segundo no GA36 e de 59,0 a 59,4 no R36S,
que é a frequência da tela de cada um. A família Paradise fica igual às outras.

**O aparelho dormindo.** Uns 30 s depois do último botão (a contar do fim das telas de abertura), o programa apaga
a tela, pede o sono profundo e espera num `WFI`: no aparelho, o processador fica sem energia até um botão ou o
alarme do calendário. O core original ignorava o pedido e repetia a espera a toda velocidade, sempre lendo e
escrevendo registradores, o caso em que o item 3 não ajuda: 3,8 de 60 quadros por segundo nos dois consoles. Agora, no
`WFI`, só o calendário anda. O `same_machine.rs` com `QUIET=600-9000` dá, antes e depois da mudança, o mesmo quadro
em que dorme, o mesmo em que acorda pelo botão e as mesmas imagens depois. O alarme não tocou nesses 2,5 minutos, e
o código dele não mudou.

**Frequência da tela: 60 Hz.** Nenhuma fonte pública a informa. O programa configura o controlador da tela com
`B1h: 08 3B 3B`, o valor de fábrica de um [ST7735S][st7735s] para 132x132, e a fórmula do manual dá 850 kHz /
(56 x 252) = 60,2 Hz. Que o chip seja dessa família é dedução pelos comandos, não leitura da peça.

[st7735s]: https://cdn.sparkfun.com/assets/9/0/2/5/8/ST7735S_v1.1.pdf

## Risks / Trade-offs

- **[Core novo com defeitos]** → commit fixo, medição antes da escolha e o TamaLIBretro como reserva.
- **[Modelos coloridos lentos no GA36]** → a lista de aprovados é por console, e o `LEIA-ME.txt` avisa.
- **[Procura da chave do Paradise demorada]** → medir; se passar de 10 minutos, documentar como fazê-la no PC.
- **[Faltam ROMs de um modelo]** → fica como não testado.

## Migration Plan

Só acrescenta. Se um dia o core mudar, o save de um não abre no outro: por isso a escolha vem antes da entrega.

## Open Questions

- Qual core entra: respondida pelo usuário na 3.3.
