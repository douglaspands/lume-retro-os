# Design

## Context

Mesa 26.3.1 em `aports/mesa`, com a série `lume-gpu`. R36S: Mali-G31, `panfrost` (GLES) e PanVK. GA36: Mali-400, `lima` (GLES 2). A GPU não tem memória própria: tudo sai da RAM do console (926 MB no R36S), e não há limite fixo por programa.

As demandas dos emuladores estão em `demandas.md`, com um ID (G1, G2...) que o resto da change usa.

## Goals / Non-Goals

**Goals:** menos tempo de CPU no driver, em todos os sistemas; tirar dos emuladores os contornos que o driver puder resolver; cada ganho provado no aparelho.

**Non-Goals:** driver fechado da ARM (P-143, adiado pelo usuário); clock e piso da GPU (o de 480 MHz já travou o R36S duas vezes, e a decisão é do usuário); versão nova do Mesa; enviar patches ao upstream; tirar os contornos já aceitos do PPSSPP nesta change.

## Decisions

**D1. Os blocos guardados continuam ligados, com teto de 32 MB por programa (G1).** Enquanto um bloco está ligado, o kernel não consegue retomar a RAM dele; sem teto, o driver poderia segurar memória que o resto do sistema precisa. Acima do teto vale o comportamento de antes. Os blocos parados continuam devolvidos pela regra de tempo que o driver já tem. *Alternativas:* sem teto (risco de falta de memória); mudar cada emulador para não trocar de buffer (não vale para todos, e o Saturn não melhorou assim).

**D2. Medir com nomes antes de propor (G3, G4).** Um Mesa com símbolos, montado por cima do instalado só durante o teste, diz em que funções estão os 25%. Só depois a demanda vira proposta de patch, ou volta para o emulador.

**D3. Imitar antes de escrever.** Quando der, a correção é imitada de fora (uma biblioteca carregada antes do driver) e medida. Foi o que mostrou o valor do G1 em uma tarde. Sem ganho na imitação, não há patch.

**D4. Comparar sempre a partir do mesmo save state**, alternando com e sem o patch, com o console a até 58 °C no início. A diferença entre rodadas do mesmo programa é de 1 a 2 pontos.

**D5. Sessão própria, em `out/worktrees/gpu-driver-tuning`, branch `wt/gpu-driver-tuning`.** A coordenadora reúne as demandas de todas as sessões em `demandas.md`, o único a editar esse arquivo; a sessão do driver investiga, responde e pede os consoles, o build e o merge à coordenadora. As sessões dos emuladores não mexem em `aports/mesa`.

**D6. Uma série só para os dois consoles e para a base glibc.** Um patch do R36S compila também no GA36; ele só pode mudar a pasta do próprio driver, para o outro console não ser afetado.

**D7. O lima tem trilha própria, com a mesma ordem: medir, propor, corrigir.** Os itens L1 a L9 de `demandas.md` saíram da leitura do código. Todo emulador do RetroArch no GA36 envia a imagem à GPU a cada quadro, então o L1 e o L2 podem servir a todos; L4 e L5 só pesam em quem desenha muito (PSP, N64). O lima não está na lista de pastas em que o Mesa proíbe código feito com IA, mas a regra geral do Mesa também vale aqui: patch marcado e nunca enviado.

**D8. "Garantia" é uma medida que se repete, não uma promessa.** Nenhum driver garante que a GPU ganhe sempre: em tarefa pequena, só enviar os dados e esperar já custa mais que fazer na CPU. O mapa mede cada operação em vários tamanhos e diz a partir de onde a GPU ganha. As que ganham dos dois lados (tempo e CPU gasta) formam a lista que os programas podem usar sem pensar. O teste roda de novo a cada driver novo, e uma perda barra a entrada. *Alternativa recusada:* uma biblioteca própria que escolhe entre GPU e CPU; antes do mapa não se sabe se ela teria o que escolher.

**D9. O que o mapa mede.** Limpar a tela; copiar; ampliar com e sem suavização; converter cor (15 e 16 bits para 32) e aplicar paleta; misturar camadas com transparência; triângulos com textura, poucos grandes e muitos pequenos; transformar vértices; enviar uma textura; ler a imagem de volta; no R36S, também compute. Tamanhos: 160x144, 320x240, 640x480 e, para os triângulos, por quantidade. Lado da CPU: um núcleo, com NEON. Clocks fixos e os do uso normal, porque a GPU parada em clock baixo muda o resultado.

## Risks / Trade-offs

- [Um erro no driver quebra a imagem de tudo, ou trava a GPU] → conformidade, comparação de imagem, 30 minutos de jogo, e a imagem anterior guardada para voltar.
- [Memória presa sob pressão] → teto do D1, conferido em 30 minutos de jogo.
- [O mapa medir um caso que nenhum emulador tem] → as operações e os tamanhos vêm dos emuladores da imagem, e cada linha diz quem a usa.
- [Provocar uma GPU travada trava o console] → só com o usuário por perto para reiniciar, depois de copiar os saves.
- [Um bloco reusado com dados velhos aparece na tela] → o driver já reusava os mesmos blocos; a comparação de imagem cobre.
- [Mesa novo muda o arquivo do patch] → patch pequeno; na troca de versão ele é refeito ou sai.
- [O ganho real menor que o da imitação] → o número que vale é o do driver compilado.
- [Base glibc desatualizada em relação à imagem] → tarefa própria; a spec exige a mesma série.

## Open Questions

Nenhuma que mude a primeira onda. Os patches de G3 a G9 dependem do que a investigação mostrar e da aprovação do usuário.
