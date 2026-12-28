# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `msx-core`, `wonderswan-core`, `lume-link`,
`release-pipeline`, `lume-tennis`, `lume-integration`, `launcher-adjustments` e
`battery-tracking`.
**Espera externa:** a 4.3 parte do build do WonderSwan escolhido na `wonderswan-core` (3.2 dela); a 5.2 parte
da `msx-core` com a 4.1 dela concluída.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | sonnet | 1 |
| 2.1 | — | — | AG | sonnet | 1 |
| 2.2 | 2.1 | — | PR | — | 5 |
| 2.4 | 1.3 | — | PR | — | 6 |
| 4.1 | — | — | AG | opus | 1 |
| 5.1 | — | — | AG | opus | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 4.3 | 4.1 | — | AG | opus | 2 |
| 5.2 | 5.1 | — | AG | opus | 2 |
| 1.3 | 1.2, 2.1 | — | AG | sonnet | 3 |
| 4.2 | 1.2, 4.1 | — | AG | opus | 3 |
| 3.1 | 1.3 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 4 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 5 |
| 3.3 | 3.2 | GA36, R36S | PR | — | 6 |
| 4.4 | 3.2, 4.2, 4.3, 5.2 | — | AG | opus | 6 |
| 6.1 | 3.3, 4.4 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 7 |
| 6.2 | 6.1 | GA36, R36S | PR | — | 8 |
| 6.3 | 6.2 | GA36, R36S, USUARIO | PR | — | 9 |
| 6.4 | 6.3 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 10 |

Modelos aprovados pelo usuário em 2026-12-26.

```
1.1 (aport) ─> 1.2 (save) ─┬─> 1.3 (variantes) ─> 3.1 (build) ─> 3.2 (A/B) ─> 3.3 (prova) ──────┐
2.1 (catálogo) ────────────│──────┘                                  │                           │
                           └─> 4.2 (cabo NGP) ───────────────────────┤                           │
4.1 (peça comum) ─┬────────────┘                                     ├─> 4.4 (modos) ─> 6.1 ─> 6.2 ─> 6.3 ─> 6.4
                  └─> 4.3 (cabo WonderSwan) ─────────────────────────┤
5.1 (igualdade do MSX) ─> 5.2 (controles em passo) ──────────────────┘
```

Caminho crítico: 1.1 → 1.2 → 1.3 → 3.1 → 3.2 → 4.4 → 6.1 → 6.2 → 6.3 → 6.4.

Ondas:
- 1: 1.1, 2.1, 4.1 e 5.1 em paralelo.
- 2: 1.2, 4.3 e 5.2 em paralelo.
- 3: 1.3 e 4.2 em paralelo.
- 4 a 10: 3.1; 3.2; 3.3 com a 4.4; 6.1; 6.2; 6.3; 6.4.

Se a 5.1 reprovar, a 5.2 sai da change, o modo vira pendência e a 4.4 segue sem ela.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo do PC:** 3.2, 3.3 e 6.2 (a partida passa pelo proxy do PC).
- **Com o usuário:** 6.3, com os dois consoles ligados entre si.

## 1. Core do Neo Geo Pocket

- [x] 1.1 Aport `aports/libretro-mednafen-ngp/` (D1): commit fixo com o sha512 do tarball, licença e só o core no pacote. Verificação: os testes de forma dos aports passam, o core compila num container no PC, abre um cartucho gerado pelo teste, e as flags de CPU chegam às linhas do compilador.
- [x] 1.2 Patch `0001-lume-flash-save.patch` (D3). Verificação: teste em C no molde de `tests/bluemsx/`: o save sai cerca de 2 segundos depois da escrita, sem escrita não há acesso ao arquivo, uma falha no meio mantém o save anterior, um save do upstream abre e um save state volta com o mesmo conteúdo do cartucho.
- [x] 1.3 Builds `_lume` e `_lto_lume` pelo `cores_lume.py`, `rootfs/packages.txt`, nomes dos cores nos testes e plano de A/B em `tests/device/tuning/`. Verificação: a suíte de unidade inteira passa e o gerador não acha nada desatualizado.

## 2. Catálogo e tema

- [x] 2.1 Sistema `ngp` (D2, D9): `systems.json`, `LEIA-ME.txt`, `testdata.py` com jogos livres de fonte e licença anotadas, cor nos temas `lume` e `lume-marcas`, no protótipo e em `docs/lume-launcher/design-das-telas.md`, `docs/CATALOG.md` com o mapa dos botões e nota na P-24. Verificação: testes do catálogo, do `leiame` e de contraste passam (os que pedem o pacote do core passam na 1.3).
- [ ] 2.2 Separar o Neo Geo Pocket Color num sistema próprio, `ngpc` (D2, pedido do usuário em 2026-12-26): catálogo, cor nos temas e no protótipo, `LEIA-ME.txt`, documentação e roteiros de teste. Verificação: testes do catálogo, do `leiame`, das cores e da `lume-core` passam, e os dois sistemas aparecem no Dock dos dois consoles, cada um com a sua lista.
- [ ] 2.3 Tela lenta dos portáteis (D11, pedido do usuário em 2026-12-26): patch `0003-lume-lcd-ghosting.patch` no `mednafen_ngp` e no `mednafen_wswan`, com a opção ligada de fábrica. Verificação: `tests/lcd/run_tests.sh` passa (cada imagem é a metade do quadro anterior, também no quadro que o modo de 60 Hz não mostra; desligada, a imagem é a do core), os testes dos dois cores seguem passando, os jogos seguem em velocidade cheia nos dois consoles e o usuário confere a imagem. **Em parte** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles"): a imagem aprovada; falta a medição.
- [ ] 2.4 Velocidade no GA36 (pedido do usuário em 2026-12-26): patch `0005-lume-speed.patch`, com menos trabalho na memória, nos temporizadores e no desenho. Verificação: `tests/ngp/speed_test.c`, que parte de 400 estados sorteados por semente, dá a mesma imagem, som e estado com e sem o patch; no GA36 o clock médio cai, com velocidade cheia.

## 3. Build e medição

- [ ] 3.1 Merge e build dos dois consoles, com os três builds do core disponíveis para o A/B. Verificação: build sem erro, os testes passam e o core abre no `load_cores.sh` nas duas arquiteturas.
- [ ] 3.2 A/B dos três builds no GA36 e no R36S e opções de fábrica (D9). Verificação: tabela em `docs/tuning/` com o vencedor (velocidade cheia no menor clock, sem falha de som), e as opções em `factory/retroarch/config/Beetle NeoPop/`, com o `test_retroarch_cfg.py` passando.
- [ ] 3.3 Prova automática nos dois consoles por um roteiro em `tests/device/`, reaproveitando o do WonderSwan: abrir e fechar, `.zip`, botões, save state pelos atalhos, pelo menu do Fn e pelo launcher, save do cartucho gravado com o jogo aberto, e fotos do Dock nos quatro temas. Verificação: o roteiro termina sem falha no GA36 e no R36S. *(Em parte, 2026-12-28: roteiro sem falha no GA36 e no R36S; faltam as fotos do Dock nos quatro temas.)*

## 4. Cabo link: Neo Geo Pocket e WonderSwan

- [x] 4.1 Peça comum dos cabos (D4): fila de bytes sobre o `netpacket`, versão, queda e `link-want`, com a interface fixada num cabeçalho e um banco de testes no PC no molde de `tools/gb-link-harness`. Verificação: testes com dois processos: bytes na ordem nos dois sentidos, atraso e pausa simulados, queda no meio sem travar, versão diferente recusada, `link-want` escrito e apagado.
- [ ] 4.2 Cabo do Neo Geo Pocket (D5), patch `0002`. Verificação: dois cores no banco de testes com um cartucho gerado pelo teste trocam dados nos dois sentidos com 0, 2 e 10 ms de atraso; sem ligação, imagem, som e estado iguais aos de antes do patch.
- [ ] 4.3 Cabo do WonderSwan (D6), patch `0002`: medir o modo livre e o em passo e escolher um, com o motivo no design. Verificação: o mesmo banco com cartuchos gerados, nas duas velocidades da porta; os testes do upstream e os da orientação seguem sem falha; os save states antigos abrem.
- [ ] 4.4 Modos no catálogo (D8), todos `paused`: `systems.json`, oferta do convite com a BIOS e as opções no MSX, cópia dos saves antes da partida com o `.flash`, ligação automática pelo `link-want`, `docs/LUME-LINK.md`. Verificação: testes do `lume-core`, do `lume-run` e do `lume-link` passam, com casos de BIOS diferente e do save `.flash` copiado e restaurado.

## 5. Dois controles: MSX e ColecoVision

- [ ] 5.1 Igualdade da emulação do `bluemsx` entre armv7 e aarch64 (D7), no PC, sob a QEMU, com o `tools/core-ab-harness/staterun.c`. Verificação: relatório em `docs/LUME-LINK.md` com MSX, MSX2, MSX2+ e ColecoVision: estado, imagem e som iguais depois de 3.000 quadros com botões fixos, e o estado de cada arquitetura carregado na outra; ou a causa da diferença e a decisão de corrigir ou retirar o modo.
- [ ] 5.2 Controles em passo no `bluemsx` pelo `netpacket` (D7), no molde do patch do `parallel_n64`. Verificação: dois cores no banco de testes por 10.000 quadros com o mesmo hash, entrada no meio do jogo, BIOS ou opção diferente recusada, queda sem travar; sem ligação, os testes de `tests/bluemsx/` passam sem mudança.

## 6. Entrega

- [ ] 6.1 Merge e build dos dois consoles com os cores finais e os modos. Verificação: build sem erro, a suíte de unidade inteira passa e os cores abrem nas duas arquiteturas.
- [ ] 6.2 Partidas automáticas entre o GA36 e o R36S pela suíte do `lume-link` (`tests/device/link_suite.py`): dados nos dois sentidos, 10 minutos de MSX e de ColecoVision sem se afastar, velocidade e queda. Repetir as provas de um jogador da 3.3, do WonderSwan e do MSX. Verificação: os modos aprovados perdem o `paused`; os reprovados ficam desligados, com pendência e evidência.
- [ ] 6.3 Prova com o usuário: botões do Neo Geo Pocket e uma partida em cada sistema aprovado, com os consoles ligados entre si. Verificação: o usuário aprova nos dois consoles. **Em parte** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles"): jogar no Neo Geo Pocket aprovado; falta a partida entre os dois consoles.
- [ ] 6.4 Build final instalado nos dois consoles, com `docs/CATALOG.md`, `docs/LUME-LINK.md`, `docs/PENDENCIAS.md` e a spec conferidos. Verificação: a 3.3 repetida sem falha e 5 minutos de um jogo em velocidade cheia em cada console.
