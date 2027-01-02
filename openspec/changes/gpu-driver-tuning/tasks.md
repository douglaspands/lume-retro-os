# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO`, `MERGE`. Divididos com as outras changes ativas do branch (`emulator-code-tuning`, `saturn-emulator`, `launcher-adjustments`, `picture-smoothing`, `game-integrity-effects`, `msx-core`, `neogeo-pocket-core`, `wonderswan-core`, `tamagotchi-core`, `lume-link`, `battery-tracking`, entre outras).

"PR (driver)" é a sessão desta change; "PR (coordenadora)" é a do checkout principal, que controla consoles, build e merge.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | CPU, ARCH:aarch64 | PR (coordenadora) | — | 1 |
| 1.2 | 1.1 | R36S | PR (coordenadora) | — | 2 |
| 1.3 | 1.1 | CPU, R36S | PR (driver) | — | 2 |
| 1.4 | 1.2, 1.3 | MERGE, CPU, ARCH, R36S, USUARIO | PR (coordenadora) | — | 3 |
| 1.5 | 1.4 | CPU, ARCH, R36S | PR (driver) | — | 4 |
| 2.1 | — | CPU, ARCH:aarch64 | PR (driver) | — | 1 |
| 2.2 | 2.1 | R36S | PR (driver) | — | 2 |
| 2.3 | — | — | PR (driver) | — | 1 |
| 2.4 | 5.2 | GA36 | PR (driver) | — | 3 |
| 5.1 | — | — | PR (driver) | — | 1 |
| 5.2 | 5.1 | CPU, GA36, R36S | PR (driver) | — | 2 |
| 5.3 | 5.2 | — | PR (driver) | — | 3 |
| 6.1 | 5.2 | GA36 | PR (driver) | — | 3 |
| 6.2 | 5.1 | GA36, USUARIO | PR (driver) | — | 3 |
| 6.3 | — | — | PR (driver) | — | 1 |
| 6.4 | 5.2, 6.3 | CPU, ARCH:armv7, GA36 | PR (driver) | — | 3 |
| 7.1 | 2.1, 5.2 | GA36, R36S | PR (driver) | — | 3 |
| 7.2 | 7.1 | — | PR (driver) | — | 4 |
| 8.1 | — | GA36, R36S | PR (driver) | — | 3 |
| 8.2 | 8.1 | GA36, R36S | PR (driver) | — | 3 |
| 8.3 | 8.1 | CPU, ARCH, GA36, R36S | PR (driver) | — | 4 |
| 8.4 | 8.2, 8.3, 8.5, 8.7 | MERGE, CPU, ARCH, GA36, R36S, USUARIO | PR (coordenadora) | — | 6 |
| 8.11 | 8.10 | CPU, ARCH, GA36 | PR (driver) | — | 3 |
| 8.12 | 8.10 | CPU, ARCH, GA36 | PR (RetroArch) | — | 3 |
| 8.5 | — | R36S | PR (driver) | — | 3 |
| 8.7 | 8.5 | GA36, R36S, USUARIO | PR (driver) | — | 4 |
| 3.1 | 2.2, 2.3, 2.4, 5.3, 6.1, 6.2, 6.4, 7.2 | USUARIO | PR (driver) | — | 4 |
| 3.2 | 3.1 | CPU, ARCH, R36S, GA36 | PR (driver) | — | 5 |
| 3.3 | 3.2 | MERGE, CPU, ARCH, GA36, R36S, USUARIO | PR (coordenadora) | — | 6 |
| 4.1 | 1.4, 3.3 | GA36, R36S, USUARIO | PR (coordenadora) | — | 7 |

Modelos: nenhum nó usa subagente. Se um passar a usar, o modelo é proposto aqui e espera a aprovação do usuário.

```
1.1 ─┬─ 1.2 velocidade ───┬─ 1.4 imagem no R36S ─ 1.5 base dos ports
     └─ 1.3 conformidade ─┘          │
2.1 ─ 2.2 perfil do R36S ─┐          │
2.3 leitura do Vulkan ────┼─ 3.1 usuário escolhe ─ 3.2 patches ─ 3.3 entrega ─ 4.1 usuário joga
5.1 mapa: ferramenta ─ 5.2 medidas ─┬─ 5.3 documento ──┤
                                    ├─ 2.4 perfil GA36 ┤
                                    └─ 6.1 lima L1 a L7┤
5.1 ─ 6.2 lima: GPU travada ───────────────────────────┤
6.3 patches do lima ─ 6.4 prova no GA36 (após 5.2) ────┤
2.1, 5.2 ─ 7.1 chamadas ao kernel ─ 7.2 plano ─────────┘
8.1 perfil do sistema ─┬─ 8.2 ajustes sem patch ─┬─ 8.4 entrega
                       └─ 8.3 patches ───────────┤
8.5 clock nos jogos leves (P-159) ─ 8.7 bateria ─┘
Caminho crítico: 5.1 → 5.2 → 6.1 → 3.1 → 3.2 → 3.3 → 4.1
```

**Ondas:** 1: 1.1, depois 2.1 (um build por vez), com 2.3 e 5.1 em paralelo. 2: 1.2, 1.3 e 2.2 em fila no R36S; 5.2 no GA36 e depois no R36S. 3: 1.4, 5.3, 2.4, 6.1, 6.4, 7.1 e 8.5 (em fila nos consoles) e 6.2 com o usuário. 4: 1.5, 7.2, 8.7 e 3.1. A 6.3 só escreve código e roda na onda 1. 5: 3.2. 6: 3.3. 7: 4.1.

**Patches de driver e IA (regra, 2026-12-30):** os autores do Panfrost pedem, em `docs/drivers/panfrost.rst` do Mesa, que ninguém envie patch feito com IA. Todo patch `lume-gpu` é feito com IA, diz isso no cabeçalho com `Generated-by: LLM`, vale só no Lume e nunca vai para o Mesa nem para o kernel. Patch novo em pasta do Panfrost espera a palavra do usuário sobre esse pedido (a coordenadora leva a pergunta).

**Janelas de aparelho:** as medições rodam sem o usuário, com os consoles no cabo e sem jogo aberto. Com o usuário: o OK de cada instalação (1.4 e 3.3), a 6.2 (o GA36 pode precisar ser reiniciado na mão) e a 4.1.

## 1. Blocos guardados continuam ligados à memória (G1 e G2, aprovado em 2026-12-28)

- [ ] 1.1 Patch `lume-gpu-0003` na série do `aports/mesa`, só em `src/panfrost`, com o teto de 32 MB, o cabeçalho que o marca como gerado e o build do R36S. Verificação: o patch aplica no fonte fixado, os testes do aport passam e o pacote compila nas duas arquiteturas.
- [ ] 1.2 Medição do driver compilado no R36S, montado por cima do instalado, do mesmo save state e alternado: a cena pesada do Saturn e a do N64, mais um jogo 2D do Saturn, um de PSP e um sistema leve. Verificação: pelo menos 3 pontos a mais na cena do Saturn, nenhum outro pior além do ruído, a mesma imagem e o mesmo som, memória e temperatura anotadas, 30 minutos sem travar e com a memória ligada dentro do teto.
- [ ] 1.3 Conformidade: dEQP GLES no R36S com e sem o patch, e shader-db igual. Verificação: nenhum teste que passava passa a falhar.
- [ ] 1.4 Merge, imagem do R36S e instalação, com o OK do usuário. Verificação: console de volta, launcher e um jogo de cada tipo abrem, saves iguais aos copiados antes.
- [ ] 1.5 Base glibc dos ports com a mesma série (`lume build-glibc`). Verificação: a lista de patches do manifesto é igual à do `aports/mesa`, e um port abre em cada console. No R36S, comparar um port pesado com e sem `SDL_KMSDRM_ATOMIC=0`: num jogo de Saturn limitado pela GPU, a coordenadora mediu 86% com a espera por cerca do SDL e 100,4% sem ela. **Feito em 2026-12-28:** as duas bases compiladas e a do GA36 aberta num port livre, sem instalar (`tests/device/glibc_base_try.py`): 15 s rodando, imagem certa, fechou, nada montado. No GA36 o driver é byte a byte o já instalado, porque o 0002 e o 0003 só mudam Vulkan e panfrost. **R36S, mesmo dia:** o port abriu com a base arm64 nova, imagem certa, arquivos do cartão iguais; manifestos em `wt/glibc-base` (eb669cea). **Falta:** instalar na primeira imagem do R36S depois da entrega do GA36, e a comparação do `SDL_KMSDRM_ATOMIC=0`, que precisa de um port pesado (o cartão só tem dois leves).

## 2. Investigação das demandas

- [ ] 2.1 Mesa do R36S com nomes de funções, só para teste, fora da imagem. Verificação: o perfil de um jogo mostra funções do driver pelo nome, com a mesma velocidade do normal.
- [ ] 2.2 Perfil do driver no R36S (G3 e G4) nas cenas do Saturn e do N64: as funções mais caras, o motivo de cada envio à GPU e quem o pede, o driver ou o emulador. Inclui a G17: num jogo de Saturn, a geometria ocupa 78 a 85% da GPU e a pintura 15 a 17%; dizer por quê (vértices repetidos, índices, `tiler_heap`, passes sem desenho), só medindo. Verificação: tabela no `docs/tuning/r36s.md`, sem nome de jogo, com o ganho máximo possível de cada item.
- [x] 2.3 Leitura do PanVK para G5, G6 e G7: o que o driver GLES já faz com as constantes, o tamanho do patch e o risco. Verificação: texto no `design.md` com o caminho e o ganho esperado; o P-147 atualizado.
- [ ] 2.4 Perfil do driver no GA36 (G8) num sistema que use a GPU de verdade além do PSP. A medida do shader do P-89 (G9) saiu daqui em 2026-12-29: a imagem não traz shader nenhum, e ela espera a change deles (P-68). Verificação: tabela no `docs/tuning/ga36.md` que diga se o defeito aparece fora do PSP.
- [x] 2.5 P-147, caminho (b) (**encerrada sem fazer por decisão do usuário, 2026-12-29:** o caminho (a) já está feito, e a leitura da 2.3 espera ganho perto de zero no (b), que pediria um patch complexo no PanVK).

## 3. Patches novos

- [ ] 3.1 Proposta à coordenadora, que aprova em nome do usuário (autorização dele, 2026-12-29), ou ao próprio usuário: os patches candidatos, cada um com o motivo medido, o plano, o ganho esperado e o risco, do melhor para o pior. Verificação: a escolha, e quem a fez, registrada no `design.md`; os recusados com o motivo. As tarefas de cada patch aprovado entram aqui antes do código.
- [ ] 3.2 Cada patch aprovado, um por vez, pelo portão da spec: imitação quando der, código, conformidade, velocidade em jogos diferentes, imagem igual e 30 minutos. Verificação: o registro completo de cada um no `docs/tuning/`.
- [ ] 3.3 Merge, imagens, base glibc e instalação dos aceitos, com o OK do usuário. Verificação: a mesma da 1.4, nos consoles que mudaram.

## 4. Entrega

- [ ] 4.1 O usuário joga nos consoles que mudaram e confere imagem, som e fluidez em sistemas diferentes. Verificação: a resposta dele registrada aqui.

## 5. Mapa GPU contra CPU (D8 e D9)

- [ ] 5.1 Ferramenta que mede cada operação do D9 na GPU e na CPU com NEON, com o envio e a espera incluídos, e compara o resultado. Verificação: roda no PC com o Mesa por software, com teste de unidade do formato e da classificação `gpu`, `cpu` ou `depende`; duas rodadas seguidas dão a mesma classificação.
- [ ] 5.2 Medidas nos dois consoles, com clock fixo e com o normal, a até 58 °C no início. Verificação: três rodadas por linha, variação anotada, energia quando o console estiver na bateria.
- [ ] 5.3 Documento `docs/gpu/gpu-cpu-map.md`: a tabela de cada console, a lista das chamadas com ganho provado e o tamanho a partir do qual valem, as que se deve evitar e por quê, quem usa cada uma hoje, e como repetir. Verificação: cada linha `gpu` tem as medidas dos dois lados e o build; a lista de trocas possíveis nos emuladores (CPU para GPU) vai para a coordenadora.

## 6. Lima: eficiência e segurança (L1 a L9)

- [ ] 6.1 Medir L1 a L7 no GA36, num sistema 2D comum, no N64 e no PSP: tempo parado esperando a GPU, cópias a mais, blocos novos por segundo, memória guardada no pior caso. Verificação: tabela no `docs/tuning/ga36.md` com o ganho máximo possível de cada um; os sem ganho saem da lista com o motivo.
- [ ] 6.2 Falhas (L8 e L9): o que acontece no GA36 quando um envio falha e quando a GPU não termina, provocado de propósito, com os saves copiados e o usuário por perto. Verificação: o que o kernel, o jogo, o launcher e o log fizeram, e se foi preciso reiniciar.
- [x] 6.3 Patches `lume-gpu-0004` (L1) e `lume-gpu-0005` (L7), pedidos pelo usuário em 2026-12-28, guardados em `patches/` desta change (D12). Verificação: aplicam em ordem no fonte fixado, só mudam a pasta do lima, e a biblioteca do lima compila sem aviso novo.
- [ ] 6.4 Portão da spec para o 0004 e o 0005 no GA36, um de cada vez: shader-db igual, dEQP GLES2 com e sem, velocidade num jogo pesado, num 2D e num sistema leve a partir do mesmo save state, imagem igual e 30 minutos com a memória guardada dentro do teto. Antes do 0005, medir o máximo que o launcher, o `lume-menu` e um jogo guardam hoje, cada um e somados, e escolher o teto por isso (os 32 MB vieram do R36S). No 0004, contar os blocos novos por segundo com e sem o patch, em 2D e no N64. O driver de teste é montado por cima do instalado e desmontado no fim. Verificação: registro completo no `docs/tuning/ga36.md`; o que passar entra em `aports/mesa`, o que não passar fica com o motivo. **0004: medido em 2026-12-28, sem ganho em N64, SNES e Game Boy; não entra, e o resto do portão não foi feito. 0005: parado, falta medir o máximo guardado.**
  - **0006 e 0007 (menos perguntas ao kernel, busca direta dos blocos), 2026-12-28:** sem ganho em N64, SNES e PSP no GA36; não entram, guardados em `patches/`.
  - **0007 reaberto e 0008 (GL em outra thread), 2026-12-29:** ganharam no GA36, jogo 3 do N64 de 72,4 para 98,3%, mesma imagem; a coordenadora aprovou os dois na candidata e, depois da prova, na imagem final. No pacote: `lume-gpu-0004` e `lume-gpu-0005`, branch `wt/gpu-mesa-package`. **Nada disso é publicado (usuário, 2026-12-29): P-161.** Medidas em `docs/tuning/ga36.md`. **Prova na candidata feita em 2026-12-29:** 30 minutos de N64 sem travar, SNES, PSP, Saturn e launcher sem custo. A memória do jogo 3 estabiliza (10,4 minutos, coordenadora). **Falta, por ordem:** os trechos lentos dos jogos 2 e 5 contra o driver anterior; ~~a lista do dEQP~~ (feita em 2026-12-30: 17.160 testes, shaders inteiros incluídos, nenhum pior; `docs/tuning/ga36.md`) e o 0005 sozinho; a foto do PSP; e o passo de carregar estado do `driver_soak.py`, que acusa falha sem ser.
- [ ] 6.5 `lume-gpu-0006` no R36S (GL em outra thread, 2026-12-29). Aprovado pela coordenadora e junto em `e1754834`; medidas e 30 minutos em `docs/tuning/r36s.md`. Falta, por ordem: a conformidade à noite, nos dois consoles (base, novo, novo com a thread; `--dir /storage/.lume-test/conformance`, apagada no fim), e só depois dela o "em prova" da Wiki vira "de fábrica"; o Saturn depois da instalação; N64 com clock livre contra o modo desempenho. Verificação: nenhum teste do dEQP que passava passa a falhar.
  - **Conformidade no R36S feita em 2026-12-30:** 24.787 testes iguais, nenhuma falha (`docs/tuning/r36s.md`). O GA36 foi feito no mesmo dia, pela RAM. Faltam 2.764 testes de textura do GLES3, o Saturn e o clock livre no N64.
  - **Histórico, parado em 2026-12-29, 23h07:** o R36S está fora de uso (gravações perdidas no cartão 1 com um cartão em cada entrada; change `second-card`). A conformidade não rodou, e a decisão final do 0006 espera por ela. Um grupo pequeno de 168 testes terminou com o driver antigo pela RAM e foi descartado; com o driver novo e a thread, nenhum terminou. Ao voltar: enviar de novo as suítes (`install --suites gles2,gles3,gles31`), porque a pasta do cartão não é confiável.
- [ ] 6.7 **Para a sessão do PSP: sombra ou recorte errado no GA36 e certo no R36S** (stencil da Mali-400, 2026-12-30). O sintoma possível: sombra que falta, dobra ou cobre a área errada, ou recorte que deixa passar o que devia esconder. A GPU grava valor errado quando o desenho soma ou subtrai 1 no stencil e só pode gravar parte dos bits. Existe com e sem os nossos patches, e o PPSSPP é o único emulador conferido que usa essas operações. Nenhum caso visto; decisão da coordenadora: não mexer sem um. Verificação, se aparecer: a mesma cena nos dois consoles, e no PPSSPP a operação e a máscara de escrita do desenho. Detalhes em `docs/tuning/ga36.md`.
- [ ] 6.6 A memória da GPU do jogo 3 no R36S sobe cerca de 15 MB em 6 minutos, com o driver antigo e com o 0006: saber de quem é (R36S, depois da conformidade). `driver_soak.py --console r36s --system n64 --games 3 --minutes 30 --blocks`, que lista os blocos por dono e tamanho e, no fim, o que cresceu. Verificação: tabela em `docs/tuning/r36s.md` com o dono do aumento e onde ele para, ou quanto sobe por minuto se não parar.

## 7. Conversa com o kernel, nos dois drivers (D11)

- [ ] 7.1 Contar as chamadas ao kernel por quadro e o tempo delas, no lima (GA36) e no panfrost (R36S), num sistema 2D, no N64 e no PSP, com e sem os patches 0003 e 0004. Verificação: tabela por tipo de chamada em `docs/tuning/ga36.md` e `docs/tuning/r36s.md`, sem nome de jogo, com o ganho máximo possível de cada caminho do `design.md`.
  - **Parcial, 2026-12-28:** GA36 com PSP, N64 e SNES, e R36S com PSP, em `docs/tuning/`. R36S com N64 e SNES no mesmo dia. Falta com e sem o 0003; o 0004 foi recusado.
- [ ] 7.2 Plano dos caminhos que valem: só no Mesa, ou no kernel e no Mesa, com tamanho, risco e o efeito na base glibc. Verificação: os candidatos entram na proposta da 3.1.

## 8. O sistema inteiro a favor dos emuladores (D13)

- [ ] 8.1 Perfil do sistema durante um jogo, no GA36 e depois no R36S: N64 e PSP nas cenas pesadas e um sistema 2D. Quanto de cada núcleo vai para emulador, driver, musl, kernel (por função), interrupções e outros programas. Verificação: tabela em `docs/tuning/ga36.md` e `docs/tuning/r36s.md`, sem nome de jogo, e os candidatos S1 a S5 do `design.md` em ordem de ganho máximo possível; os sem ganho saem com o motivo.
  - **Parcial, 2026-12-28:** GA36 com N64 e SNES em `docs/tuning/ga36.md`; perfil do PSP feito pela sessão psp. Funções do driver no GA36 e R36S com N64 e SNES no mesmo dia. Falta o PSP no R36S.
- [ ] 8.2 Os que se testam sem patch (S1 e o que a 8.1 mostrar): A/B alternado, ajuste desfeito no fim. Verificação: velocidade, CPU por imagem e falhas de som com e sem, em N64, PSP e um 2D; nenhum pior.
  - **S1 no R36S, 2026-12-28:** sem ganho em N64 e SNES, PSP um pouco pior; não entra. Falta o GA36.
- [ ] 8.3 Patches do sistema (S3 e o que a 8.1 mostrar), um por vez, cada um com o seu A/B. O que pode impedir o console de ligar ou diminuir a segurança é perguntado ao usuário antes. Verificação: registro de cada um em `docs/tuning/`; o primeiro aceito fora do Mesa leva junto o requisito dele na spec.
  - **S3, 2026-12-28:** funções de memória em NEON no GA36, sem ganho em N64, SNES e PSP; não entra.
- [ ] 8.4 Merge, imagens e instalação dos aceitos, com o OK do usuário. Verificação: a mesma da 1.4.
- [x] 8.5 P-159: confirmar que as trocas de clock do R36S vêm dos jogos leves (o launcher já tem a espera do P-60 e os sistemas pesados usam clock fixo): trocas por segundo e CPU da `sugov:0` no launcher, num SNES e num GBA. Depois, A/B do `rate_limit_us` do perfil `game` igual ao do GA36, desfeito no fim. Verificação: menos trocas e menos CPU, com a mesma velocidade e o mesmo som, em `docs/tuning/r36s.md`. O gasto na bateria fica no P-108.
  - **Resultado, 2026-12-29:** confirmado, 150 a 210 trocas por segundo e 15 a 22% de um núcleo nos jogos leves. O valor do GA36 (2 ms) não ajuda; **10 ms** cai para 7 a 9%, com a mesma velocidade, som, pior quadro e resposta. Entra no perfil `game` do `r36s.conf`; tabela em `docs/tuning/r36s.md`. Falta só conferir na imagem o menu do Lume por cima do jogo.
  - **Onde vai o tempo de cada troca, 2026-12-29:** rastreio do kernel no R36S com o launcher aberto, 524 trocas: 2,8 ms de relógio e 1,3 ms de CPU por troca, com o custo do próprio rastreio incluído. São 6,3 conversas i2c com o chip de energia por troca, e só uma é a escrita da tensão: as outras são leituras (o registrador `0xBE` 4,2 vezes), porque o `rk817` está com o cache de registradores desligado (`REGCACHE_NONE` em `drivers/mfd/rk8xx-i2c.c`). Numa troca vista em detalhe, mais ~0,7 ms foram sem dormir antes de o clock novo valer, onde o código espera o PLL travar lendo o registrador em laço (`clk-pll.c`). Correção seria patch de kernel, em tensão e clock: **sem código**, só com a decisão do usuário. Antes: ver o kernel estável mais novo e estimar o ganho além dos 10 ms, que é no máximo os 7 a 9% que sobraram; abaixo de 2% de um núcleo não vale.
- [x] 8.6 P-93 (**encerrada sem fazer, 2026-12-29:** conferida a pedido do usuário, já estava resolvida pela `game-governor` e pela `psp-n64-portmaster` 10.2; o que falta é o painel a 60 Hz, no P-25).
- [x] 8.8 Kernel de baixa latência no GA36 (pergunta do usuário, 2026-12-30): hoje contra `11-preempt-full`, `20-hz-250` e `15-preempt-full-hz-250`, pelo plano do `design.md`. Dependências: palavra da coordenadora para compilar (`CPU`), cartão novo no GA36, OK do usuário para instalar. Recursos: `CPU`, `GA36`, `USUARIO`. Verificação: tabela em `docs/tuning/ga36.md` e a decisão pelo critério do plano; no fim, o GA36 no kernel escolhido.
  - **Aprovado pela coordenadora, 2026-12-30:** só a versão curta (hoje, 15, 15, hoje); a 11 e a 20 separadas só se a 15 ganhar; empate fica com o kernel de hoje. O build é dela, junto da imagem do cartão novo.
  - **Leitor do atraso pronto, 2026-12-30:** `tests/device/wake_delay.py`, nos dois consoles. Primeira leitura do GA36 em `docs/tuning/ga36.md`: num jogo leve, jogo e som nunca esperam mais de 0,2 ms. No N64 também não (pior caso 0,54 ms). O rastreio pesa até 1,5%. 
  - **Saturn e PSP lidos, 2026-12-30:** o PSP não espera. O som do Saturn espera 14% do tempo, mas em pedaços de 1 a 4 ms, que 250 Hz tiraria em 0,2 ponto (1,9 no máximo), abaixo da variação de 2 pontos da luta.
  - **Fechada sem kernel novo, 2026-12-30 (coordenadora):** só a luta do Saturn espera, e o ganho não paga o risco de trocar o kernel. A variante 15 e o leitor ficam no repositório.
- [ ] 8.9 Botões do GA36 lidos a cada 30 ms (achado da 8.8, 2026-12-30, `docs/tuning/ga36.md`): o driver pede 16 ms e o tique de 100 Hz arredonda. Proposta: no patch `0006`, um temporizador de alta resolução e uma thread própria com prioridade, a cada 8 ms. Dependências: aprovação da coordenadora antes do código; OK do usuário para instalar o kernel; cartão novo. Recursos: `CPU`, `GA36`, `USUARIO`. Verificação: intervalo entre leituras e esperas pelo `wake_delay.py` (N64, SNES e launcher), CPU e bateria no launcher parado sem piora, botões e analógicos conferidos pelo usuário.
  - **Aprovada pela coordenadora, 2026-12-30,** para código e teste no PC, com seis condições.
  - **Código pronto no PC, 2026-12-30:** patch `0006`, a cada **10 ms**, lidos no próprio temporizador, sem thread nem prioridade (os pinos são registradores e a leitura não dorme). O repique vira um tempo explícito de 30 ms, o de hoje. Uma leitura com erro mantém o botão, avisa uma vez e tenta de novo; antes contava como apertado. Bancada em `tests/kernel/gamepad_keys_test.c`, driver compilado sem avisos, testes do `lume-input` passando. Tabela em `docs/tuning/ga36.md`.
  - **Falta no console:** build e instalação com o cartão novo e o OK do usuário; intervalo real, custo no launcher parado, `lume-input`, Fn+Start e o botão que acorda; roteiro em `docs/BRINGUP-GA36.md`, com `tests/device/button_read.py`.
  - **R36S, correção, 2026-12-30:** os botões dele chegam por interrupção (`gpio-keys`), sem intervalo. Os 10 ms do device tree são só dos analógicos; pela conta do kernel a 250 Hz, saem de 12 a 16 ms. ~~Falta medir.~~
  - **Analógicos do R36S medidos, 2026-12-30** (20 s, launcher aberto, 1.249 leituras): a cada **16,0 ms**, pior caso 20,2 ms. Cada leitura dura uns 0,7 ms, pior 4,3 ms, com o rastreio incluído. É a duração, não CPU gasta: parte dela pode ser espera pelo conversor. Nada a mudar agora: cabe em um quadro de 60 Hz (16,7 ms), e os botões não passam por aqui.
- [ ] 8.10 A thread de vídeo do RetroArch não reenvia a imagem repetida (achado da sessão saturn, 2026-12-30). Dependências: build dos dois consoles pela coordenadora, `GA36` e `R36S` para a medida. Verificação: imagem igual no PC, ponto a ponto; nos consoles, CPU da thread de vídeo menor além do ruído e nenhum sistema pior em velocidade, trocas de tela e som.
  - **Aprovada pela coordenadora, 2026-12-30:** só o envio da textura. O desenho e a troca de tela continuam em todo quadro. Pular também esses dois só depois da medida.
  - **`0038`, pronto no PC:** 601 imagens iguais com e sem o patch, em 32 e em 16 bits, com três filtros que usam as imagens anteriores, aviso na tela, troca de tamanho, de filtro, de suavização e de rotação, e o vídeo recriado. Envios: 601 antes, 227 agora, para 209 imagens novas. Duas versões estragadas de propósito são reprovadas.
  - **`0039`, separado, pedido da coordenadora:** se a thread estava ocupada e descartou uma imagem, a repetida seguinte mostra a que faltou, e não a anterior. No teste, faltava em 20 de 45 grupos; com o patch, nenhum. Custa uma cópia por imagem descartada e a memória de uma imagem do tamanho máximo do core.
  - **As teclas do jogador, com o mesmo teste:** salvar e carregar state, rebobinar, avanço rápido, pausa e três passos de um quadro. 1.193 imagens iguais com os dois patches; envios, de 1.193 para 510.
  - **Medida decidida pela coordenadora, 2026-12-30:** GA36, depois da imagem dele. A = instalado, B = só o `0038`, C = os dois, na ordem A,B,C,C,B,A, pela RAM e do mesmo state: a luta do Saturn, um PS1 a 30 imagens, um portátil com a tela lenta e um jogo de 60 sem repetidas, que não pode piorar. Anotar velocidade, falhas de som, CPU da thread de vídeo, imagens novas, atraso do controle se der, e a memória do `0039` por core. Antes, conferir que o binário sem os patches sai igual do mesmo aport. **Nenhum dos dois entra na imagem antes disso.**
  - **Medido em 2026-12-30** (tabela em `docs/tuning/ga36.md`): a luta foi de 81,7 para 89,7% com o `0038`; SNES e Game Boy iguais; no PS1, mesma velocidade, mas a thread de vídeo gasta mais (15,9 para 20,6% de um núcleo). A causa é o formato da textura no lima. Recomendado: `0039` fora, por recuperar menos de uma imagem por segundo; `0038` só junto com o conserto no lima. **Decidido pela coordenadora no mesmo dia:** `0039` fora (guardado em `patches/retroarch-0039-*.patch`); no GA36, o `0038` só entra junto com a 8.11. **No R36S ele entra já:** o APKBUILD desfaz o `0038` no armv7, e o desvio sai quando a 8.11 passar.
  - **R36S, medido em 2026-12-30: `0038` recomendado.** No PS1 a thread de vídeo cai de 15,1 para 10,8% de um núcleo e o processo gasta 11% menos; SNES, Game Boy e arcade iguais. Não depende da 8.11 (tabela em `docs/tuning/r36s.md`).
  - **Quem ganha:** só o que passa por essa thread. N64, PSP e o Saturn do R36S não passam.
- [ ] 8.11 `lume-gpu-0007`: o lima passa para linha a textura que recebe sempre o mesmo canto (aprovado pela coordenadora, 2026-12-30; só no Lume). Dependências: 8.10, `CPU` e `ARCH:armv7` para o Mesa, `GA36` para a prova. Verificação: `tests/device/texture_stream.py` sem imagem errada nem diferente; dEQP de textura igual ao de hoje; PS1, SNES, um portátil, a luta do Saturn, N64 e PSP sem nenhum pior; a pausa da troca e o tempo de GPU medidos; 30 minutos sem travar.
  - **Onde está:** o patch e o teste ficam só no branch `wt/gpu-driver-tuning` até a prova no GA36. O pacote do Mesa daqui não o tem.
  - **Limites:** só o mesmo canto em 8 envios seguidos, a partir de 64 x 64. Ficam como estão: textura com mipmap, camadas, compressão ou profundidade; a que a GPU desenhou; a importada ou compartilhada; a que outro contexto usa. Troca uma vez só e não volta. `LIMA_DEBUG=nostream` desliga.
  - **Teste próprio:** 942 imagens, com quatro formatos, cinco tamanhos, troca de tamanho e de formato, desenho em andamento, alvo de desenho antes e depois, cópia pela GPU, mipmap e dois contextos. Nenhuma errada no driver do PC, que não é o lima.
  - **R36S: sem patch.** O caso do lima não existe lá: a imagem do jogo já vai em linha desde 2026-12-14 (`LUME_FRAME_DMABUF=1`). Pôr também as outras texturas em linha gasta mais CPU (`docs/tuning/r36s.md`).
  - **Fora da imagem (coordenadora, 2026-12-30):** a 8.12 dá o mesmo ganho sem mexer no driver. O patch fica como documento no branch `wt/gpu-driver-tuning`: imagem certa em 942 de 942, mas a troca de formato trava o envio por 38 a 49 ms.
- [ ] 8.12 A imagem do jogo em linha também no GA36, com o `0038` nos dois consoles (aprovado pela coordenadora, 2026-12-30). RetroArch r143, `lume-core` r8. Números em `docs/tuning/ga36.md`.
  - [x] Comparativo no GA36 em 4 sistemas, imagem no mesmo quadro em 2, falha de reserva simulada, 10 aberturas.
  - [ ] Imagem do GA36 com o r143, pela coordenadora.
  - [x] R36S: visita curta antes de ele entrar na imagem de lá. Feita com o r144, que contém o r143 (2026-12-31): empate com o r142 em 5 jogos, imagem igual (`docs/tuning/r36s.md`). A partida a dois do r144 é da sessão `link`.
  - [ ] O r141 caiu uma vez ao abrir o PS1 no GA36: achar a causa, e 30 aberturas do r141 e do r143.
    - **Aberturas com o core r5 (o usuário pediu 150), parado em 2026-12-31 a pedido do usuário:** 63 boas, 0 quedas (2 de conferência, 19 e 42). Faltam 89, cerca de 1 h 05 no GA36, só com novo "pode" da coordenadora. As 21 primeiras na imagem `20261231-064440`, as 42 seguintes na `20261231-103301`: mesmo core (`7b88e2b2`) e mesmo Mesa r108; o RetroArch passou a r146, que só muda as partidas entre consoles. Ainda não prova que a queda acabou, porque ela é rara.
    - **Para continuar:** `tests/device/open_loop.py --console ga36 --game psx:1 --core <core r5 do pacote> --times 89 --hours 0.5`, conferindo antes o core, o Mesa e a posição do jogo. Parar na primeira queda; o core r6 (`e6393d13`) só é testado se o r5 cair.
  - **Incidente no R36S (2026-12-30, 18h35):** a primeira versão do teste de memória pedia buffers da tela até o kernel recusar. O console parou de responder e só voltou reiniciado pelo usuário, às 18h58; cartões e saves conferidos. Causa provável, só pelo código: a tela do R36S tem IOMMU, usa RAM comum, e o pedido ia até 1 GB. O log e o pstore não mostram falta de memória. Ele ficou travado em vez de reiniciar, o que também não tem explicação. O teste de hoje não ocupa memória.
- [x] 8.13 Estudo dos dois drivers (pedido do usuário, 2026-12-31), só no PC: o que o lima oferece além do ES 2 e o que o PanVK e o Panfrost oferecem na G31. Verificação: `docs/tuning/gles-lima.md` e `docs/tuning/vulkan-panvk.md`, com o que não foi provado.
- [x] 8.14 `lume-gpu-0008`: o lima não anuncia mais a textura de sombra do ES, só no armv7 (aprovado pelo usuário, 2026-12-31). Dependências: 8.13, build da coordenadora, `GA36`. Verificação: no PC, a lista difere só nessa extensão e o LÖVE responde que não há (**feito**, `gles-lima.md`); no GA36, o mesmo com `gl_features-armv7`: o "antes" está lido (2026-12-31, o defeito existe no aparelho); o "depois" também, na imagem `20261231-064440`: some só essa extensão e o shader não compila.
- [x] 8.15 Contar no GA36 as esperas do lima e o tempo delas (`drm_calls.py`, linha "wait, not a question"), no PSP, no N64 e num sistema 2D. Dependências: `GA36`. Verificação: tabela em `docs/tuning/ga36.md`; sem tempo a ganhar, o item 3 do `gles-lima.md` sai da lista.
- [ ] 8.16 A espera por eventos do SDL no KMSDRM acorda a cada 1 ms (pedido da coordenadora, 2026-12-31). Dependências: `R36S`, com a sessão psp, que escreve a biblioteca de teste; esta sessão revisa. Verificação: A, B, B, A com velocidade, uso da thread, consumo e atraso do botão em `docs/tuning/r36s.md`; patch no PPSSPP se 2 ou 4 ms bastar, patch no SDL só com outro programa afetado.
  - **Feito, 2026-12-31:** estudo de quem é afetado e desenho do patch no SDL em `docs/tuning/sdl-espera.md`. Só o PSP no R36S foi confirmado.
  - **Medido pela sessão psp no R36S, 2026-12-31:** a thread cai de 8,5% para 3,6% de um núcleo com 4 ms e 1,1% por evento, sem botão perdido. Falta explicar o som, que falhou em 2 de 4 rodadas por evento no mundo aberto.
- [ ] 8.7 P-137, só a parte de CPU e GPU: nenhuma mudança aceita está anotada com gasto maior, porque quase tudo foi medido no carregador. Primeiro medir na bateria, por console, o que pode gastar mais (modo desempenho e overclock no PSP, N64 e Saturn, patches da `lume-gpu`); só depois buscar a mesma velocidade gastando menos. Os núcleos ociosos são da `battery-tracking` 8.1. Verificação: tabela com o gasto com e sem cada um, e cada caso de volta ao nível de antes, dentro do ruído, ou o motivo anotado; velocidade igual.
