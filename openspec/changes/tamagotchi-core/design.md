# Design

## Context

Lido no código em 2026-12-26; **nada foi compilado nem medido**.

**TamaLIBretro** (`celerizer/tamalibretro`, `ea8dd612eaab375a04f976149dc693cb5d208b27`, com os submódulos
`tamalib` `96e31ace1d6f942a1ac8c76cf20e1f92c56b7251` e `libretro-common`
`68d02c1b94c7e72c4207693c9861ace966c790db`)
- Extensões `b`, `bin` e `rom`; sem BIOS. Botões: Y = A (Selecionar), B = B (Executar), A = C (Cancelar).
- Tem save state, mas nenhuma memória de save: `retro_get_memory_data` só dá a RAM. Nada é gravado ao fechar.
- Nenhuma leitura da hora do console: com o jogo fechado, o tempo para (o patch da D4 muda isso).

## Goals / Non-Goals

**Goals:** o P1 na imagem; o bichinho sempre salvo; velocidade cheia nos dois consoles.

**Non-Goals:** as outras gerações, ligar dois consoles e distribuir ROMs.

## Decisions

### D1. Só a primeira geração
O TamaLIBretro cobre o P1 (decisão do usuário, 2026-12-27). O `tamagotchi-libretro`, que abre também as outras
gerações, foi recusado: é recente, de um só autor, tem uma parte em Rust e pede a procura de uma chave em alguns
modelos.

### D2. Um sistema só, `tamagotchi`
Extensões `b`, `bin`, `rom`, `zip` e `7z`. O nome no launcher
é "Tamagotchi". O logo é marca registrada: fica só no cartão; sem ele, o Dock mostra a sigla `TAMA`.

### D3. O bichinho não se perde
- **TamaLIBretro:** patch `0001-lume-keep-the-pet.patch`. O core passa a oferecer o próprio estado como memória
  de save, com marca e versão, e o RetroArch grava esse save como o de um cartucho: de tempo em tempo e ao
  fechar. Ao abrir, o core volta desse ponto. Um save de outra versão ou estragado é recusado, e o jogo começa
  do zero sem apagar o arquivo.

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
Y, B e A são os botões da esquerda, do meio e da direita. O direcional esquerdo, baixo e direito fazem o mesmo.

### D7. Prova
Os documentos não dizem de onde veio a ROM. Os testes no PC usam um programa gerado pelo próprio teste.

## Risks / Trade-offs

- **[Core sem lançamento]** → commit fixo, com os patches testados contra o caminho normal do core.
- **[Abertura demorada depois de muito tempo fora]** → etapa própria na tela de abertura, com limite de 40 s; o que
  faltar é vivido com o jogo já aberto.

## Migration Plan

Só acrescenta.
