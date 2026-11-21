# Proposal

## Why

O repositório usa o motor `ctx` (`policy.toml` + `scripts/guardrail.py`) e regras de governança voltadas ao Claude Code, mas no Antigravity o guardrail hoje falha silenciosamente aberto (`.agents/hooks.json` está num formato antigo não validado e `scripts/guardrail.py` não lê o payload `toolCall` do Antigravity), faltam regras críticas do projeto em `AGENTS.md`/`GEMINI.md` (que ainda entram duplicadas no contexto), faltam skills de operação (`.agents/skills/`) e o grafo de execução em `openspec/config.yaml` cita apenas nomes de modelos e ferramentas do Claude. Alinhar os dois harnesses sobre o mesmo `ctx` devolve segurança, autonomia e economia de tokens (RAG) ao Antigravity sem duplicar a fonte de verdade.

## What Changes

- **Hook e guardrail compatíveis com Antigravity:**
  - Atualizar `.agents/hooks.json` para o formato oficial do Antigravity (chave raiz nomeada, `PreToolUse` com `matcher` e comando relativo ao CWD `.agents/`).
  - Atualizar `scripts/guardrail.py` para detectar e extrair `payload["toolCall"]` (`name`, `args`) e `workspacePaths`, mapear `defer` para `"ask"` (respeitando cache *Always Allow*) e `ask` forte para `"force_ask"`, e citar `read_file`/`edit_file`/`write_file` no coaching de `[file_tools]`.
  - Adicionar suíte de testes unitários (`tests/unit/test_guardrail_antigravity.py`) cobrindo o schema do `.agents/hooks.json`, o parse de `toolCall`, as decisões e o coaching.
- **Política única em `policy.toml`:**
  - Incluir os diretórios de artefatos/brain do Antigravity em `paths.harness_allow` e as pastas de skills globais/builtin em `paths.readonly_system`.
- **Regras do projeto sincronizadas e sem duplicação de contexto:**
  - Trazer para `AGENTS.md` as 3 seções que só existem em `CLAUDE.md` (`.venv` com `uv sync --inexact`, temporários em `./cache/tmp/` e perguntar pelo emulador x86 quando o console não estiver no cabo) e mencionar `run_workflow` no grafo.
  - Transformar `GEMINI.md` em symlink para `AGENTS.md` para que o Antigravity deduplice pelo caminho resolvido (evitando injetar ~20 KB duplicados a cada sessão).
- **Skills em paridade (`.agents/skills/`):**
  - Expor `change-status` em `.agents/skills/` (symlink para `.claude/skills/change-status`) e criar `.agents/skills/ctx-avaliar/SKILL.md` (equivalente ao `.claude/commands/ctx-avaliar.md`).
- **Mapeamento de modelos e ferramentas em `openspec/config.yaml`:**
  - Manter compatibilidade com `opus`/`sonnet`/`haiku` nas changes ativas e documentar o mapeamento para o Antigravity (`pro`/`flash`/`flash_lite`, `invoke_subagent`, `run_workflow`).
- **Integração com o `ctx` (`docs/ctx/MELHORIAS.md` + protótipo no `.venv`):**
  - Registrar a melhoria **M-32** em `docs/ctx/MELHORIAS.md` (formato oficial do `.agents/hooks.json`, `toolCall` + `defer→ask` no guardrail e próximo passo para transcripts do Antigravity em `ctx recall`/`ctx metrics`).
  - Aplicar o protótipo mínimo em `.venv/lib/python3.14/site-packages/ctx/policy.py` para que `.venv/bin/ctx rule sync` preserve o formato válido do `.agents/hooks.json`.

## Capabilities

### New Capabilities
<!-- Nenhuma: mudança puramente de governança de harness e ferramental de desenvolvimento (`skip_specs: true` em `.openspec.yaml`). -->

### Modified Capabilities
<!-- Nenhuma: nenhuma especificação do Lume Retro OS muda de comportamento. -->

## Impact

- **Governança e hooks:** `.agents/hooks.json`, `scripts/guardrail.py`, `policy.toml`, `tests/unit/test_guardrail_antigravity.py`.
- **Instruções e skills:** `AGENTS.md`, `GEMINI.md` (symlink → `AGENTS.md`), `.agents/skills/change-status`, `.agents/skills/ctx-avaliar/SKILL.md`.
- **OpenSpec:** `openspec/config.yaml` (sem alterar os `tasks.md` das 5 changes já ativas na branch `feature/game-experience-tuning`).
- **Motor `ctx`:** `docs/ctx/MELHORIAS.md` (M-32) e protótipo local em `.venv/lib/python3.14/site-packages/ctx/policy.py` (fora do git).
- **Sem impacto na imagem dos consoles:** nenhuma alteração em `aports/`, `kernel/`, `initramfs/`, `rootfs/` ou `src/`.
