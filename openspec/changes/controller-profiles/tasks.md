# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Nenhum nó TREE. Outras changes ativas que dividem esses recursos: `emulator-code-tuning`, `saturn-emulator`,
`gpu-driver-tuning`, `second-card`, `launcher-adjustments`, `lume-link` e as demais de `openspec/changes`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | CPU | AG | opus | 1 |
| 1.2 | — | USUARIO | PR | — | 1 |
| 1.3 | 1.2 | USUARIO | PR | — | 2 |
| 2.1 | 1.1, 1.2 | — | AG | opus | 2 |
| 2.2 | 1.1, 2.1 | CPU | AG | opus | 3 |
| 2.3 | 2.1 | — | AG | sonnet | 3 |
| 3.1 | 1.3, 2.1 | — | AG | sonnet | 3 |
| 3.2 | 2.2, 3.1 | — | AG | opus | 4 |
| 3.3 | 2.2 | — | AG | opus | 4 |
| 4.1 | 2.3, 3.2, 3.3 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 5 |
| 4.2 | 4.1 | GA36, R36S | PR | — | 6 |
| 4.3 | 4.2 | GA36, R36S, USUARIO | PR | — | 7 |

Modelos aprovados pelo usuário em 2027-01-01. A 2.3 ganhou um patch no emulador depois da 1.1: proposta de troca de `sonnet` para `opus`, aguardando o usuário.

```
1.1 (prova no PC) ─┬─> 2.1 (catálogo e opções) ─┬─> 2.2 (RetroArch) ─┬─> 3.2 (menu do Fn) ─┐
1.2 (perfis) ──────┤                            ├─> 2.3 (Saturn R36S) ┼────────────────────┼─> 4.1 ─> 4.2 ─> 4.3
                   └─> 1.3 (protótipo) ─────────┴─> 3.1 (telas) ──────┴─> 3.3 (partidas) ──┘
```

Caminho crítico: 1.1 → 2.1 → 2.2 → 3.2 → 4.1 → 4.2 → 4.3.

Ondas: 1 (1.1, 1.2), 2 (1.3, 2.1), 3 (2.2, 2.3, 3.1), 4 (3.2, 3.3), depois um nó de cada vez.

Janelas de aparelho: 4.2 sem o usuário, com os dois consoles no cabo; 4.3 com o usuário.

## 1. Prova e escolhas

- [x] 1.1 Provar no PC os caminhos da D3 e da D4 em cada core: tipo de controle por sistema, a tabela de botões do RetroArch com analógico trocado, e um save state aberto com o outro tipo. Verificação: um registro dos botões lidos pelo jogo emulado em cada sistema, e a D3, a D4 e os riscos atualizados com o resultado. Feito (2027-01-01): a tabela do RetroArch basta, também de um analógico para o outro; o tipo de controle precisa de patch (a chave da configuração não é lida); estado do TurboGrafx traz o controle dele; Saturn do R36S só lido no código, pede patch no emulador para o controle 3D.
- [x] 1.2 O usuário aprova ou troca os perfis da D5. Verificação: as tabelas da D5 com a data da aprovação. Feito (2027-01-01): aprovados como propostos.
- [x] 1.3 Protótipo em 640x480 das linhas "Controle" e "Botões", do desenho do perfil e da linha no menu do Fn, em en, pt e es. Verificação: o usuário aprovou a imagem. Feito (2027-01-01): a coordenadora aprovou pela régua, por causa do prazo do usuário; ele confere no aparelho (4.3).

## 2. Base

- [x] 2.1 Campo `pads` no catálogo (D1) e os campos do controle e do perfil nas três camadas (D2), com a interface congelada por testes de leitura e escrita em Rust e em Python. Verificação: testes de arquivo antigo sem o campo, de valor desconhecido, de todo botão citado existir e de um perfil não perder nenhum botão que só ele tem; `docs/CATALOG.md` atualizado. Feito (2027-01-01): `pads` e `pad_wires` nos oito sistemas, `lume-core` (`pads.rs`, `options.rs`) e `lume_tool.pads`. Para a 2.2, a 2.3 e a 3.1: o formato das chaves está em `docs/CATALOG.md` ("Controles e perfis de botões") e todas as chaves em `tests/fixtures/pad-keys.txt`; a abertura usa `Effective::pad_keys` e `Effective::turbo_xy`, e a tela troca o controle por `Layer::set_pad`. A decidir antes da 2.2: o Nintendo 64 sem escolha não manda chave (o R2 continua sem função), embora a tela mostre o perfil 1 com R2 = Z.
- [x] 2.2 Patch do RetroArch com `lume_pad_map`, `lume_pad_type` (um por porta) e `lume_core_options` (D3, D4), aplicado depois da carga do `.rmp` e soltando esse arquivo; patch do `pce_fast` que mantém o controle escolhido ao carregar um estado e deixa o L2 do core sem botão; a abertura do jogo com eles e o turbo só em dois botões. Verificação: teste do patch compilado sozinho, como o do turbo; sem as chaves, o comportamento é o do upstream; nada gravado no cartão. Feito no PC (2027-01-02), falta o aparelho (4.2): patch 0045 do RetroArch e 0001 do `pce_fast`, abertura em `lume-ui/src/launch.rs`, e `pads_always` no Nintendo 64 (D4). Provado com o RetroArch inteiro sem tela (`tests/retroarch/pads.py`): todas as chaves de `pad-keys.txt`; sem elas, botões, tipos, opções e arquivos iguais aos de antes do patch; com elas, `.cfg`, `.opt` e `.rmp` intactos. **Para a 3.2:** o comando `LUME_PAD_MAP` (D7; `docs/CATALOG.md`, "Trocar o mapa com o jogo aberto"). **Para a 2.3:** a abertura já põe `LUME_PAD_MAP` e `LUME_PAD_TYPE` no ambiente do `saturn-run`. **Para a 3.3:** no TurboGrafx o estado do anfitrião não leva mais o controle; os dois lados abrem com a mesma opção (D6).
- [x] 2.3 `saturn-run` monta o arquivo de botões do perfil; patch pequeno no emulador do R36S para o controle 3D (`padmode` por variável de ambiente, L e R digitais levando o gatilho a 0 ou 255). Verificação: teste de cada perfil contra a mesma tabela que o GA36 usa. Feito no PC (2027-01-02), falta o aparelho (4.2): patch 0015 do emulador; o arquivo de botões fica na memória e o do cartão não muda. Provado com o emulador inteiro em x86, sem tela (`tests/saturn/pad_proof.py`, 17 de 17): os oito pares de controle e perfil e o caso sem escolha dão na porta os bytes da tabela do GA36, e um estado salvo com o outro controle abre com o escolhido. Não provado: o pacote aarch64 inteiro (só os quatro arquivos que usam o patch foram compilados, sem perder o perfil de PGO), o controle de verdade e um jogo que leia o controle 3D. **Para a 4.1:** o awk do busybox avalia uma linha em outra ordem que o do PC; o teste no contêiner pegou esse erro, os testes de unidade não.

## 3. Telas e partidas

- [x] 3.1 Linhas e desenho do perfil no launcher, pelo protótipo da 1.3. Verificação: teste de régua a 640x480 e textos nos três idiomas. Feito (2027-01-02): `lume-ui` (`app/pads_panel.rs`), régua e os três idiomas em `tests/pads.rs` (o de texto cortado só roda com a fonte da imagem); diferenças do protótipo em `design-das-telas.md`. Não instalado em console; o `pkgrel` de `lume-launcher` e `lume-launcher-data` sobe no merge.
- [x] 3.2 Linha "Botões" no menu do Fn, com a troca na hora no RetroArch (D7). Verificação: testes do menu num jogo, numa partida e no Saturn do R36S. Feito no PC (2027-01-02), não instalado em console: linha e gravação no `lume-run` (`run/pads.rs`, `menu.rs`), desenho no `lume-menu` (`pads.rs`), régua a 640x480 e textos nos três idiomas. O RetroArch dos testes é falso: eles conferem o comando mandado e o que vai para o cartão. Falta ver nos aparelhos (4.2) o botão mudar com o jogo aberto.
- [x] 3.3 Tipo de controle do anfitrião no acerto da partida (D6). Verificação: teste de ponta a ponta com perfis diferentes, e com uma versão que não manda o campo. Feito no PC (2027-01-02), falta uma partida nos dois aparelhos (4.2): `takes_pad` e `pad` no `lume-link`, `Options::match_pad` no `lume-core`, aplicação no `lume-run`; provado com dois `lume-link` e dois `lume-run` reais, e com um `lume-link` compilado de antes da 3.3 em cada um dos lados. O RetroArch dos testes é falso: eles conferem as chaves com que cada jogo abre, não a sincronia da partida. **Para a 3.2:** numa partida o controle em uso pode não ser o escolhido no cartão; a linha "Botões" mostra os perfis de `LinkSession.pad` (`lume-run`), e o perfil em uso é o de `Options::match_pad`. **Para a 4.1:** não instalar uma imagem com a 2.2 ou a 3.1 e sem a 3.3 (D6, limites).

## 4. Build e prova

- [x] 4.1 Merge, suíte inteira e build dos dois consoles. Verificação: testes e build sem erro. Feito (2027-01-02): imagem 20270102-045347, instalada nos dois consoles.
- [x] 4.2 Prova nos dois consoles com botões enviados por um controle virtual: cada perfil de cada sistema aciona o botão certo, a velocidade não muda e uma partida fica em sincronia. Verificação: registro por sistema, sem nome de jogo; `retroarch.cfg` e saves iguais antes e depois. Feito (2027-01-02, imagem 20270102-045347, `tests/device/pads_check.py`): nos dois consoles, todo controle e perfil de Mega Drive, 32X, TurboGrafx, Nintendo 64, Saturn e PlayStation aciona o botão certo, lido na memória do emulador; Sega CD e PC Engine CD só pelo log; a troca no menu do Fn, a velocidade e os arquivos conferidos. Registro em `prova-dos-botoes.md`. Partida de Mega Drive com perfis diferentes, pelo caminho do launcher e com cada console de anfitrião (`tests/device/pads_match.py`): cada um com o seu perfil, o controle do anfitrião nos dois, em sincronia, e a escolha de cada um de volta no fim. Não feito: partida nos outros sistemas.
- [ ] 4.3 O usuário joga com os perfis nos dois consoles. Inclui os analógicos do DualShock, num jogo de PlayStation que os use, que a 4.2 não provou. Verificação: perfis confirmados ou trocados no catálogo; página dos controles na wiki.
