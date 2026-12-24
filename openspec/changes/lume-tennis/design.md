# Design

## Context

Motivação e escopo: `proposal.md`. Comportamento: `specs/lume-tennis/spec.md`. Visual: `prototype/index.html` (abrir no navegador; as cenas trocam pelos botões).

O que já existe e é reaproveitado:

- **Contrato da partida** (`docs/LUME-LINK.md`, "Partida de jogos LÖVE"): `LUME_LINK_ROLE`, `LUME_LINK_SERVER`, `LUME_LINK_NAME`. O membro pode abrir antes de o centro escutar.
- **Link Pong** (`tests/device/love/linkpong/main.lua`): *lockstep* por TCP com 3 quadros de atraso, lógica em inteiros, hash a cada 60 quadros. Provado em 60 s pelo proxy, sem diferença, entre armv7 e aarch64.
- **`tests/device/link_love.py`**: copia o jogo para os dois cartões, abre pelo launcher, lê o resultado e apaga tudo no fim.
- **`lume link-proxy`** (`tools/link-proxy`): `--delay MS` atrasa cada sentido; `--loss PERCENT`, em TCP, não perde nada: segura esse percentual dos blocos (e tudo atrás deles) por 200 ms; `--cut-after S` encerra com um *reset*, que é percebido na hora. Silêncio, como o do cabo tirado, o proxy não simula. Ele aceita o membro **antes** de falar com o centro e o derruba se o centro não escuta.
- **Controle:** o primeiro joystick é o aparelho bruto e não manda nada; ler todos os que respondem `isGamepad()`.

## Goals / Non-Goals

**Goals:** pouco código (alvo: até ~900 linhas de Lua no total); toda a regra do jogo testável no PC sem LÖVE; a mesma partida reproduzível a partir das entradas.

**Non-Goals:** previsão ou *rollback*; física realista; um motor de rede genérico para outros jogos.

## Decisions

### D1. Lockstep por TCP, copiado do Link Pong
Cada console manda só os botões do quadro `f + 3` e simula `f` quando tem os dois lados. É o desenho já provado nos dois consoles, e o estado igual sai de graça.
- *Cliente-servidor sem previsão (como os Zumbis):* o membro veria a bola com atraso extra e o golpe seria injusto.
- *Rollback:* melhor sensação com atraso alto, mas muito mais código; pelo cabo não faz falta.

O Link Pong não muda: ele continua sendo a referência mínima. A cópia do trecho de rede é aceita de propósito.

### D2. Arquivos separados por responsabilidade

| Arquivo | Conteúdo | Usa `love.*`? |
|---|---|---|
| `sim.lua` | estado, golpes, bola, regras, placar, hash | não |
| `bot.lua` | os botões do modo automático a partir do estado | não |
| `net.lua` | conexão, protocolo, entradas, conferência, medidas | não (o relógio é passado) |
| `view.lua` | projeção, quadra, jogadores, bola, textos | sim |
| `main.lua` | configuração, idioma (`LANG`, que o `lume-run` define), controle, laço, arquivo de resultado | sim |
| `conf.lua` | janela 640x480, vsync | sim |

`sim`, `bot` e `net` rodam no `luajit` do PC, que **não** tem LuaSocket. Por isso `net.lua` recebe de fora o relógio e um transporte (enviar, receber, fechar); `main.lua` dá o do LuaSocket, e os testes ligam duas partidas por um transporte em memória que atrasa, silencia e fecha. O socket real é provado nos consoles (3.1).

`view.lua` separa a projeção em funções puras, testáveis no `luajit`.

### D3. Estado só com inteiros
Posições em 1/65536 de metro, tempo em quadros. Nada de `math.random`, `math.sin`, tempo real ou ordem de `pairs` dentro de `sim.lua`. Toda variação sai do próprio estado. O hash cobre **todos** os campos que influenciam o quadro seguinte, numa ordem fixa, inclusive os botões do quadro anterior, o golpe guardado, quem saca e quem já aceitou jogar de novo.

### D4. A trajetória é decidida no golpe
O golpe escolhe o alvo do quique e o número de quadros do voo. A posição em cada quadro é **calculada** do ponto de partida, do alvo e dos quadros passados, não somada a cada quadro: assim não acumula arredondamento e a bola quica exatamente na marca. O trecho depois do quique é calculado do mesmo jeito, até o segundo quique; o efeito o desvia de lado.

O golpe acontece quando a bola cruza o plano do jogador (o `y` dele). Um botão apertado até 20 quadros antes fica guardado e vale nesse momento, então apertar cedo não prejudica. O erro depende só da distância lateral entre o jogador e a bola: zero até metade do alcance, e daí cresce e afasta o alvo, que pode cair fora.

#### Regras em aberto na spec
Os números são o ponto de partida e ficam na tabela de ajustes no topo de `sim.lua`.

| Assunto | Regra |
|---|---|
| Quadra | meia largura 5,5 m, meio comprimento 11,9 m, saque a 6,4 m da rede, rede de 1,1 m |
| Alcance | 1,6 m para cada lado, altura até 2,6 m |
| Mirar com um golpe guardado | o direcional não afasta o jogador da bola para os lados, e para cima e para baixo só escolhe a profundidade: andando para trás ele fugiria de uma bola lenta |
| Largura da rede | até 0,6 m além da linha lateral; mais para fora a bola passa ao lado |
| Golpe no vazio | trava um novo golpe por 20 quadros; o jogador continua andando |
| Voleio | permitido, menos na devolução do saque |
| Segundo quique | ponto de quem bateu por último |
| Fora ou na rede | ponto do adversário de quem bateu; a linha é dentro |
| Lob | passa a mais de 2,6 m de altura de quem está a até 4 m da rede |
| Lado do saque | direita de quem saca com soma de pontos par, esquerda com ímpar |
| Lançar o saque | qualquer golpe lança; não bater deixa a bola cair e não conta como falta |
| Bater o saque | qualquer golpe, até 12 quadros antes ou depois do ponto mais alto; o botão desse golpe escolhe o tipo. Fora disso é falta |
| Mira do saque | esquerda e direita dentro da área; bater perto do limite dos 12 quadros afasta o alvo |
| *Let* | não existe: na rede é falta |
| Entre pontos | 90 quadros de aviso, depois cada um volta à sua posição |
| Posição | cada um anda só no próprio lado; quem saca fica atrás da linha até bater |

### D5. Mundo único, câmera por console
A simulação tem um só sistema de coordenadas. O centro joga em `y < 0` e o membro em `y > 0`. O membro inverte `x` e `y` em dois lugares só: na entrada do direcional, dentro de `sim.lua`, e no desenho, em `view.lua`. A projeção é a do protótipo: `escala = f / (y - câmera)`.

### D6. Protocolo
Linhas de texto, como no Link Pong: `HELLO tennis <versão> <nome>`, `I <quadro> <botões>`, `H <quadro> <hash>`, `P <n>` e `Q <n>` (ida e volta, uma vez por segundo) e `BYE`.

- **Versão:** é o número do protocolo **e das regras**: sobe em qualquer mudança de `sim.lua`. Um `HELLO` com outra versão leva ao estado `version`: cada lado manda o seu `HELLO` até o fim, fecha e mostra que o jogo precisa ser igual nos dois.
- **Nome:** `LUME_LINK_NAME` traz só o do próprio console, então o do outro vem no `HELLO`, limitado a 8 letras e números. Sem nome, "P1" e "P2". Com dois consoles iguais, a cor distingue.
- **Antes do `HELLO` completo:** uma conexão fechada, ou sem resposta por 4 s, volta a `waiting`, limpa os dois *buffers* e tenta de novo a cada segundo. É o que o membro vê pelo proxy enquanto o centro não abriu.
- **Depois do `HELLO`:** a perda (`lost`) é final. Não reconecta e o centro para de escutar. Aqui o Link Pong não serve de modelo: ele reconecta também de `lost`.
- **Silêncio:** sem nenhum dado por **4 s**, a ligação é dada como perdida e o aviso já está na tela antes dos 5 s da spec. O `P` por segundo garante dados mesmo com o jogo parado.
- **Botões:** um toque recebido por evento (`gamepadpressed`) fica guardado até entrar num quadro enviado, senão um toque durante uma parada se perde. Os toques de antes de a partida começar são descartados, para não lançarem o primeiro saque. O direcional é lido na hora.
- **Endereço:** o centro escuta só no endereço da partida, nunca em outra rede do console.
- **Jogar de novo:** dentro do *lockstep*, com A **novo**, depois de 60 quadros na tela final. Quem aceita primeiro vê "Esperando o outro jogador". O contador de quadros nunca volta a zero, porque as entradas em viagem são guardadas por ele. Quem perdeu saca primeiro na partida nova.
- **Diferença de estado:** a linha de medidas abre sozinha nos dois consoles e a partida continua.

**Fn:** num jogo LÖVE em partida o Fn não para o jogo (`lume-run`), então não esbarra nos 4 s.

### D7. Resultado para o teste
Uma linha `chave=valor` em `/tmp/lume-test-tennis.result`, a cada segundo, com as chaves do Link Pong que valem aqui (`role peer frames played_s fps wait_ms hashes desync score done`) mais:

- `score=<pontos do centro>:<pontos do membro>`, somados desde o começo, e `games=<centro>:<membro>`;
- `rtt_ms`, `rtt_max_ms`, `stall_max_ms` (a maior parada) e `lost_ms` (do último dado até o aviso);
- `mark=<hash do quadro 1200>`: o robô decide só pelo estado, então este valor tem que ser o mesmo nos dois consoles **e em todos os cenários**.

- `up`: um relógio que só anda com o jogo vivo; no `cut` ele tem que avançar depois da perda;
- `across=<centro>:<membro>`: a distância de cada jogador até o meio da quadra, em cm para a direita dele. Mostra, na partida pelo convite, que o botão chegou ao jogo dos dois.

O robô também aceita jogar de novo. A configuração vem do ambiente ou de `/tmp/lume-test-link.conf`, como nos outros jogos de teste.

### D8. Cenários do teste
`link_love.py --game tennis --scenario <nome>`. O `proxy_argv` passa a aceitar os defeitos, e o tênis tem o próprio julgamento.

| Cenário | Proxy | Termina | Passa quando |
|---|---|---|---|
| `good` | sem defeito | `--seconds` | 59,4 quadros por segundo, tela a 98% do painel, uma conferência por segundo, 0 diferença, mesmo `score`, os dois lados pontuam, mesmo `mark` |
| `delay` | `--delay 80` | `--seconds` | 0 diferença, mesmo `score`, `mark` igual ao do `good`. A velocidade é informada, não julgada: no *lockstep* conta o atraso de um sentido, e 80 ms passam dos 50 ms de atraso das entradas, então o jogo fica mais lento |
| `loss` | `--loss 2` | `--seconds` | igual ao `delay` |
| `cut` | `--cut-after 20` | os dois com `peer=lost` | 0 diferença até o corte e o jogo ainda aberto. Prova só o *reset*; o silêncio é provado em memória (2.2) e com o cabo (3.3) |

Para um defeito que não chegou à ligação não passar por bom, `delay` exige também uma ida e volta de pelo menos 160 ms, e `loss` uma parada de pelo menos 100 ms. Os dois podem levar até 3 vezes `--seconds`. O mínimo é 40 s, com folga sobre os 23 s em que o segundo robô pontua; uma partida inteira entre robôs leva 192 s.

O `mark` de referência é uma constante no teste, atualizada junto com a versão das regras, e conferida também no `luajit` do PC.

### D9. Onde o jogo fica
O código em `tests/device/love/tennis/`, ao lado dos outros. Para jogar, `tests/device/love_card.py` põe `lume-tennis.love`, a capa e a ficha no `gamelist.xml` dos dois cartões (pedido do usuário, 2026-12-24). O nome do arquivo é o mesmo nos dois, porque ele é o código do jogo na partida. A capa sai da cena `cover` do protótipo.

### D10. Agentes sem o contexto da conversa
Pedido do usuário: cada etapa de escrita ou revisão é de um agente novo, que recebe só os documentos desta change e os arquivos citados neles. O agente que escreve os testes parte da spec e das interfaces públicas, não da explicação de quem escreveu o jogo. O que os documentos não disserem é falha dos documentos, e se corrige neles.

## Risks / Trade-offs

- **[O jogo funciona e não é divertido]** → velocidades, alcance e tolerâncias numa tabela só no topo de `sim.lua`; o ajuste fino espera o usuário jogar.
- **[3 quadros de atraso (50 ms) no botão]** → o golpe aceita o botão apertado antes da bola chegar, então o atraso não vira erro.
- **[O robô joga sem errar e ninguém pontua]** → ele erra de propósito, a partir do estado, em momentos fixos.
- **[Diferença entre armv7 e aarch64]** → inteiros abaixo de 2^53 e conferência por hash; provado antes com o Link Pong.
- **[A prova pelo proxy não é a do cabo direto]** → o resultado diz por onde passou; a partida no cabo direto fica na janela do usuário.
- **[Os nomes dos botões X e Select no LÖVE não foram conferidos]** → conferir nos dois consoles no começo da 3.1.

## Migration Plan

Nada a migrar: não muda o sistema instalado. Para desfazer, apagar o arquivo `.love` dos cartões.
