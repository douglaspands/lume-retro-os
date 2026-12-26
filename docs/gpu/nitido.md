# Nítido: o shader da opção Suavizar (picture-smoothing, tarefa 1.2)

O Nítido amplia a imagem do jogo e mistura só a emenda entre dois pontos: cada ponto da tela recebe a cor dos
pontos do jogo que ele cobre, na proporção da área. Os shaders são do projeto (GPL-2.0-or-later), sem código de
terceiros, e ficam em `/usr/share/lume/shaders/`, fora da pasta que o menu lista:

| Preset | Forma |
|---|---|
| `lume-sharp.glslp` | um passo (recomendada) |
| `lume-sharp-2pass.glslp` | dois passos: dobra sem filtro e depois o bilinear |

Os dois fixam o filtro de cada passo, então `video_smooth` não muda o resultado. Só precisam de
`video_shader_enable = "true"` e do driver de vídeo `gl`.

## Um passo

A Mali-400 faz as contas do fragmento em 16 bits, e a posição numa imagem de 384 pontos erraria até 1/8 de ponto.
O shader não calcula a posição: lê a distância até a emenda numa textura pequena que se repete
(`lume-sharp-wave.png`) e busca as cores no meio dos dois pontos vizinhos, onde um erro de até quase meio ponto
não muda nada.

**Cuidado ao mexer nas `varying`:** o Mesa as empacota de quatro em quatro, e o `lima` copia uma coordenada
empacotada por um registrador de 16 bits antes da leitura. Só um `vec2` sozinho no seu grupo vai direto. O teste
confere isso na listagem do compilador.

## Dois passos

A faixa misturada tem sempre meio ponto do jogo de largura. Só é igual à imagem exata em 2x: abaixo disso fica mais
dura, acima mais borrada. O fator é 2 porque 3 ou 4 levam o buffer, que o RetroArch arredonda para potência de 2,
a 2048x2048 (16 MB) num core de textura 512; com 2 são 1024x1024 (4 MB), ou 1 MB num core de textura 256.

## Resultado no PC

Erro máximo por cor (0 a 255) contra a imagem exata, com imagens geradas (pontilhado preto e branco, ruído e
degradê, em 8888 e 565). "16 bits" é a conta da Mali-400 emulada.

| Imagem | Tela | Um passo | Um passo, 16 bits | Dois passos |
|---|---|---|---|---|
| 384x224 | 640x480 | 1 | 1 | 11 |
| 256x224 | 640x480 | 1 | 1 | 34 |
| 240x160 | 640x427 | 2 | 2 | 59 |
| 224x144 | 640x411 | 2 | 2 | 70 |
| 320x224 | 640x480 | 1 | 1 | 9 |
| 320x240 | 640x480 | igual ao Desligado | igual | igual ao Desligado |

Em 1x, 2x, 3x e 4x o de um passo é igual ao Desligado, ponto a ponto. Acima de 3x quebrado (160x144 em 533x480) o
erro chega a 3.

| Instruções do fragmento | Mali-400 (`lima`) | Mali-G31 (`panfrost`) |
|---|---|---|
| Um passo | 19 | 40 (3,0 ciclos) |
| Dois passos: dobrar | 1 | 5 (0,5 ciclo) |
| Dois passos: ampliar | 4 | 15 (1,125 ciclo) |

**Falta provar nos consoles (tarefa 3.2):** a emulação supõe 24 bits no caminho direto da `varying` até a textura e
8 bits no filtro. Se o caminho direto também for de 16 bits, o erro sobe para 25 a 38 níveis. A velocidade também não
foi medida.

## Como repetir

```sh
.venv/bin/python tests/sharp/sharp_test.py      # desenha, emula e compila para as duas GPUs
.venv/bin/python tests/sharp/model.py           # refaz lume-sharp-wave.png
```

Usa a imagem e o Mesa do PC do `shaderdb.md`, sem console.
