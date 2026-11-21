# Design

## Context

Veja `proposal.md` para motivação e escopo. O repositório usa `agent-harness-hub` (`ctx` 0.5.0) instalado no `.venv` com `policy.toml` como fonte única de governança, `scripts/guardrail.py` como hook `PreToolUse` multi-harness e `docs/ctx/MELHORIAS.md` como registro de protótipos locais que depois sobem para o upstream (`agent-harness-hub`).

Hoje há 5 pontos de assimetria entre Claude Code e Antigravity:
1. `.agents/hooks.json` usa o stub antigo (`{"hooks": {"PreToolUse": [{"command": ...}]}}`) gerado pelo `ctx` 0.5.0 antes da documentação oficial de hooks do Antigravity.
2. `scripts/guardrail.py` não extrai `payload["toolCall"]` (`name`, `args`), não lê `workspacePaths`, mapeia `defer` para `force_ask` (ignorando *Always Allow*) e usa mensagens genéricas em `DEFAULT_FILE_TOOL_MESSAGES["antigravity"]`.
3. `policy.toml` só libera caminhos de trabalho do Claude em `paths.harness_allow`.
4. `AGENTS.md` e `GEMINI.md` não trazem 3 seções de regra do projeto presentes em `CLAUDE.md`, e o Antigravity carrega ambos os arquivos (~20 KB duplicados no contexto).
5. `.claude/skills/change-status/` e `.claude/commands/ctx-avaliar.md` não estão expostos em `.agents/skills/`, e `openspec/config.yaml` cita apenas nomes de modelos/ferramentas do Claude.

## Goals / Non-Goals

**Goals:**
- Garantir que o Antigravity execute sob as mesmas regras de segurança, autonomia e coaching do Claude Code via `policy.toml` + `scripts/guardrail.py`.
- Preservar o `ctx` como fonte única (`ctx rule sync` sem regredir `.agents/hooks.json`).
- Eliminar a injeção duplicada de `AGENTS.md` + `GEMINI.md` no Antigravity.
- Manter 100% de compatibilidade com o Claude Code e com os `tasks.md` das 5 changes já ativas na branch `feature/game-experience-tuning`.

**Non-Goals:**
- Implementar parser de transcripts do Antigravity para `ctx recall` e `ctx metrics` nesta change (fica registrado como próximo passo no M-32 de `docs/ctx/MELHORIAS.md`).
- Reescrever os `tasks.md` das changes ativas para trocar nomes de modelos.
- Publicar nova versão do `agent-harness-hub` no repositório upstream (só protótipo local no `.venv` + registro em `docs/ctx/MELHORIAS.md`).

## Decisions

### D1. Formato oficial do `.agents/hooks.json`
Adotar o contrato oficial de hooks do Antigravity (chave raiz com nome do hook, `PreToolUse` agrupado com `matcher` e `hooks`):

```json
{
  "ctx-guardrail": {
    "PreToolUse": [
      {
        "matcher": "*",
        "hooks": [
          {
            "type": "command",
            "command": "../scripts/venv-python ../scripts/guardrail.py",
            "timeout": 10
          }
        ]
      }
    ]
  }
}
```

- **Por quê `../scripts/...`:** no Antigravity, o CWD do processo do hook é o diretório que contém `hooks.json` (`.agents/`).
- **Por quê `matcher: "*"`:** cobre `run_command`, `read_file`, `edit_file`, `write_file` e demais ferramentas com a mesma matriz de `scripts/guardrail.py` usada no Claude Code (`"matcher": ""`).
- **Alternativa descartada:** caminhos absolutos fixos quebrariam em worktrees (`out/worktrees/<nó>`) ou clones em outro diretório.

### D2. Parse de `toolCall` e mapeamento `defer` → `"ask"` em `scripts/guardrail.py`
- `detect_harness()`: reconhecer explicitamente Antigravity quando `"toolCall" in payload` ou `"hookEventName" in payload` (além do fallback existente).
- `extract_request()`: quando `isinstance(payload.get("toolCall"), dict)`, extrair `tool_name = toolCall.get("name")` e `tool_args = toolCall.get("args")` antes de olhar chaves de raiz. Os campos já reconhecidos (`CommandLine`, `Path`) casam direto com `run_command`, `read_file`, `edit_file` e `write_file`.
- `main()`: usar `workspacePaths[0]` como fallback de `cwd` quando `cwd` não vier preenchido.
- `format_response()` para `antigravity`:
  - `"allow"` → `"allow"`
  - `"deny"` → `"deny"`
  - `"defer"` (baixo risco fora da whitelist) → `"ask"` (respeita cache *Always Allow*, equivalente ao `defer` do Claude Code)
  - `"ask"` (ask forte: `sudo`, `git push`, `rm` fora de `cache/`, `~/data`, arquivos protegidos) → `"force_ask"` (sempre pergunta, ignorando cache)
- `DEFAULT_FILE_TOOL_MESSAGES["antigravity"]`: nomear `read_file`, `edit_file` e `write_file` explicitamente.
- **Alternativa descartada:** manter `defer` como `force_ask` obrigaria o usuário a confirmar repetidamente comandos seguros fora da whitelist em toda chamada.

### D3. Caminhos do Antigravity em `policy.toml`
- `paths.harness_allow`: acrescentar `~/.gemini/antigravity-cli/brain/**`, `~/.gemini/antigravity/brain/**` e `~/.gemini/antigravity-ide/brain/**` para que artefatos, scratch e logs de sessão do harness não disparem confirmação de escrita fora do workspace.
- `paths.readonly_system`: acrescentar `~/.gemini/config/skills/**`, `~/.gemini/antigravity-cli/builtin/**` e `~/.gemini/skills/**` para leitura de skills globais e embutidas sem `defer`.

### D4. Unificação `GEMINI.md` → `AGENTS.md` via symlink
- Sincronizar em `AGENTS.md` todas as seções de regra do projeto que existem em `CLAUDE.md`:
  - `Ambiente Python: o .venv do repositório, gerido pelo uv` (`uv sync --inexact`);
  - `Arquivos temporários: só dentro do repositório` (`./cache/tmp/`, distinguindo artefatos do harness);
  - `Teste sem o console: perguntar pelo emulador x86`;
  - menção a `run_workflow` junto a subagentes no `Planejamento e execução em grafo`.
- Substituir `GEMINI.md` por um symlink relativo para `AGENTS.md` (`GEMINI.md -> AGENTS.md`).
- **Por quê:** o Antigravity carrega tanto `AGENTS.md` quanto `GEMINI.md`, mas deduplica por caminho resolvido (`rules.md`). O symlink mantém compatibilidade com Gemini CLI e com `ctx rule sync` (que escreve seguindo o symlink) e elimina ~20 KB (~5 mil tokens) duplicados em toda sessão do Antigravity.
- **Trade-off:** em `ctx rule sync`, o loop grava `AGENTS.md` e depois `GEMINI.md`; como ambos apontam para o mesmo arquivo, o bloco autogerado final fica com a variante `antigravity` (que cita `read_file`/`edit_file`/`write_file`). O `CLAUDE.md` continua independente para o Claude Code.

### D5. Paridade de skills em `.agents/skills/`
- `.agents/skills/change-status` como symlink relativo para `../../.claude/skills/change-status` (mesmo padrão dos `openspec-*`, zero divergência entre `SKILL.md` e `status.py`).
- `.agents/skills/ctx-avaliar/SKILL.md` com frontmatter YAML (`name: ctx-avaliar`, `description`) e as instruções de `.claude/commands/ctx-avaliar.md`, tornando `/ctx-avaliar` invocável no Antigravity.

### D6. Mapeamento de modelos e ferramentas em `openspec/config.yaml`
- Manter `opus`/`sonnet`/`haiku` válidos nos `tasks.md` das changes ativas.
- Adicionar na regra `rules.tasks` e em `operations.apply.guidance` a equivalência explícita para o Antigravity:
  - `opus` ↔ `neon` (mais capaz; parâmetro `pro` ou `inherit` no `invoke_subagent`)
  - `sonnet` ↔ `hydrogen` (intermediário; parâmetro `flash` ou `inherit` no `invoke_subagent`)
  - `haiku` ↔ `flash_lite` (mais leve)
  - ferramenta `Agent` ↔ `invoke_subagent`; ferramenta `Workflow` ↔ `run_workflow`.

### D7. Protótipo no `ctx` instalado e registro M-32
- Atualizar `.venv/lib/python3.14/site-packages/ctx/policy.py` (bloco de geração e checagem de `.agents/hooks.json` e `FILE_TOOLS_TEXT["antigravity"]`) para que `.venv/bin/ctx rule sync` e `.venv/bin/ctx doctor` não revertam `.agents/hooks.json` para o formato antigo.
- Registrar tudo como **M-32** em `docs/ctx/MELHORIAS.md` (incluindo o próximo passo de parser de transcripts do Antigravity para `ctx recall` e `ctx metrics`).

## Risks / Trade-offs

- **[Reinstalação do `ctx` no `.venv` perde o protótipo de `ctx/policy.py`]** → Mitigação: o teste `tests/unit/test_guardrail_antigravity.py` valida o formato real de `.agents/hooks.json` no repositório; se um `ctx rule sync` após reinstalação regredir o arquivo, a suíte de unidade falha imediatamente e o M-32 em `docs/ctx/MELHORIAS.md` documenta o patch exato até subir para o `agent-harness-hub`.
- **[Symlink `GEMINI.md -> AGENTS.md` em `ctx rule sync`]** → Mitigação: validar com execução real de `.venv/bin/ctx rule sync` na tarefa de verificação, conferindo que o symlink é preservado (`os.path.islink`) e que as seções de regra fora do bloco `AUTOGENERATED_BY_CTX` continuam intactas.
- **[Hook do Antigravity passando a bloquear comandos que antes passavam em fail-open]** → Mitigação: validar em teste unitário todos os comandos corriqueiros (`ctx status`, `ctx search`, `pytest`, `git status`, `read_file`/`edit_file` no workspace e em `~/.gemini/antigravity-cli/brain/**`) antes de encerrar a change.
