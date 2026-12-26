# Tasks

## Grafo de execução

**Recursos exclusivos:** `CPU` (um build pesado por vez), `GA36`, `R36S`,
`USUARIO` (ação, decisão ou olho humano), `MERGE` (um por vez) e `GITHUB` (nó que escreve no
repositório do GitHub: precisa do pedido do usuário). São divididos com as outras changes ativas:
`lume-link`, `lume-tennis`, `launcher-adjustments`, `lume-integration`, `battery-tracking` e
`r36s-gpu-wake`. Nenhum nó `TREE`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 1.1 | — | — | AG | opus | 1 |
| 1.4 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | sonnet | 1 |
| 4.2 | — | — | AG | opus | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 1.3 | 1.1 | — | AG | sonnet | 2 |
| 2.1 | 1.2, 1.3, 1.4 | MERGE | PR | — | 3 |
| 2.2 | 2.1 | CPU, GITHUB, USUARIO | PR | — | 3 |
| 3.2 | 3.1 | MERGE, GITHUB, USUARIO | PR | — | 3 |
| 2.3 | 2.2 | GA36, R36S, USUARIO | PR | — | 4 |
| 2.4 | 2.3 | GITHUB, USUARIO | PR | — | 4 |
| 4.1 | 3.2, 4.2 | GITHUB, USUARIO | PR | — | 4 |
| 5.1 | 4.1 | — | AG | opus | 5 |
| 5.2 | 4.1 | — | AG | opus | 5 |
| 5.3 | 4.1, 2.4 | — | AG | opus | 5 |
| 6.1 | 5.1, 5.2, 5.3 | MERGE | AG | opus | 6 |
| 6.2 | 6.1 | GITHUB, USUARIO | PR | — | 6 |
| 6.3 | 6.2 | CPU, GITHUB | PR | — | 7 |
| 6.4 | 6.3 | GA36, R36S, USUARIO | PR | — | 7 |

Modelos: propostos, aguardando aprovação do usuário.

- **opus:** 1.1, 1.2, 1.4, 4.2, 5.1, 5.2, 5.3, 6.1
- **sonnet:** 1.3, 3.1

```text
Fase 1   1.1 ─┬─ 1.2 ─┐
              └─ 1.3 ─┼─ 2.1 ── 2.2 ── 2.3 ── 2.4 ───────┐
         1.4 ─────────┘                                  │
Push     3.1 ── 3.2 ─┐                                   │
Fase 2   4.2 ────────┴─ 4.1 ─┬─ 5.1 ─┐                   │
                             ├─ 5.2 ─┼─ 6.1 ── 6.2 ── 6.3 ── 6.4
                             └─ 5.3 ─┘ <─────────────────┘
```

**Caminho crítico:** 1.1, 1.2, 2.1, 2.2, 2.3, 2.4, 5.3, 6.1, 6.2, 6.3, 6.4.

**Ondas:** 1 = 1.1, 1.4, 3.1, 4.2 · 2 = 1.2, 1.3 · 3 = 2.1, 2.2, 3.2 · 4 = 2.3, 2.4, 4.1 ·
5 = 5.1, 5.2, 5.3 · 6 = 6.1, 6.2 · 7 = 6.3, 6.4. As ondas 5 a 7 só existem se a 4.1 passar.

**Janelas de aparelho:** J1 (2.3) = imagem baixada do rascunho, gravada e testada nos dois
consoles. J2 (6.4) = o mesmo com a imagem compilada no GitHub.

## 1. Comando de publicação

- [ ] 1.1 Congelar o formato da pasta de envio (D3): nomes, `SHA256SUMS`, lista de arquivos e limite de 2 GiB, com leitura e escrita. Verificar com testes de unidade de ida e volta e de arquivo acima do limite
- [ ] 1.2 `lume publish` (D2): escolha do build, recusas da spec, conferência de privacidade, `--dry-run`, criação do rascunho, envio retomável e conferência de cada arquivo. Verificar com testes de unidade e um `gh` falso para cada cenário de `release-distribution`, inclusive queda no meio e versão já publicada
- [ ] 1.3 `docs/RELEASE.md` e README: guia de download, conferência e gravação nos três sistemas, modelo das notas e passos da publicação. Verificar que cada comando citado existe na ajuda do `lume`
- [ ] 1.4 Licenças e fontes (D3): `LICENSES.txt` e os pacotes de fontes a partir dos manifestos, com recusa de pacote sem licença, e a análise do que cada licença pede para os pacotes do Alpine sem mudança. Verificar num build arquivado que todo pacote compilado pelo projeto tem o fonte e a licença

## 2. Primeira release

- [ ] 2.1 Mesclar o grupo 1 e rodar `lume publish --dry-run` sobre um build real. Verificar a pasta de envio com `sha256sum -c` e a suíte de unidade completa
- [ ] 2.2 Build completo de um commit limpo e enviado, e rascunho no GitHub com o OK do usuário. Verificar que os arquivos baixados do rascunho têm os mesmos SHA256
- [ ] 2.3 (J1) Gravar a imagem baixada com um programa gráfico e testar boot, jogo e desligamento no GA36 e no R36S; testar a abertura do `.img.zst` nos gravadores do guia. Verificar pelo `VERSION` de cada console; sem gravador que abra zstd, acrescentar o `.img.xz`
- [ ] 2.4 O usuário revê os avisos da área de boot e das licenças e publica a release. Verificar o download sem login

## 3. Verificação dos pushes

- [ ] 3.1 Workflow de verificação: testes de unidade, `cargo test` do workspace `lume/` e `openspec validate --all --strict`, sem segredos, só leitura e com as ações fixadas por commit. Verificar que os mesmos comandos passam no PC e que um teste confere permissões e fixações do arquivo
- [ ] 3.2 Ligar a verificação no GitHub com o OK do usuário. Verificar uma execução verde e uma vermelha com um teste quebrado de propósito num branch de teste

## 4. Prova da compilação no GitHub

- [ ] 4.1 Medir com um workflow descartável (D6): tempo e disco do menor pacote e do maior núcleo, arm64 nativo e armv7 com qemu, e a taxa de acerto do repositório de pacotes do PC. Verificar com a tabela no `design.md` e a decisão do usuário: seguir, runner próprio ou parar aqui
- [ ] 4.2 Remover a trava de temperatura (D9): pausa, aborto e exigência do sensor saem do código, dos testes, de `docs/BUILD.md`, do README, do `CLAUDE.md` e do `openspec/config.yaml`; fica o pico no resumo. Verificar com testes de unidade dos cenários de `build-performance` e um `rg` sem menções à trava fora do histórico

## 5. Peças da fase 2

- [ ] 5.1 Repositório de pacotes na pré-release `build-cache` (D4): enviar, baixar, conferir assinatura e SHA256, índice por último. Verificar com testes de unidade de pacote alterado, envio interrompido e repositório vazio
- [ ] 5.2 Cortes do build (D5): `lume pkg --outdated` por arquitetura, com gancho a cada pacote pronto, e a montagem da imagem que nunca compila. Verificar com testes de unidade e um build local que reaproveita tudo
- [ ] 5.3 Área de boot e arquivos de fábrica vindos de uma release (D7), com SHA256 fixado. Verificar com testes de unidade de área errada e que a peça extraída é igual à do build local

## 6. Imagem compilada no GitHub

- [ ] 6.1 Workflow da imagem (D5, D8): tag e disparo manual, jobs por arquitetura, ambiente `signing`, progresso guardado e rascunho no fim. Verificar com um teste do arquivo: nenhum segredo fora dos jobs que assinam e nenhum caminho que publique
- [ ] 6.2 O usuário cria o ambiente `signing` com a chave, a carga inicial dos pacotes sai do PC e um disparo manual gera a imagem. Verificar o tempo, o disco e que a chave não aparece nos registros
- [ ] 6.3 Comparar a imagem do GitHub com a do PC do mesmo commit. Verificar pelos manifestos e pelo conteúdo dos pacotes; cada diferença explicada ou corrigida
- [ ] 6.4 (J2) Gravar a imagem do GitHub e repetir os testes da 2.3 nos dois consoles. Verificar pelo `VERSION` e registrar em `docs/RELEASE.md` qual é o caminho oficial

## Workflow follow-up

- Mover a P-105 para "Concluídas" e arquivar a change depois da aprovação do usuário.
