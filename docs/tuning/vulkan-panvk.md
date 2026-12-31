# "Um Vulkan melhorado" no R36S: o que o PanVK já faz e o que falta

Estudo de 2026-12-31 (change `gpu-driver-tuning`), só no PC. Nada mudou no driver. Mesa 26.3.1, Mali-G31 (Bifrost v7).

**Resposta curta: dá para melhorar, mas quem ganha hoje é quase ninguém.** Dos nossos programas, só o PPSSPP usa o Vulkan de
fábrica, e ele já contorna os dois maiores custos. Levar os contornos para o driver serviria a um programa futuro.

A lista foi tirada com o driver verdadeiro e a GPU simulada do Mesa, que não desenha: versão e extensões valem, imagem e
velocidade não. As horas da GPU aparecem como ausentes na simulação e precisam do aparelho.

## O que ele anuncia

- **Vulkan 1.3.363, com 159 extensões** de dispositivo. O 1.4 só existe da v10 em diante.
- **Tem:** dynamic rendering, pipeline library, push descriptor, timeline semaphore, synchronization2, grupos de 8 com todas
  as operações, inteiros de 8 e 16 bits, `buffer_device_address`, ASTC.
- **Não tem na v7, por falta de código ou de hardware:** contas em meia precisão no shader (`shaderFloat16`), vetores de
  descritores sem limite, vários desenhos indiretos de uma vez, `robustness2`, escrita de dados no shader de vértice.
- **Também não tem:** geometria, tesselação, distância de corte, precisão dupla.

**Por que a Mesa pede `PAN_I_WANT_A_BROKEN_VULKAN_DRIVER`:** o aviso diz "not well-tested on v7". Só a v10 é certificada. Os
testes automáticos deles rodam uma Mali-G52 (também v7, nunca uma G31), com a variável ligada e um trabalho por vez. A lista de
falhas conhecidas tem, entre outras, 8 fechamentos num teste de imagem com limites, erros na consulta de nível de textura e uma
falha de GPU ao zerar a memória de grupo. Trabalhos ao mesmo tempo, como nós usamos, eles não testam.

## O que dá para resolver no driver

| # | Custo | De onde vem | No driver | Quem ganha hoje | Risco | Tamanho (estimativa) |
|---|---|---|---|---|---|---|
| 1 | Desenho com índices vira indireto, com três trabalhos em série | `CmdDrawIndexed` procura o menor e o maior índice na GPU | procurar no processador, no envio, quando só ele pode ter escrito os índices; senão, o caminho de hoje | ninguém: o PPSSPP já desenha sem índices (5,8 para 13,3 e 3,8 para 7,8 quadros/s) | médio: índice errado é imagem errada | 250 linhas |
| 2 | Cada passada envia a lista de memória do command buffer inteiro, duas vezes | `panvk_vX_gpu_queue.c`; o próprio código diz "FIXME: should be done at the batch level" | guardar a faixa de memória de cada passada | quase ninguém: o PPSSPP usa um command buffer por passada (8,1 para 10,5 quadros/s) | baixo a médio: memória esquecida é falha de GPU | 60 a 100 linhas |
| 3 | O vértice de um quadro espera os pontos do anterior | um sinal só para toda a fila, uma memória de blocos só, e dependências do kernel em toda a lista | duas memórias, dois sinais e barreiras que respeitam a etapa | o PPSSPP, quanto não se sabe | **alto**: os testes da Mesa nunca passam por aí, e o erro é imagem quebrada | grande, não estimado |

- **O 3 tem teto baixo:** a G31 tem um núcleo só, dividido entre vértices e pontos. O driver OpenGL tem o mesmo desenho.
- **Recomendação:** não escrever nenhum agora. Se outro programa em Vulkan entrar na imagem, começar pelo 2 e depois o 1.
- **Antes do 3**, medir no aparelho por quanto tempo a fila de vértices fica parada esperando os pontos.

## parallel-RDP (P-140): falta o quê

- **Resolvido pela versão:** a recusa por "Vulkan 1.0". O 26.3.1 dá 1.3 com grupos.
- **Não resolvido, ou não se sabe:** no 26.1.6, com a versão forçada, houve 368 falhas de GPU (instrução inválida) e 9,6
  quadros/s. É assunto do compilador de shaders, e ninguém repetiu no 26.3.1.
- **Viável?** Improvável em velocidade cheia, porque 9,6 quadros/s é muito longe. Mas aquele número saiu com falhas, então não é
  o limite da GPU. A decisão é da `emulator-code-tuning` 7.2: 60 s sem `js fault`.

## OpenGL

- **Confirmado: OpenGL ES 3.1**, no driver 26.3.1 com a G31 simulada.
- O que faltava no GA36 existe aqui: ler o ponto já desenhado, buffer sempre mapeado, instanciamento, textura float, sombra.
- **Falta para os nossos programas:** só `EXT_clip_cull_distance`, que o PPSSPP procura no OpenGL; no R36S ele usa o Vulkan. Sem ganho.

## O que não foi provado

- Nada foi medido no R36S. Os ganhos dos contornos são os já medidos no PPSSPP (`codigo-emuladores.md`), não os de um patch no driver.
- Tamanho e risco são leitura de código.
- **A regra da Mesa:** os desenvolvedores do Panfrost pedem que IA não gere patches, só análise. Um patch nosso seria local e
  marcado, nunca enviado, e só com a aprovação do usuário.
