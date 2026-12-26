# Proposal

## Why

A imagem do Lume só sai no PC do usuário e não há nenhuma release publicada, embora o README já
fale da "imagem pronta" das releases. Quem tem um GA36 ou um R36S não consegue baixar o sistema,
e o projeto não tem uma verificação automática a cada push. Pedido do usuário em 2026-12-25
(nasceu da P-105, de 2026-11-19).

**É viável, e de graça.** O repositório é público e a imagem comprimida tem cerca de 742 MB:

| Limite do GitHub | Valor | Situação do Lume |
| :--- | :--- | :--- |
| Arquivo anexado a uma release | menos de 2 GiB, até 1.000 por release, sem limite de total nem de banda | cabe com folga |
| Runners padrão em repositório público | sem custo; 4 núcleos, 16 GB de RAM e 14 GB de disco no arm64 | disco apertado: a build é dividida |
| Tempo por job | 6 horas | o build do zero pode não caber; o incremental é o caminho |
| Cache do Actions | 10 GB grátis, apagado após 7 dias sem uso | não serve como única guarda dos pacotes |

O risco maior não é o download, é o tempo de compilar tudo nas máquinas do GitHub. Por isso a
entrega é em duas fases, e a primeira já põe a imagem no ar sem depender da segunda.

## What Changes

- **Fase 1, publicar a partir do PC:** um comando novo, `lume publish`, pega um build completo já
  arquivado, confere tudo e cria uma release em **rascunho** no GitHub com a imagem, os
  checksums, os manifestos, as notas e os fontes exigidos pelas licenças.
- **Verificação a cada push e pull request:** um workflow roda os testes de unidade, os do Rust e a
  validação das specs, sem segredos.
- **Fase 2, compilar no GitHub:** um workflow disparado por tag de versão ou à mão gera a imagem
  em jobs separados por arquitetura, reaproveita os pacotes já compilados e termina no mesmo
  rascunho de release da fase 1.
- **Repositório de pacotes reaproveitável:** os pacotes compilados e assinados ficam numa
  pré-release própria (`build-cache`), usada pelo workflow e, se o usuário quiser, pelo PC.
- **BREAKING, sem trava de temperatura:** o build não pausa, não aborta e não exige mais o sensor,
  nem no PC nem no GitHub (decisão do usuário, 2026-12-25). A temperatura fica só no resumo.
- **Publicação sempre manual:** nem o comando nem o workflow tornam a release pública. O usuário
  testa o rascunho nos dois consoles e publica.
- **Guia de download e gravação** para quem não compila o projeto.

Fora do escopo: atualização do console pela internet, imagem `vm` (P-81), compilação sem qemu
(P-36, P-80) e suporte a Docker ou a build sem container.

## Capabilities

### New Capabilities

- `release-distribution`: a release para download: o que ela contém, as conferências antes de
  publicar, as licenças, a privacidade e a gravação por quem não compila.
- `build-pipeline`: a verificação e a compilação automáticas no GitHub: disparo, reaproveitamento
  de pacotes, segredos, limites e o resultado em rascunho.

### Modified Capabilities

- `build-performance`: sai a proteção de calor; a temperatura passa a ser só informação.

## Impact

- **Código:** módulos novos em `src/lume_tool/` (publicação e troca do repositório de pacotes),
  `cli.py`, `heat.py`, `doctor.py`, `image.py` e `bootarea.py` (área de boot vinda de uma release).
- **Repositório:** `.github/workflows/` (não existe hoje), `docs/RELEASE.md`, `docs/BUILD.md` e
  README.
- **GitHub:** releases, uma pré-release `build-cache`, um ambiente protegido com a chave de
  assinatura dos pacotes.
- **Dependências:** o `gh` no PC, já instalado e usado no projeto. Nada novo na imagem.
- **Consoles:** a imagem é a mesma de `lume build console`; muda só de onde ela vem.
- **Pendências:** a P-105 vira esta change; a P-104 fica relacionada (evita recompilações à toa).
