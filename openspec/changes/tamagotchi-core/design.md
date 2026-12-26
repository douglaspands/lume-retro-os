# Design

## Context

Lido no código em 2026-12-26; **nada foi compilado nem medido**.

**TamaLIBretro** (`celerizer/tamalibretro`, `ea8dd612eaab375a04f976149dc693cb5d208b27`, com os submódulos
`tamalib` `96e31ace1d6f942a1ac8c76cf20e1f92c56b7251` e `libretro-common`
`68d02c1b94c7e72c4207693c9861ace966c790db`)
- Extensões `b`, `bin` e `rom`; sem BIOS. Botões: Y = A (Selecionar), B = B (Executar), A = C (Cancelar).
- Tem save state, mas nenhuma memória de save: `retro_get_memory_data` só dá a RAM. Nada é gravado ao fechar.
- Nenhuma leitura da hora do console: com o jogo fechado, o tempo para.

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

### D1. Medir antes de escolher
Os dois viram pacotes na primeira onda, sem entrar na imagem. A 3.2 mede no GA36 e no R36S e a 3.3 leva a tabela
ao usuário. Recomendação para essa hora: o `tamagotchi-libretro`, se passar no P1 e nos clássicos, porque um
core só cobre tudo; senão, o TamaLIBretro. Ter os dois na imagem contraria a regra de um emulador por sistema.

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

Recusado: ligar o save state automático do RetroArch só neste sistema. Mexeria no slot do usuário e não
cobriria a bateria que acaba.

### D4. O tempo para com o jogo fechado
De fábrica, para o bichinho não morrer com o console guardado. No `tamagotchi-libretro` a opção continua
disponível. Os modelos com relógio próprio seguem a hora do console; a 3.2 anota quais.

### D5. Controle
Y, B e A como nos dois cores: esquerda, meio e direita. O direcional esquerdo, baixo e direito fazem o mesmo,
como no segundo core. Os modelos com disco ou toque usam o mapa do autor, anotado em `docs/CATALOG.md`.

### D6. Rust sem rede no build
A parte em Rust é compilada com as dependências já baixadas e conferidas, como o launcher. Se ela não
compilar para armv7 ou custar demais, o segundo core pode entrar **sem** Paradise, My Lab e Pix.

### D7. Prova
O roteiro abre os modelos pela posição na lista. Os documentos registram o resultado por **modelo de aparelho**,
sem dizer de onde vieram as ROMs nem quantas havia. Os testes no PC usam ROMs geradas pelo próprio teste. Um
modelo que ninguém pôde testar aparece como "não testado", nunca como aprovado.

## Risks / Trade-offs

- **[Core novo com defeitos]** → commit fixo, medição antes da escolha e o TamaLIBretro como reserva.
- **[Modelos coloridos lentos no GA36]** → a lista de aprovados é por console, e o `LEIA-ME.txt` avisa.
- **[Procura da chave do Paradise demorada]** → medir; se passar de 10 minutos, documentar como fazê-la no PC.
- **[Faltam ROMs de um modelo]** → fica como não testado.

## Migration Plan

Só acrescenta. Se um dia o core mudar, o save de um não abre no outro: por isso a escolha vem antes da entrega.

## Open Questions

- Qual core entra: respondida pelo usuário na 3.3.
