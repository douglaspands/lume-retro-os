# Design

## Context

Medido em 2026-12-23, builds `20261223-182842` (GA36, boot 481) e `20261223-183045` (R36S, boot 75), tempo do kernel em segundos:

| Etapa | GA36 | R36S |
|---|---|---|
| Kernel até o `/init` | 1,24 | 2,16 |
| Initramfs até a raiz e os módulos montados | 1,79 (até 3,03) | 1,26 (até 3,42) |
| **Parada até a `ROMS` em `/storage`** | **5,13 (até 8,16)** | **2,68 (até 6,10)** |
| Até o `udevd` começar | 1,57 (até 9,73) | 2,59 (até 8,69) |
| Serviços até o frontend começar | 4,41 (até 14,13) | 6,99 (até 15,68) |
| Launcher pronto para o primeiro quadro | ~16,4 | a medir |
| Final da barra do splash | ~0,5 | ~0,4 |

Nos últimos 15 boots o GA36 ficou entre 14,0 e 15,2 s até o frontend, e o R36S, em 8, entre 14,9 e 15,7 s.

O que os dados indicam:

- **A parada do initramfs (causa provável, a confirmar na 2.1).** Entre as duas marcas o `init` só roda o `jq` num chroot para listar os sistemas do catálogo e cria pastas. Nos 6 boots do GA36 conferidos, a `ROMS` monta 0,15 s depois do `random: crng init done`; no R36S, 0,25 s depois. A `libjq` usa `getentropy`, que espera o gerador ficar pronto. No sistema já ligado o mesmo `jq` leva 0,05 s.
- **A serial.** O GA36 escreve o log a 115200 baud (~11 KB/s) e o kernel espera cada linha de console. As listas de pacotes dos slots ocupam 0,9 s entre 2,07 e 2,98 s; no R36S, a 1500000 baud, o mesmo trecho leva ~0,2 s.
- **O kernel do R36S** parte do `defconfig` do arm64: 208 opções `ARCH_*` e 51 MB sem compressão, que o U-Boot de fábrica lê inteiros do cartão antes do kernel. O do GA36 tem 8,9 MB.
- **O painel do GA36** ocupa 0,54 s dentro do kernel (0,60 a 1,13 s).
- **Antes do kernel** não há medida nenhuma.

Restrições: raiz imutável em slots com queda para `SLOTS.old`; bootloaders de fábrica; linha de comando fixa no kernel (`CMDLINE_FORCE`); logs completos no cartão; versões estáveis; nada pode deixar o console sem acesso pelo cabo.

## Goals / Non-Goals

**Goals:** tirar esperas antes de otimizar trabalho; medir cada passo com vários boots; manter a recuperação (console na tela, `SLOTS.old`, SSH pelo cabo) igual ou melhor.

**Non-Goals:** trocar o OpenRC ou o udev por outro sistema; mudar o desenho do splash; ganhar tempo retirando verificação do cartão marcado como sujo. O clock, que estava fora do escopo, entrou por pedido do usuário (D12).

## Decisions

**Escopo em 2026-12-24:** o usuário deu as otimizações por suficientes. A D8, a D9 e, na D11, tudo o que é kernel e initramfs ficam como desenho para a P-154; o resto está feito.

### D1. A medida é o primeiro quadro do launcher
O `lume-ui` grava em RAM o instante logo depois de apresentar o primeiro quadro (o usuário `game` não escreve no log do kernel), e o `bootlog` o transforma em evento; o formato está em `docs/LOGS.md`, "Tempos do boot". O campo atual (`frontend in <s>s from kernel`) continua com o mesmo texto, porque o `push`, o `integration_check.py` e o histórico o leem; o novo tempo entra depois dele, na mesma linha. *Alternativa:* só o início do frontend, como hoje; esconde os ~2 s do launcher.

### D2. A lista de sistemas é gerada no build
O build grava os ids do catálogo num arquivo de texto ao lado do `systems.json`, e o `init` o lê com o shell, sem `jq` nem chroot. Um teste compara os dois arquivos. *Alternativas:* trocar o `jq` por um que não peça números aleatórios (mais um pacote próprio); mover as pastas para depois do launcher (o índice precisa delas).

### D3. Semente guardada no cartão
Tirar o `jq` só remove quem espera hoje; outro programa pode ser o próximo a esperar. O initramfs usa o `seedrng` do OpenRC, que está na raiz do sistema (o busybox do initramfs não o tem), em segundo plano, com uma pasta da `ROMS` por cartão (`system/random/<id do cartão>`): ele troca a semente antes de creditá-la, então a mesma não vale duas vezes. Falha de leitura ou escrita vira uma linha de log e o boot segue. *Risco aceito:* quem lê o cartão lê a semente; o console não guarda segredo que dependa disso no boot. A primeira semente que vale é gravada pelo `bootlog`, depois do primeiro quadro do launcher. Falta provar no console (2.4) o crédito e a gravação no exFAT; se não funcionar, usa-se só a D2.

### D4. Serial quieta, log inteiro
O `loglevel` da linha de comando baixa para avisos e erros. O buffer do kernel, de onde sai o log do cartão, não muda. Um arquivo na `BOOT` (`verbose`) faz o `init` subir o nível assim que a monta, e o `rc-tee` deixa de copiar os serviços para a serial sem ele. As mensagens do kernel anteriores a esse ponto continuam só no log. *Alternativa:* tirar o console da serial; perderia os erros de quem depura pela UART.

### D5. Só o necessário antes do launcher
A ordem passa a ser declarada por necessidade: antes do frontend ficam os nós de vídeo e de entrada, `seatd`, `lume-input`, a configuração persistida e o mixer. O resumo de hardware vai para depois. A rede USB começa cedo mas deixa de ser `before frontend`: a prova de 3 falhas do launcher garante que o SSH pelo cabo não depende dele. Quem abre um jogo espera os serviços que o jogo usa (D6). *Alternativa:* lançar o `lume-ui` direto do initramfs; ganharia mais, mas faria duas formas de iniciar a sessão. Só volta à mesa se a meta não for alcançada, com decisão do usuário.

### D6. O jogo espera, não o launcher
Se um serviço que o jogo usa ainda não terminou, o `lume-run` o espera com prazo, já com a tela de carregamento. O caso comum não espera nada.

### D7. Udev sem o `settle` global
O frontend hoje vem depois do `udev-settle`, que espera todos os dispositivos. A tarefa 4.1 mede quanto isso custa e quais nós o launcher usa; a 4.2 troca a espera global pela espera desses nós. Os módulos que não são de tela, controle, som ou cartão (por exemplo, o codificador de vídeo do R36S) carregam depois.

### D8. Kernel: tirar com prova, um grupo por vez
O R36S passa a ter só a plataforma Rockchip e os drivers do console e dos clones importados; o GA36 perde NFS, CAN e o que mais a lista mostrar sem uso. Cada corte sai como build `--experiment`, para o `latest` nunca apontar para um kernel não provado. O alvo principal no R36S é o tamanho lido pelo U-Boot. Os dongles USB que funcionam hoje (Wi-Fi, Bluetooth, controles) ficam na lista do que não pode sair, e os 169 DTBs convertidos definem os drivers que ficam.

### D9. O tempo antes do kernel
Os dois processadores têm um contador de 24 MHz que o kernel lê desde o começo. Se o bootloader não o zera, o valor no início do kernel dá o tempo desde a energia. A 1.3 confere isso contra um vídeo do aparelho ligando. O que se pode mudar sem trocar o bootloader (tamanho do kernel, ordem dos arquivos na `BOOT`, esperas do `boot.ini`) entra no grupo 6.

### D11. O boot em vários núcleos (pedido do usuário, 2026-12-23)
Os 4 núcleos estão ligados desde ~0,01 s no GA36. O cartão não é o limite: no R36S, 19 minutos depois de ligar, ele tinha lido 45 MB no total, com 3,2 s de cartão ocupado, contra 15 a 16 s só até o frontend. O que é fila hoje e o que fazer:

| Etapa | Hoje | Proposta | Tarefa |
|---|---|---|---|
| Descompressão do sistema (squashfs) | um bloco por vez em cada slot (`SQUASHFS_DECOMP_SINGLE` nos dois kernels), mesmo com vários serviços lendo | um descompressor por núcleo (`DECOMP_MULTI_PERCPU`); custa alguma RAM por núcleo e por slot, a medir no GA36 (512 MB) | 3.4 |
| Drivers do kernel | um por vez; o painel do GA36 segura 0,54 s | os drivers lentos da 1.4 em paralelo (`driver_async_probe=` na linha de comando), nunca o cartão nem o que muda a numeração dos dispositivos | 3.4 |
| Initramfs | um script em fila | montar a raiz e preparar a `ROMS` ao mesmo tempo quando a escolha do DTB já está feita; antes dela não, porque ela pode reiniciar o kernel | 2.5 |
| Serviços | já em paralelo (`rc_parallel`), mas presos por dependências em cadeia | cortar as dependências que não são reais | 4.2 |
| Launcher | carrega depois de todos os serviços, numa thread | ler as bibliotecas dele para a memória num processo de fundo desde que a raiz monta, e abrir o vídeo e ler os dados em threads separadas | 2.5, 5.2 |

A 4.1 mede o uso de cada núcleo por etapa: onde os 4 estão ocupados, dividir mais não ajuda. Paralelismo que só troca a ordem da espera sai pela regra da D10. *Alternativa:* fixar tarefas em núcleos; o escalonador já as distribui, e fixar atrapalha quando uma termina antes.

### D10. Como se decide que uma mudança fica
Cada passo é medido com 5 boots por build no mesmo cartão e console, e fica se a mediana melhora mais que a variação entre boots, sem falha nova no log. Um passo sem ganho medido é desfeito.

### D12. Clock máximo em toda tela de carregamento (pedido do usuário, 2026-12-23 e 24)
O boot roda no clock máximo até o primeiro quadro do launcher, e a abertura e a saída de um jogo também, com teto de 30 s em cada caso (`lume-power`, `loading on|off`). Depois disso valem os perfis de sempre: `menu` no launcher e o do jogo, com o `schedutil`. No boot do R36S o ganho foi de 0,13 s, igual à variação; ficou porque o usuário quer o clock máximo em todos os splashes. Na abertura de um jogo o ganho é claro (tabela abaixo).

### D13. Fontes pequenas no começo
O `fontdue` prepara todas as letras do arquivo ao abri-lo, e a Roboto inteira custava de 0,2 a 0,6 s de um núcleo no launcher, nas telas de carregamento e no menu do jogo. O pacote leva também cópias só com as letras latinas e os sinais dos nossos textos (`fonts/latin/`, 25 KB em vez de 400), com o mesmo desenho e as mesmas medidas (1.705 comparações por fonte, todas iguais). Um texto com outra letra, como o nome de um jogo em grego ou cirílico, carrega a fonte inteira na hora.

## Resultados (2026-12-24, builds de experimento)

Primeiro quadro do launcher, em segundos do início do kernel, mediana de 5 boots:

| Build | O que entrou | R36S | GA36 |
|---|---|---|---|
| `20261223-231621` | initramfs sem o `jq`, semente, serial quieta | 16,89 | 12,21 |
| `20261223-235014` | dependências dos serviços, mapa do OpenRC pronto | 15,07 | 10,95 |
| `20261224-001254` | udev em duas partes (D7) | 12,37 | 10,19 |
| `20261224-002023` | as três fontes em paralelo | 11,96 | — |
| `20261224-003315` | listas em paralelo, o resto depois do primeiro quadro | 10,72 | — |
| `20261224-004046` | clock máximo no boot (D12) | 10,59 | 8,18 |
| `20261224-023150` | fontes pequenas (D13), logos em paralelo | 10,31 | 7,94 |
| `20261224-025302` | bibliotecas do launcher lidas em segundo plano desde o primeiro serviço (D11) | **9,89** | **7,53** |
| `20261224-115124` | build normal, com tudo acima (o `latest`) | **9,79** (9,74 a 9,88) | **7,58** (7,42 a 7,61) |

**Build normal nos dois (tarefa 7.1, 2026-12-24):** kernel e initramfs iguais aos do `025302`; a única diferença de pacote é o core de N64. 5 de 5 boots em cada um, PC alcança o console por USB (100 pings, 20 de 20 conexões, 32 MB com SHA256 igual em cada sentido), NES e N64 abrem e voltam ao launcher. O evento `link FAIL search: no center` de alguns boots é a procura de outro console Lume com o PC no cabo: esperado.

O GA36 cumpre a meta de 8 s (7,25 a 7,59 nos 5 boots). O R36S fica 1,9 s acima dela, aceito pelo usuário em 2026-12-24 (a spec passou a pedir 10 s no R36S): o kernel leva 2,16 s até o `/init` (1,27 no GA36), os serviços 5,20 s e o launcher 1,09 s.

A leitura antecipada (`/usr/libexec/lume/readahead`, 26 MB, a Mesa quase toda) divide o cartão com os serviços: o frontend começa 0,2 a 0,3 s mais tarde e o launcher leva 0,6 a 0,7 s a menos. Ganho líquido de 0,43 s no R36S (variação 0,17) e 0,41 s no GA36 (variação 0,34). Ela fica nos serviços, e não no initramfs como a D11 previa: a 2.5 deve comparar com esta.

Jogos, com o cache de disco limpo antes de cada abertura, mediana de 3 (ms; antes = `004046`, depois = `015707`, com as mesmas mudanças menos os logos):

| Sistema | R36S abrir | R36S voltar | GA36 abrir | GA36 voltar |
|---|---|---|---|---|
| NES | 7230 → 6468 | 989 → 629 | 7013 → 6725 (na variação) | 803 → 607 |
| Mega Drive | 7341 → 6537 | 1005 → 641 | 7218 → 6966 | 847 → 613 |
| GBA | 8744 → 7825 (na variação) | 1057 → 657 | 8881 → 8465 (na variação) | 895 → 652 |
| PSX | 10781 → 9778 | 1022 → 629 | 10620 → 10164 | 874 → 603 |
| N64 | 8145 → 7977 (na variação) | 969 → 617 | — | — |
| PSP | sem medida do primeiro quadro | 980 → 632 | — | — |

A tela de carregamento aparece em ~0,15 s no R36S (antes ~0,6). Dos ~6,5 s que sobram, ~3 s passam antes de o RetroArch começar a carregar o core, com o cache vazio: não investigado.

**Conferido nos dois consoles com o `023150` (USB e jogo de novo com o `025302`):** PC alcança o console por USB depois de todos os boots (100 pings sem perda, 20 de 20 conexões SSH, 32 MB com SHA256 igual em cada sentido); listas do launcher e do RetroArch atualizadas depois do primeiro quadro (`lists_check.py`, sem falha). Com o `015707`, jogo aberto alguns segundos depois do launcher com imagem, som, controle e pasta de saves (`early_game.py`, 2 boots em cada um). O teste pelo cabo não alcança o primeiro segundo: a rede USB só responde 3 a 5 s depois do launcher.

**Launcher por etapa no boot (ms):** R36S com o `004046`: SDL ~240, janela ~890, renderizador ~260, primeiro quadro ~490; com fontes pequenas e logos em paralelo: 227, 735, 241 e 367. GA36 com o `015707`: 252, 419, 244 e 532. Com a leitura antecipada (`025302`), o R36S: 155, 308, 199 e 305.

**Logos em paralelo (D10):** R36S sem diferença além da variação; GA36 −0,09 s na etapa do launcher, com variação de 0,06. Ficam.

**Launcher falhando 3 vezes (R36S, `115124`, `tests/device/frontend_fails.py`):** com um launcher que só falha, a sessão desiste e mostra o erro, o PC abre 20 de 20 conexões SSH, e volta a conectar 6,6 s depois de o serviço do USB recomeçar sem launcher. A falha foi provocada com o sistema já ligado, não desde o boot: a troca do programa fica na RAM e some ao reiniciar.

**Modo `verbose` (R36S, `115124`, 1 boot):** nível da serial 8 em vez de 5, 4.765 bytes dos serviços na serial em vez de 107, primeiro quadro em 9,75 s (igual), log do cartão completo nos dois modos (463 e 462 linhas). Medido pelo contador do kernel, sem um cabo na UART.

**Registro de um dado falso:** o `logd start` rodado à mão no R36S em 2026-12-23 gravou um evento de boot que não existiu e somou 1 ao contador de boots.

## Risks / Trade-offs

- [Kernel ou initramfs que não sobe] → build `--experiment`, um console por vez, o outro com o build bom; `SLOTS.old` cobre os slots, mas **não** o kernel: a volta de um kernel ruim é pelo cartão no PC, por isso essas provas só com o usuário por perto.
- [Serviço que chega tarde e um jogo sem som ou sem save] → D6 e um teste que abre um jogo no primeiro segundo.
- [Sem o resumo e sem a serial, um defeito fica mais difícil de ver] → log completo no cartão, erros nos dois lugares e o arquivo `verbose`.
- [Driver cortado que um clone usa] → lista tirada dos DTBs importados, com teste no build.
- [Muitos reboots remotos] → o GA36 já ficou desligado uma vez depois de um reboot; as séries rodam com o usuário avisado.

## Migration Plan

Cada grupo entra por `lume push`, primeiro em um console. Volta: `lume push --build <anterior>`; para o kernel, o mesmo pelo cabo, ou o cartão no PC se ele não subir. Um cartão antigo sem a semente ou sem a lista de sistemas sobe como hoje.
