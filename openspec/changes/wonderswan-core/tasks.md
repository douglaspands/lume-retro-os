# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `msx-core`, `lume-link`, `release-pipeline`,
`lume-tennis`, `lume-integration`, `launcher-adjustments` e `battery-tracking`.
**Espera externa:** a onda 1 pode ir em paralelo com a `msx-core`; a 1.3 e a 2.1 partem do branch com a
1.3 dela mesclada (mesmos arquivos); a 3.1 vem depois do build da `msx-core` ou no mesmo.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 2.1 | — | — | AG | sonnet | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 1.3 | 1.2, 2.1 | — | AG | sonnet | 3 |
| 3.1 | 1.3 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 4 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 5 |
| 3.3 | 3.2 | GA36, R36S | PR | — | 6 |
| 4.1 | 3.3 | GA36, R36S, USUARIO | PR | — | 7 |
| 4.2 | 4.1 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 8 |

Modelos aprovados pelo usuário em 2026-12-26.

```
1.1 (aport) ─> 1.2 (orientação e controle) ─┬─> 1.3 (variantes) ─> 3.1 (build) ─> 3.2 (A/B) ─> 3.3 (prova automática) ─> 4.1 (usuário) ─> 4.2
2.1 (catálogo, LEIA-ME, temas) ─────────────┘
```

Caminho crítico: 1.1 → 1.2 → 1.3 → 3.1 → 3.2 → 3.3 → 4.1 → 4.2.

Ondas:
- 1: 1.1 e 2.1 em paralelo.
- 2 e 3: 1.2 e depois 1.3.
- 4 a 8: 3.1, 3.2, 3.3, 4.1 e 4.2, um de cada vez.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo:** 3.2 e 3.3.
- **Com o usuário:** 4.1; pode juntar-se à 4.2 da `msx-core`.

## 1. Core

- [x] 1.1 (2026-12-26; 151 testes do upstream, 0 falhas) Aport `aports/libretro-mednafen-wswan/` (D1): commit fixo com o sha512 do tarball, licença e só o core no pacote. Verificação: os testes de forma dos aports passam, o core compila num container no PC, os testes do próprio upstream (`test/`) passam e as flags de CPU chegam às linhas do compilador.
- [x] 1.2 (2026-12-26; 1.520 conferências em C, 0 falhas; a ordem Select e depois Fn gira a tela, ver as decisões do design) Patch `0001-lume-orientation.patch` (D3, D4): valor `auto` (rodapé do cartucho ao abrir, ícones de orientação durante o jogo), giro ao soltar o Select, segundo direcional no analógico direito, rotação no save state. Verificação: teste em C com o core compilado no PC e cartuchos gerados pelo teste, no molde de `tests/bluemsx/`: abre deitado e em pé, cada botão nas duas orientações, Select e Fn nas duas ordens, estado que volta na orientação certa e estado do upstream que ainda abre.
- [x] 1.3 (2026-12-26) Builds `_lume` e `_lto_lume` pelo `cores_lume.py`, `rootfs/packages.txt`, nomes dos cores nos testes e plano de A/B em `tests/device/tuning/`. Verificação: a suíte de unidade inteira passa e o gerador não acha nada desatualizado.

## 2. Catálogo e tema

- [x] 2.1 (2026-12-26) Sistema `wonderswan` (D2, D7): `systems.json`, `LEIA-ME.txt`, `testdata.py`, cor nos temas `lume` e `lume-marcas`, no protótipo e nas tabelas de `docs/lume-launcher/design-das-telas.md`, `docs/CATALOG.md` com o mapa dos botões e nota na P-24. Verificação: testes do catálogo, do `leiame` e de contraste dos temas passam (os que pedem o pacote do core passam na 1.3).

## 3. Build e medição

- [ ] 3.1 Merge e build dos dois consoles, com os três builds do core disponíveis para o A/B. Verificação: build sem erro, os testes passam e o core abre no `load_cores.sh` nas duas arquiteturas.
- [ ] 3.2 A/B dos três builds no GA36 e no R36S e opções de fábrica (D5). Verificação: tabela em `docs/tuning/` com o vencedor (velocidade cheia no menor clock, sem falha de som), e os valores em `factory/retroarch/config/Beetle WonderSwan/`, com o `test_retroarch_cfg.py` passando.
- [ ] 3.3 Prova automática nos dois consoles por um roteiro em `tests/device/` (D8), reaproveitando o da `msx-core`: abrir e fechar, `.zip`, orientação, botões, Fn+Select nas duas ordens, save state pelos atalhos, pelo menu do Fn e pelo launcher, foto do estado na orientação certa (D6), save do cartucho que volta depois de fechar; e fotos do Dock nos quatro temas. Verificação: o roteiro termina sem falha no GA36 e no R36S. *(Em parte, 2026-12-28: roteiro sem falha no GA36 e no R36S; faltam as fotos do Dock nos quatro temas.)*

## 4. Entrega

- [x] 4.1 Prova com o usuário: jogar deitado e em pé, avaliar os botões, a rolagem a 60 Hz e a paleta dos jogos em preto e branco (D5). Verificação: o usuário aprova nos dois consoles, e as escolhas entram nas opções de fábrica. **Aprovada** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles").
- [ ] 4.2 Build final só com o vencedor, instalado nos dois consoles, com `docs/CATALOG.md`, `docs/PENDENCIAS.md` (P-24) e a spec conferidos. Verificação: a 3.3 repetida sem falha e 5 minutos de um jogo em velocidade cheia em cada console.
