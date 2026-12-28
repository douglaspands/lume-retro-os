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
| 2.4 | — | GA36 | PR (driver) | — | 2 |
| 3.1 | 2.2, 2.3, 2.4 | USUARIO | PR (driver) | — | 3 |
| 3.2 | 3.1 | CPU, ARCH, R36S, GA36 | PR (driver) | — | 4 |
| 3.3 | 3.2 | MERGE, CPU, ARCH, GA36, R36S, USUARIO | PR (coordenadora) | — | 5 |
| 4.1 | 1.4, 3.3 | GA36, R36S, USUARIO | PR (coordenadora) | — | 6 |

Modelos: nenhum nó usa subagente. Se um passar a usar, o modelo é proposto aqui e espera a aprovação do usuário.

```
1.1 ─┬─ 1.2 velocidade ───┬─ 1.4 imagem no R36S ─ 1.5 base dos ports
     └─ 1.3 conformidade ─┘          │
2.1 ─ 2.2 perfil do R36S ─┐          │
2.3 leitura do Vulkan ────┼─ 3.1 usuário escolhe ─ 3.2 patches ─ 3.3 entrega ─ 4.1 usuário joga
2.4 perfil do GA36 ───────┘
Caminho crítico: 2.1 → 2.2 → 3.1 → 3.2 → 3.3 → 4.1
```

**Ondas:** 1: 1.1, depois 2.1 (um build por vez), com 2.3 em paralelo. 2: 1.2, 1.3 e 2.2 em fila no R36S, com 2.4 em paralelo no GA36. 3: 1.4 e 3.1. 4: 1.5 e 3.2. 5: 3.3. 6: 4.1.

**Janelas de aparelho:** as medições rodam sem o usuário, com os consoles no cabo e sem jogo aberto. Com o usuário: o OK de cada instalação (1.4 e 3.3) e a 4.1.

## 1. Blocos guardados continuam ligados à memória (G1 e G2, aprovado em 2026-12-28)

- [ ] 1.1 Patch `lume-gpu-0003` na série do `aports/mesa`, só em `src/panfrost`, com o teto de 32 MB, o cabeçalho que o marca como gerado e o build do R36S. Verificação: o patch aplica no fonte fixado, os testes do aport passam e o pacote compila nas duas arquiteturas.
- [ ] 1.2 Medição do driver compilado no R36S, montado por cima do instalado, do mesmo save state e alternado: a cena pesada do Saturn e a do N64, mais um jogo 2D do Saturn, um de PSP e um sistema leve. Verificação: pelo menos 3 pontos a mais na cena do Saturn, nenhum outro pior além do ruído, a mesma imagem e o mesmo som, memória e temperatura anotadas, 30 minutos sem travar e com a memória ligada dentro do teto.
- [ ] 1.3 Conformidade: dEQP GLES no R36S com e sem o patch, e shader-db igual. Verificação: nenhum teste que passava passa a falhar.
- [ ] 1.4 Merge, imagem do R36S e instalação, com o OK do usuário. Verificação: console de volta, launcher e um jogo de cada tipo abrem, saves iguais aos copiados antes.
- [ ] 1.5 Base glibc dos ports com a mesma série (`lume build-glibc`). Verificação: a lista de patches do manifesto é igual à do `aports/mesa`, e um port abre no R36S.

## 2. Investigação das demandas

- [ ] 2.1 Mesa do R36S com nomes de funções, só para teste, fora da imagem. Verificação: o perfil de um jogo mostra funções do driver pelo nome, com a mesma velocidade do normal.
- [ ] 2.2 Perfil do driver no R36S (G3 e G4) nas cenas do Saturn e do N64: as funções mais caras, o motivo de cada envio à GPU e quem o pede, o driver ou o emulador. Verificação: tabela no `docs/tuning/r36s.md`, sem nome de jogo, com o ganho máximo possível de cada item.
- [ ] 2.3 Leitura do PanVK para G5, G6 e G7: o que o driver GLES já faz com as constantes, o tamanho do patch e o risco. Verificação: texto no `design.md` com o caminho e o ganho esperado; o P-147 atualizado.
- [ ] 2.4 Perfil do driver no GA36 (G8) num sistema que use a GPU de verdade além do PSP, e a medida do shader do P-89 (G9). Verificação: tabela no `docs/tuning/ga36.md` que diga se o defeito aparece fora do PSP.

## 3. Patches novos

- [ ] 3.1 Proposta ao usuário: os patches candidatos, cada um com o motivo medido, o plano, o ganho esperado e o risco, do melhor para o pior. Verificação: a escolha do usuário registrada no `design.md`; os recusados com o motivo. As tarefas de cada patch aprovado entram aqui antes do código.
- [ ] 3.2 Cada patch aprovado, um por vez, pelo portão da spec: imitação quando der, código, conformidade, velocidade em jogos diferentes, imagem igual e 30 minutos. Verificação: o registro completo de cada um no `docs/tuning/`.
- [ ] 3.3 Merge, imagens, base glibc e instalação dos aceitos, com o OK do usuário. Verificação: a mesma da 1.4, nos consoles que mudaram.

## 4. Entrega

- [ ] 4.1 O usuário joga nos consoles que mudaram e confere imagem, som e fluidez em sistemas diferentes. Verificação: a resposta dele registrada aqui.
