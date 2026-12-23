---
name: workspace-ctx
description: Regras do guardrail do repositório (decisões, encadeamento, toolchains do .venv, containers) e os dois comandos do ctx que compensam, recall (memória entre sessões) e upstream get (fonte upstream em cache). Ative ao retomar uma sessão, ao precisar de fonte upstream ou quando o guardrail recusar um comando.
---
<!-- CTX_SKILL_START (bloco gerenciado pelo `ctx upgrade`: edite fora destes marcadores) -->

# Workspace CTX: guardrail, memória e upstream

As regras vêm de `policy.toml` e são aplicadas por `scripts/guardrail.py`.

## 1. Memória e upstream
- **Sessão retomada ou contexto compactado?** Antes de reabrir arquivos ou repetir comandos: `.venv/bin/ctx recall "<pergunta>"` (ex.: `"último comando de build que deu certo"`, `"URL usada para o patch X"`). Os fatos registrados sobre o assunto saem junto. Nada sai da máquina.
- **Fontes upstream**: `.venv/bin/ctx upstream get <projeto> <versão> <caminho>` baixa uma única vez para `.ctx/upstream/` e devolve o caminho local; não baixe de novo à mão. Projetos e URLs ficam em `[upstream.*]` no `policy.toml`.

## 2. Ferramentas e toolchains
- **Busca**: `rg -n --heading -C 2 "<padrao>" [caminho]`, `fd --max-depth 3 --exclude archive "<padrao>"`, `tree -L 2 --dirsfirst`, `git log --oneline -n 10`. `ls -R`, `find .`, `grep -r`, `tree` sem `-L` e `git log` sem `-n` recebem `deny` com a forma certa.
- **Sem sondagem**: nada de `which`, `whereis` ou `--version`; consulte `.ctx/bins.json`.
- **Python**: `uv run ...` ou `.venv/bin/python`. Os globais recebem `deny`; sem `uv`, o da máquina serve só para `python3 -m venv .venv`.
- **Node.js**: `asdf exec` ou os shims em `~/.asdf/shims`.
- **Arquivos**: leia, edite e crie com as ferramentas do harness (Claude Code: `Read`/`Edit`/`Write`).

## 3. Decisões do guardrail
- `deny`: segredos, padrões destrutivos, toolchains globais, comandos ineficientes e linhas que ele não consegue dividir. É definitivo: use a forma que a mensagem indica.
- `ask`: `sudo`, instalação de pacotes, `systemctl start/stop/restart`, `git push`, wrappers (`env`, `xargs`, `sh -c`…), `>`, `tee`, `--privileged`, escrita em arquivos protegidos ou fora do workspace, `~/data`.
- `defer`: baixo risco fora da whitelist; o harness decide pelo próprio modo de permissão.

## 4. Encadeamento
- `&&`, `||` e `;` entre comandos simples passam: cada parte vai por todas as regras e vale a decisão mais severa (`git status && git diff` passa, `ls ; sudo x` pergunta).
- `cd X && cmd`: as partes seguintes são avaliadas a partir de `X` e também da pasta de antes, porque o `cd` pode falhar. `X` precisa ser um caminho literal.
- Recusados: `&` (use `run_in_background`), `$()`, crase, `<()`, subshell, várias linhas, laços, `$'…'`, `export`, `alias`, `source` e atribuição solta antes de outro comando, e operador entre aspas como palavra sozinha (`\;`, `';'`) numa linha encadeada.
- Script para outra máquina ou shell vai inteiro em aspas simples (`ssh host 'a ; b'`): só as regras destrutivas valem dentro dele. Em aspas duplas, `$(…)` roda na máquina local e é recusado.

## 5. Containers e Btrfs
- Utilitários e bancos temporários em containers efêmeros rootless (`podman run --rm`). Nunca instale pacotes no host sem confirmação.
- Pergunte antes de salvar bancos de dados ou datasets pesados em `~/data` (`chattr +C` / No-COW).
<!-- CTX_SKILL_END -->
