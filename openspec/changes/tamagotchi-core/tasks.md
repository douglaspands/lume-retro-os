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
| 1.2 | — | — | PR | — | 1 |
| 2.1 | — | — | PR | — | 1 |
| 2.2 | 2.1 | GA36, R36S | PR | — | 2 |
| 3.1 | 1.1, 1.2, 2.1 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 2 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 3 |
| 3.3 | 3.2 | USUARIO | PR | — | 4 |
| 4.1 | 3.3 | — | PR | — | 5 |
| 4.2 | 4.1 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 6 |
| 4.3 | 4.2 | GA36, R36S | PR | — | 7 |
| 4.4 | 4.3 | GA36, R36S, USUARIO | PR | — | 8 |

Sem subagentes: tudo na sessão principal. A 4.1 foi feita antes no TamaLIBretro; se o segundo core for o
escolhido, ela se repete nele, e a 4.2 e a 4.3 também.

```
1.1 (TamaLIBretro) ────────┐
1.2 (tamagotchi-libretro) ─┼─> 3.1 (build) ─> 3.2 (medir) ─> 3.3 (usuário escolhe) ─> 4.1 (progresso) ─> 4.2 ─> 4.3 ─> 4.4
2.1 (catálogo) ────────────┘
```

Caminho crítico: 1.2 → 3.1 → 3.2 → 3.3 → 4.1 → 4.2 → 4.3 → 4.4.

Ondas:
- 1: 1.1, 1.2 e 2.1 em paralelo.
- 2 a 8: 2.2 com a 3.1; depois 3.2, 3.3, 4.1, 4.2, 4.3 e 4.4, um de cada vez.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo:** 2.2, 3.2 e 4.3.
- **Com o usuário:** 4.4. A 3.3 é só uma escolha, sem aparelho.

## 1. Os dois candidatos

- [x] 1.1 Aport `aports/libretro-tamalibretro/`: commit e submódulos fixos com sha512, licença e só o core no pacote. Verificação: os testes de forma dos aports passam, o core compila num container no PC, abre uma ROM gerada pelo teste, e as flags de CPU chegam às linhas do compilador.
- [ ] 1.2 Aport `aports/libretro-tamagotchi/` (D6): commit fixo, dependências do Rust baixadas antes e conferidas, sem rede no build. Ler o código que abre arquivos (ROM, `.zip`, saves e chaves) em busca de falha de memória. Verificação: o core compila no PC para as três arquiteturas, abre uma ROM clássica gerada pelo teste, um `.zip` cortado não derruba o core com o `-fsanitize=address`, e o relatório diz o que cada parte custa em tamanho.

## 2. Catálogo e tema

- [x] 2.1 Sistema `tamagotchi` (D2, D5): `systems.json`, `LEIA-ME.txt`, `testdata.py`, cor nos temas `lume` e `lume-marcas`, no protótipo e em `docs/lume-launcher/design-das-telas.md`, `docs/CATALOG.md` com o mapa dos botões e nota na P-24. Verificação: testes do catálogo, do `leiame` e de contraste passam (os que pedem o pacote do core passam na 3.1).

- [ ] 2.2 Capa do jogo na lista e logo do sistema nos temas `lume` e `lume-marcas`, só nos cartões dos dois consoles (marca registrada: nada no git nem na imagem). Verificação: fotos da lista e do Dock nos dois consoles.

## 3. Medição e escolha

- [ ] 3.1 Merge e pacotes dos dois cores para os dois consoles, fora da imagem. Verificação: os dois abrem no `load_cores.sh` nas duas arquiteturas.
- [ ] 3.2 Medir os dois cores no GA36 e no R36S: velocidade, clock, som, imagem, save ao fechar e volta, por modelo de aparelho disponível; no segundo core, também o tempo fora e a hora errada (D1). Verificação: tabela em `docs/tuning/tamagotchi.md`, com cada modelo como aprovado, reprovado (com o motivo) ou não testado, em cada console.
- [ ] 3.3 O usuário escolhe o core com a tabela na mão (D1). Verificação: a escolha e o motivo ficam no design, e o aport recusado sai do repositório.

## 4. Entrega

- [x] 4.1 Progresso gravado sozinho, o tempo de fora vivido ao abrir e o jogo que não abre com a hora errada (D3, D4), com as opções de fábrica. Verificação: teste em C: o save sai em até um minuto e volta igual, um save estragado não impede de abrir nem é apagado, uma falha no meio da gravação mantém o anterior, uma hora fora vira uma hora de vida, e o relógio perdido, acertado depois ou acertado errado não estraga o bichinho; testes do `lume-clock` e do launcher.
- [ ] 4.2 Core em `rootfs/packages.txt`, lista de modelos no `LEIA-ME.txt` e build dos dois consoles. Verificação: build sem erro e a suíte de unidade inteira passa.
- [ ] 4.3 Prova automática nos dois consoles por um roteiro em `tests/device/`: abrir e fechar, `.zip`, botões, progresso depois de fechar e depois de um reinício sem fechar, e fotos do Dock nos quatro temas. Verificação: o roteiro termina sem falha no GA36 e no R36S.
- [x] 4.4 Prova com o usuário: cuidar do bichinho por um dia, com o console desligado no meio. Verificação: o usuário aprova nos dois consoles; `docs/CATALOG.md`, a P-24 e a spec conferidos. **Aprovada** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles").
