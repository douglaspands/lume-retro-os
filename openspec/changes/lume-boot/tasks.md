# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor), ARCH:aarch64 (o U-Boot e o kernel do R36S), ARCH:armv7 (a imagem `console` leva o GA36), GA36, R36S, USUARIO e MERGE. Nenhum nó TREE: o layout novo da `BOOT` é dividido em nós de uma área cada (build, `lume-bootsel`, initramfs), cada um provado nos testes de unidade antes do seguinte.

Estas changes ativas dividem os recursos no mesmo branch (`feature/launcher-adjustments`), e esta usa o branch `feature/lume-boot`:
- `overclock-and-factory-settings` (a próxima prova é a 2.8 no R36S), `sdl3-runtime`, `launcher-adjustments`, `lume-gpu`, `psp-n64-portmaster`, `battery-tracking` e `r36s-usb-proof`;
- as janelas de aparelho podem ser juntadas com as delas, com a change de cada prova anotada.

**Sem o adaptador serial** (o usuário não o tem): o nó 1.1 o obtém. Os nós que não dependem dele (formatos, testes de unidade, U-Boot compilado, fase 1) andam antes; a fase 2 (6.6) só depois.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | USUARIO | PR | — | 1 |
| 1.2 | — | R36S | PR | — | 1 |
| 1.3 | — | — | AG | sonnet | 1 |
| 1.4 | — | — | PR | — | 1 |
| 2.1 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | opus | 1 |
| 2.2 | 2.1 | — | AG | opus | 2 |
| 2.3 | 2.1 | — | AG | opus | 2 |
| 2.4 | 2.1 | — | AG | opus | 2 |
| 3.2 | 3.1 | CPU, ARCH:aarch64 | PR | — | 2 |
| 2.5 | 2.3, 2.4 | — | AG | opus | 3 |
| 3.3 | 1.2, 3.1 | — | AG | opus | 3 |
| 3.4 | 2.2, 2.3, 3.1 | — | AG | opus | 3 |
| 4.1 | 2.2, 2.4 | — | AG | opus | 3 |
| 5.1 | 2.2 | — | AG | opus | 3 |
| 6.1 | 1.2, 3.2, 5.1 | R36S | PR | — | 4 |
| 3.5 | 3.3, 3.4 | — | AG | opus | 4 |
| 5.2 | 2.2, 2.4, 3.5, 5.1 | — | AG | opus | 5 |
| 6.2 | 2.5, 3.2, 4.1, 5.2 | CPU, ARCH:aarch64, ARCH:armv7 | PR | — | 6 |
| 6.3 | 6.1, 6.2 | R36S, USUARIO | PR | — | 7 |
| 6.4 | 2.5, 6.2 | GA36, USUARIO | PR | — | 7 |
| 6.5 | 6.3 | R36S | PR | — | 7 |
| 6.6 | 1.1, 6.3, 5.1 | R36S, USUARIO | PR | — | 8 |
| 7.1 | — | — | AG | sonnet | 4 |
| 7.2 | 6.3, 6.4 | — | AG | sonnet | 8 |

Modelos aprovados pelo usuário em 2026-12-17. Antes de cada onda, os nós dela e o modelo de cada um são mostrados de novo, e nenhum subagente é criado sem essa aprovação.
- opus:
  - 2.1: congela os formatos (configuração, região crua, índice, assinaturas); um erro aqui contamina todos os consumidores;
  - 2.2: região crua na área de boot, com a checagem de não sobreposição entre os dois consoles;
  - 2.3: biblioteca C de regras, índice e assinaturas, compartilhada com o `lume-bootsel`;
  - 2.4: pasta única `dtbs/` no build e no `dtb-import` (layout da imagem);
  - 2.5: `lume-bootsel` na pasta única (o GA36 depende dele para iniciar);
  - 3.1, 3.3, 3.4, 3.5: aport e patches do U-Boot, painel, botões, escolha do DTB e menu (boot);
  - 4.1: initramfs do R36S com o `lume-boot` (boot);
  - 5.1: gravação do primeiro estágio e backup da cadeia anterior (setores crus);
  - 5.2: a imagem `console` com o `lume-boot` (área de boot).
- sonnet:
  - 1.3: documentação da serial, conferida pelo usuário;
  - 7.1: registro do P-19 e da condição para abrir o GA36, texto e links;
  - 7.2: documentação final (`NOMES`, `LOGS`, `BRINGUP-GA36`).

```
viabilidade  1.1 (adaptador, usuario) ---------------------------------------------+
             1.2 (comandos do U-Boot de fabrica, R36S) --+                          |
formatos     2.1 (congela) -- 2.2 (regiao crua), 2.3 (lib C), 2.4 (build)           |
                         \-- 2.5 (lume-bootsel, GA36)                                |
u-boot       3.1 (aport) -- 3.2 (build) -- 3.3 (painel, botoes) -- 3.5 (menu) --+    |
                      \--- 3.4 (escolha do DTB) -----------------------------+    |
linux        4.1 (initramfs)                                                  |    |
gravacao     5.1 (lume bootloader) -- 5.2 (imagem console) --------------------+    |
provas       6.1 (payload minimo) -- 6.2 (builds) -- 6.3 (fase 1, R36S) -- 6.5 -----+
                                                 \-- 6.4 (GA36 layout)               |
                                                       6.6 (fase 2, serial) <--------+
fecho        7.1 (P-19), 7.2 (docs) -- fim
caminho critico: 2.1 -> 2.3 -> 3.4 -> 3.5 -> 5.2 -> 6.2 -> 6.3 -> 6.6
```

**Ondas:**
- 1: 1.1, 1.2 (R36S no cabo), 1.3, 1.4 e os nós de código 2.1 e 3.1, em paralelo;
- 2: 2.2, 2.3, 2.4 (código em paralelo) e o build 3.2, na fila de CPU;
- 3: 2.5, 3.3, 3.4, 4.1 e 5.1, em paralelo;
- 4: 6.1 (payload mínimo no R36S), 3.5 e 7.1;
- 5: 5.2;
- 6: os builds da imagem 6.2, na fila de CPU;
- 7: as provas 6.3, 6.4 e 6.5 (a janela J2);
- 8: a fase 2, 6.6 (a janela J3, só com o adaptador serial), e 7.2.

**Janelas de aparelho:**
- **J1, R36S no cabo (pode vir junto com a 2.8 da `overclock-and-factory-settings`):** 1.2 e 6.1. Sem o usuário, só o R36S ligado ao cabo; a tela mostra o resultado e o log vai para a `BOOT`.
- **J2, R36S e GA36, com o usuário:** 6.3 (menu, DTB automático e um só kernel no R36S), 6.5 (tempo de boot) e 6.4 (o GA36 com a pasta única).
- **J3, R36S, com o usuário e o adaptador serial:** 6.6 (cadeia nos setores crus).

## 1. Preparação e viabilidade

- [ ] 1.1 Obter um adaptador USB-serial de 3,3 V a 1500000 baud e conferir a ligação na UART2 do R36S (pinos m1). Verificação: o usuário confirma que vê o log do U-Boot de fábrica no PC, e o `docs/BRINGUP-R36S.md` registra o modelo do adaptador (sem dado pessoal).
- [ ] 1.2 Descobrir, com um `boot.ini` de prova, quais comandos o U-Boot de fábrica do R36S tem (`go`, `bootm`, `fdt`, `adc`, `i2c`, `fatwrite`) e o que ele deixa no painel. Verificação: um arquivo gravado na `BOOT` pelo PC lista os comandos, e a conclusão ("o encadeamento é possível ou não") está no `docs/BRINGUP-R36S.md`.
- [ ] 1.3 Documentar a serial de debug do R36S e do GA36 (pinos, tensão, velocidade) em `docs/BRINGUP-R36S.md` e `docs/BRINGUP-GA36.md`. Verificação: o cenário "Documentação da ligação" da spec `device-support` passa, conferido pelo usuário.
- [x] 1.4 Anotar no `docs/PENDENCIAS.md` o nome da change nos itens P-43, P-34, P-19, P-33, P-40 e P-58. Verificação: cada item cita `lume-boot`.

## 2. Formatos e camada de ferramenta

- [ ] 2.1 Congelar os formatos com testes de leitura e escrita: `BOOT/lume/boot.env`, a região crua de estado e o anel de log (duas cópias, CRC), o `dtbs/.index` e `dtbs/signatures`. Verificação: `uv run pytest` do módulo novo passa, com um caso de cada formato corrompido, e os formatos estão descritos em `docs/`.
- [ ] 2.2 Reservar a região crua do estado e do log na área de boot e estender a checagem de não sobreposição em `bootarea.py`. Verificação: os testes de `bootarea` passam e o build falha se a região invadir dados do GA36 ou do R36S.
- [ ] 2.3 Extrair a lógica de regras, prioridade, assinatura e índice do `lume-bootsel` para uma biblioteca em C sem dependência do U-Boot. Verificação: os testes de `tests/unit/test_lume_bootsel.py` passam e os casos novos (índice, assinatura, DTB sem regra) também.
- [ ] 2.4 Gravar os DTBs na pasta única `dtbs/` no build e no `lume dtb-import`, gerar o `.index` e retirar `dtbs/a33/`, `dtbs/rk3326/` e `vendor/`. Verificação: a imagem gerada tem a pasta única e o índice, `test_fdt`, `test_image` e `test_stage_inputs` passam.
- [ ] 2.5 Fazer o `lume-bootsel` do GA36 ler a pasta única, filtrar por `compatible` e usar o índice. Verificação: os testes passam e o GA36 sobe com o DTB certo nas duas variantes de painel (prova em 6.4).

## 3. U-Boot do Lume

- [ ] 3.1 Criar o aport `lume-uboot`: U-Boot mainline fixado, `odroid-go2_defconfig` como base, patches numerados e o build cruzado em container. Verificação: `test_aports.py` passa e o `APKBUILD` fixa versão e SHA256.
- [ ] 3.2 Compilar o U-Boot para o R36S e para o payload da fase 1. Verificação: os binários existem com o SHA256 registrado no manifesto, na fila de CPU, com a proteção de calor.
- [ ] 3.3 Patches do U-Boot: o painel ST7703 do R36S V5 (a sequência do DTB nativo), a leitura dos botões e a luz de fundo. Verificação: a configuração compila e o payload mostra texto e reage aos botões (prova em 6.1 e 6.3).
- [ ] 3.4 Escolha do DTB no U-Boot: varrer `dtbs/`, usar o índice, avaliar regras, assinatura e estado, ID do painel, `force`, e carregar `Image` e o DTB. Verificação: testes de unidade da biblioteca e a execução no `sandbox` do U-Boot para os casos da spec `dtb-selection`.
- [ ] 3.5 Menu e telas (spec `boot-menu`): menu inicial, tela de configuração, lista com rolagem, mensagens e idioma. Verificação: o `sandbox` roda o menu e os cenários da spec passam; as telas são conferidas no aparelho em 6.3.

## 4. Linux

- [ ] 4.1 `initramfs/init` do R36S com o `lume-boot`: aceitar o DTB do primeiro estágio, pedir a confirmação, gravar o resultado no estado cru, copiar o anel de log para `ROMS/logs/boot/` e atualizar o `.index`. Verificação: `test_initramfs_bootsel` e os testes novos passam, e o `lume-bootsel` não é chamado nesse console.

## 5. Gravação e imagem

- [ ] 5.1 Comando `lume bootloader`: fase 1 (arquivo na `BOOT`) e fase 2 (setores crus), com backup da cadeia anterior, leitura de volta e instrução de recuperação. Verificação: testes de unidade com uma imagem de arquivo, e `push` e `flash --update` não tocam nos setores do primeiro estágio.
- [ ] 5.2 A imagem `console` com o `lume-boot`: a área de boot montada, sem `boot.ini` nem DTBs do RG351 quando a fase 2 está gravada. Verificação: `test_bootarea`, `test_image` e `test_slots` passam, e a imagem recém-gerada passa na checagem de não sobreposição.

## 6. Provas

- [ ] 6.1 Fase 1, payload mínimo: o `boot.ini` do U-Boot de fábrica carrega o payload e ele escreve na tela e no anel de log. Verificação: o texto aparece no R36S e o log sai pelo PC; o R36S volta ao boot de fábrica se o payload falta. (R36S, janela J1.)
- [ ] 6.2 Builds da `console` e dos pacotes novos. Verificação: as imagens existem, o manifesto bate e a temperatura da CPU ficou abaixo do limite do projeto.
- [ ] 6.3 Fase 1 completa no R36S: menu pela tecla, DTB automático e um só kernel, com o DTB padrão, um DTB convertido e um DTB novo copiado pelo PC. Verificação: o log tem um só início de kernel nos três casos, o DTB certo em uso e a confirmação na tela. (R36S, janela J2; só `[x]` depois da prova.)
- [ ] 6.4 GA36 com a pasta única: o GA36 inicia nas duas variantes de painel e o `force` funciona. Verificação: boot e log nos dois painéis, sem regressão do boot de hoje. (GA36, janela J2.)
- [ ] 6.5 Medida do boot: R36S com o DTB padrão e com um DTB diferente, antes e depois. Verificação: o `boot OK completed: frontend in Ns from kernel` do DTB diferente não tem o segundo kernel (alvo: a diferença cai para a leitura do índice) e o tempo vai para o `docs/tuning/r36s.md`.
- [ ] 6.6 Fase 2 no R36S, com o adaptador serial: gravar o `idbloader`, o U-Boot e o BL31 do Lume nos setores crus e iniciar sem a cadeia de fábrica. Verificação: o log serial mostra a cadeia do Lume do início ao kernel, o menu aparece e o cartão se recupera regravando a cadeia anterior. (R36S, janela J3; só `[x]` depois da prova.)

## 7. Fechamento

- [ ] 7.1 Registrar no P-19 a condição para abrir o U-Boot próprio do GA36 (serial ou FEL pela OTG, `sunxi-fel`). Verificação: o P-19 cita a condição e o link para esta change.
- [ ] 7.2 Documentar o layout e o fluxo em `docs/NOMES.md`, `docs/LOGS.md` e `docs/BRINGUP-GA36.md`. Verificação: os comandos e caminhos citados existem no repositório.
