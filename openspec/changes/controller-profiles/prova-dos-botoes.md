# Prova dos botões nos consoles (tarefa 4.2)

Imagem 20270102-045347, medida por `tests/device/pads_check.py`. Cada linha foi aberta pelo launcher, e cada
botão foi apertado no controle do próprio console.

**Evidências**, da mais forte para a mais fraca:

- **jogo**: um programa nosso lê a porta do controle dentro da máquina emulada e deixa os bytes na memória dela.
- **porta**: a resposta do controle emulado, lida na memória do emulador com um jogo do cartão aberto.
- **log**: só o mapa e o tipo de controle que o RetroArch diz estar usando. Não prova o botão.

Onde há RetroArch, as evidências "jogo" e "porta" também conferem o log.

## R36S (2027-01-02)

"—" é botão sem função. Start e o direcional para cima deram certo em todas as linhas de "jogo" e "porta".

| Sistema | Controle e perfil | Y | X | B | A | L1 | R1 | L2 | R2 | Select | Evidência |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Mega Drive | nada escolhido ou automático, jogo de 3 botões | A | — | B | C | — | — | — | — | — | jogo |
| Mega Drive | nada escolhido ou automático, jogo de 6 botões | A | Y | B | C | X | Z | — | — | Mode | jogo |
| Mega Drive, 32X | 3 botões, por posição | A | — | B | C | — | — | — | — | — | jogo |
| Mega Drive, 32X | 3 botões, ação | B | — | C | A | — | — | — | — | — | jogo |
| Mega Drive, 32X | 6 botões, luta | X | Y | A | B | Z | C | — | — | Mode | jogo |
| Mega Drive, 32X | 6 botões, luta com defesa | A | C | X | Z | Y | B | — | — | Mode | jogo |
| Mega Drive, 32X | 6 botões, luta com os fortes à direita | X | Y | A | B | — | Z | — | C | Mode | jogo |
| Mega Drive, 32X | 6 botões, por posição | A | Y | B | C | X | Z | — | — | Mode | jogo |
| 32X | nada escolhido | A | — | B | C | — | — | — | — | — | jogo |
| TurboGrafx | nada escolhido, ou 2 botões | II repete | I repete | II | I | — | — | — | — | Select | jogo |
| TurboGrafx | 6 botões, por posição | III | V | II | I | IV | VI | — | — | Select | jogo |
| TurboGrafx | 6 botões, luta | IV | V | III | II | VI | I | — | — | Select | jogo |
| TurboGrafx | 6 botões, luta com os fortes à direita | IV | V | III | II | — | VI | — | I | Select | jogo |
| Nintendo 64 | nada escolhido, ou plataforma | B | — | A | — | L | R | Z | Z | — | porta |
| Nintendo 64 | luta | B | C◀ | A | C▼ | C▲ | C▶ | Z | R | — | porta |
| Nintendo 64 | tiro com dois analógicos | B | C▲ | A | C▼ | L | R | R | Z | — | porta |
| Nintendo 64 | tiro | B | C▲ | A | C▼ | C◀ | C▶ | R | Z | — | porta |
| Nintendo 64 | C na frente | C◀ | C▲ | C▼ | C▶ | B | A | Z | R | — | porta |
| Saturn | nada escolhido, ou por posição | A | Y | B | C | X | Z | L | R | — | porta |
| Saturn | luta | X | Y | A | B | Z | C | L | R | — | porta |
| Saturn | luta com os fortes à direita | X | Y | A | B | L | Z | R | C | — | porta |
| Saturn | corrida | A | Y | B | C | L | R | X | Z | — | porta |
| PlayStation | nada escolhido, digital ou DualShock | □ | △ | ✕ | ○ | L1 | R1 | L2 | R2 | Select | porta |

- **Sega CD e PC Engine CD:** só a evidência "log". Em todos os controles e perfis o RetroArch diz usar o mapa e o tipo
  do catálogo. Os cores são os mesmos do Mega Drive e do TurboGrafx.
- **Analógicos do Nintendo 64:** o esquerdo é o analógico do controle e o direito são os botões C. No perfil de tiro
  com dois analógicos é o contrário.
- **Saturn:** cada perfil foi provado com o controle digital e com o 3D. No digital o analógico esquerdo é o direcional;
  no 3D ele é o analógico, e L e R levam o gatilho até o fim.
- **PlayStation:** o jogo usado deixou o controle no modo digital, então os analógicos do DualShock não foram provados.

### Troca do perfil no menu do Fn

| Sistema | Com o jogo aberto | Depois de fechar e abrir |
|---|---|---|
| Mega Drive, 32X, TurboGrafx, Nintendo 64 | muda na hora | o perfil escolhido |
| Sega CD, PC Engine CD (só pelo log) | muda na hora | o perfil escolhido |
| Saturn | não muda, e a tela avisa que vale na próxima abertura | o perfil escolhido |

O PlayStation tem um perfil só, então não há o que trocar.

### Velocidade e arquivos

- **Velocidade:** um jogo de Mega Drive do cartão fez 59,2 de 59,92 quadros por segundo sem escolha e com o perfil de
  luta. Nintendo 64 (58,8 a 59,2 de 60,02) e PlayStation (59,2 de 60,0) também na velocidade cheia.
- **Sem escolha:** nenhum mapa nem tipo de controle é mandado ao RetroArch, menos no Nintendo 64 (D4).
- **Arquivos:** os 646 saves e estados ficaram com o mesmo tamanho e a mesma data. Os 42 arquivos de configuração,
  opções e mapas do RetroArch ficaram iguais. A exceção é `video_refresh_rate`, a medida da tela, que o RetroArch
  regrava com o último dígito diferente.

## GA36 (2027-01-02)

Os mesmos casos, com os mesmos botões da tabela do R36S em todas as linhas e a mesma evidência em cada sistema.
Diferenças da prova:

- **Onde o botão foi apertado:** no controle que o `lume-input` publica. Um botão enviado ao controle do kernel não
  chegou ao jogo no GA36. O trecho entre o botão físico e o `lume-input` fica fora desta prova.
- **Saturn:** aqui é o core do RetroArch, então o perfil muda na hora no menu do Fn e continua depois de fechar e abrir.
  O log também foi conferido.
- **Velocidade:** jogo de Mega Drive do cartão com 60,4 de 59,92 sem escolha e 60,0 com o perfil de luta. Nintendo 64
  (60,0), Saturn (60,0 a 60,2), PlayStation (60,2 a 60,4) e Sega CD (60,2) na velocidade cheia. O PC Engine CD sem
  escolha deu 55,0 numa medida e 60,2 nas duas repetições.
- **Arquivos:** os 690 saves e estados com o mesmo tamanho e a mesma data. Os 62 arquivos do RetroArch iguais, menos
  numa das rodadas, que acusou o `retroarch.cfg`. Comparado depois, linha a linha, com as cópias de antes, ele estava
  igual. A causa não foi achada; pode ter sido lido no meio de uma gravação.

## Partida com perfis diferentes (2027-01-02, Mega Drive)

Medida por `tests/device/pads_match.py`, pelo caminho real do launcher: convite, aceite, `lume-link` e `lume-run`, com a
sessão passando pelo PC. O jogo é um programa nosso que lê as duas portas e guarda uma soma de todas as leituras desde o
início. Cada caso foi feito duas vezes, uma com cada console de anfitrião.

| Anfitrião (porta 1) | Convidado tem escolhido | Convidado joga com (porta 2) | Controle nas duas portas, nos dois consoles |
|---|---|---|---|
| 6 botões, luta | 6 botões, luta com defesa | 6 botões, luta com defesa | 6 botões |
| 3 botões, ação | 6 botões, luta | 3 botões, por posição | 3 botões |

- **Botões:** cada botão de cada console chegou à porta dele com o perfil dele, lido na memória dos dois consoles. No
  segundo caso o convidado não tinha escolha para o controle de 3 botões, então vale o primeiro perfil (D6).
- **Sincronia:** com os dois apertando ao mesmo tempo, a soma foi a mesma nos dois consoles em toda volta do programa
  comparada. A comparação de estados do RetroArch também não achou diferença.
- **Depois da partida:** a escolha de cada console não foi regravada, e o jogo aberto sozinho voltou ao controle e ao
  perfil dele.

## O que não foi provado

- **Partida nos outros sistemas:** só o Mega Drive foi jogado. 32X e TurboGrafx levam o controle por opção do core, e não
  pelo tipo da porta.
- **Partida pelo cabo entre os consoles:** a sessão passou pelo PC.
- **Analógicos do DualShock:** falta um jogo de PlayStation que ligue o modo analógico. Fica para a 4.3.
- **Sega CD e PC Engine CD:** o botão dentro do jogo; só o log foi conferido.
- **Segundo controle:** só o tipo da porta 2, pelo log.
