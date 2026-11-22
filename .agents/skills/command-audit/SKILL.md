---
name: command-audit
description: Audita comandos de terminal executados (ou propostos) contra o policy.toml e scripts/guardrail.py do repositório, classificando cada um (allow, defer, ask, deny) e avaliando quais podem virar comandos livres de permissão ([commands].allow) ou receitas com segurança. Use sempre que o usuário pedir para revisar permissões de comandos, analisar comandos que pediram aprovação, otimizar a lista allow do policy.toml, validar se um comando pode ficar livre de permissão, ou invocar /command-audit.
---

# Auditoria de Comandos e Permissões (`command-audit`)

Skill compartilhada entre **Claude Code** e **Antigravity (AGY)** para validar comandos executados contra a política ativa (`policy.toml` + `scripts/guardrail.py`) e decidir, com critério técnico, quais podem virar comandos livres de permissão (`[commands].allow`) ou receitas (`[recipes.*]`).

## Fluxo de execução

### 1. Coletar e validar os comandos

Execute o script de apoio da própria skill usando o Python do `.venv` do repositório (nunca o `python` global):

- **Auditoria automática das sessões recentes** (transcripts do AGY e do Claude Code deste workspace nos últimos 7 dias + bloqueios em `.ctx/events.jsonl`):
  ```bash
  .venv/bin/python .agents/skills/command-audit/scripts/audit_commands.py --days 7
  ```
- **Auditoria de um transcript específico** (ex.: a conversa atual):
  ```bash
  .venv/bin/python .agents/skills/command-audit/scripts/audit_commands.py --transcript <caminho/para/transcript.jsonl>
  ```
- **Validação de comandos avulsos** informados pelo usuário:
  ```bash
  .venv/bin/python .agents/skills/command-audit/scripts/audit_commands.py --cmd "<comando 1>" --cmd "<comando 2>"
  ```

O script avalia cada comando no motor real `scripts/guardrail.py` (`evaluate_shell_command`), agrupa por prefixo sugerido e **simula em memória** o efeito de adicionar o prefixo em `[commands].allow` (confirmando se o comando realmente passaria para `allow` ou se outra regra — `ask`, `wrappers`, `file_tools`, `chaining`, `toolchain` — continuaria exigindo confirmação ou bloqueando).

### 2. Avaliar risco de cada candidato (critérios obrigatórios)

Classifique cada comando que hoje cai em `defer` ou `ask` em uma das 4 categorias abaixo:

| Veredito | Quando usar | Exemplos típicos |
|---|---|---|
| **Liberar (`allow`)** | Somente leitura ou teste determinístico dentro do workspace, sem efeito colateral destrutivo, sem execução arbitrária remota, sem escalada de privilégio, com prefixo específico (não genérico demais). | `cargo test`, `openspec status`, `openspec list`, `openspec instructions`, `.venv/bin/pytest`, `git worktree list` |
| **Restringir / Receita** | Tem efeito colateral controlado (escreve no workspace/build, mexe em hardware/rede ou tem subcomandos perigosos se liberado de forma ampla). Preferir prefixo mais estreito ou receita em `[recipes.*]`. | `.venv/bin/lume build`, `.venv/bin/lume push`, `git worktree add` |
| **Manter com confirmação (`ask`)** | Operação sensível ou reversão difícil: escrita fora do workspace, rede/SSH arbitrário, alteração de sistema/serviços, pacotes no host, `git push`/`reset`/`checkout`, remoção fora de `./cache/`. | `ssh`, `.venv/bin/lume dev sh`, `git push`, `rm`, `sudo`, `systemctl restart`, `dnf install` |
| **Nunca liberar (`deny`)** | Bloqueado por segurança, encadeamento shell (`&&`, `;`, `$()`), wrapper opaco (`env`, `sh`, `bash`, `xargs`), toolchain global proibido (`python3`, `/usr/bin/node`) ou variante ineficiente (coaching). | `python3 ...`, `grep -r`, `find .`, `cat arquivo`, `cmd1 && cmd2` |

**Regra do menor privilégio no prefixo:**
- Sempre proponha o prefixo **mais específico** que cubra o uso legítimo (ex.: `cargo test` em vez de `cargo`; `openspec status` e `openspec instructions` em vez de `openspec`; `.venv/bin/lume dev log` em vez de `.venv/bin/lume`).
- Nunca promova um prefixo que também libere subcomandos destrutivos ou de execução arbitrária.
- Se a simulação indicar que o comando continuaria `ask` ou `deny` mesmo entrando em `[commands].allow`, explique **qual regra** o intercepta (ex.: regra `[commands].ask`, `wrappers`, `file_tools` ou `BypassSandbox` do ambiente).

### 3. Apresentar o relatório ao usuário

Mostre uma resposta objetiva em português contendo:
1. **Resumo**: quantos comandos foram analisados e a distribuição atual (`allow`, `defer`, `ask`, `deny`).
2. **Tabela de candidatos**: `Prefixo sugerido` | `Ocorrências` | `Decisão atual` | `Pode liberar?` (`Sim` / `Receita` / `Manter ask` / `Não`) | `Justificativa e risco`.
3. **Trecho pronto para `policy.toml`**: apenas os itens marcados como `Sim`, comentados com o motivo.
4. **Confirmação explícita**: pergunte quais itens o usuário quer adicionar ao `policy.toml`.

### 4. Aplicar somente após aprovação

`policy.toml` é um arquivo protegido de governança: **nunca edite sem aprovação explícita do usuário**. Quando o usuário aprovar:
1. Edite `policy.toml` com a ferramenta nativa de edição (`edit_file`), adicionando apenas os prefixos aprovados em `[commands].allow` (com comentário curto e data).
2. Sincronize Claude Code e Antigravity rodando:
   ```bash
   .venv/bin/ctx rule sync
   ```
3. Reexecute `audit_commands.py` nos comandos aprovados para confirmar que todos passaram a retornar `allow`.
