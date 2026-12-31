# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO`, `MERGE`. Divididos com as outras changes ativas do branch (`saturn-emulator`, `launcher-adjustments`, `picture-smoothing`, `game-integrity-effects`, `msx-core`, `neogeo-pocket-core`, `wonderswan-core`, `tamagotchi-core`, `lume-link`, entre outras).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 2.1 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.2 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.3 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.10 | 2.4, 2.5 | GA36 (pela fila) | PR (sessão PSP) | — | 2 |
| 2.11 | 2.10 | GA36, R36S (pela fila) | PR (sessão PSP) | — | 2 |
| 2.12 | 2.11 | GA36 (pela fila) | PR (sessão PSP) | — | 2 |
| 2.13 | 2.11 | GA36, R36S (pela fila) | PR (sessão PSP) | — | 2 |
| 2.14 | 2.13 | GA36 (pela fila) | PR (sessão PSP) | — | 2 |
| 2.15 | 2.13 | R36S (pela fila) | PR (sessão PSP; revisão da gpu-driver) | — | 2 |
| 2.16 | 2.15 | R36S, GA36 (pela fila) | PR (sessão PSP) | — | 2 |
| 3.1 | 2.1, 2.2, 2.3 | MERGE, CPU, ARCH | PR | — | 3 |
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
- [ ] 2.4 PSP, segunda rodada: som depois de uma queda (0009), listas de comandos (0010), decodificador NEON (0011) e buffer de som de 512. Verificação: A,B,B,A nos dois consoles, imagem e som iguais no PC e em ARM. *(Em parte, 2026-12-28: R36S medido, com ganho de cerca de 10% no mundo aberto; 0009 provado no R36S; no PC x86, 9 cenas de 6 jogos com imagem e som idênticos, o que prova o 0010. Imagem e som provados em ARM emulado e segunda rodada feita no GA36. O 0011 muda de propósito os bits baixos de algumas cores. Falta o usuário ver a cor e ouvir o som no aparelho. Tabelas no `docs/tuning/`.)*
- [ ] 2.5 PSP, saltos e comparações do recompilador ARM (0012 e 0013), no branch `wt/psp-arm-jit`. Verificação: ganho em duas rodadas por lado nos dois consoles, imagem e som iguais em ARM. *(2026-12-28: cerca de 2% menos CPU por quadro no mundo aberto do R36S, ruído no futebol. Segunda medição no R36S com o mesmo ganho; no GA36, nenhum ganho e nenhuma piora; imagem e som iguais em ARM. A coordenadora aceitou a entrada; falta a conferência do usuário no aparelho.)*
- [ ] 2.6 PSP fecha sozinho com `sig11`, 3 a 5 s depois de abrir. **Causa provável corrigida no 0018, ainda não provada no console.** *(2026-12-28: 5 em 67 aberturas no R36S e 1 em 39 no GA36, com e sem save state, a primeira já antes desta rodada. Depois, 0 em 54 no R36S, 0 em 31 no GA36 com o binário de diagnóstico e 0 em 40 no PC. Entre os dois períodos do R36S mudaram a imagem e a forma de fechar o jogo nos testes, de `killall` para Fn+Start; não está provado que um deles explique. O binário de diagnóstico, que escreve no log onde morreu, está em `cache/psp-sig11/` do checkout principal. 2026-12-29: na carga, duas threads mexiam nos objetos da GPU sem trava. No PC com o ThreadSanitizer, 13 de 24 aberturas morreram sem o patch 0018 e 0 de 24 com ele. Com o patch, 40 aberturas boas no R36S e 9 no GA36, poucas para provar pela contagem. Fecha com uma série longa sem queda ou com uma queda registrada, que mostre outra causa.)*
- [ ] 2.10 PSP nos dois consoles: perfil PGO (0016, só no GA36) e matriz dos ossos reusada (0017 no GA36, 0019 no R36S). Verificação: A,B,B,A sem piora em nenhum jogo, contando os segundos abaixo de 28 quadros/s; imagem e som iguais em ARM. *(2026-12-29: 9 a 10% menos tempo por quadro nas duas cenas pesadas do futebol e menos segundos lentos (4 para 3 e 4 para 2 em 18), com o clock caindo pelo calor nos dois lados; o outro jogo não piorou; imagem e som iguais. Medida longa, 4,5 min: 56 de 266 segundos lentos a 1344 MHz e 65 a 1200 MHz fixo; a oscilação vem de momentos da partida, não do calor. Falta o usuário jogar. Tabelas no `docs/tuning/codigo-emuladores.md`. No R36S, a mesma mudança em ARM64 (0019): 2,2% e 1,4% menos tempo por quadro em dois jogos e igual no terceiro, todos a 30 quadros/s.)*
- [ ] 2.11 PSP nos dois consoles: desenhos inteiros fora da tela são descartados antes da GPU (0020). Verificação: A,B,B,A sem piora em nenhum jogo, com o pior caso do teste incluído; imagem igual no PC. *(2026-12-29, GA36: segundos lentos da cena 4 do futebol de 10 para 3 em 51 a 1344 MHz; a 1200 MHz, de 12 (uma rodada) para 4 a 11; pior caso 3% mais rápido; jogo leve igual; imagem igual. R36S: cerca de 2,5% menos tempo por quadro no futebol; som igual em 12 rodadas. O perfil PGO treinado de novo com o 0020 empatou no GA36 e ficou fora. Falta o usuário jogar.)*
- [x] 2.12 PSP no GA36: vértices com ossos decodificados direto no buffer de envio, sem a cópia (0021, só OpenGL ES). O patch só entra no `APKBUILD` se passar. Verificação: imagem e som iguais no PC; no GA36, A,B,B,A na cena 4 do futebol com pelo menos 0,5 ms a menos por quadro no segundo lento nas duas rodadas, e jogo leve sem piora. *(2026-12-30: testado e RECUSADO. No PC, 1.216 imagens de 7 cenas e o som iguais; no GA36, empate: 35,61 ms contra 35,64 nos momentos lentos, jogo leve igual. O patch saiu do branch; está no commit 3f5d2e92.)*
- [ ] 2.13 PSP nos dois consoles: o pulo automático de quadros só age com atraso de mais de meio quadro (0022). Verificação: velocidade do jogo e som não piores, mais imagens no mundo aberto andando e no futebol, em rodadas intercaladas. *(2026-12-30: R36S, mundo aberto andando, de 26,8 para 29,5 imagens/s e pior segundo de 18 a 20 para 22 a 27; GA36, futebol, de 28,7 para 29,6 e pior segundo de 21 para 26; velocidade 100%, som sem falha no clock normal. O critério do pior segundo mudou no meio, e o futebol a 816 MHz forçado no GA36 teve 1 falha de som por rodada: ver `docs/tuning/codigo-emuladores.md`. pkgrel 16. Falta instalar e o usuário jogar.)*
- [x] 2.14 PSP no GA36: a limpeza da tela com recorte que passa do alvo vira limpeza de verdade (0023, só OpenGL ES). Verificação: cor, profundidade e stencil iguais no PC; no GA36, A,B,B,A no futebol com o caso forçado, que dá o teto do ganho (critério trocado pela coordenadora: o mundo aberto não está no cartão do GA36). *(2026-12-31: testado e RECUSADO. Prova no PC passou, 19.385 passadas iguais; no GA36, 29,46 e 29,39 imagens/s sem o patch, 29,52 e 29,49 com ele: sem ganho. A parte do Vulkan não será feita. O patch saiu do branch, pkgrel 16; está no commit c732e7a1.)*
- [x] 2.15 PSP no R36S: a thread principal espera o botão em vez de procurá-lo a cada 1 ms (o SDL não sabe esperar no KMSDRM). Primeiro uma biblioteca de teste pré-carregada (espera original, 2 ms, 4 ms e por evento do evdev); o patch no PPSSPP só se ela passar. Verificação: velocidade, pior segundo e som iguais ou melhores, uso da thread bem menor, e o botão até 3 ms mais lento no máximo, medido do kernel à entrega. *(2026-12-31: biblioteca pronta e testada no PC com um SDL de mentira: por evento, 0,04 ms de atraso médio contra 0,50 da original. R36S: futebol passou em tudo, thread de 8,5% para 1,1% de um núcleo e botão de 0,77 para 0,47 ms; mundo aberto, thread de 11,2% para 1,3%, mas 2 de 4 rodadas por evento com 1 falha de som, contra 0 de 4 na espera atual. SEM patch enquanto isso não for explicado. Próximo: 8 rodadas de cada, com um terceiro modo que proíbe o sono profundo dos núcleos, só para achar a causa; em cada rodada, também o maior atraso da thread de som ao acordar e o clock. Regra fixada antes de medir: a espera por evento só entra com zero falhas a mais que a atual nas 8 rodadas. RESULTADO: RECUSADO. Couberam 7, 7 e 6 rodadas: falha de som em 3 de 7 por evento e em nenhuma de 7 na atual (1 na borda da medição, fora da conta). A causa não ficou provada: a proibição do sono profundo acabava antes do fim da medição, por erro do script. Achado: a thread de som espera de 5 a 9 ms por um núcleo em qualquer modo. Biblioteca e scripts só em cache/tmp, fora do git.)*
- [ ] 2.16 Som dos emuladores standalone no R36S: a thread de som do SDL pede uma fatia de 0,1 ms ao kernel (`sched_setattr`), sem tempo real e com o mesmo nice. Verificação, fixada antes de medir: 4 + 4 rodadas intercaladas do PSP no mundo aberto; a mediana do pior atraso da thread de som por rodada cai pelo menos à metade, velocidade dentro de 0,5 ponto e nenhuma falha de som a mais; a fatia lida de volta no console e as interrupções da emulação contadas. Passando: futebol, GA36 e um emulador do RetroArch, antes de propor o lugar definitivo. *(2026-12-31: o nice -8 foi testado antes e RECUSADO, 7,0 para 5,9 ms. No PC, 99% dos despertares em até 0,3 ms com a fatia, contra 3,3. Falta a janela no R36S.)*
- [ ] 2.7 PSP, memória pedida antes e gravação simples dos vértices (0014 e 0011). Verificação: 30 quadros/s no mundo aberto do R36S, andando, sem piora nos outros jogos, imagem e som iguais no PC e em ARM. *(2026-12-28: 28,8 para 30,1 quadros/s no R36S; dois outros jogos iguais; GA36 sem ganho e sem piora; imagem e som iguais. A procura de texturas foi testada e saiu, sem ganho. Falta o usuário jogar no aparelho.)*

## 3. Entrega

- [ ] 3.1 Merge dos patches aceitos, um de cada vez, com as suítes de unidade e de shell, e o build dos dois consoles. *(Em parte, 2026-12-28: os três merges e o build dos dois consoles feitos; faltam as suítes de shell.)*
- [ ] 3.2 Prova automática na imagem nova: os jogos de referência e um jogo comum de cada sistema, nos dois consoles, com a velocidade contra a imagem anterior; a partida de N64 entre os consoles. Verificação: tabela no `docs/tuning/`. *(Em parte, 2026-12-28: partida de N64 entre os consoles: 14 de 14 em 3 minutos, sem perder a sincronia; o jogo 14 de SNES do R36S, que faltava, em 100,2 e 100,3% sem falha de som; o PSP novo abre e fecha nos dois. Falta repetir os outros jogos de referência na imagem final.)*
- [ ] 3.3 O usuário joga os jogos de referência e confere imagem, som e fluidez.
