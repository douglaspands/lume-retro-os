# Design: upgrade da distro (Alpine 3.25 e kernel 7.3.9)

## Contexto

O motivo está na proposta. O que molda a solução:

- **Versões fixadas num lugar só por peça:**
  - o Alpine em `src/lume_tool/container.py` (`ALPINE_VERSION = "3.24"`);
  - o kernel em `src/lume_tool/kernel.py` (`KERNEL_VERSION = "6.18.62"`, URL `v6.x` e soma);
  - o Mesa em `aports/mesa/APKBUILD` (`pkgver=26.1.6`, mais 4 patches: `23575`, `llvm22-armhf`, `riscv64-tls` e `lume-gpu-0001-panvk-display-device-for-khr-display`);
  - o SDL da base glibc em `src/lume_tool/glibc_base.py`, conferido contra o índice do Alpine.
- **Patches do kernel:** a série de `kernel/patches/` tem 36 patches (do 0001 ao 0037, sem o 0023): painéis, DSI, controles, áudio do RK817, clock, USB, carga, kexec do A33 e os contadores de `fdinfo` do `lima` e do DRM.
- **Arquivamento:** o `archive.py` já sabe arquivar um build sem mexer no `latest` (`latest=False`), como faz hoje a variante de kernel. Esse build só vai ao console por `lume push --build <id>`, e um `lume push` comum volta ao `latest`.
- **Projeto:**
  - todo o trabalho fica num branch só (`feature/launcher-adjustments`), com outras changes abertas que constroem e provam imagens no 3.24 durante esta;
  - o cache do build fica em `<repo>/.cache` e o arquivo das imagens em `<repo>/out`;
  - o GA36 sobe pelo U-Boot 2017 de fábrica, com o kexec para o DTB do Lume; o R36S, pelo U-Boot de fábrica com o `boot.ini`.

## Objetivos e não objetivos

**Objetivos:**
- O branch corrente passa ao Alpine 3.25 e ao kernel 7.3.9, e a imagem nova vira o `latest` depois de provada nos dois consoles.
- Cada patch do projeto (kernel, Mesa, SDL) tem um destino registrado no 7.3.9, no 26.3.1 ou no 3.4.20: aplica igual, foi incorporado pelo upstream (sai) ou foi refeito.

**Exceção à regra do projeto (decisão do usuário, 2026-12-18):** a regra "troca de versão só por change com A/B medido nos consoles" não se aplica a esta change ("não precisa de A/B para a atualização de distro nesse momento"). O A/B fica como pendência no `docs/PENDENCIAS.md`, e as provas que faltam nas outras changes rodam na versão nova.

**Não objetivos:**
- Trocar o RetroArch, o LÖVE ou o PPSSPP de versão. Eles ficam como estão, só reconstruídos.
- Trocar a base Debian 13 dos ports. Ela muda só o SDL, que segue o Alpine.
- O U-Boot mainline (P-19, P-34, P-43) e qualquer mudança no boot de fábrica.

## Decisões

### D1. Builds de experimento, no branch corrente

**Revisão (2026-12-18, decisões do usuário):** sem worktree e sem branch próprio; a change roda no checkout principal, no branch corrente, e as versões novas viram o padrão do branch assim que entram (1.3 e 2.1). O `--experiment` fica só para a primeira subida do kernel 7.3.9 nos consoles (2.3), para um `lume push` comum ainda voltar ao kernel anterior se ele não subir; a imagem completa (4.2) é um build normal e vira o `latest`. O que segue sobre a worktree fica como registro da proposta original.

A change vivia numa worktree em `out/worktrees/distro-upgrade`, no branch `distro-upgrade`, criado a partir do branch principal e trazido para perto dele de tempos em tempos. Lá:
- `ALPINE_VERSION` vai para `3.25`;
- `KERNEL_VERSION` vai para `7.3.9`, com a URL `v7.x`;
- a série de patches e os aports mudam direto, sem duas cópias de cada coisa.

Os builds da worktree são arquivados com `latest=False`: um `lume build` ganha a opção `--experiment` para isso, que vale para a imagem inteira e não só para o kernel. Eles vão ao console por `lume push --build <id>` a partir da worktree. O branch principal continua no 3.24 até a decisão, e aí a worktree entra por merge, sem `--experiment`.

**Alternativas recusadas:**
- **Duas versões lado a lado no mesmo checkout** (`ALPINE_VERSION` escolhida por opção, `kernel/patches-7.3/`, `aports/mesa-next/`): duplicaria a série de patches e os aports durante semanas, e cada fix teria de ir aos dois lados.
- **Trocar direto no branch principal:** as provas das outras changes passariam a rodar sobre uma base ainda não medida.

**Custo:** a worktree tem o próprio `.cache` e o próprio `out`, um build completo a mais em disco. O `lume repo-clean` limpa a worktree depois do merge.

### D2. Patches do kernel: aplicar, classificar e só então refazer

1. O `git am` da série sobre o `linux-7.3.9` pristino gera uma tabela por patch: aplica igual, aplica com ajuste de contexto, foi incorporado ou conflita.
2. **"Foi incorporado"** só vale com o commit do mainline que fez a mesma coisa, citado na tabela.
3. **Conflitos:** os patches que conflitam são refeitos um a um, mantendo o número e o título; o patch refeito diz no corpo o que mudou em relação ao do 6.18.
4. **Patches de diagnóstico** de bring-up que só servem ao 6.18 (os de log do DSI, 0012 a 0017, e o 0021) entram na tabela como candidatos a sair. Eles saem só com a aprovação do usuário.
5. **Configuração:** a de cada console passa pelo `olddefconfig` do 7.3.9. As opções novas que o `olddefconfig` ligar por padrão, e que tocam memória, tamanho do `zImage`/`Image` ou o tempo de boot, vão para a tabela com a decisão de cada uma.

### D3. Mesa 26.3.1 e SDL3 3.4.20 do mesmo jeito

- **Mesa:** o `aports/mesa` passa ao 26.3.1. Cada um dos 4 patches entra na mesma tabela da D2. O `23575` (um MR do upstream) e os dois do Alpine saem se o 26.3.1 já os tiver; o `lume-gpu-0001` do PanVK é refeito se conflitar. Os testes de GPU da `lume-gpu` (deqp onde existir, a captura de PSP e de N64 conferida pelo usuário) provam o Mesa novo.
- **SDL3:** o `glibc_base.py` passa ao SDL3 3.4.20 e ao sdl2-compat 2.32.74, com as somas dos APKBUILDs do Alpine 3.25. O patch `0001-hide-the-cursor-of-an-idle-mouse` é refeito se não aplicar. As duas bases glibc são reconstruídas.

### D4. Os aports do projeto

- **`aports/_upstream`:** os APKBUILDs copiados do Alpine voltam a ser copiados da tag do 3.25, e o diff contra os do 3.24 é lido antes de entrar.
- **Os aports que compilam contra a base** (os cores `_lume` e os `-lto-lume`, os standalone, `lume-*`, `retroarch`) sobem o `pkgrel` e são reconstruídos.
- **Cores com PGO** (`-pgo-lume`): o perfil foi gerado com o GCC 15.2.0-r5. O 3.25 traz o mesmo GCC 15.2.0, só numa revisão nova, então o perfil vale se o build não avisar de perfil incompatível. Se avisar, o perfil é refeito pelo caminho de sempre, num nó à parte.
- **Rust 1.100:** o `cargo test` do workspace e as duas execuções dos testes do `lume-ui` precisam passar. Os avisos novos do `clippy` são corrigidos no código, nunca silenciados.

### D5. Prova da versão nova, sem A/B

Revisão de 2026-12-18 (decisão do usuário): o A/B medido saiu desta change e ficou como pendência. No lugar dele, a imagem nova é provada nos dois consoles:
- **boot:** sobe até o launcher, com o tempo de boot anotado;
- **periféricos:** tela e brilho, som (alto-falante e fone), botões e analógicos, carga, USB (cabo e OTG), Wi-Fi e Bluetooth com os dongles, suspender e acordar 3 vezes;
- **jogos:** o PSP (Vulkan no R36S, OpenGL no GA36), os dois cores de N64, os ports de prova e um jogo leve de cada sistema do conjunto de teste no RetroArch abrem e rodam;
- **conferência do usuário:** a imagem e o som, nunca só os quadros.

Uma falha grave num console (não bootar, perder um periférico, um sistema que não abre) segura a troca nos dois, porque o cartão é um só, e volta à correção (série do kernel, Mesa, aports), não à base antiga.

### D6. Os dois consoles ao mesmo tempo, o cartão é um só

O cartão leva os dois consoles e uma versão só do Alpine (requisito "Uma imagem por alvo a partir da mesma base"), então a imagem nova só vira o `latest` quando o kernel novo tiver subido nos dois (2.3). Um console fora do cabo na hora de uma prova faz a pergunta de sempre: ele espera, ou a prova roda no emulador x86, valendo só para a `vm`.

## Riscos e compromissos

- **[O 7.3.9 não sobe no GA36]** (o U-Boot 2017 e o boot0 encolhido aceitam um tamanho máximo de `zImage`; o kexec do A33 depende do patch 0027) → primeiro um build só do kernel, com o `--experiment`, no GA36. Não há cabo serial (o usuário não tem um, 2026-12-18): o boot é acompanhado pelo cabo USB, e se o kernel não subir a volta é pelo leitor de cartão, com o kernel do `latest` (o 6.18) copiado de novo e a sha256 conferida. O tamanho do `zImage` fica medido na tabela da D2.
- **[O painel do R36S perde a imagem]** (a série 0010 a 0020 é a mais sensível) → o mesmo caminho: primeiro o kernel, depois a imagem. A volta é pelo `lume push` ou, sem boot, pelo cartão no leitor do PC (o leitor USB que corrompe a escrita continua valendo: conferir a sha256 depois de copiar).
- **[Regressão no Mesa 26.3.1]** (a lição do `SkipBufferEffects`) → a imagem de cada sistema é conferida pelo usuário na 5.1, nunca só os quadros.
- **[O `pkgrel` de todos os aports]** → um build completo das duas arquiteturas, com a fila de CPU e a vigia de temperatura do PC.
- **[As outras changes sobre a base nova]** → o branch passa ao 3.25 e ao 7.3.9 assim que a 1.3 e a 2.1 entram; um build comum de outra change já sai com eles. Até a imagem nova ser provada (5.1), um build de outra change pode falhar ou levar a base nova ao console antes da hora: os builds de prova das outras changes esperam a 4.2, e as provas que faltam nelas rodam na versão nova.
- **[Sem A/B]** → uma perda de desempenho só aparece no uso ou no A/B adiado (pendência); a conferência do usuário na 5.1 pega o que for visível.

## Plano de migração

1. No branch corrente, o 3.25 e o 7.3.9, com os patches classificados e refeitos.
2. Um build só do kernel no GA36 e no R36S, com o `--experiment`; um `lume push` comum volta se ele não subir.
3. A imagem completa num build normal, que vira o `latest`.
4. A prova nos dois consoles (D5). Uma falha volta à correção.

## Perguntas abertas

- Quais patches de diagnóstico de bring-up (D2 item 4) ainda servem no 7.3.9. Isso se responde com a tabela de patches e a aprovação do usuário.
- Se o 7.3 tem suporte longo no kernel.org. Não muda nada aqui (o requisito não exige LTS), só o ritmo das próximas atualizações do kernel.
