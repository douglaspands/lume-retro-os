# Tasks

## Grafo de execução

Regras do projeto em `openspec/config.yaml` (`rules.tasks`, `operations.apply`).

**Recursos exclusivos:** `CPU` (um build pesado por vez, sob a proteção de calor), `ARCH:armv7` e `ARCH:aarch64` (um `lume pkg` por arquitetura), `GA36`, `R36S`, `USUARIO` (ação física ou olho humano), `MERGE` (um merge por vez). Sem nó `TREE`. Valem também para as outras changes ativas do branch: `lume-link`, `lume-integration`, `launcher-adjustments`, `r36s-gpu-wake` e `battery-tracking`.

**Executores:** `AG` = subagente em `out/worktrees/<nó>` (código e teste de unidade); `PR` = sessão principal (merge, build, aparelho).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | 1.1 | — | AG | sonnet | 2 |
| 1.3 | 1.2 | CPU, GA36, R36S, USUARIO | PR | — | 3 |
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | 2.1 | — | AG | opus | 2 |
| 2.3 | 2.1 | — | AG | opus | 2 |
| 2.4 | 1.3, 2.1, 2.2, 2.3 | CPU, GA36, R36S, USUARIO, MERGE | PR | — | 4 |
| 4.2 | 1.3 | — | AG | opus | 4 |
| 4.4 | 2.4, 4.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.1 | 1.3 | GA36, R36S | PR | — | 3 |
| 5.2 | 5.1 | — | AG | opus | 4 |
| 5.3 | 4.4, 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.4 | 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.5 | 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 7.1 | 2.4, 4.4, 5.3, 5.4, 5.5 | CPU, GA36, R36S | PR | — | 6 |
| 7.2 | 7.1 | GA36, R36S, USUARIO | PR | — | 6 |
| 7.3 | 7.1 | — | AG | sonnet | 6 |

**Modelos aprovados pelo usuário em 2026-12-23**, junto com a meta de 8 s e as três mudanças de comportamento (serial só com avisos e erros, resumo de hardware depois do launcher, rede USB sem segurar o launcher). opus: 1.1, 2.1, 2.2, 2.3, 3.1, 3.2, 4.2, 4.3, 5.2. sonnet: 1.2, 7.3. Núcleos (D11): opus em 2.5 e 3.4, aprovados pelo usuário em 2026-12-23, com a onda 2 em três subagentes ao mesmo tempo.

**Escopo reduzido em 2026-12-24** (usuário: "acho que esta de bom tamanho as otimizações"): 1.4, 2.5, 3.1, 3.2, 3.3, 3.4, 4.3, 6.1 e o que faltava da 1.3 e da 4.1 saíram para a **P-154** (`docs/PENDENCIAS.md`); a abertura dos jogos foi para a **P-155**. Dos nós que saíram, só a 4.3 tinha uma parte feita (o número do boot no serviço de logs), que fica.

**Trilhas e caminho crítico (`*`):**

```
medida     1.1* -> 1.2* -> 1.3*
initramfs  2.1 -> 2.2, 2.3 -> 2.4 -> 4.4
serviços   1.3* -> 4.2* -> 4.4* -> 5.3* -> 7.1* -> 7.2*
launcher   1.3 -> 5.1 -> 5.2 -> 5.3, 5.4, 5.5 -> 7.1 -> 7.3
```

**Ondas:** 1 = 1.1, 2.1. 2 = 1.2, 2.2, 2.3. 3 = 1.3, 5.1 (fila nos aparelhos). 4 = 2.4 nos aparelhos, com 4.2 e 5.2 em paralelo. 5 = 4.4, 5.3, 5.4, 5.5 (fila). 6 = 7.1, 7.2, 7.3.

**Janelas de aparelho:**
- **J1** (1.3, 5.1): os dois consoles no cabo.
- **J2** (2.4): initramfs novo, um console por vez, com você por perto e o leitor de cartão à mão para o caso de um não subir.
- **J3** (7.2): uso normal nos dois.

## 1. Medir

- [x] 1.1 Marcas de etapa e evento de fim de boot (D1): congelar o formato das linhas (initramfs, raiz, `ROMS`, serviços, frontend, primeiro quadro), a do `lume-ui` depois do primeiro quadro e o evento do `bootlog`, mantendo o texto `frontend in <s>s from kernel`; "sem primeiro quadro" quando o launcher não desenha. Verificação: testes de unidade do formato, do `bootlog` e dos leitores (`push`, `dev`, `integration_check.py`).
- [x] 1.2 `tests/device/boot_timing.py`: reinicia o console N vezes, lê as etapas e escreve a tabela (mediana, menor e maior) e a comparação entre dois builds. Verificação: testes de unidade com logs de exemplo.
- [x] 1.3 (**encerrada sem o build só com a 1.1**, dispensado pelo usuário em 2026-12-24: a base é a tabela do Contexto no `design.md`, medida até o frontend, e o `20261223-231621`, o primeiro build com o primeiro quadro medido) Linha de base nos dois consoles (J1): build só com a 1.1, 5 boots cada. O tempo antes do kernel (D9) foi para a P-154. Verificação: tabela no `design.md`.

## 2. Initramfs

- [x] 2.1 Lista dos sistemas gerada no build e lida pelo `init` sem `jq` (D2); com o arquivo ausente, as pastas básicas são criadas e o log registra. Verificação: teste que compara a lista com o `systems.json` e os testes do `init`.
- [x] 2.2 Semente do gerador com o `seedrng` (D3): o busybox do initramfs não tem o applet, mas a raiz do sistema tem o do OpenRC (`/usr/libexec/rc/sbin/seedrng`, visto em 2026-12-23): chamá-lo de lá e conferir se credita a semente num exFAT (mesclado em 2026-12-23; conferido nos dois consoles em 2026-12-24: `random seed: 256 bits credited, new one saved`, gravada no exFAT). Verificação: testes com pasta ausente, somente leitura e semente truncada.
- [x] 2.3 (provada no R36S em 2026-12-24, `design.md`, Resultados) Serial quieta (D4): `loglevel` nos dois `kernel.config`, o arquivo `verbose` da `BOOT` no `init` e no `rc-tee`, e as listas de pacotes dos slots sem um `awk` por linha. Verificação: testes do `init` e do `rc-tee` nos dois modos; erro de montagem na tela e na serial.
- [x] 2.4 (**encerrada sem os passos separados**, dispensados pelo usuário em 2026-12-24) Build e prova nos dois consoles (J2), um passo por vez para confirmar a causa da parada: primeiro só a 2.1, depois as outras. Verificação: a parada antes da `ROMS` some do log; 5 boots por passo; log do cartão completo; modo `verbose`.
  - **Feito em 2026-12-23 e 24:** a parada sumiu nos dois consoles, 5 boots por build, log completo e modo `verbose` (R36S). **Não feito:** os passos separados; a 2.1, a 2.2 e a 2.3 entraram juntas no `20261223-231621`, então a causa da parada (o `jq`) não foi isolada.


## 3. Kernel

Fora desta change desde 2026-12-24: P-154.

## 4. Serviços

**Leitura que deu origem à 4.2** (a tabela completa por serviço e por núcleo, antiga 4.1, e os scripts mais curtos, antiga 4.3, foram para a P-154):

  - **R36S (2026-12-23, boot 83, build `20261223-231621`; `dmesg` e a hora dos arquivos do OpenRC, resolução de 1 s nos serviços):** do início dos serviços (3,62 s) ao `udevd` (6,04 s) passam 2,4 s; hipótese a medir: o OpenRC refaz o mapa de dependências a cada boot, porque `/run` começa vazio. `udev` até o fim do `udev-settle`: ~3 s. Nível `boot`: ~1 s. Nível `default` até o frontend: ~3 s (controle, mixer, `lume-persist`, `lume-jack`, `lume-logd`, `lume-audiotest`, `lume-hwsummary` e `lume-usb`, este o último, 0,03 s antes do frontend). Depois do frontend, `lume-playlists` roda por ~24 s junto com a abertura do launcher, com `networkmanager`, `bluetooth` e `lume-index` começando no mesmo segundo.
- [x] 4.2 Ordem por necessidade (D5, D7): resumo de hardware depois do frontend, rede USB sem segurá-lo, espera só dos nós do launcher e módulos sem uso no boot depois. Verificação: teste da ordem dos `depend()`, `test_selftest_device.sh`.
- [x] 4.4 Prova nos dois consoles: 5 boots; jogo aberto no primeiro segundo do launcher com som, controle e save; SSH pelo cabo com o launcher falhando 3 vezes. Verificação: tabela e log.
  - **Feito em 2026-12-24 (`design.md`, Resultados):** 5 boots por build nos dois; USB, listas; jogo aberto alguns segundos depois do launcher. Launcher falhando 3 vezes no R36S: o PC continua com SSH (`tests/device/frontend_fails.py`). **Falta:** o jogo no primeiro segundo, pela mão do usuário (com a 7.2).
  - **Fechada em 2026-12-24 com a 7.2,** pela palavra do usuário; o jogo aberto no primeiro segundo não foi medido à parte.

## 5. Launcher

- [x] 5.1 Medir o início do `lume-ui` por etapa (carga das bibliotecas, SDL e Mesa, fontes, biblioteca de jogos, texturas, barra do splash) nos dois consoles. Verificação: tabela no `design.md`.
- [x] 5.2 Encurtar as maiores etapas da 5.1: ler em paralelo com a abertura do vídeo o que não depende dele e deixar para depois do primeiro quadro o que ele não mostra. Verificação: testes do `lume-ui`; o primeiro quadro igual ao de hoje na captura.
- [x] 5.3 Prova nos dois consoles: 5 boots e a volta de um jogo ao launcher sem ficar mais lenta. Verificação: tabela.

- [x] 5.4 Clock máximo nas telas de carregamento (D12, pedido do usuário): `loading on|off` no `lume-power`, chamado pelo `lume-run` e pelo launcher, com teto de 30 s. Verificação: testes de cada parte; `tests/device/splash_time.py` nos dois consoles e o clock de volta ao `schedutil` depois.
- [x] 5.5 Fontes pequenas no launcher, nas telas de carregamento e no menu do jogo (D13). Verificação: desenho igual ao da fonte inteira; boot, abertura e volta medidos nos dois consoles.

## 6. Antes do kernel

Fora desta change desde 2026-12-24: P-154.

## 7. Fechamento

- [x] 7.1 (2026-12-24, build `20261224-115124`: GA36 7,58 s, R36S 9,79 s) Build completo dos dois consoles e comparação com a linha de base: 5 boots cada, etapa por etapa, com as metas da spec (GA36 8 s, R36S 10 s). Verificação: tabela final e evento de fim de boot.
- [x] 7.2 Prova do usuário (J3): ligar pelo botão, abrir um jogo logo, desligar e ligar de novo, com e sem o cabo. Verificação: nada falta no launcher nem no jogo.
  - **2026-12-24, o usuário:** "o fast-boot esta testado e rapido, podemos concluir ele?". Os logs dos boots recentes nos dois consoles (build `20261224-144223`) não têm falha e ficam nas metas: primeiro quadro em 7,52 s no GA36 e 9,77 s no R36S.
- [x] 7.3 (2026-12-24, na sessão principal; a P-58 vai para as concluídas ao arquivar) Documentação: `docs/LOGS.md`, `docs/BUILD.md`, os dois bring-ups e a P-58 em `docs/PENDENCIAS.md`. Verificação: revisão na sessão principal.
