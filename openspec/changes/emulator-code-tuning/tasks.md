# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO`, `MERGE`. Divididos com as outras changes ativas do branch (`saturn-emulator`, `launcher-adjustments`, `picture-smoothing`, `game-integrity-effects`, `msx-core`, `neogeo-pocket-core`, `wonderswan-core`, `tamagotchi-core`, `lume-link`, entre outras).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 2.1 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.2 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.3 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 3.1 | 2.1, 2.2, 2.3 | MERGE, CPU, ARCH | PR | — | 3 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 4 |
| 3.3 | 3.2 | GA36, R36S, USUARIO | PR | — | 5 |
| 6.1 | 2.2 | — | PR (sessão SNES) | — | 3 |
| 6.2 | 6.1 | MERGE, CPU, ARCH, GA36, R36S | PR (coordenadora) | — | 4 |
| 6.3 | 6.2 | GA36, R36S, USUARIO | PR | — | 5 |

Modelos aprovados pelo usuário em 2026-12-28 ("Deixo preaprovado a change e os modelos, pode iniciar o tuning de codigo"), que também pediu os subagentes em paralelo e com o contexto vazio.

```
1.1 ─┬─ 2.1 PSP  ─┐
     ├─ 2.2 SNES ─┼─ 3.1 merge e build ─ 3.2 prova automática ─ 3.3 usuário
     └─ 2.3 N64  ─┘
Caminho crítico: 1.1 → 2.1 → 3.1 → 3.2 → 3.3
```

**Ondas:** 1: 1.1. 2: 2.1, 2.2 e 2.3 em paralelo (compilações leves, com poucos processos cada). 3: 3.1. 4: 3.2. 5: 3.3.

**Janelas de aparelho:** as medições da onda 2 e a 3.2 rodam sem o usuário, com os consoles no cabo. A 3.3 é a única com ele.

## 1. Preparação

- [x] 1.1 Fila dos consoles, comum às trilhas e às outras provas: um comando por vez em cada console. Verificação: dois pedidos ao mesmo tempo para o mesmo console rodam um depois do outro. *(2026-12-28: usada a noite toda pelas três trilhas e pelas provas da imagem; os pedidos esperaram a vez.)*

## 2. Perfil e patches

- [x] 2.1 PSP (PPSSPP): perfil nos dois consoles, teste do P-147 pelo caminho (a), e os patches que o perfil justificar (D1 a D7). Verificação: tabela A,B,A por console no `docs/tuning/`, capturas da mesma cena iguais, testes do aport. *(2026-12-28: cinco patches no branch; o jogo 1 passou de 5,8 para 15,4 quadros/s no R36S e de 5,3 para 7,6 no GA36, e o jogo 2 de 3,7 para 10,9 no R36S. Nenhum chega à velocidade cheia. Tabela no `docs/tuning/codigo-emuladores.md`.)*
- [x] 2.2 SNES com Super FX (`snes9x2005_plus_lume`): velocidade e perfil nos dois consoles, e os patches que o perfil justificar. Verificação: tabela A,B,A, hash dos quadros e do som igual no PC, save state de antes abrindo. *(2026-12-28: seis patches e o perfil PGO no branch; três jogos em cada console com a velocidade cheia no RetroArch, no GA36 um deles vinha de 87%. Um jogo do R36S teve a medição incompleta: repetir na 3.2.)*
- [x] 2.3 N64 (`parallel_n64_lume`): perfil nos dois consoles, e os patches que o perfil justificar. Verificação: tabela A,B,A, hash dos quadros e do som igual, save state de antes abrindo, mesmo resultado nas duas arquiteturas. *(2026-12-28: sete patches, 11 a 40% menos tempo por quadro, no branch; tabela no `docs/tuning/codigo-emuladores.md`. Falta a partida entre os consoles, que está na 3.2.)*

## 3. Entrega

- [ ] 3.1 Merge dos patches aceitos, um de cada vez, com as suítes de unidade e de shell, e o build dos dois consoles. *(Em parte, 2026-12-28: os três merges e o build dos dois consoles feitos; faltam as suítes de shell.)*
- [ ] 3.2 Prova automática na imagem nova: os jogos de referência e um jogo comum de cada sistema, nos dois consoles, com a velocidade contra a imagem anterior; a partida de N64 entre os consoles. Verificação: tabela no `docs/tuning/`. *(Em parte, 2026-12-28: partida de N64 entre os consoles: 14 de 14 em 3 minutos, sem perder a sincronia; o jogo 14 de SNES do R36S, que faltava, em 100,2 e 100,3% sem falha de som; o PSP novo abre e fecha nos dois. Falta repetir os outros jogos de referência na imagem final.)*
- [ ] 3.3 O usuário joga os jogos de referência e confere imagem, som e fluidez.

## 6. SNES: barra preta que pisca e som (relato do usuário, 2026-12-28)

- [x] 6.1 Achar e corrigir no core as piscadas na beira da faixa preta, com mudança geral. Verificação, no PC: bordas do jogo relatado tão firmes quanto no Snes9x atual; imagem, som e velocidade sem piora nos outros 14 jogos do roteiro; estado de antes abrindo; mesmo resultado nas arquiteturas dos consoles. *(2026-12-28: patch 0009, quatro tempos corrigidos (retraço, tabela de HDMA duas vezes, interrupção); piscadas de 676 e 956 para 1 e 0 em 7200 quadros, contra 2 e 0 no Snes9x atual. Tabela no `docs/tuning/codigo-emuladores.md`.)*
- [ ] 6.2 Merge do branch `wt/snes-bar`, build dos dois consoles e medição neles: velocidade e falhas de som, contra a imagem anterior, no jogo relatado, em outro jogo Super FX e em dois comuns; gravar o som do jogo relatado no console e comparar com o do PC. Verificação: velocidade cheia sem falha de som, e a tabela no `docs/tuning/`. *(O som do relato não aparece no PC: a causa ainda não é conhecida.)*
- [ ] 6.3 O usuário joga o jogo relatado nos dois consoles e confere a faixa preta e o som. *(Em parte, 2026-12-28, imagem 20261228-112515: no R36S o usuário confirmou que a faixa preta parou de piscar. O som está certo no core, sem patch: o efeito que ele ouvia como um motor é do jogo, com o mesmo ritmo e volume no Snes9x atual, a partir do mesmo save state. O alto-falante quase não toca os graves e deixa o efeito na frente; o usuário reconheceu o barulho no som do Snes9x atual passado pela resposta do alto-falante. A ideia de um equalizador é a P-158. Falta o GA36.)*
