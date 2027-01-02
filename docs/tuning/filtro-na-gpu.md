# O filtro do cabo e do tubo na GPU (lima e Panfrost)

Estudo de 2027-01-02 para as decisões D19 e D20 da `game-integrity-effects`. Nenhum driver muda e nada rodou num console. As
instruções foram contadas no PC com os drivers da imagem (Mesa 26.3.1) numa GPU simulada. Os tempos são estimativas.

**Conclusão:** dividir o filtro. O processador continua a achar e juntar malhas, colunas e degradês (`lume_dither.h`, como
está). A GPU espalha só a cor, na mesma passagem que já amplia a imagem. O filtro inteiro na GPU não serve.

**Decisão da coordenadora, 2027-01-01:** a cor na GPU não entra agora, pelo custo no GA36 em todo jogo e porque a imagem não foi
conferida. Fica como ideia para a próxima change do usuário.

## Por que dividir

- **Achar o desenho pede memória de linha e de coluna** (7 pontos por 10 linhas), que um shader não tem. Uma regra local de 5
  pontos, que caberia na GPU, falhou no papel: numa letra de três traços, o vão entre eles foi de 0 para 50% do brilho e
  surgiu um halo de 25% de cada lado. A D19 proíbe isso.
- **Espalhar a cor muda quase todos os pontos.** No processador, acaba o atalho de devolver a imagem do core sem cópia, que
  hoje deixa barato o jogo sem malha. Na GPU, cada ponto da tela já é desenhado de qualquer jeito.
- **Não toca no jogo:** save state e partida a dois não veem o que a GPU desenha.

## O shader da cor

Três leituras com o filtro linear ligado: o ponto, e meio ponto do jogo para cada lado. A média das duas dos lados é o filtro
1-2-1 exato, que apaga a cor que se alterna de ponto em ponto. O brilho do próprio ponto volta por cima:

```glsl
vec3 c = texture2D(Texture, p0).rgb;                                     // the pixel
vec3 m = (texture2D(Texture, p1).rgb + texture2D(Texture, p2).rgb) * 0.5; // half a texel to each side
gl_FragColor = vec4(m + dot(c - m, vec3(0.299, 0.587, 0.114)), 1.0);
```

- **`p1` e `p2` vêm do vertex shader**, cada um no seu `varying vec2`, `highp`. No lima, somar o deslocamento no fragment
  custa 9 instruções em vez de 7 e faz a conta em 16 bits, que erra a posição.
- **Uma passagem só.** Com um passo intermediário o lima ainda gasta 4 instruções por ponto da tela para consertar a borda
  preta (foi assim no Nítido), e o total fica quase igual.
- **Limites da conta, no papel:** um traço vermelho de um ponto perde metade da força da cor e solta 5% de brilho para os
  lados. Preto ao lado de azul puro também sobe 5%. Traço branco e borda entre preto e branco ficam iguais.

## Custo

| Shader | Leituras | lima, instruções | G31, ciclos por ponto |
|---|---|---|---|
| ampliar, como hoje | 1 | 1 | 0,5 |
| **cor, 1-2-1** | 3 | **7** | **1,5** |
| cor mais larga (5 pontos) | 3 | 10 | 1,5 |
| cor e brilho, regra local de 5 pontos | 5 | 16 | 2,5 |
| pontilhado fraco, 3x3 | 5 | 14 | 2,5 |
| Nítido de uma passagem (medido em 2026-12-26) | 5 | 20 | 3,0 |

**GA36, estimativa.** O Nítido de uma passagem levou a GPU a 405 dos 408 MHz, 97% do tempo no máximo, e perdeu quadros. Dele sai perto de
1,5 ciclo por instrução e ponto, supondo a imagem com 505x480. Na tela inteira (640x480), a 408 MHz:

| Shader, em uma passagem | Tempo por quadro de 16,7 ms |
|---|---|
| cor, 1-2-1 | cerca de 8 ms |
| cor mais larga | cerca de 11 ms |
| pontilhado fraco | cerca de 16 ms: não cabe |
| cor e brilho | cerca de 18 ms: não cabe |

A cor cabe, com o clock médio da GPU perto de 300 MHz (hoje cerca de 180). Isso gasta bateria e precisa ser medido.

**R36S, estimativa.** A GPU desenha o quadro em 0,8 a 1,6 ms a 200 MHz, o clock mais baixo visto. O ciclo a mais por ponto soma até
1,5 ms. Há folga.

## Por sistema

- **Mega Drive, Sega CD, 32X e Master System:** malha no processador com `full`, cor na GPU. É o candidato B.
- **Arcade:** monitor RGB, sem cor espalhada: nenhum shader.
- **PlayStation:** o pontilhado do console difere pouco do vizinho. Olhar antes o que sobra com o Suave, ligado de fábrica:
  de 320 para 640 pontos, ele já tira metade do contraste numa direção e três quartos num xadrez. Se sobrar, o
  pontilhado fraco cabe no R36S; no GA36, só em duas passagens ou no processador.
- **Candidato C (feixe do tubo):** pede mais leituras em cada ponto da tela. No GA36 não sobra GPU para somá-lo à cor.
  O Suave já mistura uma linha com a outra.

## O que falta provar

1. Fotos do candidato B **depois do Suave**, no tamanho da tela: é o que o jogador vê.
2. A imagem do shader contra a mesma conta feita no PC. Aqui os shaders foram só compilados.
3. No GA36: quadros, som, clock da GPU e da CPU e bateria, no jogo mais pesado, com a barra do Lume aberta.
4. O tempo a mais para abrir o jogo, por compilar o shader.

Se o GA36 perder quadros ou gastar demais, a cor fica desligada nele e o resto do filtro não muda.
