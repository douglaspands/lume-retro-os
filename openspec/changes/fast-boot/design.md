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

**Non-Goals:** trocar o OpenRC ou o udev por outro sistema; mudar o desenho do splash; ganhar tempo retirando verificação do cartão marcado como sujo; clock fora do perfil `boot` atual.

## Decisions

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

## Risks / Trade-offs

- [Kernel ou initramfs que não sobe] → build `--experiment`, um console por vez, o outro com o build bom; `SLOTS.old` cobre os slots, mas **não** o kernel: a volta de um kernel ruim é pelo cartão no PC, por isso essas provas só com o usuário por perto.
- [Serviço que chega tarde e um jogo sem som ou sem save] → D6 e um teste que abre um jogo no primeiro segundo.
- [Sem o resumo e sem a serial, um defeito fica mais difícil de ver] → log completo no cartão, erros nos dois lugares e o arquivo `verbose`.
- [Driver cortado que um clone usa] → lista tirada dos DTBs importados, com teste no build.
- [Muitos reboots remotos] → o GA36 já ficou desligado uma vez depois de um reboot; as séries rodam com o usuário avisado.
- [A meta de 8 s depende de estimativas] → a 1.4 refaz a conta com as medidas; se a meta mudar, o usuário decide.

## Migration Plan

Cada grupo entra por `lume push`, primeiro em um console. Volta: `lume push --build <anterior>`; para o kernel, o mesmo pelo cabo, ou o cartão no PC se ele não subir. Um cartão antigo sem a semente ou sem a lista de sistemas sobe como hoje.
