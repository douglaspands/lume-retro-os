# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `neogeo-pocket-core`, `tamagotchi-core`, `msx-core`,
`wonderswan-core`, `lume-link`, `release-pipeline`, `lume-tennis`, `lume-integration`,
`launcher-adjustments` e `battery-tracking`.
**Cuidado:** enquanto a 2.1 ou a 2.2 roda, nenhum `push` nem teste de outra change usa o mesmo console.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | — | — | AG | opus | 1 |
| 2.1 | 1.1 | R36S, USUARIO | PR | — | 2 |
| 2.2 | 1.1 | GA36, USUARIO | PR | — | 2 |
| 2.3 | 1.2, 2.1, 2.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 3 |
| 3.1 | 2.3 | — | AG | opus | 4 |
| 3.2 | 2.1 | — | AG | opus | 4 |
| 3.3 | 3.1, 3.2 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 5 |
| 4.1 | 3.3 | GA36, R36S, USUARIO | PR | — | 6 |
| 4.2 | 4.1 | — | PR | — | 7 |

Modelos aprovados pelo usuário em 2026-12-26: opus em 1.1, 1.2, 3.1 e 3.2.

```
1.1 (coletor) ─┬─> 2.1 (R36S) ─┬──────────────> 3.2 (recuperação) ─┐
               └─> 2.2 (GA36) ─┼─> 2.3 (builds) ─> 3.1 (correção) ─┴─> 3.3 ─> 4.1 ─> 4.2
1.2 (revisão) ─────────────────┘
```

Caminho crítico: 1.1 → 2.1 → 2.3 → 3.1 → 3.3 → 4.1 → 4.2.

Ondas:
- 1: 1.1 e 1.2 em paralelo.
- 2: 2.1 e 2.2, um console de cada vez na mão do usuário.
- 3: 2.3.
- 4: 3.1 e 3.2 em paralelo.
- 5 a 7: 3.3, 4.1 e 4.2, um de cada vez.

Janelas de aparelho:
- **Com o usuário:** 2.1 e 2.2 (trocar cabo e porta, uns 5 minutos por rodada) e 4.1 (tirar e ligar o cabo).
- **Sem o usuário, os dois consoles no cabo:** 2.3 e as partes paradas e de cópia da 4.1.

> 2026-12-27: a change `r36s-gpu-wake` foi removida a pedido do usuário; a investigação das quedas do R36S
> segue só aqui. O patch `0038` do kernel e o teste `tests/device/gpu_wake.py` ficam no projeto.

## 1. Preparação

- [x] 1.1 `tests/device/usb_watch.py` (D2): linha do tempo com o log do PC e o do console, coletor no console com registradores, interrupções, UDC, gadget e VBUS, e resumo por rodada (quedas, erros, tempo parado). Verificação: testes de unidade com logs gravados, sem dado pessoal, separam "o console travou" de "erro de sinal"; uma rodada de 1 minuto nos dois consoles termina com o resumo.
- [x] 1.2 Revisar o que mudou desde 20 de dezembro e chega ao USB (D4): `usb-gadget`, ordem dos serviços, `udev`, clock no carregamento, configuração e patches do kernel; e procurar no Linux estável correções do dwc2 e do musb posteriores à versão fixada (D6). Verificação: lista no design com cada mudança, o efeito possível no USB e o teste que a confirma ou descarta.

## 2. Causa

- [ ] 2.1 R36S (D3): repetir o travamento a partir da condição em que ocorreu e, com ele travado, testar religar o gadget e depois o driver. Verificação: o design diz a condição que trava, o estado do controlador na falha e o que o destrava; se não se repetir, diz quantas rodadas de cada condição foram feitas.
- [ ] 2.2 GA36 (D3): cruzar cabos e portas (direta e hub), parado e com cópia. Verificação: tabela no design com quedas e erros por combinação, e a conclusão: cabo, porta, hub ou console.
- [ ] 2.3 Comparar builds `--experiment` para as suspeitas da 1.2, só para a falha que se repetiu. Verificação: a mudança culpada é apontada com a falha presente num build e ausente no outro, no mesmo número de rodadas; ou a `fast-boot` é descartada com essa mesma prova; ou a tarefa registra que não se aplica porque nada se repetiu.

## 3. Correção

- [ ] 3.1 Corrigir a causa apontada (D6): patch numerado do kernel ou mudança no `lume-usb`. Verificação: o teste que repetia a falha passa no mesmo número de rodadas; se a causa for só cabo, porta ou hub, a tarefa fecha com essa evidência e sem código.
- [ ] 3.2 Recuperação do USB travado e registro das falhas no `usb-gadget` (D5). Verificação: testes de unidade cobrem o travamento, o limite de tentativas e cada condição em que não pode agir (rede no ar, partida, procura, papel host, dormindo); os testes da `lume-link` continuam passando, e uma volta parada do laço não cria processo.
- [ ] 3.3 Merge e build dos dois consoles. Verificação: testes de unidade passam e as imagens ficam em `out/images/`.

## 4. Prova

- [ ] 4.1 Provar a spec nos dois consoles: 10 minutos parado, 500 MB em cada sentido, 10 trocas de cabo, travamento provocado e uma ligação entre os dois consoles pelo cabo. Verificação: todos os cenários da spec aprovados, com o resumo do `usb_watch.py` no design.
- [ ] 4.2 Documentar o diagnóstico em `docs/USB.md` (cabo, porta ou console) e ligar a página ao bring-up dos dois consoles. Verificação: os comandos da página rodam como escritos.
