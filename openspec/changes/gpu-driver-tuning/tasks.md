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
| 8.4 | 8.2, 8.3 | MERGE, CPU, ARCH, GA36, R36S, USUARIO | PR (coordenadora) | — | 6 |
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
                       └─ 8.3 patches ───────────┘
Caminho crítico: 5.1 → 5.2 → 6.1 → 3.1 → 3.2 → 3.3 → 4.1
```

**Ondas:** 1: 1.1, depois 2.1 (um build por vez), com 2.3 e 5.1 em paralelo. 2: 1.2, 1.3 e 2.2 em fila no R36S; 5.2 no GA36 e depois no R36S. 3: 1.4, 5.3, 2.4, 6.1, 6.4 e 7.1 (em fila nos consoles) e 6.2 com o usuário. 4: 1.5, 7.2 e 3.1. A 6.3 só escreve código e roda na onda 1. 5: 3.2. 6: 3.3. 7: 4.1.

**Janelas de aparelho:** as medições rodam sem o usuário, com os consoles no cabo e sem jogo aberto. Com o usuário: o OK de cada instalação (1.4 e 3.3), a 6.2 (o GA36 pode precisar ser reiniciado na mão) e a 4.1.

## 1. Blocos guardados continuam ligados à memória (G1 e G2, aprovado em 2026-12-28)

- [ ] 1.1 Patch `lume-gpu-0003` na série do `aports/mesa`, só em `src/panfrost`, com o teto de 32 MB, o cabeçalho que o marca como gerado e o build do R36S. Verificação: o patch aplica no fonte fixado, os testes do aport passam e o pacote compila nas duas arquiteturas.
- [ ] 1.2 Medição do driver compilado no R36S, montado por cima do instalado, do mesmo save state e alternado: a cena pesada do Saturn e a do N64, mais um jogo 2D do Saturn, um de PSP e um sistema leve. Verificação: pelo menos 3 pontos a mais na cena do Saturn, nenhum outro pior além do ruído, a mesma imagem e o mesmo som, memória e temperatura anotadas, 30 minutos sem travar e com a memória ligada dentro do teto.
- [ ] 1.3 Conformidade: dEQP GLES no R36S com e sem o patch, e shader-db igual. Verificação: nenhum teste que passava passa a falhar.
- [ ] 1.4 Merge, imagem do R36S e instalação, com o OK do usuário. Verificação: console de volta, launcher e um jogo de cada tipo abrem, saves iguais aos copiados antes.
- [ ] 1.5 Base glibc dos ports com a mesma série (`lume build-glibc`). Verificação: a lista de patches do manifesto é igual à do `aports/mesa`, e um port abre em cada console. No R36S, comparar um port pesado com e sem `SDL_KMSDRM_ATOMIC=0`: num jogo de Saturn limitado pela GPU, a coordenadora mediu 86% com a espera por cerca do SDL e 100,4% sem ela. **Feito em 2026-12-28:** as duas bases compiladas e a do GA36 aberta num port livre, sem instalar (`tests/device/glibc_base_try.py`): 15 s rodando, imagem certa, fechou, nada montado. No GA36 o driver é byte a byte o já instalado, porque o 0002 e o 0003 só mudam Vulkan e panfrost. **Falta o R36S.**

## 2. Investigação das demandas

- [ ] 2.1 Mesa do R36S com nomes de funções, só para teste, fora da imagem. Verificação: o perfil de um jogo mostra funções do driver pelo nome, com a mesma velocidade do normal.
- [ ] 2.2 Perfil do driver no R36S (G3 e G4) nas cenas do Saturn e do N64: as funções mais caras, o motivo de cada envio à GPU e quem o pede, o driver ou o emulador. Inclui a G17: num jogo de Saturn, a geometria ocupa 78 a 85% da GPU e a pintura 15 a 17%; dizer por quê (vértices repetidos, índices, `tiler_heap`, passes sem desenho), só medindo. Verificação: tabela no `docs/tuning/r36s.md`, sem nome de jogo, com o ganho máximo possível de cada item.
- [x] 2.3 Leitura do PanVK para G5, G6 e G7: o que o driver GLES já faz com as constantes, o tamanho do patch e o risco. Verificação: texto no `design.md` com o caminho e o ganho esperado; o P-147 atualizado.
- [ ] 2.4 Perfil do driver no GA36 (G8) num sistema que use a GPU de verdade além do PSP, e a medida do shader do P-89 (G9). Verificação: tabela no `docs/tuning/ga36.md` que diga se o defeito aparece fora do PSP.

## 3. Patches novos

- [ ] 3.1 Proposta ao usuário: os patches candidatos, cada um com o motivo medido, o plano, o ganho esperado e o risco, do melhor para o pior. Verificação: a escolha do usuário registrada no `design.md`; os recusados com o motivo. As tarefas de cada patch aprovado entram aqui antes do código.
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

## 7. Conversa com o kernel, nos dois drivers (D11)

- [ ] 7.1 Contar as chamadas ao kernel por quadro e o tempo delas, no lima (GA36) e no panfrost (R36S), num sistema 2D, no N64 e no PSP, com e sem os patches 0003 e 0004. Verificação: tabela por tipo de chamada em `docs/tuning/ga36.md` e `docs/tuning/r36s.md`, sem nome de jogo, com o ganho máximo possível de cada caminho do `design.md`.
  - **Parcial, 2026-12-28:** GA36 com PSP, N64 e SNES, e R36S com PSP, em `docs/tuning/`. Falta o R36S com N64 e um 2D.
- [ ] 7.2 Plano dos caminhos que valem: só no Mesa, ou no kernel e no Mesa, com tamanho, risco e o efeito na base glibc. Verificação: os candidatos entram na proposta da 3.1.

## 8. O sistema inteiro a favor dos emuladores (D13)

- [ ] 8.1 Perfil do sistema durante um jogo, no GA36 e depois no R36S: N64 e PSP nas cenas pesadas e um sistema 2D. Quanto de cada núcleo vai para emulador, driver, musl, kernel (por função), interrupções e outros programas. Verificação: tabela em `docs/tuning/ga36.md` e `docs/tuning/r36s.md`, sem nome de jogo, e os candidatos S1 a S5 do `design.md` em ordem de ganho máximo possível; os sem ganho saem com o motivo.
  - **Parcial, 2026-12-28:** GA36 com N64 e SNES em `docs/tuning/ga36.md`; perfil do PSP feito pela sessão psp. Falta separar as funções do driver e o R36S.
- [ ] 8.2 Os que se testam sem patch (S1 e o que a 8.1 mostrar): A/B alternado, ajuste desfeito no fim. Verificação: velocidade, CPU por imagem e falhas de som com e sem, em N64, PSP e um 2D; nenhum pior.
- [ ] 8.3 Patches do sistema (S3 e o que a 8.1 mostrar), um por vez, cada um com o seu A/B. O que pode impedir o console de ligar ou diminuir a segurança é perguntado ao usuário antes. Verificação: registro de cada um em `docs/tuning/`; o primeiro aceito fora do Mesa leva junto o requisito dele na spec.
- [ ] 8.4 Merge, imagens e instalação dos aceitos, com o OK do usuário. Verificação: a mesma da 1.4.
