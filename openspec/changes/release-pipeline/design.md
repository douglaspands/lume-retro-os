# Design

## Context

Motivação e limites do GitHub: ver `proposal.md`. O que o código tem hoje (lido em 2026-12-25):

- `lume build console` gera as duas camadas e a imagem; `archive.py` guarda `.img.zst`,
  `build.json`, manifestos, `SHA256SUMS`, `boot-files.sha256` e `image-parts.sha256`. É quase tudo
  o que uma release precisa. Um build pontual não tem `.img.zst`.
- Cada pacote é recompilado só quando as entradas mudam (`hashes.json` em `out/repo/<arch>`, 1,2 GB
  no total). A impressão das entradas usa a receita do compilador, não o caminho da máquina, então
  em tese vale entre o PC e o GitHub. **Isso ainda não foi provado.**
- Medidas do cache no PC: ccache 5,8 GB, distfiles 4,0 GB, kernel 6,1 GB, glibc 2,2 GB. Tudo junto
  não cabe nos 14 GB de disco de um runner.
- A proteção de calor (`heat.py`) pausa e aborta o build e recusa começar sem o sensor da CPU, que
  as máquinas do GitHub não expõem.
- O README já decidiu que a imagem pronta das releases inclui a área de boot dos fabricantes, que
  não está no repositório. A área montada é uma peça única e fixa (`boot-area` em
  `image-parts.sha256`).
- O sistema tem a versão `0.1.0` (`version.py`), e o repositório não tem tags nem releases.

Fontes dos limites: [releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases),
[runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners),
[limites do Actions](https://docs.github.com/en/actions/reference/limits) e
[tamanho do cache](https://github.blog/changelog/2025-11-20-github-actions-cache-size-can-now-exceed-10-gb-per-repository/).

## Goals / Non-Goals

**Goals:**

- Ter uma imagem para download já na fase 1, sem depender da compilação no GitHub.
- Um só caminho de publicação: o PC e o workflow chamam o mesmo `lume publish`.
- A lógica fica no `lume`, testável no PC; os arquivos de workflow só chamam comandos.

**Non-Goals:**

- Imagem idêntica byte a byte (o `VERSION` muda); a igualdade exigida é a dos pacotes.
- Compilar do zero numa só execução. A primeira carga dos pacotes vem do PC.

## Decisions

### D1. Download por GitHub Releases

A imagem vai como anexo de uma release: sem custo, sem prazo e sem limite de banda.
**Alternativas:** artefato do workflow (expira e pede login), Git LFS (tem cota), hospedagem externa
(custo e mais uma conta). Os artefatos ficam só para os disparos de teste.

### D2. Duas fases, com o rascunho como fronteira

A fase 1 (`lume publish` no PC) entrega valor sozinha. A fase 2 troca só quem compila. Se a
compilação no GitHub se mostrar lenta demais (D6), a fase 1 continua sendo o modo oficial.

`lume publish [--build ID] --tag vX.Y.Z [--dry-run]`: escolhe o build, faz as conferências, monta a
pasta de envio em `out/release/<tag>/`, cria o rascunho com o `gh`, envia o que falta e confere cada
arquivo. Nunca tira a release do rascunho. `--dry-run` faz tudo menos falar com o GitHub.

### D3. O que vai na release

| Arquivo | Origem |
| :--- | :--- |
| `lume-<versão>-<build>.img.zst` | `.img.zst` do arquivo do build |
| `SHA256SUMS` | recalculado sobre os arquivos com o nome final |
| `build.json`, `manifest-ga36.txt`, `manifest-r36s.txt` | arquivo do build |
| `LICENSES.txt` | licença de cada pacote dos dois manifestos |
| `sources-<versão>-NN.tar` | fontes e patches dos pacotes compilados pelo projeto, do kernel e das peças fixadas, em partes de até 1,9 GiB |
| notas | modelo em `docs/RELEASE.md`: novidades, consoles provados, gravação, avisos de licença |

Os pacotes do Alpine usados sem mudança são listados com versão e origem no `aports` do Alpine. A
tarefa 1.4 confere se isso basta para cada licença antes da primeira release pública.

A compressão continua zstd. A tarefa 2.3 prova que um gravador gráfico comum a abre nos três
sistemas; se nenhum abrir, a release ganha também um `.img.xz`.

### D4. Pacotes guardados numa pré-release `build-cache`

Uma pré-release fixa guarda `repo-<arch>-<sha>.tar.zst` e um índice com o SHA256 de cada pacote.
Não expira, usa a mesma API da D2 e cada peça fica abaixo de 2 GiB. O envio troca o índice por
último, então uma execução interrompida nunca aponta para um arquivo incompleto.
**Alternativas:** o cache do Actions sozinho (10 GB e 7 dias sem uso) perderia horas de compilação;
um registro de containers seria mais uma peça para entender. O cache do Actions fica para o que é
barato perder: ccache e distfiles.

Só jobs confiáveis escrevem ali. Quem lê confere assinatura e SHA256.

### D5. Jobs do workflow de imagem

```text
plan ──> noarch (x86) ──┬─> pacotes aarch64 (arm64 nativo) ──┐
                        ├─> pacotes armv7   (qemu)  ─────────┤
                        └─> kernel dos dois (x86, cruzado) ──┴─> imagem (x86) ──> rascunho
```

- **aarch64** compila sem emulação no runner `ubuntu-24.04-arm`.
- **armv7** usa qemu. Relatos de dezembro de 2026 dizem que parte dos runners arm64 deixou de
  executar código de 32 bits, então o projeto não pode contar com execução nativa.
- **kernel e imagem** usam os containers x86 que já existem.
- Cada job baixa só o que usa, por causa do disco de 14 GB, e envia os pacotes prontos ao terminar
  cada um, não no fim do job.

O `lume` ganha os cortes que faltam: `lume pkg` para todos os pacotes desatualizados de uma
arquitetura (`--outdated`) e `lume build console --packages-only-from-repo`, que falha em vez de
compilar um pacote na montagem.

### D6. Medir antes de construir a fase 2

A tarefa 4.1 é uma prova com critério de saída, num workflow descartável: tempo e disco de um pacote
pequeno e do maior núcleo no arm64 nativo e no armv7 com qemu, e a taxa de acerto de um repositório
de pacotes vindo do PC. **Segue** se uma mudança comum couber em 6 horas com folga e nenhum pacote
sozinho passar de 5 horas. **Se não**, a compilação passa para um runner próprio no PC do usuário,
só com o pedido dele, ou a fase 2 para na verificação dos pushes.

### D7. Área de boot a partir da release anterior

O job da imagem baixa a peça `boot-area` e os arquivos de fábrica do `BOOT` da última release
pública, conferidos com valores fixados no código. A primeira release sai do PC, que já tem as
peças. Assim nada fechado entra no repositório. A `boot-area` já é pública dentro da imagem.
**Alternativa:** segredo do repositório; tem limite de tamanho e esconderia algo que já é público.

### D8. Segredos e permissões

A chave `lume.rsa` fica num ambiente protegido (`signing`) com o usuário como aprovador. Só os jobs
de pacotes de uma tag ou de um disparo manual no repositório principal a recebem, por arquivo e nunca
por argumento. Pull requests não recebem segredos nem permissão de escrita, e as ações de terceiros
são fixadas por commit. A chave do PC e a do GitHub são a mesma, senão os pacotes guardados não
valeriam nos dois lados.

### D9. Sem trava de temperatura

Decisão do usuário (2026-12-25). Saem de `heat.py` a pausa, a retomada, o aborto e a recusa sem
sensor; fica a leitura para o resumo. O rótulo `lume.build=1` dos containers continua, porque
outras partes o usam para achar o que está rodando. **Alternativa recusada:** manter a trava no PC
e desligá-la só no GitHub.

### D10. Versão e fuso

A tag é `v` mais a versão de `version.py`. O número do build usa a hora local; no GitHub ela é UTC, e
o commit no `build.json` desfaz qualquer dúvida. Uma release por versão: uma correção muda a versão.

## Risks / Trade-offs

- **O build não cabe em 6 horas** → pacotes enviados um a um, carga inicial do PC e a decisão da D6.
- **Área de boot fechada na imagem pública** → decisão já escrita no README; a release repete o
  aviso, e o rascunho dá ao usuário a chance de rever antes da primeira publicação.
- **Núcleos de uso não comercial** → distribuição gratuita, sem doações, com o aviso nas notas.
- **A chave de assinatura vaza** → ambiente com aprovação e sem uso em pull request; se vazar, chave
  nova e pacotes assinados de novo com a rotina que já existe (`resign_published`).
- **Uma imagem ruim vai para outras pessoas** → rascunho obrigatório e prova nos dois consoles.
- **Outros modelos e clones** → a cadeia de boot provada é a dos dois aparelhos do projeto; as notas
  dizem isso e não prometem os demais.
- **O PC esquenta sem a trava** → a proteção nasceu para o PC não desligar no meio de um build. Sem
  ela resta a do próprio processador; `--jobs` menor alivia, e o resumo mostra o pico.
- **O armv7 com qemu é lento** → só pacotes alterados; a solução de fundo é a P-36.

## Migration Plan

1. Fase 1 mesclada: primeira release em rascunho a partir do PC, prova nos consoles, publicação pelo
   usuário.
2. Verificação dos pushes ligada.
3. Prova da D6. Só com o critério atendido a fase 2 é construída.
4. Uma versão compilada no GitHub é comparada com a do PC antes de virar o caminho oficial.

**Volta atrás:** desligar o workflow não afeta o build do PC nem as releases já publicadas. Um
rascunho pode ser apagado; uma release pública com defeito é marcada como tal e seguida de outra.
