# Tasks

## Grafo de execução

### 1. Recursos exclusivos

- `MERGE`: um merge por vez na branch `feature/game-experience-tuning` (seguido da suíte de unidade).
- Nenhum nó usa `CPU`, `ARCH:<arch>`, `GA36`, `R36S`, `USUARIO` ou `TREE`.
- Outras changes ativas na mesma branch (`feature/game-experience-tuning`), que dividem os recursos exclusivos do repositório: `game-experience-tuning`, `r36s-usb-proof`, `hide-clock`, `lume-shaders`, `launcher-adjustments`.

### 2. Tabela de nós

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | MERGE (no merge) | AG | opus | 1 |
| 1.2 | — | MERGE (no merge) | AG | sonnet | 1 |
| 2.1 | — | MERGE (no merge) | AG | sonnet | 1 |
| 2.2 | — | MERGE (no merge) | AG | sonnet | 1 |
| 2.3 | — | MERGE (no merge) | AG | sonnet | 1 |
| 3.1 | 1.1, 1.2 | — | PR | — | 2 |
| 3.2 | 1.1, 1.2, 2.1, 2.2, 2.3, 3.1 | — | PR | — | 3 |

Modelos: aprovados pelo usuário em 2026-11-21 (Antigravity: `opus` ↔ `neon` / `pro`, `sonnet` ↔ `hydrogen` / `flash`; Onda 1 executada direto na sessão principal `PR`)

### 3. Trilhas e caminho crítico

```text
Onda 1 (AG em paralelo)           Onda 2 (PR)         Onda 3 (PR)
-----------------------           -----------         -----------
[1.1 guardrail + hooks] ----+---> [3.1 ctx .venv + M-32] ---+
                            |                               |
[1.2 policy.toml paths] ----+                               +---> [3.2 sync + doctor + pytest]
                                                            |
[2.1 AGENTS/GEMINI.md ] ------------------------------------+
[2.2 .agents/skills   ] ------------------------------------+
[2.3 openspec/config  ] ------------------------------------+

Caminho critico: 1.1 --> 3.1 --> 3.2
```

### 4. Ondas

- **Onda 1:** `1.1`, `1.2`, `2.1`, `2.2`, `2.3` (sem arquivos em comum; podem rodar em paralelo em `out/worktrees/<nó>` mediante pedido do usuário e aprovação dos modelos).
- **Onda 2:** `3.1` (na sessão principal `PR`, porque altera `.venv/lib/python3.14/site-packages/ctx/policy.py` fora do git e registra M-32 em `docs/ctx/MELHORIAS.md`).
- **Onda 3:** `3.2` (na sessão principal `PR`: validação integrada com `ctx rule sync`, `ctx doctor` e `pytest tests/unit/`).

### 5. Janelas de aparelho

Nenhuma — esta change altera apenas governança de harness e ferramental no PC, sem impacto em imagem, build de console ou hardware.

---

## 1. Guardrail e política para o Antigravity

- [x] 1.1 Atualizar `.agents/hooks.json` para o formato oficial do Antigravity (D1: chave `"ctx-guardrail"`, `PreToolUse` com `matcher: "*"`, comando `"../scripts/venv-python ../scripts/guardrail.py"`, `timeout: 10`) e atualizar `scripts/guardrail.py` (D2: detectar Antigravity por `toolCall`/`hookEventName`, extrair `toolCall.name`/`toolCall.args`, usar `workspacePaths[0]` como fallback de `cwd`, mapear `defer` → `"ask"` e `ask` forte → `"force_ask"`, e citar `read_file`/`edit_file`/`write_file` em `DEFAULT_FILE_TOOL_MESSAGES["antigravity"]`); criar `tests/unit/test_guardrail_antigravity.py` cobrindo schema do `.agents/hooks.json`, parse de `toolCall`, decisões `allow`/`ask`/`force_ask`/`deny` e coaching `file_tools`. Verificação: `.venv/bin/pytest tests/unit/test_guardrail_antigravity.py tests/unit/test_guardrail_readonly_paths.py tests/unit/test_guardrail_rm_scratch.py tests/unit/test_guardrail_timeout.py` passa sem falhas.
- [x] 1.2 Adicionar em `policy.toml` (D3) os caminhos de trabalho do Antigravity em `paths.harness_allow` (`~/.gemini/antigravity-cli/brain/**`, `~/.gemini/antigravity/brain/**`, `~/.gemini/antigravity-ide/brain/**`) e as pastas de skills globais/builtin em `paths.readonly_system` (`~/.gemini/config/skills/**`, `~/.gemini/antigravity-cli/builtin/**`, `~/.gemini/skills/**`), cobrindo leitura e escrita nesses caminhos em `tests/unit/test_guardrail_readonly_paths.py`. Verificação: `.venv/bin/pytest tests/unit/test_guardrail_readonly_paths.py` passa confirmando `allow` em `brain/**` (leitura e escrita) e em `skills/**` (leitura) e `ask` em escrita fora de `brain/**`.

## 2. Regras, skills e configuração do OpenSpec

- [x] 2.1 Sincronizar em `AGENTS.md` (D4) as regras de projeto presentes em `CLAUDE.md` que faltam (`.venv` com `uv sync --inexact`, temporários em `./cache/tmp/` distinguindo artefatos do harness, perguntar pelo emulador x86 quando o console não estiver no cabo, e menção a `run_workflow` no grafo) e substituir `GEMINI.md` por um symlink relativo para `AGENTS.md`. Verificação: `GEMINI.md` aponta para `AGENTS.md` (`test -L GEMINI.md`) e todas as seções de regra de projeto de `CLAUDE.md` existem em `AGENTS.md`.
- [x] 2.2 Expor em `.agents/skills/` (D5) o symlink relativo `change-status -> ../../.claude/skills/change-status` e criar `.agents/skills/ctx-avaliar/SKILL.md` com frontmatter YAML (`name: ctx-avaliar`, `description`) espelhando `.claude/commands/ctx-avaliar.md`. Verificação: `.agents/skills/change-status/SKILL.md` e `.agents/skills/change-status/status.py` resolvem para os arquivos em `.claude/skills/change-status/`, e `.agents/skills/ctx-avaliar/SKILL.md` tem frontmatter válido.
- [x] 2.3 Atualizar `openspec/config.yaml` (D6) em `rules.tasks` e `operations.apply.guidance` para manter compatibilidade com `opus`/`sonnet`/`haiku` nas changes ativas e documentar o mapeamento equivalente do Antigravity (`opus` ↔ `neon` / `pro`, `sonnet` ↔ `hydrogen` / `flash` ou `inherit`, `haiku` ↔ `flash_lite`; `Agent` ↔ `invoke_subagent`; `Workflow` ↔ `run_workflow`). Verificação: `openspec list --json` e `openspec status --change "antigravity-parity" --json` validam o `config.yaml` sem erros.

## 3. Integração com o `ctx` e verificação final

- [x] 3.1 Aplicar o protótipo em `.venv/lib/python3.14/site-packages/ctx/policy.py` (D7) para que `ctx rule sync` gere `.agents/hooks.json` no formato oficial (D1), `ctx doctor` valide o novo formato e `FILE_TOOLS_TEXT["antigravity"]` cite `read_file`/`edit_file`/`write_file`; registrar a melhoria **M-32** em `docs/ctx/MELHORIAS.md` (incluindo o próximo passo de parser de transcripts do Antigravity em `ctx recall`/`ctx metrics`). Verificação: `docs/ctx/MELHORIAS.md` contém a seção `### M-32.` e `.venv/bin/ctx doctor` passa na checagem do hook do Antigravity.
- [x] 3.2 Rodar a verificação integrada completa após os merges: executar `.venv/bin/ctx rule sync`, conferir que `GEMINI.md` continua symlink para `AGENTS.md`, que `.agents/hooks.json` permanece no formato oficial e que as regras manuais em `AGENTS.md` foram preservadas; rodar `.venv/bin/ctx doctor` e a suíte de unidade completa (`.venv/bin/pytest tests/unit/`). Verificação: `ctx rule sync`, `ctx doctor` e `pytest tests/unit/` passam com exit code 0 e `git diff` não mostra regressão em `.agents/hooks.json` nem em `GEMINI.md`. (Concluído em 2026-11-21: `ctx rule sync`, `ctx index` e `ctx doctor` exit 0; `GEMINI.md`, `.agents/hooks.json` e `AGENTS.md` sem regressão; `pytest tests/unit/`: 1886 passed, 1 skipped, todos os 18 testes de guardrail passaram; 5 falhas alheias à change — 2 de sandbox em `test_console_boot.py` e `test_manifests.py`, 3 pré-existentes na branch em `test_lume_fragments.py`, `test_lume_names.py` e `test_manifest_parity.py`.)
