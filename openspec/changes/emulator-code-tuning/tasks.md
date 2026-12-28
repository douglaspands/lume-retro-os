# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO`, `MERGE`. Divididos com as outras changes ativas do branch (`saturn-emulator`, `launcher-adjustments`, `picture-smoothing`, `game-integrity-effects`, `msx-core`, `neogeo-pocket-core`, `wonderswan-core`, `tamagotchi-core`, `lume-link`, entre outras).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 2.1 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.2 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.3 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.4 | 2.3 | GA36, R36S (pela fila) | PR | — | 2 |
| 3.1 | 2.1, 2.2, 2.3, 2.4 | MERGE, CPU, ARCH | PR | — | 3 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 4 |
| 3.3 | 3.2 | GA36, R36S, USUARIO | PR | — | 5 |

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
- [x] 2.4 N64: a tela cortada em um quarto e a lentidão de um jogo (relato do usuário, 2026-12-28), com correção geral. Verificação: tela inteira por captura e velocidade A,B,B,A nos dois consoles; os outros nove jogos com imagem, som e memória iguais no PC, nas duas arquiteturas. *(2026-12-28: patches 0013 e 0014; a mesma cena foi de 10,4% para 71,5% no R36S e de 8,6% para 92,7% no GA36, com a tela inteira nos dois; ainda não é a velocidade cheia. **Save state desse jogo feito no core anterior não serve:** ele já guarda o jogo sem som, relógio e controle, e para ao abrir; os dos outros jogos testados abrem iguais. **Não testado com jogo real:** a lista de desenho montada aos poucos, que deve continuar no RSP LLE; só há o teste de unidade.)*

## 3. Entrega

- [ ] 3.1 Merge dos patches aceitos, um de cada vez, com as suítes de unidade e de shell, e o build dos dois consoles. *(Em parte, 2026-12-28: os três merges e o build dos dois consoles feitos; faltam as suítes de shell.)*
- [ ] 3.2 Prova automática na imagem nova: os jogos de referência e um jogo comum de cada sistema, nos dois consoles, com a velocidade contra a imagem anterior; a partida de N64 entre os consoles. Verificação: tabela no `docs/tuning/`. *(Em parte, 2026-12-28: partida de N64 entre os consoles: 14 de 14 em 3 minutos, sem perder a sincronia; o jogo 14 de SNES do R36S, que faltava, em 100,2 e 100,3% sem falha de som; o PSP novo abre e fecha nos dois. Falta repetir os outros jogos de referência na imagem final.)*
- [ ] 3.3 O usuário joga os jogos de referência e confere imagem, som e fluidez.
