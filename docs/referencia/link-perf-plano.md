# Desempenho das partidas: plano da visita e melhorias (2026-12-30)

Feito só com leitura de código e dos registros antigos. **Nada aqui foi medido nesta rodada.** "Lido" é o que está no
código; "estimado" é conta minha.

## Os dois consoles jogam juntos com as imagens de hoje?

Pelo código, sim (falta a prova no aparelho). O netplay compara a versão 1.22.2 e o protocolo, iguais no r142 e no r143,
e uma diferença só gera aviso. Os cores que trocam estado têm as mesmas fontes nas duas imagens: onde o número do
pacote difere (Mega Drive, MSX, N64, 32X), os dois foram compilados depois do último patch daquele core.
**Risco para depois:** o convite compara a versão do core escrita no `.info`, não a do pacote; dois consoles com imagens
de dias diferentes e estados diferentes passariam pelo convite. Fica como melhoria 6.

## Visita aos dois no cabo do PC: ~90 min (estimado: ~31 min de partida e ~1,5 min por troca de jogo)

Ordem da coordenadora (30/12). O r144 roda da RAM (`--retroarch-bin`); nada é gravado nos consoles.

1. ~3 min: copiar os registros do GA36 (ele guarda só 30 partidas), nenhum jogo aberto, cartões conferidos, temperatura.
2. ~5 min: um sistema leve sozinho (`--only`); conferir que nenhum arquivo do cartão mudou e que um botão para tudo.
3. ~45 min: a suíte com as imagens instaladas e a configuração de 23/12, sem o PS1. É a base; repetir o que ficar
   abaixo de 98%. Sai por sistema: velocidade dos dois, quadros refeitos, paradas, ida e volta e falhas de som.
4. ~8 min: três sistemas com o r144 nos dois, um deles com estado grande (o tamanho sai no registro do passo 3).
5. ~3 min: o sistema de estado grande com o r144 só no GA36 (`--retroarch-on ga36`) e o instalado no R36S: a
   partida abre e os dois jogos ficam iguais? É o caso de quem atualiza um console só.
   ~12 min: o R36S sozinho, sem partida, num dos três sistemas: r142 (instalado), r143 e r144 na ordem A, B, C, C, B, A,
   os mesmos quadros (`driver_ab.py --watch`, começando a 58 C). A imagem do R36S tem o r142, e o r143 mudou o caminho do
   quadro até a tela: assim essa mudança não se mistura com a do netplay. O r143 usado é a compilação da sessão do
   driver, de antes do limite de 24 MB por quadros muito grandes.
6. ~8 min: PS1 com o r144, R36S no centro: `--only psx --include-paused --min-free 60 --hold 300`. O próprio console
   fecha o jogo do teste se a memória livre ficar abaixo de 60 MB (lida a cada segundo). Contar "waited N frames with
   its states full" com o cabo bom: o esperado é zero ou quase.
7. ~3 min: saves e estados iguais aos de antes, nada do teste montado nos consoles.

**O que para tudo:** 80 C no sensor mais quente, um erro novo de cartão no registro do kernel, um botão apertado, um
jogo aberto por alguém ou o console sem resposta. Com calor, cartão ou pouca memória, o próprio console fecha o jogo do
teste, sem esperar o PC; um jogo do usuário nunca é fechado. Pouca memória acaba só com aquela partida.

**O que esta visita mede:** velocidade, processador, memória, som, quadros refeitos e se os dois jogos ficam iguais.
**O que ela não mede:** o cabo direto. Aqui cada pacote vai de um console ao PC e do PC ao outro, por dois cabos e um
programa no meio, e nenhum console faz o papel de quem dá energia. A ida e volta, as paradas do cabo e o ganho da
melhoria 1 só saem com o cabo direto; os números de espera daqui não valem para ele.

A suíte foi corrigida antes: a partida usa cópias na RAM (o cartão só é lido), nunca fecha jogo do usuário, e para tudo
se alguém abrir um jogo ou apertar um botão. Provado só no PC, com o script de abertura real e um RetroArch de mentira.

**PS1 com a imagem instalada: não medir com o GA36**, nem como membro. Sobram ~298 MB com um jogo de PS1 aberto (4 amostras dos registros)
e o netplay instalado reserva 62 estados de 4,25 MB, 264 MB: ficam ~34 MB. Só com o r144 (passo 6).
GA36 no centro só depois desse resultado.

**Cabo direto (~10 min, com o usuário):** `tests/device/link_direct.sh` no R36S mede a ida e volta com e sem a espera da
melhoria 1 (A, B, B, A) e devolve o valor original.

## Resultado da visita (31/12/2026, 2h27 a 3h27)

> **⚠ Números sob suspeita.** Cada partida da suíte deixava um vigia vivo em cada console, e eles se acumularam: de 1
> às ~2h30 a 27 no GA36 e 29 no R36S às ~3h25. Com 29, o R36S parado gastava 31% dos quatro núcleos; sem eles, 1,1%.
>
> - **Não valem, medir de novo:** velocidade, som e calor do N64 (~17 vigias a mais no R36S), do Game Boy (~20) e do
>   PS1 (~22), e a comparação de velocidade e som entre o r143 e o r144.
> - **Repetir para confirmar:** as falhas de som com a conferência ligada e desligada, e as do SNES no GA36. Elas não
>   cresceram com os vigias (Mega Drive 78 e 71, arcade 40 e 39, SNES 23 e 20 no GA36, na primeira e na segunda rodada).
> - **Continuam valendo:** a memória livre do PS1, a sincronia e o que foi achado no PC.
>
> Corrigido: o vigia se encerra com a partida e com a conexão, é um só por console, e a suíte não começa se houver outro
> vivo. Provado no PC, no busybox do Alpine e, às 5h, nos dois consoles (abaixo).

Tudo pelo cabo do PC: vale para comparar as versões entre si, não como velocidade do cabo direto. Uma rodada de cada.

**Base, r143 nos dois:** 12 de 14 sistemas passaram. O N64 ficou em 46 de 50 quadros no R36S (o limite dele é 85%), com
centenas de falhas de som. Reprovados: Game Boy Color, por erro do teste (o cabo do core se religa no mesmo segundo do
corte, e o teste não vê os dois desligados), e arcade, no limite de bytes diferentes. NES também passou com as versões
instaladas (r142 e r143).

**r144 (0041 e 0042):**

- SNES, Mega Drive e arcade: velocidade, sincronia e som iguais aos do r143.
- PS1, memória livre mínima no R36S (centro): 144 MB com o r142, 555 MB com o r144. GA36 com o r144: 238 MB.
- Só no GA36, com o R36S no r142: a partida de PS1 abriu e ficou em sincronia por 49 s, com 5 estados reenviados.
- PS1 com r144 nos dois, 5 min: em sincronia, mas 54,5 de 60 quadros, mais de 3000 falhas de som em cada console, trava
  a cada 10 s, 2687 quadros de espera com a fila cheia no GA36 e 78 C no R36S. **Continua pausado** até uma medida sem os vigias.

**Falhas de som na partida, causa principal:** a cada 600 quadros (`netplay_check_frames`) o membro compara o estado com o
do centro. Nesses cores alguns bytes sempre diferem; isso conta como dessincronia, o centro reenvia o estado inteiro e o
membro refaz 11 a 39 quadros de uma vez (130 a 270 ms no GA36). Falhas em 45 s, com a conferência ligada e desligada:

| Sistema | GA36 ligada | GA36 desligada | R36S ligada | R36S desligada |
|---|---|---|---|---|
| Mega Drive | 46 | 3 | 23 | 6 |
| Arcade | 39 | 6 | 3 | 1 |

NES, PC Engine e Atari, em que os estados batem, têm zero. O SNES também bate e teve 20 a 23 no GA36: outra causa, não
achada. Desligar a conferência não serve como conserto, porque ela também corrige dessincronia de verdade: o caminho é
achar esses bytes e tirá-los da comparação, ou corrigir o core.

**Em aberto:** Game Boy a 55 de 60 quadros e 160 falhas de som no R36S com o r144, sem medida com o r143 (o cabo dele é
do core; ida e volta de 11 ms pelo PC); GBA não rodou (o texto da configuração acha dois jogos); o jogo sozinho não foi
medido para comparar o som.

**Erro do teste, corrigido:** o launcher mostra os dois cartões numa lista só e o teste contava só o cartão 1. Duas vezes
o jogo vizinho abriu no R36S com as configurações do usuário; nenhum save mudou por isso. Agora a posição conta os dois
cartões, e um jogo diferente do pedido nem começa (provado só no PC). A parada por botão funcionou no aparelho.

## Segunda visita (31/12/2026, 4h54 a 5h24): medida limpa

Uso parado de ~1% nos dois antes e depois, 0 vigias após as 13 partidas, no máximo 62 °C no R36S e 58 °C no GA36. Pelo
cabo do PC, 30 s por partida, na ordem r143, r144, r144, r143:

| Sistema | qps, r143 | qps, r144 | Falhas R36S, r143 / r144 | Falhas GA36, r143 / r144 |
|---|---|---|---|---|
| Game Boy (59,7) | 56,7 e 53,2 | 54,4 e 54,9 | 173, 167 / 167, 173 | 0 / 0 |
| SNES (59,9) | 59,0 e 59,1 | 59,1 e 59,2 | 0, 1 / 0, 0 | 10, 7 / 5, 4 |
| Mega Drive (59,9) | 58,5 e 58,7 | 58,5 e 58,8 | 10, 10 / 16, 11 | 36, 37 / 36, 37 |

O qps é o do console mais lento. As duas versões empatam; duas partidas por lado não mostram diferença pequena. O Game
Boy é lento no R36S também sem os vigias. Arcade, N64 e PS1 não foram medidos de novo.

## Consertos nos cores, provados no PC

Provas com `staterun rollback` (volta de 3 quadros, conferência em cada quadro) e com o x86; só o do Game Boy rodou nos consoles.

| Core | O que faltava | Antes | Depois |
|---|---|---|---|
| Arcade, CPS-1, CPS-2, Neo Geo | partes do estado, e o tipo do YM2610, trocado por um `=` no lugar de `==` | diferença em todos | 0 em 600 |
| 32X (PicoDrive) | estado do FM, da fila do VDP e dos dois SH2; a carga jogava fora o código compilado | 600 de 600 | 0, menos um jogo (SRAM) |
| Mega Drive, Master System | bandeiras de sprite no quadro sem imagem; "ocupado" do YM2612; botão de pausa | 6 de 10 jogos e o Master System | 0 em 1200 |
| Game Boy (Gambatte) | ver abaixo; este também medido nos consoles | | |

- **SRAM:** nenhum core a põe no estado. Se o jogo a grava num quadro que é desfeito, os dois lados podem diferir. É raro
  e já era assim.
- **YM2610:** muda o som do jogo sozinho em 2 dos 12 jogos de Neo Geo do conjunto que rodam (100 s cada); a imagem, em nenhum.
- **PicoDrive e Genesis Plus GX** precisam do perfil treinado de novo antes de entrar numa imagem.

**Game Boy, a causa dos 11 ms:** quem manda o byte para até a resposta, e o outro console só olhava o cabo enquanto a
emulação dele rodava, poucos ms de cada quadro. A espera era a distância entre as duas telas, e não o cabo: com telas a
8 ms, 8,0 ms por resposta. Agora uma linha à parte responde enquanto o jogo dorme, com o mesmo byte que ele daria no
quadro seguinte: 0,1 ms. Também foi corrigida a perda de bits quando o jogo lê a porta no meio da transferência. Teste:
`tests/gambatte/run_tests.sh`. Nos consoles (31/12, 6h15, um jogo, 30 s por partida, core antigo e novo da RAM, r144):

| Core | qps R36S | Falhas de som R36S | Resposta do cabo |
|---|---|---|---|
| antigo | 52,6 e 59,0 | 161 e 161 | 12,8 e 12,5 ms |
| novo | 58,0 e 59,2 | 2 e 8 | 5,0 e 4,9 ms |

O painel do R36S dá 59,02. GA36: 60,0 e 0 falhas nas quatro. Falta uma troca de verdade jogada por alguém.

## O relógio dos dois consoles (RetroArch 0043, r145)

O R36S segue o painel (59,02 Hz). O painel do GA36 (55,13 Hz) está longe do ritmo dos jogos, então ele segue o som (60,1 no
SNES). Com o R36S de centro, o GA36 se adiantava ~1 quadro por segundo durante toda a partida. A espera que o centro pede só
esvaziava o buffer de som, e o jogo corria para enchê-lo. Quanto mais adiantado, mais quadros ele refaz a cada botão do outro:
no Mega Drive das 5h, 16, 20 e 27 quadros, a última vez com 219 ms parado.

Agora quem está adiantado estica o som pela diferença dos dois, no máximo 2,5%, e o jogo desacelera junto. No PC
(`tests/retroarch/netplay_pace.py`, relógios de 60,1 e 59,02):

| Caso | Quadros refeitos por volta, sem | com |
|---|---|---|
| membro mais rápido | 4 a 41 em 40 s | 5, depois 3 |
| centro mais rápido | ~4,5, com o membro acelerando em rajadas | 5, depois 3 |
| relógios iguais | 2 | 2, sem esticar nada |

- **Limite:** depois de uma parada, a volta ao normal é aos poucos: ~15 a 20 s para 150 ms, ~40 s para 300 ms. Antes não vinha.
- **Tom:** o GA36 fica 1,8% mais grave em partida, igual ao que o R36S já toca.

Nos consoles (31/12, 7h24 a 7h48, da RAM, ordem A, B, B, A, 60 s, pelo cabo do PC; "direita" apertada no centro de vez em
quando). R36S de centro; números do GA36, salvo onde diz:

| | SNES r144 | SNES r145 | Mega Drive r144 | Mega Drive r145 |
|---|---|---|---|---|
| Falhas de som | 72 e 68 | 0 e 0 | 67 e 68 | 0 e 1 |
| Esperas por segundo | 5,8 e 5,5 | 0,1 e 0,2 | 4,4 e 4,4 | 0,0 e 0,1 |
| Quadros refeitos por volta | 10,7 e 9,9 | 2,5 e 2,5 | 8,2 e 8,0 | 2,6 e 2,5 |
| Tempo de uma volta, média | 63 e 58 ms | 15 e 16 ms | 62 e 60 ms | 22 e 20 ms |
| Pior média de volta em 5 s | 80 ms | 22 ms | 103 ms | 33 ms |
| Falhas de som no R36S | 0 e 0 | 0 e 12 | 0 e 0 | 0 e 0 |

Médias sem os 5 s da entrada. O registro não guarda a volta mais longa sozinha, só a soma de cada 5 s.

- **As 12 falhas do R36S:** não vêm do 0043; ver a seção seguinte.
- **Sozinho (SNES, 40 s, 2 vezes cada):** empate. GA36 60,15 qps nos quatro; R36S 59,23 com o r144 e 59,20 com o r145; 0 falhas.
- **GA36 de centro (SNES, 1 vez cada):** sem falhas, sem volta e sem espera depois da entrada, nos dois. O r144 mantinha os dois
  a 60,1; o r145 os leva a 59,1, o ritmo do painel do R36S.

Outros sistemas (31/12, 9h29 a 9h49, um jogo e uma partida de 60 s por versão), falhas de som:

| | GA36 r144 | GA36 r145 | R36S r144 | R36S r145 |
|---|---|---|---|---|
| NES | 72 | 0 | 0 | 0 |
| PC Engine | 67 | 2 | 16 | 16 |
| Arcade | 79 | 9 | 0 | 0 |
| 32X | 108 | 123 | 70 | 77 |

No 32X as falhas são dos reenvios do estado: o PicoDrive da imagem perde a sincronia em toda verificação (cada 600 quadros).
O conserto dele (0003-state) foi provado na seção "Os cores novos numa partida".

## A parada quando o outro console entra (RetroArch 0044, r146)

Em todas as 8 partidas de SNES com o r145, o R36S teve 12 ou 13 falhas de som num bloco só, no quadro em que manda o estado
do jogo a quem entrou. A contagem do teste às vezes começava depois: daí o "0 ou 12". No PC Engine o r144 tem o mesmo bloco.

O RetroArch comprimia o estado no nível 9 do zlib, com o jogo parado. No nível 1, em 16 estados reais no PC, leva um quinto
do tempo ou menos, por até 8 KB a mais. Nos consoles, com o r146 (uma partida cada):

| | Falhas na entrada, antes | com o r146 | Tempo para comprimir |
|---|---|---|---|
| SNES (565 KB) | 12 ou 13 | 0 | 33 e 38 ms |
| PC Engine (81 KB) | 16 | 0 | 10 ms |

- O r144 e o r146 leem o estado um do outro (no PC, nos dois sentidos, com 256 KB e 4,25 MB).
- Um estado que não comprime ocupa metade do espaço reservado. O N64 não usa este caminho.
- O log mostra tamanho e tempo: "Lume: a state of ... bytes packed in ...".

## Os cores novos numa partida (31/12, 10h19 a 10h32)

Genesis Plus GX e PicoDrive com os consertos do estado, o filtro de pontos em faixas e o perfil treinado; RetroArch r146;
R36S de centro; uma partida de 60 s por linha. Nenhuma perda de sincronia.

| | Filtro | Falhas R36S | Falhas GA36 | GA36 refazendo quadros |
|---|---|---|---|---|
| Mega Drive | ligado | 0 | 0 | 5 ms por segundo |
| Mega Drive | desligado | 0 | 0 | 6 ms por segundo |
| 32X, jogo das medidas anteriores | ligado | 0 (r144: 70) | 0 (r144: 108) | 0 |
| 32X, outro jogo | ligado | 0 | 5 | 7 ms por segundo |
| 32X, outro jogo | desligado | 0 | 6 | 8 ms por segundo |

- O filtro não pesa na partida.
- As falhas do GA36 no 32X são espalhadas. Causa provável, não provada: 11 a 13 ms por quadro refeito, em voltas de 2 a 4.
- O "outro jogo" não tem medida com o core antigo. Os jogos do filtro foram escolhidos pela medida no PC, sem conferir a tela.

## O quadro refeito, sem desenhar, e o estado do arcade (provado só no PC, 31/12)

As falhas de som do GA36 caem nos segundos das voltas. O RetroArch refaz de 2 a 4 quadros de uma vez e avisa que não
vai mostrá-los, mas o PicoDrive e o FBAlpha2012 desenhavam todos: por quadro, 11 a 13 ms no 32X e 15 a 18 ms no jogo
de arcade medido.

**O pulo** (`libretro-picodrive` 0004, `libretro-fbalpha2012` 0012). Tempo do quadro refeito no PC:

| onde | antes → depois | estado | imagem mostrada |
|---|---|---|---|
| 32X (5 jogos, filtro da trama ligado) | −30 a −48% | 0 diferentes | igual a sem o pulo |
| Sega System 16B (1 jogo) | −61% | 0 diferentes | igual a sem o pulo |
| CPS-1 (6 dos 7 jogos) | ~−45% | 0 diferentes | igual a sem o pulo |
| CPS-2 e Neo Geo | não pulam | 0 diferentes | igual a sem o pulo |

O CPS-2 e o Neo Geo ficam fora porque o filtro que junta o que pisca guarda os dois quadros anteriores. Com o pulo,
eles seriam os do palpite errado: até meia tela errada por um quadro. As outras placas também desenham tudo: em
algumas, desenhar escreve na RAM do jogo.

**Provar sempre com o jogo em andamento** (`staterun ... rollback 3600 1800 3 -c -p`). Na demonstração o palpite
errado nunca aparece na tela, e nem o defeito acima nem os de baixo apareceram.

**Estado incompleto** (`libretro-fbalpha2012` 0013, versão do core `lume2`). Com ficha e botões, 4 jogos davam outro
estado depois de uma volta (de 679 a 1800 de 1800 quadros). Numa partida isso é o estado inteiro reenviado, com um
buraco no som. Causas: no CPS-1, o banco de memória do Z80 do som não era remontado; nas placas do `d_tmnt.cpp`, bits
guardados em variáveis escondidas. Agora são 0 em 32 jogos. O estado tem o mesmo tamanho e os antigos abrem.

**Sem estado:** 2 jogos da placa Irem M72 não têm função de estado neste core (tamanho 0). O RetroArch não prepara a
partida sem ele, e salvar estado também não funciona. Lido no código, não visto no aparelho.

Falta a medida nos consoles, com e sem o pulo.

### Uma falha do pulo no PicoDrive, corrigida (2027-01-02, só no PC)

Se o jogo apaga a tela no meio do quadro, o core guarda a linha em que isso aconteceu, e só o desenho a limpava. Com o
pulo ela ficava no estado: 768 de 1800 quadros diferentes em 1 de 16 jogos. Agora são 0 nele, e os outros não mudaram.

### O filtro novo da imagem (D19 e D20 da `game-integrity-effects`)

Conferido na versão `772e05e7`: o filtro lê o quadro pronto e não toca no jogo.

- **Som e estado iguais** com o filtro inteiro, pela metade e desligado, após 5400 quadros: Mega Drive e Master System no
  Genesis Plus GX (11 jogos), Mega Drive e 32X no PicoDrive (16 jogos).
- **Partidas de 32X no PC**, dois RetroArch, filtro ligado e pulo corrigido, 30 s: 5 de 5 jogos sem perda de sincronia
  (de 64 a 78 conferências iguais, nenhuma diferente).
- **Versão final** (`9e735b65` no PicoDrive, `c391b844` no Genesis Plus GX): tudo igual de novo, e 5 de 5 partidas de 32X.
- **Arcade** (`7865deb7`): som e estado iguais em 21 de 21 jogos de CPS-2 e Neo Geo. Para comparar dois processos é preciso
  fixar a hora e dar a cada um uma pasta sem os `.fs` e `.nv` do outro: o core grava neles a memória da placa.
- **Limite:** foi x86.

### O controle do Mega Drive depois de uma volta (Genesis Plus GX 0006)

O jogo lê o controle mexendo numa linha da porta, e o de 6 botões conta quantas vezes ela mudou. Nada disso estava no
estado: no primeiro quadro depois de carregar, o jogo podia ler botões que ninguém apertou. Numa partida isso acontece a
cada palpite errado. Provas, no PC:

| prova | resultado |
|---|---|
| quadros diferentes depois das voltas, jogo 9 | 1166 de 1200 → 0 |
| partida de 25 a 30 s, jogo 9 | 12 a 33 perdas de sincronia → 0 |
| estado do core antigo no novo, e do novo no antigo | 34 de 34 iguais ao core sem o patch, cada um |
| jogo sozinho, 2400 quadros | 34 de 34 iguais |
| armv7 e aarch64, e o estado de um no outro | 6 de 7; o outro já falhava (14.9) |

Os testes com um jogador não viam isso. `staterun -j` aperta botões dos dois jogadores, `-m` imita a partida em processos
separados, e `rollback -l QUADRO` mostra que variáveis do core uma carga não repõe.

### A janela de 2027-01-02, 2h01 às 2h48 (GA36 e R36S)

R36S no centro, partidas de ~55 s pelo proxy do PC, cores sem perfil treinado. A = sem o pulo, B = com. A partida do A/B
começa de um estado salvo.

| caso | falhas de som no GA36 | custo de um quadro refeito no GA36 |
|---|---|---|
| arcade A | 20, 23 | 18,6 e 18,4 ms |
| arcade B | 2, 6, 6 | 7,6, 8,0 e 7,7 ms |
| 32X A | 1, 5 | 14,2 e 12,9 ms |
| 32X B | 2, 2 | 10,7 e 10,6 ms |

Nenhuma perda de sincronia, nenhuma falha de som no R36S, ~59 fps, no máximo 69 C no R36S e 60 C no GA36. Foi um jogo por
sistema. Neo Geo e CPS-2 continuam desenhando os quadros refeitos.

Mega Drive, 5 ou 6 conferências do estado em cada partida:

| jogo | core | arquivo no GA36 | resultado |
|---|---|---|---|
| 9 | com o patch 0006 | estragado | 5 perdas de sincronia |
| 9 | instalado | estragado | 5 perdas, nos mesmos quadros |
| 9 | com o patch, treinado | bom | em sincronia |
| 9 | instalado | bom | em sincronia |
| 4 e 10 | com o patch, treinado | o do cartão, igual ao do R36S | em sincronia |

- "Estragado" é como o GA36 lê o arquivo (erro de CRC): pode ser o arquivo ou a leitura, pois este cartão tem páginas fracas.
- **O jogo tem de ser o mesmo:** uma perda de sincronia em toda conferência pode ser só um arquivo diferente num dos cartões.
  Comparar o sha256 nos dois consoles vem antes de procurar a falha no core.
- **O ganho do patch 0006 nos consoles não foi mostrado**, só que ele não piora (14.13).

### A configuração do usuário e o RetroArch de teste

Um programa iniciado através de uma montagem (`mount --bind`) passa a ver o próprio caminho como `/` depois de um
`umount -l`. O RetroArch troca a pasta do programa por `:` quando grava caminhos, e `/home/...` vira `:/home/...`. Esse
texto foi achado no R36S, e o `link_suite.py --retroarch-bin` podia causá-lo. Agora ele espera o programa acabar, ou deixa
a montagem e avisa, e compara a configuração antes e depois.

## PS1: por que o estado nunca batia (31/12, só no PC, rascunho)

Com o core dos consoles (aarch64, em QEMU), 6 jogos com botões e voltas de 3 quadros: **toda** conferência dava estado
diferente, e a imagem depois da volta também mudava. Numa partida, são 4 MB reenviados sem parar. Causas achadas:

1. O estado leva quantos estados o console já gravou (`save_counter`) e memória não limpa na parte do som.
2. O registrador GP1(02h) da GPU volta com outro valor.
3. `psxRcntFreeze` recalcula um contador acima de `0x1000` e perde o resto da divisão: o relógio do jogo muda e os
   sorteios saem outros. Vale também para quem carrega um estado sozinho.
4. O estado leva a lista de blocos do recompilador, que é de cada console.
5. Toda carga avisa o jogo de que o cartão de memória foi trocado.
6. O tamanho da fila do CD é recalculado pelo modo atual.

Rascunho: `link-ps1-estado-rascunho.patch`. **Não está em nenhum pacote.** Com as causas 1 a 5 corrigidas, 240 quadros:
5 de 6 jogos com 0 diferentes, e nesses a imagem quase não muda (no máximo 2 de 141 quadros). Com as 6, 1800 quadros:

| jogo | estados diferentes |
|---|---|
| 1 e 2 | sem resultado: o processo foi morto (código 137), causa não vista; repetir um de cada vez |
| 3 e 5 | 0 |
| 4 | 548, a partir do quadro 1253: 16 bytes no começo da RAM do som (3774809 a 3774824) |
| 6 | 650, a partir do quadro 1151: um contador com 1 de diferença (4379395 e 4379399) |

Falta: os jogos 4 e 6, repetir 1 e 2, o armv7, carregar um estado antigo e um estado entre as duas arquiteturas.
O pulo do desenho não serve ao PS1: o jogo desenha na VRAM, que é parte do estado. Pular só a cópia para a tela poupou
35% do quadro refeito no PC, mas a imagem piorou no protótipo (`psx_skip.py`); só vale voltar a ele com o estado certo.

## Melhorias, por ganho provável

| # | O quê | Lido no código | Ganho (estimado) | Risco | Desfazer |
|---|---|---|---|---|---|
| 1 | Console que dá energia manda o pacote na hora: `cdc_ncm/tx_timer_usecs` em 0, no `usb-gadget` | pacote sozinho espera 3 × 400 µs | ida e volta de ~1,7 para ~0,5 ms; ajuda GBA e Game Boy, que esperam uma por transferência | mais pacotes USB e interrupções: medir CPU | uma linha; volta ao tirar o cabo |
| 2 | O outro lado também: `f_ncm`, espera de 300 µs | constante sem ajuste, embutida no kernel | mais ~0,3 ms | **kernel novo: decisão do usuário** | tirar o patch |
| 3 | Fila de estados do netplay menor quando o estado é grande (PS1) | 62 estados, 124 no centro | libera ~200 MB no membro e o dobro no centro; abre o PS1 no GA36 | espera menor antes de parar numa falha longa do cabo | tirar o patch |
| 3b | Estado do centro recebido enquanto o membro espera: o quadro avança (patch 0042) | o membro ficava um quadro deslocado do centro | acaba com a dessincronia logo na entrada, nos estados grandes | baixo; muda só esse caso | tirar o patch |
| 4 | Não zerar a memória do estado antes de gravá-lo no quadro refeito | `memset` do estado inteiro a cada quadro refeito | pequeno; PS1 e arcade | core que não preenche tudo daria falsa dessincronia | tirar o patch |
| 5 | Esperar o pacote com `poll()` no lugar de dormir 50 a 200 µs (GBA, N64, MSX) | `usleep` + leitura | até ~0,1 ms por espera | baixo | tirar o patch |
| 6 | Convite compara também o formato do estado | só a versão do `.info` | nenhum em velocidade; evita dessincronia | contrato do `lume-link` muda | voltar o campo |

**Decisões da coordenadora (30/12):** 1 aprovada se a medida no cabo direto confirmar; 2 vai ao usuário depois dela;
3 e 6 aprovadas para o PC; 4 recusada.

**3 e 3b, feitas e provadas só no PC** (`tests/retroarch/netplay.py`: dois RetroArch, estado de 4,25 MB, cabo que
atrasa 40 ms ou para 0,7 s a cada 4 s):

- Memória do processo: centro de 540 para 81 MB, membro de 276 para 81 MB. Com estado de 256 KB, nada muda.
- Diferença entre os dois logo após a entrada: 8 de 8 partidas antes, 0 de 8 depois. Sem o 0042, uma partida inteira
  chegou a correr diferente. Com o membro atualizado, todas as conferências deram igual, também com o centro antigo.
- O preço: numa parada longa do cabo, o jogo espera depois de 14 quadros (0,23 s), e não de 60. Com as paradas acima,
  o centro rodou ~1330 quadros em 25 s, contra ~1480 antes.
- Membro **sem** o 0042 com centro novo pode ficar diferente: atualizar os dois consoles juntos.
- No aparelho: ver o resultado da visita, acima. O PS1 continua pausado.

**6, feita de outro jeito:** o projeto já marca a mudança de emulação na versão do core (`-lumeN`, que o convite
compara). Um campo novo preenchido à mão seria a mesma coisa, e um automático recusaria partidas boas a cada build. O
que faltava era não esquecer: um teste agora falha quando um patch de core de partida muda, até alguém decidir se o
número sobe. O convite não muda.

Já está bom, não mexer: `TCP_NODELAY` ligado nos dois lados, botões enviados na hora. O atraso dos sistemas por botões
é escolhido (1 a 2 quadros, 17 a 33 ms), dez vezes a ida e volta: a melhoria 1 quase não muda esses jogos.
Não estudado ainda: em que núcleo caem as interrupções do USB e o clock durante a espera; a visita mostra se vale.

**Pedido:** aprovar a visita e a melhoria 1 (código só depois da medida no cabo direto, se ela confirmar o ganho).
