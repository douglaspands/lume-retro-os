# Boot e escolha da tela (DTB)

## O que acontece ao ligar

1. O bootloader de fábrica do console carrega o Lume (a tela pode ficar preta um ou dois segundos).
2. Aparece o **logo do Lume com a barra de progresso**: iniciando o sistema, montando o cartão, iniciando os serviços, abrindo o launcher.
3. Abre o Dock: em cerca de **8 segundos no GA36 e 10 no R36S**, contados do começo do sistema.

![Logo e barra de progresso](images/pt/boot-splash.png)

- **R2 mostra o texto do boot.** Embaixo do logo há a dica "R2 console": apertar R2 em qualquer momento troca o logo pelo texto do sistema (o log), desde o começo. O boot seguinte volta ao logo.
- **Uma falha aparece sozinha.** Se uma etapa falha, o texto do boot aparece sem precisar do R2, com a linha do erro.

![O texto do boot (R2)](images/pt/boot-console.png)

- **Primeiro boot e tarefas demoradas.** Às vezes o boot faz uma tarefa antes de abrir os jogos (conferir o cartão, otimizar o cartão, atualizar as listas, receber uma atualização). Ela tem uma tela própria com a etapa e a barra. Não desligue o console nessa hora.

![Tarefa demorada no boot](images/pt/task-card-check.png)

## A escolha da tela (device tree, DTB)

O device tree (DTB) diz ao sistema como é o hardware do seu aparelho: tela, botões, som e bateria. Existem muitas variantes do R36S e dos clones, e cada uma pode precisar de um DTB diferente.

**Normalmente você não precisa fazer nada.** O Lume confere a tela ao ligar e:

- usa o DTB que reconhece o painel (o R36S "V5" é reconhecido assim);
- usa o que já aprendeu neste aparelho;
- se a tela não responde (tela preta), testa os outros DTBs do console, um por boot, e aprende o primeiro que funciona.

No GA36 existem duas telas (painel 1, o de fábrica, e painel 2), e nada as diferencia sozinho: se a imagem do seu GA36 sair errada, escolha o outro painel pela lista.

### Escolher na lista, pelos botões

1. Com o console desligado, **segure Vol −** e ligue.
2. **Continue segurando o Vol −** até a lista aparecer (uns 3 segundos depois de ligar; soltar antes não abre a lista).
3. A lista mostra os DTBs do console, os convertidos de outros modelos (marcados "converted") e **Automatic**. As marcas dizem: `(auto)` é o que seria escolhido sozinho, `(ok)` já funcionou neste aparelho, `(forced)` está forçado pelo PC.
4. **▲ ▼** (ou Vol + / Vol −) movem; no R36S, **◀ / L1** e **▶ / R1** pulam uma página.
5. **A** escolhe.

A escolha fica guardada no cartão, por aparelho, e vale nos boots seguintes. Sem nenhuma tecla em 60 s, o boot segue com a escolha automática.

> **GA36: não ligue segurando Vol +.** Isso coloca o GA36 num modo USB de fábrica, sem tela, até desligar.

### A confirmação "If you can read this, press A to keep it."

No primeiro boot com um DTB novo para o aparelho, a tela pergunta, em inglês, se você consegue ler o texto, com uma contagem de 15 s:

- **A**: mantém o DTB, e ele passa a ser o deste aparelho.
- **Sem resposta** (tela preta ou ninguém na frente): o console volta sozinho ao DTB anterior e não usa mais esse neste aparelho.

O R36S troca de DTB reiniciando o sistema por dentro, alguns segundos a mais. O GA36 grava a imagem de boot com o painel escolhido e reinicia uma vez.

### Desfazer a escolha

- **Pela lista:** escolha **Automatic** (a última linha). A escolha guardada é apagada e o automático volta.
- **Pelo PC:** apague, na pasta `ROMS/system/etc/` do cartão, o arquivo `dtb-<soc>-<número>.conf` do seu aparelho (`dtb-rk3326-…` no R36S, `dtb-a33…` no GA36). Para esquecer também o que foi aprendido, apague `dtb-<soc>-learned.conf`.

### Tela preta: forçar o DTB pelo PC

Se a tela fica preta e você sabe qual DTB serve:

1. Ponha o cartão no PC.
2. Na partição **BOOT**, crie a pasta `dtbs` se precisar e nela o arquivo de texto `force`, com o nome do DTB numa linha: por exemplo `ga36-panel2` (GA36 com o painel 2) ou `r36s-v5` (R36S V5). Os nomes são os dos arquivos em `BOOT/dtbs/a33/` (GA36) e `BOOT/dtbs/rk3326/` (R36S, e os convertidos em `BOOT/dtbs/rk3326/vendor/`), sem o `.dtb`.
3. Devolva o cartão e ligue.

O `force` vale enquanto o arquivo existir. **Apague o `BOOT/dtbs/force`** para voltar à escolha automática. Um nome que não existe é ignorado. Se o DTB forçado travar antes da pergunta, desligue e ligue: o boot seguinte volta ao último que funcionou.

Os DTBs convertidos de outros modelos são **compatíveis por conversão, sem garantia**: só o R36S V5 foi provado.

## Onde ficam os logs

Na partição `ROMS` do cartão (abre em qualquer PC, ou pelo cabo do PC):

- `ROMS/logs/boot/boot-<n>.log`: o log de cada boot. As linhas `lume-bootsel:` dizem qual DTB foi usado e por quê (`selected <nome> (reason: …)`).
- `ROMS/logs/events.log`: um resumo, com a linha `boot OK device tree selected …`.

Os logs são sempre em inglês.
