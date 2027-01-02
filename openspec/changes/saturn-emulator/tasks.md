# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `tamagotchi-core`, `msx-core`,
`battery-tracking`, `launcher-adjustments`, `game-integrity-effects`, `picture-smoothing`, `lume-tennis`,
`release-pipeline`, `usb-link-stability`, `lume-link`, `lume-integration`, `wonderswan-core` e
`neogeo-pocket-core`.
**Espera externa:** o material de teste das medições precisa estar pronto antes da 1.3 e da 2.2.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | — | — | AG | sonnet | 1 |
| 2.1 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | sonnet | 1 |
| 1.3 | 1.1, 1.2 | CPU, ARCH:aarch64, R36S, MERGE | PR | — | 2 |
| 2.2 | 1.2, 2.1 | CPU, ARCH:armv7, GA36, MERGE | PR | — | 3 |
| 2.3 | 2.2 | — | AG | opus | 4 |
| 2.4 | 2.2, 2.3 | CPU, ARCH:armv7, GA36, USUARIO | PR | — | 5 |
| 3.2 | 1.3, 3.1 | — | AG | sonnet | 4 |
| 3.3 | 1.3 | — | AG | opus | 4 |
| 4.1 | 1.3 | — | AG | opus | 4 |
| 3.4 | 3.2, 3.3 | — | AG | opus | 5 |
| 4.2 | 2.4 | — | AG | opus | 6 |
| 5.1 | 1.3, 3.4, 4.1 | CPU, ARCH:aarch64, R36S | PR | — | 6 |
| 5.2 | 2.4, 4.2 | CPU, ARCH:armv7, GA36 | PR | — | 7 |
| 6.1 | 5.1, 5.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, MERGE | PR | — | 8 |
| 6.2 | 6.1 | GA36, R36S, USUARIO | PR | — | 9 |

Modelos aprovados pelo usuário em 2026-12-27. Onda 1 iniciada em 2026-12-27, a pedido do usuário, com um
agente por tarefa.

```
R36S  1.1 ─┐
      1.2 ─┼─> 1.3 PROVA ─┬─> 3.2 ─┐
      3.1 ─│──────────────┤        ├─> 3.4 ─┐
           │              ├─> 3.3 ─┘        ├─> 5.1 ─┐
           │              └─> 4.1 ──────────┘        ├─> 6.1 ─> 6.2
GA36  2.1 ─┴─> 2.2 PROVA A ─> 2.3 ─> 2.4 DECISÃO ─> 4.2 ─> 5.2 ─┘
```

Caminho crítico: 2.1 → 2.2 → 2.3 → 2.4 → 4.2 → 5.2 → 6.1 → 6.2.

Ondas:
- 1: 1.1, 1.2, 2.1 e 3.1 em paralelo.
- 2 e 3: 1.3 e depois 2.2 (dividem a CPU).
- 4: 2.3, 3.2, 3.3 e 4.1 em paralelo.
- 5: 2.4 e 3.4 em paralelo.
- 6: 4.2 e 5.1 em paralelo.
- 7 a 9: 5.2; 6.1; 6.2.

**Portas de decisão:**
- **1.3 reprovada:** o R36S para ali, e o motivo volta ao usuário antes de qualquer integração.
- **2.4:** o usuário decide se o GA36 segue, segue só com alguns jogos ou para. Se parar, 4.2 e 5.2 saem, o
  sistema fica oculto no GA36, vira pendência com a medida, e a 6.1 segue só com o R36S.
- **2.3** só é feita se a 2.2 abrir os jogos e faltar velocidade, ou se ela não abrir os jogos.

Janelas de aparelho:
- **Sem o usuário, consoles no cabo:** 1.3, 2.2, 5.1, 5.2 e 6.1.
- **Com o usuário:** 2.4 (ver os jogos no GA36 e decidir) e 6.2 (jogar nos consoles aprovados).

## 1. Prova no R36S

- [x] 1.1 Aport `aports/yabasanshiro-standalone/` (D2): commit fixo, build sem rede, RetroAchievements fora, licença, só aarch64. Verificação: os testes de forma dos aports passam, o pacote compila num container sem rede, as flags do Cortex-A35 chegam ao compilador e o programa responde ao `--help` sob a QEMU. Pela D11: abre `.chd`, o dynarec vem ligado, e fica escrito no design que threads o programa usa (som, vídeo, outras) e o que falta. **Feita em 2026-12-28, só no PC:** o pacote aarch64 chega ao jogo sob a QEMU com o dynarec ligado, imagem igual à do interpretador e som certo; threads e o que falta em "Achados da 1.1". Nada medido no console.
- [x] 1.2 Plano de medição dos jogos-alvo em `tests/device/tuning/` (D10): velocidade, quadros mostrados, falhas de som, clocks e temperatura, com jogos por número. Verificação: testes de unidade do leitor da medição com saídas de exemplo, e nenhum nome de jogo nem caminho nos arquivos.
- [ ] 1.3 (**Em parte, 2026-12-28:** um jogo medido, 78% da velocidade sem pulo e 97,6% com ele, som sem falha. Faltam os outros jogos.) Prova (D1): instalar num build de experimento e medir os jogos-alvo sem integração, com a GPU a 480 e a 520 MHz e com `chd` e `bin/cue`. Verificação: tabela em `docs/tuning/r36s.md` com a versão de GLES do console, a imagem conferida por foto em cada jogo e a decisão da porta escrita.

## 2. Prova no GA36

- [x] 2.1 (**Feita em 2026-12-28, só no PC:** com disco livre, 3.000 quadros com imagem, som e RAM iguais aos do interpretador; em programas grandes há diferença de tempo, explicada em "Achados da 2.1". Abre `.chd` com o dynarec e as threads ligados. Nada medido no console.) Aport `aports/libretro-yabause/` (D3, candidato A) com JIT de 32 bits, threads e flags do Cortex-A7. Verificação: compila para armv7, abre um programa livre de teste do Saturn no PC sob a QEMU, e depois de 3.000 quadros a memória e a imagem são as do mesmo core com o interpretador, ou a diferença está explicada no design. Pela D11: abre `.chd`, o dynarec vem ligado, som e vídeo em threads próprias, e a base pode ser outra se a leitura do código mostrar uma melhor.
- [ ] 2.2 (**Em parte, 2026-12-28:** um jogo medido nos dois clocks, com e sem pulo; com o pulo de fábrica, 48,4 a 49,8 de 50 quadros por segundo no título e na demonstração. **2026-12-29:** cinco jogos medidos a partir de save state, tabela em `docs/tuning/ga36.md`: a luta 3D fica em 73%, os outros de 86 a 97%, e o som falha em todos os segundos em todos. Overclock medido na luta (2,3 pontos) e recusado. Falta a partida jogada.) Medir o candidato A nos jogos-alvo, a 1200 e a 1344 MHz, com e sem pulo de quadros. Verificação: tabela em `docs/tuning/ga36.md` com velocidade do jogo e quadros mostrados em separado, e o perfil de onde o tempo vai.
- [ ] 2.3 Candidato B (D3): a base do `yabasanshiro-pirry` com JIT de 32 bits e desenho por CPU, mostrado por GLES 2. Verificação: a mesma comparação da 2.1 passa, e o programa abre um jogo livre no PC sob a QEMU.
- [ ] 2.4 Medir o candidato B, comparar com o A e levar os números e os jogos ao usuário. Verificação: tabela A contra B em `docs/tuning/ga36.md`, um só candidato escolhido e a decisão do usuário, com a data, no `design.md`.

## 3. Sistema e integração

- [x] 3.1 Sistema `saturn` no catálogo, oculto até a prova: `systems.json`, console sem suporte escondido pelo catálogo, `LEIA-ME.txt`, cor nos temas e `docs/CATALOG.md`. Verificação: testes do catálogo, do `leiame` e de contraste passam, com um caso em que só um console mostra o sistema.
- [ ] 3.2 Escolha da BIOS (D5): leitura do código do disco em `chd`, `cue` e `m3u`, arquivo de dados com a fonte pública anotada e aviso em pt, en e es. Verificação: testes com cabeçalhos de disco gerados: original, livre, sem entrada, BIOS ausente e disco ilegível.
- [ ] 3.3 Patches do emulador do R36S (D7): slots de save state do sistema, gravação segura dos saves, saída por SIGTERM e troca de disco. Verificação: testes em C com os patches: salvar e voltar dá a mesma memória, uma falha no meio mantém o save anterior, e o fim por SIGTERM grava dentro do prazo.
- [ ] 3.4 (**Em parte, 2026-12-28:** runner e botões por posição prontos nos dois consoles, com testes; `tests/device/saturn_check.py` passa inteiro nos dois: abrir, botões, salvar, carregar, menu e fechar. Falta o texto em `docs/LAUNCHER.md`.) Runner `saturn-run`, botões e analógico (D6, D7), com o texto em `docs/LAUNCHER.md`. Verificação: testes do runner e do mapa passam no molde dos do PPSSPP: argumentos, BIOS, pasta de saves, ações e controle.

## 4. Transparência por pontos

- [ ] 4.1 Patch da transparência no desenho por GPU (D8), com opção. Verificação: teste no PC com cenas geradas: o véu é a média esperada ponto a ponto, também com polígonos sobrepostos e sobre o fundo; fora do efeito a imagem não muda; desligado, é igual à do emulador sem o patch.
- [ ] 4.2 O mesmo efeito no desenho por CPU do candidato escolhido para o GA36. Verificação: as mesmas cenas e os mesmos critérios da 4.1.

## 5. Otimização

- [ ] 5.1 R36S (D9): (**Achado, 2026-12-28:** o jogo 3D mais pesado passa de 80 °C em menos de 4 minutos com o clock de fábrica, tabela em `docs/tuning/r36s.md`. **Feito, 2026-12-29:** 30 minutos seguidos no jogo mais leve, com o Mesa 0003, sem travar, e a memória parou em 144 MB. **Saves, 2026-12-29:** um save não é mais gravado por cima de outro (patch 0014): no PC, nenhum dano em 15.360 operações; no console, com vários jogos na mesma memória, um save regravado e a memória cheia, os saves dos outros não mudaram. **Calor, 2026-12-29:** clock variável e teto fixo medidos e recusados; o teto só com folga é projeto novo, à espera do usuário. Falta: PGO treinado no console; a memória do pesado, que ainda subia aos 3,5 minutos, de 139 para 197 MB; ele em trechos até 78 °C, que não prova 30 minutos seguidos dele.) A/B de flags, LTO, PGO, threads e do que o perfil mostrar, nos jogos-alvo abaixo da meta, e o custo da transparência. Verificação: linhas A,B,A em `docs/tuning/r36s.md`, imagem e som iguais antes e depois, e a lista de jogos aprovados.
- [ ] 5.2 GA36 (D9, D4): (**Decidido, 2026-12-30:** o usuário aprovou o core com os patches 0023 a 0025 e o perfil novo, `pkgrel` 7: 27% mais imagens novas na luta. O som do 2D leve tem mais falhas curtas pelo contador, com o mesmo silêncio somado, e a escuta às cegas não mostrou diferença. **Velocidade cheia nesse jogo, 2026-12-30:** patch 0026, `pkgrel` 8, de 96,6 para 99,7%, com 0,5 silêncio por segundo em vez de 6,3; corrida e tiro ganham 3 pontos, luta e filme não perdem. Falta medir no console o core com o perfil treinado de novo. **Conserto, 2026-12-30:** patch 0027, `pkgrel` 9, o segundo SH-2 acha seus blocos na tabela; igual no PC, falta medir no console. **Em parte, 2026-12-28, código provado só no PC:** o VDP1 desenha a lista só na troca de quadro, patch 0011, e as linhas sem uma chamada e uma decodificação por ponto, patch 0012. A thread do VDP1 gasta de 5 a 6 vezes menos num jogo 3D de 20 quadros por segundo. O 0012 dá o mesmo framebuffer do código de antes em 6 milhões de linhas sorteadas, `tests/yabause/lines.py`. Com o 0011 a troca passa para a saída do retraço, e algumas cenas aparecem até 50 ms depois do que antes. Falta medir no console, e o próximo alvo é a emulação dos SH-2. **Feito, 2026-12-29:** o travamento do jogo de luta (patch 0019, provado no console); conta exata e compilação por perfil (até 5 pontos a mais, nenhum dos cinco jogos pior); o pulo de quadros que não voltava depois de um avanço rápido (patch 0020, provado só no PC, fora da imagem de 2026-12-29); MAC.L e MAC.W leem a RAM direto (patch 0021, igual no PC; no console, 6,3 pontos a mais na luta, fora da imagem de 2026-12-29 por 1,7 troca de tela por segundo a menos no tiro 3D, número que não conta imagens novas: falta contar as imagens novas com e sem ele, tabela em `docs/tuning/ga36.md`); a thread do som acorda a cada duas linhas (patch 0022, igual no PC, ganho por medir). Por thread, o limite da luta é a principal, com os dois SH-2 em série: 92% de um núcleo. O SH-2 escravo é menos de 25% dela, e por isso fica no mesmo núcleo. Falta: um jogo de fora do treino do perfil e o som.) o mesmo, com o pulo de quadros. Verificação: linhas A,B,A em `docs/tuning/ga36.md`, imagem e som iguais nos quadros mostrados, e a lista de jogos aprovados.
  - **Espera do som na luta, GA36, 2026-12-30 (sessão `gpu-driver`, pelos rastros guardados):** 13,7 e 14,5% do tempo pronto e sem núcleo, pior caso 6,6 ms, quase tudo em esperas de 1 a 4 ms; um kernel de 250 Hz tiraria ~0,2 ponto (1,9 no máximo), então não vem dali.
  - **Adversários aos saltos na corrida (relato do usuário, 2027-01-01):** ritmo e conta do jogo certos; o GA36 perde ~1 imagem por segundo (ver "Imagem repetida" no `design.md`).
    A regra de não redesenhar a repetida foi **recusada em 2027-01-02**: 56,4 → 58,5 passos duplos por minuto. As perdas vêm logo depois de uma imagem desenhada uma vez só (157 de 159), quase sempre no último campo dela (139).
    **PRÓXIMO PASSO, para a próxima change do usuário; nenhum console antes de um novo pedido:**
    1. No core, só para medir: contar por imagem quando o desenho abre e fecha, se a lista do VDP1 entrou como primeiro serviço dele, e quanto cada thread do VDP2 esperou. Isso diz o que segura o desenho por
       2 a 3 campos ("Por que começam tarde" no `design.md`).
    2. Só depois propor a correção, geral para todos os jogos.
    3. Medir com o mesmo contador de passos duplos: `mkjumpbench.py <core>` monta o roteiro e `freshturn.py HH:MM d:A,B,B,A,A,B,B,A v:A,B,B,A` roda no GA36 (17 + 10 min). Ficam em `cache/tmp/saturn/` desta
       worktree, fora do git: `jumps.py` conta (sem argumentos, testa a conta), `whylost.py` e `whylate.py` separam as causas.
    4. Referência, core r15, corrida, 4 rodadas em 2027-01-02: 56,4 passos duplos por minuto (49,0 a 63,5), 18,33 imagens diferentes por segundo, velocidade 96,51%, 13,1 a 13,4 silêncios por segundo, segundo mais
       lento 83,4%. A mesma versão varia ~14 por minuto entre rodadas: menos de quatro de cada lado não decide.
    5. Critério de entrada já escrito no `design.md`. O código da regra recusada está em `refused-skip-repeated-pictures.patch`.
  - **VDP1 avisado como pronto na hora:** fica para outra change, com a evidência no `design.md`.
  - **Espera no fim do intervalo, passos parados em 2026-12-31.** Tudo abaixo é da espera no fim do intervalo vertical (`proposed-later-wait.patch`, fora da série; core `i32` contra
    o r15 instalado, em RAM). Tiro aprovado: 96,07 → 97,98%. Limites por trecho: velocidade até 0,15 ponto abaixo, silêncios até +0,2/s, desvio do intervalo até +0,5 ms, nenhum tranco a mais, clock sempre a 1200 MHz;
    seis rodadas de cada lado onde ficar perto do limite.
    1. Com o "pode" da coordenadora, conferir antes o core instalado e as configurações (`cfgcheck.py before`, `card.py`).
    2. Completar a luta, ~10 min: faltam 3 rodadas do r15 e 2 do novo para seis de cada lado (`blankturn.py HH:MM v:A,B,A,B,A`). Já feitas: 3 do r15 (92,07%) e 4 do novo (91,83%), guardadas em
       `cache/tmp/saturn/later-wait-1231/`; em outro boot, refazer as seis de cada lado.
    3. Corrida, filme e 2D, ~45 min: `d`, `n` e `b` em A,B,B,A,A,B,B,A, no mesmo roteiro; a regularidade sai de `regular.py`.
    4. Contador de campos atrasados e imagens perdidas, ~15 min: cores `c27` e `c32` prontos, `shownturn.py`.
    5. Se passar em tudo: treinar o perfil de novo no PC, conferência curta no GA36 e pedir a entrada na série. Se um trecho piorar, não entra.
    6. Depois, uma por visita e em cima disto: a 0030 (`refused-less-work-per-slice.patch`) e a malha (`proposed-mesh-transparency.patch`, que também espera o usuário ver a imagem).

## 6. Entrega

- [ ] 6.1 Build final e roteiro automático em `tests/device/`: abrir e fechar, BIOS certa, botões, save state, save do jogo com queda de energia, troca de disco e 5 minutos por jogo aprovado. Verificação: o roteiro termina sem falha nos consoles aprovados, a suíte de unidade inteira passa e o aumento da imagem está em `docs/CATALOG.md`.
- [ ] 6.2 O usuário joga os jogos-alvo: imagem, som, botões, analógico e transparência. Verificação: aprovação por console, com P-24 e P-118 atualizadas em `docs/PENDENCIAS.md`.

## Workflow follow-up

- Arquivar a change depois da 6.2 e da decisão da 2.4.
