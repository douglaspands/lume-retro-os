# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `neogeo-pocket-core`, `msx-core`,
`wonderswan-core`, `lume-link`, `release-pipeline`, `lume-tennis`, `lume-integration`,
`launcher-adjustments` e `battery-tracking`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 2.1 | — | — | PR | — | 1 |
| 4.1 | 1.1, 2.1 | — | PR | — | 2 |
| 4.2 | 4.1 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 3 |
| 4.3 | 4.2 | GA36, R36S | PR | — | 4 |
| 4.4 | 4.3 | GA36, R36S, USUARIO | PR | — | 5 |

Sem subagentes: tudo na sessão principal. O segundo core (1.2) e a escolha entre os dois (3.1 a 3.3) saíram com a
decisão do usuário de 2026-12-27 (D1).

```
1.1 (core) ─────┬─> 4.1 (progresso e relógio) ─> 4.2 (build) ─> 4.3 (prova automática) ─> 4.4 (usuário)
2.1 (catálogo) ─┘
```

## 1. Core

- [x] 1.1 Aport `aports/libretro-tamalibretro/`: commit e submódulos fixos com sha512, licença e só o core no pacote. Verificação: os testes de forma dos aports passam, o core compila num container no PC, abre uma ROM gerada pelo teste, e as flags de CPU chegam às linhas do compilador.

## 2. Catálogo e tema

- [x] 2.1 Sistema `tamagotchi` (D2, D5): `systems.json`, `LEIA-ME.txt`, `testdata.py`, cor nos temas `lume` e `lume-marcas`, no protótipo e em `docs/lume-launcher/design-das-telas.md`, `docs/CATALOG.md` com o mapa dos botões e nota na P-24. Verificação: testes do catálogo, do `leiame` e de contraste passam.

## 4. Entrega

- [x] 4.1 Progresso gravado sozinho, o tempo de fora vivido ao abrir e o jogo que não abre com a hora errada (D3, D4), com as opções de fábrica. Verificação: teste em C: o save sai em até um minuto e volta igual, um save estragado não impede de abrir nem é apagado, uma falha no meio da gravação mantém o anterior, uma hora fora vira uma hora de vida, e o relógio perdido, acertado depois ou acertado errado não estraga o bichinho; testes do `lume-clock` e do launcher.
- [ ] 4.2 Core em `rootfs/packages.txt` e build dos dois consoles. Verificação: build sem erro e a suíte de unidade inteira passa.
- [ ] 4.3 Prova automática nos dois consoles por um roteiro em `tests/device/`: velocidade e som, abrir e fechar, `.zip`, botões, progresso depois de fechar e depois de um reinício sem fechar, e fotos do Dock nos quatro temas. Verificação: o roteiro termina sem falha no GA36 e no R36S.
- [ ] 4.4 Prova com o usuário: cuidar do bichinho por um dia, com o console desligado no meio. Verificação: o usuário aprova nos dois consoles; `docs/CATALOG.md`, a P-24 e a spec conferidos.
