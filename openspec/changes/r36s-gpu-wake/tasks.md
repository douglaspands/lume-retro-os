# Tasks

## Grafo de execução

Regras do projeto em `openspec/config.yaml`.

**Recursos exclusivos:** `CPU`, `R36S`, `USUARIO`, `MERGE`, divididos com as outras changes ativas do branch (`psp-n64-portmaster`, `launcher-adjustments`, `battery-tracking`, `lume-link`).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | R36S, USUARIO | PR | — | 1 |
| 1.2 | 1.1 | — | PR | — | 2 |
| 1.3 | 1.1 | — | PR | — | 2 |
| 2.1 | 1.2 | CPU | PR | — | 3 |
| 2.2 | 1.3, 2.1 | R36S, USUARIO | PR | — | 4 |
| 2.3 | 2.2 | R36S, USUARIO | PR | — | 4 |

Modelos: nenhum subagente; tudo na sessão principal.

```
1.1 --> 1.2 --> 2.1 --> 2.2 --> 2.3
  \---> 1.3 ------------/
```

**Janela de aparelho (onda 4):** o R36S no cabo, com o usuário por perto para religar se travar. Provas: 2.2, 2.3 e a 4.5 da `psp-n64-portmaster`, no mesmo build.

## 1. Causa e correção

- [x] 1.1 (2026-12-20: reproduzido em segundos, quatro vezes o mesmo aviso em configurações diferentes, com e sem overclock; contraprova com a GPU acordada, 2758 acordadas sem falha; tabela no `design.md`) Reproduzir o travamento do boot 38 e provar a causa. Verificação: um roteiro que trava e o mesmo roteiro sem a causa, que não trava.
- [ ] 1.2 Patch `0038` do `panfrost` (D1). Verificação: aplica na árvore fixada, compila sem aviso e os testes do kernel passam.
- [ ] 1.3 Roteiro do travamento em `tests/device/` (D2), só a pedido, com o uso documentado. Verificação: teste de unidade do que ele lê e decide, e uma rodada curta no aparelho.

## 2. Prova e entrega

- [ ] 2.1 Build do R36S com o patch, como experimento, com a correção da 4.5 da `psp-n64-portmaster`. Verificação: o build termina, e a lista de arquivos a enviar é a esperada.
- [ ] 2.2 Instalar com o usuário por perto e repetir o roteiro. Verificação: 5000 trocas com a GPU adormecida e nenhuma falta de confirmação, com 480 e com 520 MHz, e o consumo no menu igual ao de antes.
- [ ] 2.3 Abrir e fechar 50 vezes um jogo com overclock. Verificação: nenhum reinício, o menu aparece todas as vezes e o teto da GPU volta ao do menu. Depois, o build vira o padrão.
