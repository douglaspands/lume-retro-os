# Banco de A/B de cores no PC

Ferramentas para comparar dois cores libretro do mesmo sistema no PC, sem os consoles e sem o
RetroArch, de forma repetível. Usadas no estudo do `picodrive` contra o `genesis_plus_gx`
([`docs/tuning/picodrive-ab.md`](../../docs/tuning/picodrive-ab.md)). O resultado no PC (x86) é
só relativo: a prova de velocidade e de clock é a do console (`tests/device/tuning_ab.py`).

## `runner.c`: frontend libretro mínimo, sem tela

```
gcc -O2 -Wall -o cache/tmp/runner tools/core-ab-harness/runner.c \
    -I<fonte de um core>/libretro-common/include -ldl
runner <core.so> <rom> <quadros> <pasta de sistema> [opções]
```

- As opções do core que não forem passadas com `-o chave=valor` ficam no padrão que o próprio
  core declara (como no RetroArch).
- `RESULT ... ms_per_frame=...`: tempo de CPU só do `retro_run` (relógio da thread), por quadro.
- `-w arquivo.wav` grava o som (16 bits, estéreo, na taxa que o core informa); `-f N` começa no
  quadro N.
- `-s N:arquivo.png` e `-x N` (hash da imagem e da forma) para conferir telas.
- `-d N:K` confere o determinismo: estado no quadro N, K quadros, carrega, K de novo; `-L`
  carrega o estado antes das duas passadas (como o *rollback* do netplay), `-H video|audio`
  escolhe o que entra no hash. Não medir tempo junto com `-d`.
- `-i none` sem botões; o padrão (`play`) aperta uma sequência fixa, a mesma para todo core.
- A pasta de sistema é a do RetroArch (`system/`): ponha nela as BIOS que o teste pede
  (`bios_MD.bin`, `bios_CD_U.bin`...). BIOS e jogos nunca entram no repositório.

## `framelog.c`: o mesmo jogo em dois builds, quadro a quadro, e o tempo de cada quadro

```
gcc -O2 -Wall -o framelog tools/core-ab-harness/framelog.c \
    -I<fonte de um core>/libretro-common/include -ldl
framelog <core.so> <rom> <quadros> -I botoes.txt -h quadros.log    # hash de cada quadro
framelog <core.so> <rom> <quadros> -I botoes.txt -T -p perfil.txt  # só o tempo, e o perfil
```

- `-h` grava, por quadro, o hash da imagem e do som, e a cada 60 quadros o do estado (`-k` muda):
  dois builds de velocidade diferente e resultado igual dão o mesmo arquivo. Vale também sob a
  QEMU, com os builds de ARM.
- A linha `FRAMELOG` traz a média, os percentis 50, 95 e 99, o pior quadro e **quantos passaram do
  tempo de um quadro**: com uma média folgada, são eles que o jogador sente. `pictures` são as
  imagens novas por segundo, o ritmo do próprio jogo.
- `-p` grava onde o programa estava a cada 1 ms de CPU, para somar por função com o `nm`.
- Os botões vêm de um arquivo (`-I`) ou de uma semente (`-R`); as opções estão no começo do fonte.
- No console: `tests/device/core_bench.py` manda os builds para a RAM, fixa o clock, roda A, B, A
  e devolve o clock (`emulator-code-tuning` 2.2).

## `gsu_lockstep.py`: prova do interpretador do Super FX

Os passos estão no começo do script. Ele copia a fonte já com os patches do `snes9x2005_plus` e muda
a cópia para rodar cada programa do chip duas vezes, no `fxinst.c` do upstream e no `fxthread.c` do
Lume, comparando os registradores antes de **cada instrução**. O `gsu_fuzz` faz o mesmo com
programas aleatórios e passa pelas 1024 entradas da tabela de instruções, também pelas que nenhum
jogo usa. Rodar depois de cada atualização do core.

## `staterun.c`: save state entre builds (32 e 64 bits)

```
gcc -O2 -Wall -o staterun tools/core-ab-harness/staterun.c \
    -I<fonte de um core>/libretro-common/include -ldl
staterun <core.so> <rom> <pasta de sistema> save <N> <K> <saida.state> [-o chave=valor] [-e fim.state]
staterun <core.so> <rom> <pasta de sistema> load <entrada.state> <N> <K> [-o chave=valor] [-e fim.state]
staterun <core.so> <rom> <pasta de sistema> rollback <N> <K> <B> [-s PASSO] [-v PREFIXO] [-r] [-o chave=valor]
```

`rollback` faz no PC o papel do membro de uma partida: pega o estado do centro no quadro N, roda K quadros e, a cada
quadro, volta B e refaz (B = 0: só o estado do começo). Compara os dois estados a cada PASSO quadros (padrão 10) e
termina com 1 se um deles diferir, com o primeiro quadro e as faixas de bytes. `-v` grava os dois estados desse primeiro
quadro em `PREFIXO.centre` e `PREFIXO.member`. A linha `AGAIN` dá o tempo de um quadro refeito, sem
imagem. A linha `PICTURE` compara a imagem dos quadros que o membro mostra depois das voltas com a do centro; ela só
informa, não muda o resultado (o primeiro quadro costuma diferir: o centro já tinha desenhado o anterior). `wrong` conta
os quadros em que o palpite errado apareceu na tela: com 0, o teste não prova nada sobre um filtro que guarda quadros.
Nos jogos de arcade use `-c` (põe ficha e joga; vale também em `save` e `load`, igual nos dois) ou `-j SEMENTE` (os dois jogadores apertam qualquer botão, como numa partida); em `save` e `load`, `-m` pede o estado a cada quadro, como o netplay; `-t TIPO` escolhe o controle dos dois; em `rollback`, `-l QUADRO` (múltiplo de 7) lista as variáveis do core que a carga não repôs, pelo endereço (`nm` dá o nome); `-p` conta os pixels errados. A RAM de gravação (SRAM) não vai no estado: se o jogo a grava nos quadros desfeitos, os lados diferem; `-r` a
repõe junto, para saber se é só isso. Um core que passa aqui não faz o netplay reenviar o estado à toa.

O `staterun` entrega o arquivo como está, sem descompactar: `.zip` só para o core que o abre sozinho (arcade, PicoDrive).
Os outros (Genesis Plus GX) rodam lixo sem avisar, e o teste passa à toa: descompacte o jogo antes.

- `save` roda N quadros, grava o estado (o buffer inteiro do `retro_serialize`) e roda mais K;
  `load` abre o jogo, carrega um estado feito no quadro N e roda K quadros. Os botões seguem o
  número do quadro (a sequência do `runner.c`), então os K quadros têm a mesma entrada nos dois.
- Imprime `STATERUN video=… audio=… end=… quirks=…`: o hash das imagens e do som dos K quadros,
  o do estado depois deles e os avisos de estado do core. Dois `load` do mesmo estado em builds
  diferentes (um de 32 e um de 64 bits, cada um no contêiner `lume-builder` da sua arquitetura,
  sob a QEMU) dão a mesma linha quando o estado passa de um para o outro. Um `load` não refaz o
  `save` bit a bit: o Genesis Plus GX recomeça o som depois de carregar (o hash do som e 3 bytes
  do estado mudam também no core sem patch), por isso se compara `load` com `load`.
- O `load` passa o estado no tamanho do arquivo, como o RetroArch: um core que lê também um
  formato antigo de outro tamanho o recebe, e um que não lê o recusa (`unserialize failed`).
- Usado na 11.7 do `lume-link` (o estado do `genesis_plus_gx_lume` igual nos dois consoles) e na
  11.9 (o do `snes9x2005_plus_lume`; ali o estado final e as imagens depois de carregar são
  também os da gravação contínua, porque o patch mantém o evento da CPU pendente; o som não,
  nem no core sem patch).

- `-s PASSO` imprime, a cada PASSO quadros, o hash do estado, de todo o som e de todas as
  imagens até ali (da RAM do jogo e não do estado, se o core já a mostra antes do primeiro quadro;
  o `parallel-n64` não a mostra: compara-se o estado inteiro). Dois builds do mesmo core são o mesmo jogo quando todas as linhas são iguais; a
  primeira diferente diz o quadro (`emulator-code-tuning` 2.3).

## `framecost.c`: o custo de CPU de uma faixa de quadros, no console

Roda no aparelho, ao lado do RetroArch aberto, e lê o tempo de CPU de cada thread entre dois números
de quadro; com `-p` amostra também o contador de programa (núcleo, driver, código recompilado e
kernel), com `-c` os contadores do processador. Compilar estático na arquitetura do console:

```
gcc -O2 -static -Wall -o cache/tmp/framecost-<arch> tools/core-ab-harness/framecost.c
```

Com `-l <quadro>` pede ao RetroArch, nesse quadro, o save state do slot atual, para medir uma cena longe
do começo do jogo. Com `-w` diz em que chamadas do sistema a thread principal dormiu, e por quanto tempo
(lido a cada 0,5 ms; `--waits` no `n64_bench.py`).

Quem abre o jogo, monta o core de teste em RAM e repõe tudo no fim é o `tests/device/n64_bench.py`
(`--state <arquivo>` põe o save state no console e o tira no fim).

## `state_scan.py`: o estado de cada jogo igual em 32 e 64 bits

```
.venv/bin/python -I tools/core-ab-harness/state_scan.py <pasta dos staterun> <core armv7 .so> \
    <core aarch64 .so> <pasta de jogos> [<pasta de jogos> ...] [--frames N] [--timeout S]
```

- Roda cada jogo das pastas nos dois builds (o `staterun` de cada arquitetura no contêiner
  `lume-builder:3.25-<arch>`, sob a QEMU), cada execução com uma pasta de sistema **vazia** (o core
  grava a NVRAM do jogo nela, e a execução seguinte começaria dela: a imagem mudava de uma
  execução para outra), estado no quadro N, e compara byte a byte.
- Veredito por jogo, citado pela posição: `SAME`, `DIFF` (mesmo tamanho, um valor de ponteiro no
  estado), `SIZE` (outro tamanho: um campo do tamanho de um ponteiro), `NOT OPENED` (o core recusa o
  *romset*), `TIMEOUT`. Sai com 1 se algum jogo der `DIFF` ou `SIZE`.
- Usado na 11.10 do `lume-link` (o `fbalpha2012_lume`, patches 0001 a 0007): a partida do netplay
  entre o GA36 e o R36S precisa do estado igual. Os `.so` vêm dos pacotes de `out/repo`
  (`tar -xzf` do `.apk`).

## `tmss_check.py`: prova do patch da BIOS do Mega Drive no `picodrive`

Compara o `picodrive` com o patch `aports/_lume_patches/libretro-picodrive/0001-*.patch`, o
mesmo core sem o patch e o `genesis_plus_gx`, em cada ROM dada:

```
.venv/bin/python -I tools/core-ab-harness/tmss_check.py <runner> <picodrive com patch .so> \
    <picodrive sem patch .so> <genesis_plus_gx .so> <pasta com bios_MD.bin> <rom> [<rom> ...]
```

- `off`: com a opção desligada, 1800 quadros com imagem e som idênticos ao core sem o patch.
- `screen`: com a opção ligada, a tela de licença nos quadros 60 e 120 tem a mesma forma que no
  `genesis_plus_gx` com a BIOS dele, e a BIOS passa o controle ao cartucho.
- `replay`: um estado salvo durante a BIOS, carregado duas vezes, refaz a passagem para o
  cartucho com as mesmas imagens.

Os cores para o PC: a fonte fixada no aport (`_commit`, tarballs em `.cache/distfiles`), com os
submódulos no lugar como no `prepare()` do APKBUILD, `make -f Makefile.libretro`; para a versão
com o patch, `patch -p1` antes. A saída cita as ROMs pela posição, nunca pelo nome.

## `spectra.py`: comparação objetiva do som

```
.venv/bin/python -I tools/core-ab-harness/spectra.py <pasta com os .wav>
```

Para cada jogo, compara cada arquivo com a referência (no estudo, o `genesis_plus_gx` com o
YM2612 Nuked, que é exato ao ciclo): nível, distância espectral (LSD), energia acima de 12 kHz
(onde aparecem *aliasing* e chiado) e o piso dos trechos quietos (aparece um nível DC). Os WAV
ficam em `cache/`, fora do git: são o som do jogo.
