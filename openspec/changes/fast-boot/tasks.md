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
| 1.4 | 1.3 | CPU, GA36, R36S, USUARIO | PR | — | 3 |
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | 2.1 | — | AG | opus | 2 |
| 2.3 | 2.1 | — | AG | opus | 2 |
| 2.5 | 2.1, 2.3, 4.1 | — | AG | opus | 4 |
| 2.4 | 1.3, 2.1, 2.2, 2.3 | CPU, GA36, R36S, USUARIO, MERGE | PR | — | 4 |
| 3.1 | 1.4 | — | AG | opus | 4 |
| 3.2 | 1.4 | — | AG | opus | 4 |
| 3.4 | 1.4 | — | AG | opus | 4 |
| 3.3 | 2.4, 2.5, 3.1, 3.2, 3.4 | CPU, GA36, R36S, USUARIO, MERGE | PR | — | 5 |
| 4.1 | 1.3 | GA36, R36S | PR | — | 3 |
| 4.2 | 4.1 | — | AG | opus | 4 |
| 4.3 | 4.1 | — | AG | opus | 4 |
| 4.4 | 2.4, 4.2, 4.3 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.1 | 1.3 | GA36, R36S | PR | — | 3 |
| 5.2 | 5.1 | — | AG | opus | 4 |
| 5.3 | 4.4, 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.4 | 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 5.5 | 5.2 | CPU, GA36, R36S, MERGE | PR | — | 5 |
| 6.1 | 1.3 | GA36, R36S | PR | — | 4 |
| 7.1 | 3.3, 4.4, 5.3, 6.1 | CPU, GA36, R36S | PR | — | 6 |
| 7.2 | 7.1 | GA36, R36S, USUARIO | PR | — | 6 |
| 7.3 | 7.1 | — | AG | sonnet | 6 |

**Modelos aprovados pelo usuário em 2026-12-23**, junto com a meta de 8 s e as três mudanças de comportamento (serial só com avisos e erros, resumo de hardware depois do launcher, rede USB sem segurar o launcher). opus: 1.1, 2.1, 2.2, 2.3, 3.1, 3.2, 4.2, 4.3, 5.2. sonnet: 1.2, 7.3. Núcleos (D11): opus em 2.5 e 3.4, aprovados pelo usuário em 2026-12-23, com a onda 2 em três subagentes ao mesmo tempo.

**Trilhas e caminho crítico (`*`):**

```
medida     1.1* -> 1.2* -> 1.3* -> 1.4* -> 3.1/3.2* -> 3.3* -> 7.1* -> 7.2*
initramfs  2.1 -> 2.2, 2.3 -> 2.4 -> 3.3, 4.4
serviços   1.3 -> 4.1 -> 4.2, 4.3 -> 4.4 -> 5.3
launcher   1.3 -> 5.1 -> 5.2 -> 5.3 -> 7.1
bootloader 1.3 -> 6.1 -> 7.1
```

**Ondas:** 1 = 1.1, 2.1. 2 = 1.2, 2.2, 2.3. 3 = 1.3, 1.4, 4.1, 5.1 (fila nos aparelhos). 4 = 2.4 e 6.1 nos aparelhos, com 2.5, 3.1, 3.2, 3.4, 4.2, 4.3 e 5.2 em paralelo. 5 = 3.3, 4.4, 5.3 (fila). 6 = 7.1, 7.2, 7.3.

**Janelas de aparelho:**
- **J1** (1.3, 1.4, 4.1, 5.1): os dois consoles no cabo; você liga cada um pelo botão 3 vezes e filma.
- **J2** (2.4, 3.3): kernel e initramfs novos, um console por vez, com você por perto e o leitor de cartão à mão para o caso de um não subir.
- **J3** (7.2): uso normal nos dois.

## 1. Medir

- [x] 1.1 Marcas de etapa e evento de fim de boot (D1): congelar o formato das linhas (initramfs, raiz, `ROMS`, serviços, frontend, primeiro quadro), a do `lume-ui` depois do primeiro quadro e o evento do `bootlog`, mantendo o texto `frontend in <s>s from kernel`; "sem primeiro quadro" quando o launcher não desenha. Verificação: testes de unidade do formato, do `bootlog` e dos leitores (`push`, `dev`, `integration_check.py`).
- [x] 1.2 `tests/device/boot_timing.py`: reinicia o console N vezes, lê as etapas e escreve a tabela (mediana, menor e maior) e a comparação entre dois builds. Verificação: testes de unidade com logs de exemplo.
- [ ] 1.3 Linha de base nos dois consoles (J1): build só com a 1.1, 5 boots cada; o tempo antes do kernel pelo contador de 24 MHz, conferido com o vídeo (D9). Verificação: tabela no `design.md`.
- [ ] 1.4 Uma medição do kernel com `initcall_debug` em cada console (build `--experiment`) e a lista dos drivers mais lentos; refazer a conta da meta de 8 s. Verificação: lista no `design.md`; se a meta não couber, decisão do usuário.

## 2. Initramfs

- [x] 2.1 Lista dos sistemas gerada no build e lida pelo `init` sem `jq` (D2); com o arquivo ausente, as pastas básicas são criadas e o log registra. Verificação: teste que compara a lista com o `systems.json` e os testes do `init`.
- [x] 2.2 Semente do gerador com o `seedrng` (D3): o busybox do initramfs não tem o applet, mas a raiz do sistema tem o do OpenRC (`/usr/libexec/rc/sbin/seedrng`, visto em 2026-12-23): chamá-lo de lá e conferir se credita a semente num exFAT (mesclado em 2026-12-23; conferido nos dois consoles em 2026-12-24: `random seed: 256 bits credited, new one saved`, gravada no exFAT). Verificação: testes com pasta ausente, somente leitura e semente truncada.
- [ ] 2.3 Serial quieta (D4): `loglevel` nos dois `kernel.config`, o arquivo `verbose` da `BOOT` no `init` e no `rc-tee`, e as listas de pacotes dos slots sem um `awk` por linha. Verificação: testes do `init` e do `rc-tee` nos dois modos; erro de montagem na tela e na serial.
- [ ] 2.4 Build e prova nos dois consoles (J2), um passo por vez para confirmar a causa da parada: primeiro só a 2.1, depois as outras. Verificação: a parada antes da `ROMS` some do log; 5 boots por passo; log do cartão completo; modo `verbose`.

- [ ] 2.5 Initramfs em mais de um núcleo (D11): raiz e `ROMS` ao mesmo tempo depois da escolha do DTB, e a leitura antecipada das bibliotecas do launcher num processo de fundo que não segura nada e morre se sobrar. Verificação: testes do `init` com uma das duas partes falhando ou demorando; a prova entra na 3.3.

## 3. Kernel

- [ ] 3.1 R36S: cortar plataformas e drivers sem uso (D8), com a lista do que fica tirada do DTS do console, dos DTBs importados e dos dongles USB. Verificação: teste que falha se um driver citado por um DTB da imagem não está no kernel; tamanho do `Image` antes e depois.
- [ ] 3.2 GA36: cortar o que não tem uso e deixar o início do painel e os drivers lentos da 1.4 sem segurar os outros. Verificação: o mesmo teste e a lista da 1.4.
- [ ] 3.4 Kernel em mais de um núcleo (D11): descompressor do squashfs por núcleo e os drivers lentos da 1.4 em paralelo, um de cada vez para medir. Verificação: teste das opções no build; RAM livre no launcher e num jogo antes e depois; numeração do cartão, do som e dos controles igual em todos os boots.
- [ ] 3.3 Prova dos dois kernels (J2), um console por vez, build `--experiment`: tela, som, controle, cartão, USB, Wi-Fi e Bluetooth por dongle, suspensão. Verificação: 5 boots; sem erro novo no log; só então vira o `latest`.

## 4. Serviços

- [ ] 4.1 Medir do `switch_root` ao frontend (GA36 5,97 s, R36S 9,58 s): o uso de cada núcleo por etapa (D11), o tempo de cada serviço, do `udev-settle` e do trecho até o `udevd` começar, e quais nós o launcher usa. Verificação: tabela no `design.md` com o que cada serviço custa.
  - **Falta:** o uso de cada núcleo por etapa e o custo de cada serviço numa tabela; as 4.2 e 4.3 saíram da leitura abaixo.
  - **Primeira leitura no R36S (2026-12-23, boot 83, build `20261223-231621`; `dmesg` e a hora dos arquivos do OpenRC, resolução de 1 s nos serviços):** do início dos serviços (3,62 s) ao `udevd` (6,04 s) passam 2,4 s; hipótese a medir: o OpenRC refaz o mapa de dependências a cada boot, porque `/run` começa vazio. `udev` até o fim do `udev-settle`: ~3 s. Nível `boot`: ~1 s. Nível `default` até o frontend: ~3 s (controle, mixer, `lume-persist`, `lume-jack`, `lume-logd`, `lume-audiotest`, `lume-hwsummary` e `lume-usb`, este o último, 0,03 s antes do frontend). Depois do frontend, `lume-playlists` roda por ~24 s junto com a abertura do launcher, com `networkmanager`, `bluetooth` e `lume-index` começando no mesmo segundo.
- [x] 4.2 Ordem por necessidade (D5, D7): resumo de hardware depois do frontend, rede USB sem segurá-lo, espera só dos nós do launcher e módulos sem uso no boot depois. Verificação: teste da ordem dos `depend()`, `test_selftest_device.sh`.
- [ ] 4.3 Encurtar os scripts que ficam antes do launcher (menos processos por serviço) e a espera com prazo do `lume-run` pelos serviços do jogo (D6). Verificação: testes de cada script; teste do `lume-run` com um serviço atrasado e com um que não sobe.
- [ ] 4.4 Prova nos dois consoles: 5 boots; jogo aberto no primeiro segundo do launcher com som, controle e save; SSH pelo cabo com o launcher falhando 3 vezes. Verificação: tabela e log.
  - **Feito em 2026-12-24 (`design.md`, Resultados):** 5 boots por build nos dois; USB, listas; jogo aberto alguns segundos depois do launcher. **Falta:** o jogo no primeiro segundo (pela mão do usuário) e o launcher falhando 3 vezes.

## 5. Launcher

- [x] 5.1 Medir o início do `lume-ui` por etapa (carga das bibliotecas, SDL e Mesa, fontes, biblioteca de jogos, texturas, barra do splash) nos dois consoles. Verificação: tabela no `design.md`.
- [x] 5.2 Encurtar as maiores etapas da 5.1: ler em paralelo com a abertura do vídeo o que não depende dele e deixar para depois do primeiro quadro o que ele não mostra. Verificação: testes do `lume-ui`; o primeiro quadro igual ao de hoje na captura.
- [x] 5.3 Prova nos dois consoles: 5 boots e a volta de um jogo ao launcher sem ficar mais lenta. Verificação: tabela.

- [x] 5.4 Clock máximo nas telas de carregamento (D12, pedido do usuário): `loading on|off` no `lume-power`, chamado pelo `lume-run` e pelo launcher, com teto de 30 s. Verificação: testes de cada parte; `tests/device/splash_time.py` nos dois consoles e o clock de volta ao `schedutil` depois.
- [x] 5.5 Fontes pequenas no launcher, nas telas de carregamento e no menu do jogo (D13). Verificação: desenho igual ao da fonte inteira; boot, abertura e volta medidos nos dois consoles.

## 6. Antes do kernel

- [ ] 6.1 Com o tempo da 1.3, estudar o que o bootloader de fábrica faz (esperas, leitura do kernel) e o que muda sem trocá-lo. Verificação: relatório curto com o ganho de cada opção; o que exigir outro bootloader vai para as pendências P-19, P-34 e P-43.

## 7. Fechamento

- [ ] 7.1 Build completo dos dois consoles e comparação com a linha de base: 5 boots cada, etapa por etapa, com a meta de 8 s. Verificação: tabela final e evento de fim de boot; se faltar, os próximos passos com o ganho estimado para o usuário decidir.
- [ ] 7.2 Prova do usuário (J3): ligar pelo botão, abrir um jogo logo, desligar e ligar de novo, com e sem o cabo. Verificação: nada falta no launcher nem no jogo.
- [ ] 7.3 Documentação: `docs/LOGS.md`, `docs/BUILD.md`, os dois bring-ups e a P-58 em `docs/PENDENCIAS.md`. Verificação: revisão na sessão principal.
