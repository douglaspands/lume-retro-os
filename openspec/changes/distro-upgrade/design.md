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
- A imagem nova (Alpine 3.25 e kernel 7.3.9) é construída e provada sem tirar dos consoles a imagem de hoje, que continua sendo o `latest` até a decisão.
- Cada patch do projeto (kernel, Mesa, SDL) tem um destino registrado no 7.3.9, no 26.3.1 ou no 3.4.20: aplica igual, foi incorporado pelo upstream (sai) ou foi refeito.
- O A/B usa as ferramentas e as tabelas que já existem, para os números serem comparáveis.

**Não objetivos:**
- Trocar o RetroArch, o LÖVE ou o PPSSPP de versão. Eles ficam como estão, só reconstruídos.
- Trocar a base Debian 13 dos ports. Ela muda só o SDL, que segue o Alpine.
- O U-Boot mainline (P-19, P-34, P-43) e qualquer mudança no boot de fábrica.

## Decisões

### D1. Builds de experimento, no branch corrente

**Revisão (2026-12-18, decisão do usuário):** sem worktree e sem branch próprio; a change roda no checkout principal, no branch corrente. O que segue sobre a worktree fica como registro da proposta original; o `--experiment` vale igual.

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

### D5. A/B: o que se mede e a regra

- **Medidas por console**, imagem de hoje (A) contra a nova (B), na ordem A, B, A, B:
  - **boot:** a mediana de 5 boots até o primeiro quadro do launcher (o `sdl_measure.py boot`);
  - **PSP:** o PPSSPP em Vulkan (R36S) e em OpenGL (GA36), na mesma cena e com o clock fixo;
  - **N64:** os dois cores do catálogo, pelo `tuning_ab`;
  - **ports:** os ports de prova (abre, quadros, CPU, RSS, primeiro quadro);
  - **RetroArch:** um jogo leve de cada sistema do conjunto de teste, para ver se abre e se mantém os quadros;
  - **energia:** a bateria em repouso no launcher por 30 min e a temperatura no jogo pesado;
  - **sono e conexões:** suspender e acordar 3 vezes, Wi-Fi e Bluetooth com os dongles.
- **Regra:** a tolerância é a da `sdl3-runtime` 1.5 (fps −3%, launcher +100 ms, memória −10 MB, primeiro quadro do port +200 ms), e no empate fica a nova. A imagem, o som e os botões são conferidos pelo usuário. Uma perda grave num console (não bootar, perder um periférico, perder quadros num sistema inteiro) bloqueia a troca nos dois, porque o cartão é um só.

### D6. Os dois consoles ao mesmo tempo, o cartão é um só

O cartão leva os dois consoles e uma versão só do Alpine (requisito "Uma imagem por alvo a partir da mesma base"), então a imagem nova só vira padrão quando passar nos dois. Um console fora do cabo na hora de uma prova faz a pergunta de sempre: ele espera, ou a prova roda no emulador x86, valendo só para a `vm`.

## Riscos e compromissos

- **[O 7.3.9 não sobe no GA36]** (o U-Boot 2017 e o boot0 encolhido aceitam um tamanho máximo de `zImage`; o kexec do A33 depende do patch 0027) → primeiro um build só do kernel, com a variante de experimento, no GA36 com o cabo serial. Se não subir, o `lume push` comum volta ao 6.18, e o tamanho do `zImage` fica medido na tabela da D2.
- **[O painel do R36S perde a imagem]** (a série 0010 a 0020 é a mais sensível) → o mesmo caminho: primeiro o kernel, depois a imagem. A volta é pelo `lume push` ou, sem boot, pelo cartão no leitor do PC (o leitor USB que corrompe a escrita continua valendo: conferir a sha256 depois de copiar).
- **[Regressão no Mesa 26.3.1]** (a lição do `SkipBufferEffects`) → a imagem de cada sistema é conferida pelo usuário, nunca só os quadros.
- **[O `pkgrel` de todos os aports]** → um build completo das duas arquiteturas, com a fila de CPU e a vigia de temperatura do PC.
- **[As outras changes provando ao mesmo tempo]** → o branch principal continua no 3.24 até o merge (D1), e as provas pendentes das outras changes valem na imagem que estiver no padrão quando forem feitas.

## Plano de migração

1. A worktree com o 3.25 e o 7.3.9, os patches classificados e refeitos.
2. Um build só do kernel no GA36 e no R36S, com o `--experiment`.
3. A imagem completa, com o `--experiment`, e o A/B.
4. Na decisão:
   - **ganho ou empate:** o merge no branch principal e um build normal, que vira o `latest`;
   - **perda:** a worktree fica arquivada no histórico do branch `distro-upgrade`, e o branch principal só sobe o kernel para o 6.18.68.

## Perguntas abertas

- Quais patches de diagnóstico de bring-up (D2 item 4) ainda servem no 7.3.9. Isso se responde com a tabela de patches e a aprovação do usuário.
- Se o 7.3 tem suporte longo no kernel.org. Não muda nada aqui (o requisito não exige LTS), só o ritmo das próximas atualizações do kernel.
