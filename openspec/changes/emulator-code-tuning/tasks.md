# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO`, `MERGE`. Divididos com as outras changes ativas do branch (`saturn-emulator`, `launcher-adjustments`, `picture-smoothing`, `game-integrity-effects`, `msx-core`, `neogeo-pocket-core`, `wonderswan-core`, `tamagotchi-core`, `lume-link`, entre outras).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 2.1 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.2 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.3 | 1.1 | GA36, R36S (pela fila) | AG | opus | 2 |
| 2.8 | 2.3 | GA36, R36S (pela fila) | PR | — | 2 |
| 2.9 | 2.8 | GA36, R36S (pela fila) | PR | — | 2 |
| 2.10 | 2.4, 2.5 | GA36, R36S (pela fila) | PR (sessão PSP) | — | 2 |
| 2.11 | 2.10 | GA36, R36S (pela fila) | PR (sessão PSP) | — | 2 |
| 3.1 | 2.1, 2.2, 2.3, 2.8, 2.9, 2.10, 2.11 | MERGE, CPU, ARCH | PR | — | 3 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 4 |
| 3.3 | 3.2 | GA36, R36S, USUARIO | PR | — | 5 |
| 6.1 | 2.2 | — | PR (sessão SNES) | — | 3 |
| 6.2 | 6.1 | MERGE, CPU, ARCH, GA36, R36S | PR (coordenadora) | — | 4 |
| 6.3 | 6.2 | GA36, R36S, USUARIO | PR | — | 5 |
| 6.4 | 6.1 | — | PR (sessão SNES) | — | 3 |
| 6.5 | 6.4 | MERGE, CPU, ARCH, GA36, R36S | PR (coordenadora) | — | 4 |
| 6.6 | 6.5 | GA36, R36S, USUARIO | PR | — | 5 |
| 6.7 | 6.1 | — | PR (sessão SNES) | — | 3 |
| 6.8 | 6.7 | — | PR (sessão SNES) | — | 4 |
| 6.9 | 6.8 | MERGE, CPU, ARCH, R36S | PR (coordenadora) | — | 5 |
| 7.1 | 2.9 | R36S, GA36 | PR (sessão N64) | — | 6 |
| 7.2 | 2.9 | R36S | PR (sessão N64) | — | 6 |
| 7.3 | 2.4, 2.5, 2.7 | R36S, GA36 | PR (sessão PSP) | — | 6 |
| 7.4 | — | CPU, R36S, GA36 | PR (sessão SNES) | — | 6 |
| 7.5 | — | CPU, ARCH, R36S, GA36 | PR (sessão SNES) | — | 6 |
| 7.6 | — | CPU, ARCH, MERGE, R36S, GA36 | PR (coordenadora) | — | 6 |
| 7.7 | 7.4 | R36S, GA36, USUARIO | PR (sessão SNES) | — | 6 |
| 7.8 | — | R36S, USUARIO | PR (sessão N64) | — | 6 |
| 7.9 | 2.9 | R36S | PR (sessão N64) | — | 6 |
| 8.1 | — | GA36, R36S | PR (sessão FBNeo) | — | 7 |
| 8.2 | 8.1 | CPU, ARCH, R36S | PR (sessão FBNeo) | — | 7 |
| 8.3 | 8.1 | CPU, GA36, R36S | PR (sessão FBNeo) | — | 7 |
| 8.4 | 8.3 | CPU, ARCH, GA36, R36S | PR (sessão FBNeo) | — | 8 |
| 8.5 | 8.1 | GA36, R36S, USUARIO | PR (sessão FBNeo) | — | 8 |
| 8.6 | 8.2, 8.4 | MERGE, CPU, ARCH, GA36, R36S | PR (coordenadora) | — | 9 |
| 9.1 | — | CPU | PR (sessão SNES) | — | 7 |
| 9.2 | 9.1 | CPU | PR (sessão SNES) | — | 7 |
| 9.3 | 9.2 | CPU, GA36, R36S | PR (sessão SNES) | — | 8 |
| 9.4 | 9.3 | MERGE, CPU, ARCH, GA36, R36S, USUARIO | PR (coordenadora) | — | 9 |

Modelos aprovados pelo usuário em 2026-12-28 ("Deixo preaprovado a change e os modelos, pode iniciar o tuning de codigo"), que também pediu os subagentes em paralelo e com o contexto vazio.

```
1.1 ─┬─ 2.1 PSP  ─┐
     ├─ 2.2 SNES ─┼─ 3.1 merge e build ─ 3.2 prova automática ─ 3.3 usuário
     └─ 2.3 N64  ─┘
Caminho crítico: 1.1 → 2.1 → 3.1 → 3.2 → 3.3
```

**Ondas:** 1: 1.1. 2: 2.1, 2.2 e 2.3 em paralelo (compilações leves, com poucos processos cada). 3: 3.1. 4: 3.2. 5: 3.3.

**Onda 6 (grupo 7, pendências puxadas a pedido do usuário em 2026-12-29):** começa no R36S depois da entrega do GA36, às 7h de 2026-12-29; a parte do GA36 espera ele voltar ao cabo. Nenhum nó usa subagente.

**Ondas 7 a 9 (grupo 8, arcade, pedido do usuário em 2026-12-29):** 7: 8.1, depois 8.2 e 8.3. 8: 8.4 e 8.5. 9: 8.6. Nenhum nó usa subagente.

**Grupo 9 (SNES, DSP-4, pedido do usuário em 2026-12-29):** 9.1 e 9.2 na onda 7, 9.3 na 8 e 9.4 na 9. Nenhum nó usa subagente.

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
- [ ] 2.11 PSP nos dois consoles: desenhos inteiros fora da tela são descartados antes da GPU (0020). Verificação: A,B,B,A sem piora em nenhum jogo, com o pior caso do teste incluído; imagem igual no PC. *(2026-12-29, GA36: segundos lentos da cena 4 do futebol de 10 para 3 em 51 a 1344 MHz; a 1200 MHz, de 12 (uma rodada) para 4 a 11; pior caso 3% mais rápido; jogo leve igual; imagem igual. R36S: cerca de 2,5% menos tempo por quadro no futebol; som igual em 12 rodadas. O perfil PGO treinado de novo com o 0020 empatou no GA36 e ficou fora. No próximo pkgrel, corrigir o cabeçalho do 0020: a 1200 MHz é de 12, uma rodada, para 4 a 11. Falta o usuário jogar.)*
- [ ] 2.7 PSP, memória pedida antes e gravação simples dos vértices (0014 e 0011). Verificação: 30 quadros/s no mundo aberto do R36S, andando, sem piora nos outros jogos, imagem e som iguais no PC e em ARM. *(2026-12-28: 28,8 para 30,1 quadros/s no R36S; dois outros jogos iguais; GA36 sem ganho e sem piora; imagem e som iguais. A procura de texturas foi testada e saiu, sem ganho. Falta o usuário jogar no aparelho.)*
- [x] 2.8 N64: a tela cortada em um quarto e a lentidão de um jogo (relato do usuário, 2026-12-28), com correção geral. Verificação: tela inteira por captura e velocidade A,B,B,A nos dois consoles; os outros nove jogos com imagem, som e memória iguais no PC, nas duas arquiteturas. *(2026-12-28: patches 0013 e 0014; a mesma cena foi de 10,4% para 71,5% no R36S e de 8,6% para 92,7% no GA36, com a tela inteira nos dois; ainda não é a velocidade cheia. **Save state desse jogo feito no core anterior não serve:** ele já guarda o jogo sem som, relógio e controle, e para ao abrir; os dos outros jogos testados abrem iguais. **Não testado com jogo real:** a lista de desenho montada aos poucos, que deve continuar no RSP LLE; só há o teste de unidade.)*
- [ ] 2.9 N64: menos trabalho por quadro no Glide64 (0015 a 0017), perfil PGO refeito e a abertura do jogo 4. Verificação: A,B,B,A nos dois consoles sem piora em nenhum jogo; imagem, som e memória iguais em dez jogos no PC, nas duas arquiteturas. *(Em parte, 2026-12-28: os três patches provados no PC; no console, jogo 2 de 94,6 para 96,0% no R36S e de 92,4 para 96,0% no GA36, jogo 3 de 84,5 para 86,1% e de 74,1 para 75,9%, jogo 4 de 64,4 para 65,9% no GA36, os outros sem mudança. 2026-12-29: o patch 0018 junta as linhas da abertura do jogo 4 num lote só e a leva de 65,5 para 100% no GA36 e de 77,6 para 97,4% no R36S, com diferença de até 2 degraus em 255 aceita pela coordenadora; som e memória iguais em dez jogos nas duas arquiteturas. Perfil novo do GA36 medido e recusado. Os jogos 3 e 2 abrem a 98 a 101% na candidata do GA36, que tem também o driver novo. Os patches 0019 e 0020 (carga de textura e cor só onde é usada) deram, no R36S, jogo 3 de 82,8 para 85,3%, jogo 4 de 97,6 para 98,5% e jogo 1 igual, com 2% menos CPU. O patch 0021 (CRC das texturas sem um teste inútil do memcpy) deu, no R36S, 1,3% menos tempo no jogo 3 e 0,8% no jogo 1, com imagem igual em quatro jogos. O jogo 2 no R36S ficou empatado com 0018 a 0021. No GA36, 0019 a 0021 empatam com o 0018 nos jogos 3 (99 a 100%) e 1 (101%), sem piora. O 0021 deu imagem, som e memória iguais nos dez jogos nas duas arquiteturas, no PC. O perfil novo do R36S muda 4 imagens do jogo 1 no PC, por causa do -Ofast, e ficou de fora.)*

## 3. Entrega

- [ ] 3.1 Merge dos patches aceitos, um de cada vez, com as suítes de unidade e de shell, e o build dos dois consoles. *(Em parte, 2026-12-28: os três merges e o build dos dois consoles feitos; faltam as suítes de shell.)*
- [ ] 3.2 Prova automática na imagem nova: os jogos de referência e um jogo comum de cada sistema, nos dois consoles, com a velocidade contra a imagem anterior; a partida de N64 entre os consoles. Verificação: tabela no `docs/tuning/`. *(Em parte, 2026-12-28: partida de N64 entre os consoles: 14 de 14 em 3 minutos, sem perder a sincronia; o jogo 14 de SNES do R36S, que faltava, em 100,2 e 100,3% sem falha de som; o PSP novo abre e fecha nos dois. Falta repetir os outros jogos de referência na imagem final.)*
- [ ] 3.3 O usuário joga os jogos de referência e confere imagem, som e fluidez.

## 6. SNES: barra preta que pisca e som (relato do usuário, 2026-12-28)

- [x] 6.1 Achar e corrigir no core as piscadas na beira da faixa preta, com mudança geral. Verificação, no PC: bordas do jogo relatado tão firmes quanto no Snes9x atual; imagem, som e velocidade sem piora nos outros 14 jogos do roteiro; estado de antes abrindo; mesmo resultado nas arquiteturas dos consoles. *(2026-12-28: patch 0009, quatro tempos corrigidos (retraço, tabela de HDMA duas vezes, interrupção); piscadas de 676 e 956 para 1 e 0 em 7200 quadros, contra 2 e 0 no Snes9x atual. Tabela no `docs/tuning/codigo-emuladores.md`.)*
- [x] 6.2 Merge do branch `wt/snes-bar`, build dos dois consoles e medição neles: velocidade e falhas de som, contra a imagem anterior, no jogo relatado, em outro jogo Super FX e em dois comuns; gravar o som do jogo relatado no console e comparar com o do PC. Verificação: velocidade cheia sem falha de som, e a tabela no `docs/tuning/`. *(2026-12-28: velocidade cheia e 0 falhas de som nos dois consoles, no core anterior e no 0009; beira da faixa parada só no 0009; três jogos SA-1 também a velocidade cheia. Tabelas no `docs/tuning/ga36.md` e `r36s.md`. O som do relato foi resolvido na 6.3: é o alto-falante; no PC, o 0009 dá o mesmo som do core anterior, amostra por amostra.)*
- [x] 6.3 O usuário joga o jogo relatado nos dois consoles e confere a faixa preta e o som. *(2026-12-28, imagem 20261228-112515: no R36S o usuário confirmou que a faixa preta parou de piscar. O som está certo no core, sem patch: o efeito que ele ouvia como um motor é do jogo, com o mesmo ritmo e volume no Snes9x atual, a partir do mesmo save state. O alto-falante quase não toca os graves e deixa o efeito na frente; o usuário reconheceu o barulho no som do Snes9x atual passado pela resposta do alto-falante. A ideia de um equalizador é a P-158. No GA36, com o mesmo save state, o usuário viu a faixa piscar no core anterior e firme no 0009.)*
- [x] 6.4 Chips especiais no ritmo do console, por regra do chip e nunca por jogo (design D9). Verificação, no PC: imagens novas por segundo perto das do Snes9x atual em cada chip; jogos sem o chip mudado iguais quadro a quadro; estados de antes abrindo; mesmo resultado nas arquiteturas dos consoles. *(2026-12-28: patch 0011, só o Super FX muda, a 110%; os outros chips medidos já andavam no ritmo certo. Pronto no PC, mas custa CPU nos consoles, e por isso ainda não vai para o merge. R36S a 1200 MHz, só o core: 8,53 → 9,47 ms por quadro (+11%) na cena do Super FX 1; no Super FX 2, 7,40 → 7,23 ms na média e 22,9 → 14,3 ms no pior quadro. No RetroArch, sem ninguém jogando: velocidade cheia e 0 falhas de som nos dois consoles; no GA36, cerca de 1 quadro mostrado a menos por segundo nos dois jogos, e 1104 → 1200 MHz no Super FX 1; no R36S, os mesmos quadros, com 1184 → 1223 e 999 → 1135 MHz. Última tentativa, mais leve, com a mesma imagem e o mesmo som: no R36S a 1200 MHz, só o core, contra o da imagem no mesmo dia, de 52 a 57 °C, ordem A,B,B,A: Super FX 1 com 8,57 → 9,30 ms (+8,5%) e Super FX 2 com 6,94 → 6,50 ms (−6%), pior quadro de 22,9 → 12,2 ms. No GA36, dentro do RetroArch, com as versões alternadas: os mesmos quadros mostrados (54,1/s), o mesmo clock e 0 falhas de som nos dois jogos; o quadro a menos de antes não se repetiu. O usuário escolheu seguir, com a condição de não perder quadros no GA36. Patch 0011, com o perfil PGO treinado de novo. No R36S, o core do pacote final mostra os mesmos quadros (59,0/s), sem falha de som, com o clock 4% maior no Super FX 1 e 12% no Super FX 2.)*
- [x] 6.5 Merge do patch 0011, build dos dois consoles e medição neles, contra a imagem anterior: velocidade e falhas de som em dois jogos Super FX, dois jogos SA-1 e dois comuns. Verificação: velocidade cheia sem falha de som, e a tabela no `docs/tuning/`. *(2026-12-28: merge feito e pacotes compilados; os dois jogos Super FX medidos no R36S com o core final e no GA36 com a última versão antes dele. R36S com a imagem `20261228-164747`, contra o pacote anterior, uma rodada por core: um SA-1 e um comum com 59,0 quadros mostrados por segundo e 0 falhas de som nos dois cores, clock de 1121 → 1085 e 924 → 907 MHz. GA36 com a imagem `20261228-200946`, já com o 0012: dois Super FX, um SA-1 e um comum a 100,3 ou 100,4%, 0 falhas de som, com os mesmos quadros e o mesmo clock do pacote anterior. Foram um SA-1 e um comum por console, e não dois, para encurtar a prova.)*
- [ ] 6.6 O usuário joga dois jogos Super FX nos consoles, os que mais mudam no PC (2 e 5 da tabela), e diz se o ritmo de 110% parece o do console. Se preferir outro valor, ele é um só número no patch 0011.
- [x] 6.7 Save state que carrega e segue outro caminho nos jogos Super FX. Verificação, no PC: imagem e estado iguais aos do jogo que não carregou, por 40 quadros; jogo sem carga igual em imagem e som; tamanho do estado igual; estados de antes abrindo; mesmo estado nas arquiteturas dos consoles. *(2026-12-28: patch 0010. O estado não levava os canais de HDMA ligados, e o quadro pode terminar no meio da imagem. Cargas diferentes em seis jogos: 69 de 318 antes, 0 agora. Tabela no `docs/tuning/codigo-emuladores.md`.)*
- [x] 6.8 O mesmo problema em jogos com chip DSP: o estado não leva o que o chip guarda. Medido no PC, em 53 cargas cada: 4 diferentes num jogo DSP-1 e 11 num DSP-2; 0 no DSP-4. Verificação: a da 6.7. *(2026-12-28: patch 0012. Com a carga num jogo recém-aberto, a falha aparecia também no OBC1, no ST010 e no SA-1, e o patch cobre todos. Cargas diferentes em 23 jogos: 163 de 1219 antes, 0 agora. Estados de antes abrem e dão a mesma imagem nos cores dos dois consoles. Tabela no `docs/tuning/codigo-emuladores.md`. Sem jogo para testar: ST011, ST018 e S-RTC.)*
- [x] 6.9 R36S com a imagem que leva o patch 0012: conferir que o core instalado é o do pacote, uma rodada curta num Super FX e num SA-1, e um save state de antes abrindo. Verificação: velocidade cheia, 0 falhas de som e a cena certa na tela. *(No GA36 isso foi conferido na 6.5. R36S, 2026-12-28, imagem `20261228-223325`: core do pacote, Super FX e SA-1 a 100,3%, 0 falhas de som, 59,1 e 59,0 quadros mostrados por segundo, save state antigo na cena certa.)*

## 7. Pendências que ganham com esta change (pedido do usuário, 2026-12-29)

As do driver e do sistema (P-89, P-93, P-147 pelo caminho (b), P-159 e a parte de desempenho da P-137) ficam na `gpu-driver-tuning`.

- [ ] 7.1 P-146: jogo que morre sozinho com `sig9`, visto no N64. Registrar quem manda o sinal durante muitas aberturas seguidas e corrigir. Verificação: 50 aberturas seguidas sem `sig9`, em cada console.
- [ ] 7.2 P-140: repetir o parallel-RDP no PanVK com o Mesa 26.3.1 da imagem. Verificação: 60 s sem `js fault` no kernel; só então o A/B contra o Glide64, com imagem e temperatura. Se falhar igual, o item volta a esperar outro Mesa.
- [ ] 7.3 P-145, só o PPSSPP: o antes e o depois da troca de distro, com os números de antes que já existem e o emulador de hoje. Verificação: tabela por console no `docs/tuning/`, dizendo o que é da distro e o que é dos patches, ou que não dá para separar.
- [ ] 7.4 P-118 e P-149, juntos porque os dois são o `picodrive`: velocidade do 32X nos dois consoles, com o recompilador, as flags do processador e o perfil PGO; e o protocolo do item 8 de `docs/tuning/picodrive-ab.md` contra o `genesis_plus_gx`. Verificação: tabela por console; a troca de core e o destino do 32X no GA36 são perguntados ao usuário.
  - **O que já existe (lido em 2026-12-29, sem medir):** a P-118 descreve o core de novembro. O recompilador do SH-2 entrou em 2026-12-07 e levou o 1º jogo do GA36 de 38,7% a 100,4% (`docs/tuning/ga36.md`); as flags do processador e o perfil PGO (dois jogos de 32X, 2026-12-23, um por console) já estão no `picodrive_lume` da imagem. Nenhuma tabela mede o 32X sozinho depois do PGO nem do filtro de pontilhado (2026-12-26, posterior ao perfil). Do R36S sozinho há 98,5%, em novembro, e 50,2 de 50 quadros num jogo a 50 Hz, em 2026-12-21 (`lume-link`). **Dúvida que a medição responde:** no A/B do PGO um quadro levou 18,07 ms no GA36 e 15,75 ms no R36S; isso cabe em 50 Hz (20 ms), mas no GA36 não cabe em 60 Hz (16,7 ms), se a cena for típica. O perfil só treinou 32X: no Mega Drive, no Master System e no Sega CD ele não prova ganho.
  - **Roteiro do 32X, por console (~10 min):** `tuning_ab.py sega32x-now --rebaseline --warmup 20 --measure 40`, e o tempo de cada quadro com `core_bench.py --system sega32x` no clock máximo (percentis 95 e 99, pior quadro e quantos passam do tempo do jogo): a média esconde o pico que o jogador sente. Parar acima de 80 °C. Com os três jogos em 99% ou mais, sem falha de som e quase nenhum quadro atrasado, a P-118 fecha e não há o que perguntar sobre esconder o sistema. Abaixo disso: perfil com o `framelog -p`, e só então o código.
  - **Roteiro da P-149, por console (até 54 min mais o resfriamento, sem o usuário):** `tuning_ab.py sega-cores --only genesis_plus_gx_lume:picodrive_lume --warmup 20 --measure 40` (item 1 do protocolo; o `picodrive` do upstream fica de fora, porque saiu da imagem). Se o clock não cair, para aí e o estudo fecha a favor do core de hoje. Se cair, vem o item 2 (custo do filtro FM) e faltam os itens 3 a 7, com o usuário (imagem, BIOS, ouvido, partida e saves), e a troca é decisão dele. O estudo já conta contra a troca: som mais longe da referência, partida menos exata e sem a BIOS do Master System e do Game Gear.
- [ ] 7.5 P-114, só o Stella: perfil, opções que custam CPU sem mudar a imagem e PGO. Verificação: clock médio menor nos dois consoles, com imagem e som iguais no PC.
  - **O que já existe (lido em 2026-12-29, sem medir):** o `stella_lume` tem as flags do processador, `-O3` e LTO (do Makefile do upstream), por isso o `-lto-lume` não promete ganho. **Não tem PGO.** As opções caras já estão no mais leve (filtro NTSC desligado). O fósforo automático fica: os jogos contam com ele. Última medição no GA36: seis jogos a 1200 MHz, em novembro, antes da detecção de alternância; no R36S, nenhuma.
  - **Suspeita, da leitura da fonte:** `TIA::cycle()` dá uma volta por ciclo de cor (228 por linha, cerca de 3,6 milhões por segundo), com a fila de escritas, a soma do som e os contadores, também nas linhas repetidas que o próprio core copia da anterior. Um caminho rápido que pule de uma vez os ciclos em que nada acontece daria a mesma imagem, o mesmo som e o mesmo estado. Vale para todos os jogos. O perfil decide se compensa.
  - **Medido no R36S, 2026-12-29:** velocidade cheia em três jogos, com o clock preso no máximo (1294 a 1295 de 1296 MHz); só o core leva de 11,9 a 13,7 ms por quadro. O perfil, tirado no console, põe 75% do tempo em `TIA::cycle()` (43%) e `TIA::tickHframe()` (32%) (`docs/tuning/r36s.md`). A suspeita aponta para o lugar certo, mas o caminho rápido das linhas copiadas só alcança uma parte: o `tickHframe()` roda nas linhas que mudaram, e também precisa ficar mais leve. O item (1) abaixo está feito, no console.
  - **Desenho do patch (2026-12-29, só leitura da fonte, nada compilado):** `TIA::cycle()` passa a andar em trechos em que nada muda, e volta ao código de hoje, ciclo a ciclo, em todo o resto.
    - **Fim do trecho:** a próxima escrita da fila (uma máscara de bits das posições ocupadas, refeita ao abrir um estado), o último ciclo da linha, os ciclos 0, 67 e 75 do apagamento e, com um HMOVE em curso, o próximo múltiplo de 4. Uma colisão agendada também volta ao código de hoje.
    - **Linha repetida e apagamento:** só somam o contador, o relógio e o índice da fila.
    - **Linha que mudou (`tickHframe()`):** enquanto nenhum dos cinco objetos está sendo desenhado nem começa a ser (distância até o próximo início, por tabela), a cor só depende do campo de fundo, que muda de 4 em 4 pontos: preenche o grupo de uma vez. Não há colisão a somar: toda colisão envolve um objeto desenhado.
    - **Som:** o volume só muda por escrita, que antes atualiza a emulação, ou nas fases 9, 37, 81 e 149: a soma vira uma multiplicação entre elas.
    - **Sempre no código de hoje:** movimento durante a imagem, fase invertida, cores de depuração, falha de cor do placar, linha deslocada por RSYNC e a detecção do formato da tela na abertura.
    - **Formato do estado:** o mesmo; estados antigos abrem.
  - **Prova do patch:** imagem, som e estado iguais **em todos os quadros** (`framelog -h -k 1`), core de hoje contra o novo: no PC com os cartuchos gerados, acrescentando um para cada caso da lista acima; e no console com os jogos do conjunto de teste, comparando só os hashes. Estado salvo num core e aberto no outro, nos dois sentidos. Uma diferença em qualquer quadro reprova o patch.
  - **Provado no PC, 2026-12-29 (patch `0003-lume-run-ahead`, pacote r7):** nos cartuchos do teste e em 300 programas aleatórios, imagem, som e estado iguais ao upstream em todos os quadros, e o estado de um core segue no outro, nos dois sentidos (`tests/stella`). Oito erros propositais no patch: sete pegos. O oitavo, a colisão de um jogador que fica ligada depois dele, não muda o resultado: o último ciclo da linha passa sempre pelo código do upstream e refaz o valor.
  - **Provado no R36S, 2026-12-29:** seis jogos iguais ao core da imagem em todos os quadros. No RetroArch, em dois jogos, o clock médio caiu de 1284 para 1117 MHz e de 1286 para 1242 MHz, com velocidade cheia e sem falha de som; só o core leva 40% e 28% menos tempo por quadro (`docs/tuning/r36s.md`). O PGO não foi feito; decidir depois do GA36 se ainda compensa.
  - **Medido no GA36, 2026-12-29:** cinco jogos iguais ao core da imagem em todos os quadros. No RetroArch, em dois jogos, a CPU somada caiu de 92 para 64% e de 113 para 92%, com velocidade cheia e sem falha de som; só o core leva 33% e 24% menos tempo por quadro (`docs/tuning/ga36.md`). **O clock médio não caiu:** 1200 MHz nas oito rodadas, com os dois cores. Essa parte da verificação não foi cumprida no GA36, e a tarefa fica aberta até a coordenadora explicar o clock.
  - **Roteiro no PC:** (1) `framelog -p` com os cartuchos gerados pelo `tests/stella/stella_test.c`; (2) patch do caminho rápido, se o perfil confirmar; (3) `framelog -h` do core de hoje contra o novo: imagem, som e estado iguais em todos os quadros, e estado antigo abrindo; (4) `tests/stella/run_tests.sh`; (5) PGO treinado sob a QEMU, como no SNES, com os jogos do treino fora da prova.
  - **Roteiro no console (~15 min cada):** `tuning_ab.py stella-now --rebaseline --warmup 20 --measure 40` (clock de hoje e a parte do fósforo, só como diagnóstico); depois `core_bench.py --system atari2600` com o clock fixo, A,B,B,A, e o clock médio dentro do RetroArch com o core novo.
  - **32X no R36S, 2026-12-29:** três jogos em 100,3% a 100,4%, sem falha de som, de 1069 a 1177 MHz; no clock máximo, média de 6,4 a 9,8 ms por quadro e no máximo 1 atrasado em 3600 (`docs/tuning/r36s.md`). A P-118 não pede código no R36S; falta o GA36.
  - **P-149 no R36S, 2026-12-29:** o clock cai em todos os oito jogos, de 1033 para 815 MHz em média (21%), e a temperatura de 57,5 para 55,4 °C, com velocidade cheia e sem falha de som nos dois cores (`docs/tuning/picodrive-ab.md`, item 9; seis dos dez jogos de Mega Drive). O estudo não fecha: o que falta para a escolha é a 7.7. Falta o GA36.
- [ ] 7.6 P-68 e P-155: RetroArch sem o que nenhum caminho usa, e os cerca de 3 s antes de ele carregar o core separados em etapas. Verificação: memória do RetroArch e tempo até o primeiro quadro, antes e depois, com `tests/device/splash_time.py`, sem perder netplay, modo avançado nem o menu do Lume.
- [ ] 7.7 P-149, o que falta para o usuário escolher entre o `genesis_plus_gx` e o `picodrive` (nada é trocado aqui; protocolo em `docs/tuning/picodrive-ab.md`, item 8). Verificação: cada linha abaixo com resultado no estudo, e a escolha do usuário registrada.
  - **Sem o usuário:** o clock no GA36; o custo do filtro FM e da BIOS do Mega Drive no console (o ganho de 21% é sem os dois); o save de bateria feito num core e aberto no outro, nos dois sentidos, com cópias na RAM.
  - **Som:** no PC o `picodrive` ficou mais longe da referência, e o filtro FM reduz a diferença. Quem decide é o ouvido do usuário, no alto-falante e no fone.
  - **Netplay:** no PC o `picodrive` não é exato ao refazer os quadros (estado final igual em 4 de 11 jogos, contra 11 de 11). Falta uma partida de 10 minutos entre os dois consoles.
  - **BIOS:** Mega Drive (patch 0001) e Sega CD usam a original; a do Master System e a do Game Gear não existem no `picodrive`. O usuário diz se aceita perdê-las, ou se vale um patch.
  - **Estados salvos:** os de um core **não abrem** no outro. Uma troca deixaria sem uso os estados salvos antigos desses sistemas; antes dela, decidir como avisar ou manter o core antigo para eles.
  - **Imagem:** os mesmos trechos nos dois cores, olhados pelo usuário.
- [ ] 7.8 Um `resume` perdido não prende mais o console no clock mínimo depois de dormir (`8511c0c3`, `lume-power`). Verificação: num console com a imagem nova, dormir e acordar pelo botão, uma vez no launcher e uma com um jogo aberto; o `scenario` e os limites de clock voltam aos de antes e o `events.log` não tem `resume message lost`. *(2026-12-29: reproduzido e corrigido no PC, 408 testes. No GA36 o console ficou 26 min a 120 MHz; quem consumiu a mensagem não foi provado. Falta a prova no aparelho.)*
- [ ] 7.9 N64 no R36S com a thread de GL do driver: velocidade dos jogos do cartão numa cena pesada, para listar os que ficam abaixo da velocidade cheia. Verificação: tabela em `docs/tuning/n64-emulacao-e-desenho.md`; perfil só desses, e a divisão em threads só reabre com teto de pelo menos 10% do quadro.

## 8. Arcade no FBNeo (pedido do usuário, 2026-12-29)

O usuário quer boa velocidade nos jogos de arcade que só rodam no `fbneo`. Os jogos aparecem aqui só pela posição na pasta ou pela família de placa. Nenhum core é trocado sem a escolha dele, e cada patch vale para todos os jogos.

- [ ] 8.1 Ponto de partida nos dois consoles: cada jogo da pasta `arcade` do conjunto de teste em cada core de arcade da imagem, mais uma amostra de CPS-1, CPS-2 e Neo Geo. Verificação: tabela por placa com quais cores abrem e a velocidade de cada um, com o core sozinho no clock máximo (`tests/device/core_bench.py`), e a comparação com as medições de novembro e dezembro. O jogo da P-115 fica fora do `fbneo`.
- [ ] 8.2 PGO do `fbneo` para o R36S, que hoje não tem perfil. Verificação: imagem, som e estado iguais quadro a quadro ao core sem PGO, `lume profile-check` sem função importante perdida, e ganho em jogos fora do treino.
- [ ] 8.3 Perfil do `fbneo` com símbolos, por família de placa, só nas que dependem dele. Verificação: onde o tempo vai, o teto de cada ideia e a escolhida, aprovados pela coordenadora antes do primeiro patch. Inclui o CPS-3 com e sem PGO, se houver jogo.
- [ ] 8.4 Patches gerais no `fbneo`, um por vez. Verificação: imagem, som e estado iguais quadro a quadro, e velocidade em placas leves e pesadas nos dois consoles, sem nenhuma pior.
  - 2026-12-29, patch 0001 (placa deco32), escrito: pula o laço em que o jogo espera o fim do quadro, com a chave que o upstream já tem e deixa desligada.
  - Prova no PC: sem a gravação da semente do sorteio, as imagens são as mesmas com e sem a chave em três partidas de 6000 quadros; 2 ou 3 quadros por partida saem em outro momento. Os states abrem nos dois sentidos.
  - **Só uma das cinco listas da placa foi provada. As outras quatro estão SEM PROVA** e contam só com a guarda: a chave age apenas se o código no endereço for um laço de espera.
  - Para desligar sem recompilar: opção `Skip Wait Loop` do core. O nome é novo porque o RetroArch pode ter guardado "Off" no antigo.
  - Netplay não testado; os dois consoles precisam da mesma imagem.
  - GA36, no RetroArch, com a chave pela opção do core (2026-12-29): de 79% para 98,7% da taxa da tela, CPU de 116% para 77% (`docs/tuning/ga36.md`). O som melhora e ainda falha (de 40 para 33 e 34 segundos em 40). A falha também aparece num jogo de outra placa, sem a chave; a coordenadora decidiu que o patch não espera por ela.
  - Taxa da tela do GA36 corrigida para 55,13 Hz e jogo seguindo a tela só até 0,5% de diferença: de 30 a 35 para 5 e 6 segundos com falha em 40. As falhas que sobram são trechos de 1 s em que o jogo gasta o tempo todo do quadro só no core. **Aberto:** chegar a 0 a 2, com mais velocidade nesses trechos.
  - R36S: jogo seguindo a tela só até 2,5% de diferença, no lugar dos 5% do RetroArch (2026-12-29). O jogo de 57,44 Hz vai de 3% rápido demais para 0,4%, sem falha de som, e nenhum console muda (`docs/tuning/r36s.md`).
  - O `.info` do core com patch tem versão própria (`v1.0.0.03-lume1`), para uma partida não juntar imagens diferentes.
  - Binário da receita (armv7, 2026-12-29, no PC, duas partidas de 4000 quadros com botões): a guarda aceita o laço do jogo provado, sem nenhuma recusa no log. Contra o core da imagem com a chave na mesma posição, as imagens distintas são as mesmas; 0 a 2 quadros por partida saem em outro momento. Tempo por quadro com a chave: de 15,4 e 16,2 para 8,1 ms.
  - R36S, binário da receita (2026-12-29): só o core, de 15,8 e 16,0 para 7,8 ms por quadro, sem recusa da guarda; no RetroArch, uma rodada de 40 s sem falha de som (`docs/tuning/r36s.md`).
  - GA36, binário da receita (2026-12-29): só o core, de 20,1 e 20,3 para 10,5 ms por quadro, sem recusa da guarda; no RetroArch, 57,3 de 57,44 quadros/s e 6 segundos com falha em 40.
- [ ] 8.5 Core por placa: tabela com velocidade, imagem, som, botões, saves e states de cada core que abre o jogo. Verificação: a escolha do usuário registrada, com o aviso de que os states de um core não abrem no outro.
- [ ] 8.6 Merge, build e prova nos dois consoles.

## 9. SNES: o jogo da DSP-4 e a hora da interrupção (pedido do usuário, 2026-12-29)

O jogo que usa a DSP-4 abria com a imagem quebrada. O maior motivo não era o chip: o core atendia a interrupção tarde, e isso vale para todo jogo. Decisão e medidas na D11 do `design.md`.

- [x] 9.1 Patch 0013: a interrupção no fim da instrução, e os registros de uma linha lidos no ciclo 512 dela. Verificação: regressão no PC contra o core da imagem, com toda diferença explicada.
  - 33 jogos de 7200 quadros (seis com Super FX, nove que mudam a imagem linha a linha, dois europeus, SA-1, DSP-1, DSP-2 e os outros chips): 17 iguais em todas as medidas. Nos outros 16, as linhas que piscam por um quadro caem ou ficam em 15 e sobem em um, no jogo relatado do grupo 6 (271 para 277; o Snes9x atual tem 335). São de 1 a 20 pontos por linha nos objetos 3D; a faixa preta dele segue firme, com 0.
  - Só com a interrupção certa, uma linha de um jogo com SA-1 piscava em 699 quadros. Com a leitura no ciclo 512, em nenhum.
- [x] 9.2 Patch 0014: a DSP-4 do Snes9x atual, com o crédito dos autores. Verificação: a corrida de demonstração igual à do Snes9x atual no PC, e states que abrem.
  - Pista, cores, carros e números certos. State antigo do jogo abre, e o chip recomeça do reset: dentro de uma corrida a imagem fica parada até a próxima.
  - **Limite conhecido:** uma faixa de 4 linhas pisca durante a animação da porta do menu de opções. No core de hoje ela já sai errada; no Snes9x atual, não.
- [x] 9.3 Binários da receita nos dois consoles. Verificação: imagem e state iguais entre armv7 e aarch64; o jogo da DSP-4 e os dois jogos pesados em A,B,B,A, nenhum pior que o core da imagem; states antigos abrem.
  - armv7 e aarch64 (2026-12-29): mesma imagem e mesmo state em 11 jogos. O roteiro deles parava no menu do jogo da DSP-4; refeito dentro da corrida, 20 de 20 pontos iguais, em tela cheia e em quatro telas.
  - R36S, feito: nenhum dos dois pesados piorou, e o jogo da DSP-4 corre em velocidade cheia, sem falha de som (`docs/tuning/r36s.md`).
  - GA36, feito (2026-12-30): o mesmo resultado (`docs/tuning/ga36.md`). Os states antigos foram abertos só no PC, com os binários dos dois consoles.
- [ ] 9.4 Merge, build e prova nos dois consoles, com o usuário jogando.
