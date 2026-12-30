# Design

## Context

O que as medições anteriores já mostram (`docs/tuning/`, change arquivada `2026-12-20-psp-n64-portmaster`, P-147):

| Emulador | Console | Hoje | Onde está o limite |
|---|---|---|---|
| PPSSPP 1.20.4, Vulkan | R36S | 23 a 30 quadros/s nos jogos pesados | a etapa de vértices da GPU: ~80% dos acessos à memória dos shaders de vértice releem matrizes e luzes (P-147). Ganho possível não medido |
| PPSSPP 1.20.4, OpenGL | GA36 | ~14,5% da velocidade no jogo pesado | a GPU (408 MHz); no outro jogo, a velocidade já é cheia |
| `parallel_n64_lume`, Glide64, com PGO | os dois | 64% a 80% da velocidade | a CPU, sempre no clock máximo |
| `snes9x2005_plus_lume` | os dois | velocidade cheia nos jogos comuns | jogos com Super FX não medidos |

Ajustes já recusados, que não se repetem: opções do PPSSPP (sem buffer effects, skinning na GPU, ubershaders, compute), versões do PPSSPP de 1.5.4 a 2.0, outros renderizadores e cores de N64, overclock como padrão.

## Goals / Non-Goals

**Goals:** mais velocidade nos jogos de referência por mudança no código; o motivo de cada tentativa registrado.

**Non-Goals:** trocar de emulador; mudar opção de fábrica; patch no driver da GPU; frameskip ou resolução menor contados como ganho.

## Decisions

**D1. Perfil antes do patch.** Cada trilha mede primeiro onde o tempo é gasto no console e só depois escreve código para o ponto mais caro. O perfil decide a ordem das hipóteses abaixo.

**D2. Hipóteses iniciais, por trilha.**
- *PSP:* no R36S, mandar as matrizes por push constants (caminho (a) do P-147), começando por um teste pequeno que meça o ganho. Outras: menos trabalho por vértice, menos trocas de estado, código gerado pelo JIT.
- *SNES:* medir primeiro se a emulação já está na velocidade cheia, porque os jogos com Super FX já tinham poucos quadros no aparelho original. Se faltar velocidade, otimizar o interpretador do chip e o desenho de pontos; um recompilador do chip só se o perfil mostrar que o interpretador é o limite. Se a velocidade já for cheia, o ganho é de clock. Acelerar o chip acima do original fica fora (D8).
- *N64:* o código que o dynarec gera, a emulação do RSP (listas de áudio e de vídeo em NEON) e o caminho de vértices do Glide64.

**D3. Dynarec e pesquisa (usuário, 2026-12-28).** Usar o recompilador dinâmico onde ele existir e avaliar um onde não existe. A internet entra depois do perfil: procurar o ponto lento encontrado nos commits mais novos do upstream, em forks e em relatos, e trazer a correção como patch, com o crédito e a licença conferida.

**D4. Nada de patch no driver.** O caminho (b) do P-147 fica fora: o Mesa pede que o código do `src/panfrost` não seja feito por IA.

**D5. A prova de que o jogo é o mesmo.** Nos cores libretro, no PC, com as mesmas entradas, o hash de cada quadro e do som sem e com o patch. No PPSSPP, capturas da mesma cena, comparadas ponto a ponto. O `parallel_n64` tem partidas entre armv7 e aarch64: um patch na CPU ou no RSP dá o mesmo resultado nas duas arquiteturas.

**D6. Medição nos consoles.** Um teste por vez em cada console, por uma fila comum às trilhas. Clock fixo, A,B,A, a mesma cena pelo mesmo tempo. O binário de teste vai na camada de RAM, e some ao reiniciar. Os saves do usuário não são tocados.

**D7. Patches feitos para sobreviver a uma versão nova** (usuário, 2026-12-28: "gere patchs para conseguir no futuro atualizar as versões dos cores e conseguir aplicar as atualizações"). O upstream fica intacto e fixado. Cada patch é numerado, pequeno e de um assunto só, para um poder sair sem os outros. O código novo vai em arquivo próprio sempre que der, e o arquivo do upstream recebe só a chamada; nada de reformatar nem de mudar linha sem necessidade. O cabeçalho do patch diz o que ele faz, por quê, o ganho medido, de onde veio (se veio do upstream ou de um fork, o commit, para sair quando a versão nova já o trouxer) e como conferir depois de uma atualização.

**D8. O alvo é o aparelho original** (usuário, 2026-12-28: "o importante sempre é a experiencia do jogo, se no console o jogo tinha baixa perfomance, eu quero que seja semelhante no ga36 e r36s"). Velocidade cheia é a do console original, com os quadros que o jogo mostrava nele, lentidão incluída. A otimização tira só a lentidão que o emulador acrescenta. Nada de overclock do console emulado, nem como opção. Com a velocidade já cheia, o ganho que resta é um clock menor.

**D9. Os chips especiais do SNES no ritmo do console, por chip e nunca por jogo** (usuário, 2026-12-28: "a perfomance precisa ser igual ou pouca coisa melhor para nao estragar experiencia" e "eu quero uma solução para todos, ou soluções especificas para cada chip"). O core rodava o Super FX sem contar o tempo, e alguns jogos mostravam quase o triplo das imagens do console. O chip passa a contar os ciclos, a 110% do original em todos os jogos: é o "pouca coisa melhor", e a única folga sobre a D8. Os 110% são a recomendação apresentada ao usuário; ele ainda confere jogando (6.6). Os outros chips medidos já andavam no ritmo certo e ficam como estão. Números no `docs/tuning/codigo-emuladores.md`.

**D9. PSP no GA36: duas ideias adiadas, com os números** (coordenadora, 2026-12-29). Base: amostras do processador no GA36 em duas cenas pesadas, no segundo mais lento, em que a emulação gasta 39 ms por quadro e o alvo é 33.
- *Vértices em outro núcleo:* o decodificador de vértices é 14,5% da thread numa cena (5,7 ms) e 10,7% na outra (cerca de 4 ms), e esse é o teto do ganho. Os lotes têm de 15 a 25 vértices, pequenos demais para acordar uma thread a cada um: seria preciso uma fila, uma cópia dos ossos por lote e uma espera antes do desenho e antes de o jogo mexer na memória. Fica para depois de reaproveitar a matriz dos ossos na própria thread, que tira parte do mesmo custo.
- *Conta vetorial do jogo em NEON:* o código recompilado é de 38 a 40% da thread, mas espalhado: metade do tempo está em 156 a 218 pedaços de 256 bytes, e o maior tem 0,9%. Não há um bloco ruim para consertar; o ganho viria de uma mudança geral no recompilador do armv7, que faz a conta vetorial em VFP escalar. É obra para change própria. Antes dela, medir quanto desse código é conta vetorial.

**D10. Dividir o desenho do FBNeo entre os núcleos: adiado, com os números** (coordenadora, 2026-12-29). Medidas no GA36, core sozinho a 1200 MHz (`docs/tuning/ga36.md`). A imagem custa 10,6 de 19,2 ms no jogo 1 da pasta, 6,5 de 16,5 ms no 10 e só 2,0 de 23,0 ms no 7.
- *Faixas da tela (o jeito escolhido, se for feito):* nas placas dos jogos 1 e 10 a imagem é desenhada depois de a CPU emulada terminar o quadro, então 3 ou 4 threads podem desenhar uma faixa cada uma, e o core espera todas. Sem cópia, sem atraso, sem mexer em state e netplay. Exige recorte e buffers por thread nas funções comuns e em cada chip de vídeo. Conta, não medida: 19,2 para cerca de 13,9 ms e 16,7 para cerca de 13,4 ms.
- *Segunda thread com um quadro de atraso:* ganha mais na conta (cerca de 11,1 e 10,5 ms), mas copia toda a RAM de vídeo por quadro, atrasa os botões em um quadro e complica state, netplay e run-ahead.
- *Só em parte geral:* cada família com desenho próprio é um trabalho separado; a placa deco32 desenha em partes durante o quadro.
- *Por que adiar:* os jogos 1 e 10 passam de 100% em outro core da imagem. Voltar aqui se um jogo que só abre no FBNeo ficar abaixo de 99%, ou se o usuário recusar o outro core (8.5).

**D11. SNES: acertar a hora da interrupção no core, e não contornar no jogo** (coordenadora, 2026-12-29). O jogo da DSP-4 pede uma segunda interrupção do temporizador dentro da primeira, lê `$4211` e espera com `WAI`. O core atendia a primeira duas instruções depois, a leitura apagava a segunda e o jogo dormia umas 170 linhas; as transferências dele saíam com tamanho zero, que vale 65536 bytes, por cima da imagem.
- *Geral:* a interrupção no fim da instrução é o que o console faz, e vale para todos os jogos. Nada olha o nome do jogo.
- *A linha no ciclo 512:* com a interrupção no lugar, uma escrita feita para uma linha caía ora antes, ora depois do começo dela, e a linha piscava. O Snes9x atual desenha nesse ciclo. Não há evento novo nem campo novo no state.
- *A DSP-4 inteira, e não consertos na antiga:* faltavam comandos. O número do chip no state mudou, para um state antigo não ser lido com o formato novo.
- *Versão do core `v1.36-lume1`:* a partida entre dois consoles compara a versão, e um core sem os patches não pode entrar.
- *O que fica:* a faixa de 4 linhas na porta do menu de opções desse jogo. A referência do certo é o Snes9x atual.

**D12. Serviços em segundo plano: consertar a espera, não reescrever a descarga** (coordenadora, 2026-12-30). Contagem no GA36, 121 s sem ssh, com um jogo de GBA: `lume-logd` 0,41% de um núcleo mais 0,51% nos filhos; `lume-powerctl` 0,43%; `usb-gadget` 0,25%; `lume-power` 0,03%. Tudo somado, perto de 2% de um núcleo.
- *Por que não em C:* a descarga custa até 0,5% de um núcleo num jogo. Reescrevê-la traria o risco de perder ou repetir linha por um ganho que não se vê.
- *O defeito:* o `lume-logd` esperava a descarga. Com o cartão travado, paravam as amostras e a recuperação da tela. Agora ela é um filho recolhido depois; a de falha é esperada por até 4 s, e uma que não termina é esperada uma vez só.
- *Prioridade:* o `nice` 19 e a classe ociosa são do filho da descarga periódica; o `lume-logd` fica como estava.
- *O que continua como antes:* um `kill -9` no meio da descarga pode cortar ou perder linhas (o arquivo já saiu do buffer e o resto some com ele). O `logd snapshot` e o `logd kick` ainda são esperados: escrevem só na RAM e nos registradores, mas leem o `logs.conf` do cartão, quase sempre já em memória.

**D13. Os serviços do adaptador USB sobem com o adaptador e não param mais** (coordenadora, 2026-12-30). NetworkManager, `bluetoothd` e `dbus` somam perto de 6 MiB no GA36 e de 15 MiB no R36S (PSS, 2026-12-30) e só servem a quem tem o adaptador.
- *Quem inicia:* o `lume-netd` e o `lume-btd`, que já guardam as redes e os pareamentos do cartão; assim a ordem é garantida por construção. O `dbus` sobe por dependência (`need` nos scripts do Alpine 3.25, conferido).
- *Quando:* no início do serviço, no evento do udev, ou no primeiro pedido, para um adaptador que não deu evento.
- *Rádio desligado:* escrito no arquivo de estado do NetworkManager antes de ele subir (conferido com o NetworkManager do Alpine 3.25 num container).
- *Por que não parar ao tirar:* evita a corrida entre parar e iniciar num mau contato. Quem usou o adaptador recupera a memória no próximo boot.

**D14. O autogroup do R36S fica ligado, como o kernel traz** (coordenadora, 2026-12-30). A ideia era desligá-lo, porque com ele o `nice` só vale dentro da própria sessão, e o jogo tem uma só dele. O critério para ficar era ganho com carga atrás do jogo. Medido no R36S com um jogo de N64 (tarefa 7.10 b), ligado contra desligado: com o índice em laço, 98,0 e 98,1% contra 98,1 e 98,1%; com quatro laços disputando os núcleos, 78,2 e 81,0% contra 80,3 e 80,8%. Tudo dentro da variação entre rodadas iguais, e o som e as imagens atrasadas também. Saiu. A pausa do índice durante o jogo e o `nice` 19 com disco ocioso dos serviços ficam: foram pedido do usuário.

**D15. O `lume-power` que reinicia volta ao cenário em que estava** (coordenadora, 2026-12-30). O launcher e o `lume-run` só avisam mudanças. Reiniciado com o menu aberto, o serviço ficava no perfil `boot`, no clock mais alto. Agora ele grava o último cenário na RAM (`/run/lume/power.scenario`: menu, ocioso ou jogo, com sistema, core, chave, partida e escolhas do cartão 2) e, ao iniciar, confere com o que está aberto: jogo que acabou sem o serviço vira menu, jogo que começou sem ele recebe o perfil geral de jogo, e o console suspenso espera o `resume`. No boot de verdade o arquivo não existe: o custo são testes de arquivo, sem processo novo, e nada é gravado. Alternativa recusada: pedir o cenário ao launcher e ao `lume-run`, que exigiria um canal novo em dois programas.

## Risks / Trade-offs

- [O perfil não aponta nada barato de mudar] → a trilha termina com o relatório, sem patch.
- [Ganho numa cena e perda em outra] → medir em pelo menos dois jogos de referência quando o conjunto tiver.
- [Erro raro no jogo que o teste curto não vê] → comparação longa no PC e teste do usuário antes de fechar.
- [Um perfil PGO antigo não combina com o código mudado] → o compilador avisa; a trilha do N64 mede com o perfil atual e diz se vale treinar de novo.
