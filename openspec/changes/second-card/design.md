# Design

## Context

Motivação e escopo: `proposal.md`. O que o código tem hoje (lido em 2026-12-28 e 2026-12-29):

- O kernel vê o slot 2 como `mmcblk1` nos dois consoles. O R36S tem pino de detecção; o GA36 não tem (`broken-cd`, o
  controlador consulta o slot). Nada monta o cartão; só o `card2` ("Instalar no cartão 2") o usa.
- O initramfs prefere o `mmcblk0` quando há um cartão do Lume em cada slot. Falta a prova no console.
- `/storage` é a raiz única em `lume-core::paths`, e aparece fixa em serviços e scripts.
- O `lume-index` lê uma raiz e grava um índice por sistema em `ROMS/system/lume/cache/`. Ele já grava o
  `gamelist.xml` de forma atômica e nunca sobrescreve um que não consegue ler.
- O RetroArch acha save e states por `<pasta do conteúdo>/<nome sem extensão>`.
- O PPSSPP guarda tudo em `saves/psp/`, pelo código do jogo. O Yaba Sanshiro (Saturn no R36S) usa um `backup.bin` para
  todos os jogos, e os states pelo código do disco.
- O `lume-cardid` só entende exFAT e usa `logs/.boot`, que o cartão 2 não tem.

## Goals / Non-Goals

**Goals:** uma biblioteca só, com cada arquivo no seu cartão; nenhum caminho em que uma cópia, um corte de energia ou a
retirada do cartão perca o original; nada novo antes da primeira tela.

**Non-Goals:** dar boot pelo slot 2; juntar dois saves num só; sincronizar cartões; temas ou configuração
do aparelho no cartão 2; pendrive no app; copiar BIOS pelo app.

## Decisions

### D1. Duas raízes, sem montagem de união
O cartão 2 é montado em `/storage2`, e o índice, o launcher e o `lume-run` conhecem as duas raízes. **Recusado:**
overlayfs, porque a camada gravável precisa de recursos que o exFAT não tem e a união esconderia um dos jogos
repetidos. **Recusado:** montar dentro de `/storage`, porque prenderia a desmontagem do cartão do sistema.

### D2. Quem monta: o `lume-card`
O serviço já existe, roda como root e atende o slot 2. Uma regra do udev o avisa quando o cartão entra ou sai; no boot,
ele olha o slot depois da primeira tela. As chaves novas do `state` e os pedidos (`eject-card2`) seguem o contrato dos
canais (`docs/SERVICOS.md`, seção 19).

- **Partição:** num cartão do Lume, a 2 (`ROMS`); em outro, a primeira exFAT ou FAT32. A `BOOT` nunca é montada.
- **Verificação:** exFAT marcado como sujo passa pelo `fsck.exfat -p` antes. FAT32 sujo monta com um aviso no log.
- **Nunca formata sozinho.** Outro formato: não monta, e o painel Cartão diz por quê e oferece "Formatar cartão 2" (D16).
- **Pastas:** cria só as que faltam (`roms/`, `saves/`, `states/`, `bios/`); as de sistema nascem quando algo é copiado.

### D3. Identidade do cartão 2
Um arquivo oculto na raiz, `.lume-card`, guarda um identificador e um contador que sobe a cada montagem. Favorito,
vezes jogadas e última vez vão no `gamelist.xml` do próprio cartão 2. O que é do jogo e não cabe nele fica em `system/` do
cartão 2, nos mesmos caminhos do cartão 1 (D19). Assim o cartão 2 leva tudo consigo para o outro console.

### D4. Uma referência de jogo com o cartão
Um tipo único (cartão, sistema, caminho) substitui o caminho relativo solto no índice, em Recentes, na volta ao
launcher, no arquivo `launch` e no `lume-run`. Sem o campo, vale o cartão 1: arquivos antigos continuam válidos. O
formato é congelado primeiro (tarefa 2.1), porque os demais nós dependem dele.

### D5. Saves e states no cartão do jogo
O launcher passa `savefile_directory` e `savestate_directory` pelo `--lume-set`, e `LUME_SAVES` ao `ppsspp-run` e ao
`saturn-run`. O PPSSPP e o Saturn guardam as configurações junto dos saves, então elas também vão para o cartão 2. O `savesync` vigia as duas raízes. A cópia do save
antes de uma partida entre consoles usa a raiz do jogo.

### D6. Repetidos e sufixo
Repetido: mesmo sistema e mesmo nome de arquivo, sem diferença de maiúsculas, nos dois cartões. O sufixo é só de tela e
fica visível mesmo com o nome cortado. SD1 vem antes do SD2. As cópias numeradas mostram sempre o cartão.

### D7. Como a cópia numerada é feita
- **Arquivo único:** "Jogo X (USA).ext" vira "Jogo X (USA) 2.ext", e save, states e fotos são renomeados junto.
- **Número livre:** um número só serve se nenhum jogo, save ou state do sistema usa aquele nome. Sem isso, a cópia de um
  jogo poderia cair sobre a continuação dele, que se chama "... 2".
- **Disco com vários arquivos (`cue`, `m3u`):** a cópia vai inteira para uma subpasta "Jogo X 2", sem renomear nada
  dentro. Como o RetroArch separa os saves pela pasta, ela já fica com os seus.
- **Marca:** a entrada nova do `gamelist.xml` diz que é uma cópia, para a tela não confundir com uma continuação.
- **Arcade, CPS, Neo Geo, PSP, Saturn e ports, no mesmo cartão:** o app recusa e explica, salvo se a 1.2 provar uma forma
  segura (decisão do usuário, 2026-12-29). De um cartão para o outro sem repetição, o nome não muda e a cópia vale.

### D8. O que acompanha um jogo
Uma função única responde quais arquivos são de um jogo: a ROM e os arquivos que ela cita, a capa e a entrada do
`gamelist.xml`, o save (com as extensões de cada core), os states e as fotos deles, e as opções e o mapeamento próprios
do jogo (D19). O PSP entra pelo código do jogo.

**Saturn no R36S:** o `backup.bin` é de todos os jogos. Se o destino não tem um, ele vai inteiro; se tem, o save não
pode ser levado sem apagar o de outro jogo, e o app avisa **antes** de copiar. A 1.2 verifica se dá para extrair só os
saves do jogo.

### D9. Copiar e mover sem risco
1. Confere o espaço livre e o limite de 4 GB por arquivo do FAT32.
2. Copia para nomes temporários ocultos, que o índice ignora, e grava no cartão.
3. Lê de volta do cartão, sem o cache do kernel, e compara com a origem.
4. Troca os nomes temporários pelos definitivos; a ROM é a última, então a lista nunca mostra uma cópia incompleta.
5. Só ao mover: apaga a origem, com a ROM primeiro.

Um diário em `system/lume/` guarda o trabalho em andamento. Depois de um corte, o launcher apaga os temporários ou
termina a remoção do que já foi conferido. Durante o trabalho, o console não suspende (como no `card2`), e B cancela.

### D10. O motor fica no `lume-core`, e o trabalho no `lume-ui`
O usuário `game` já é dono dos arquivos dos dois cartões, então o app não precisa de root nem de serviço novo. O motor é
uma biblioteca testável sem tela; o `lume-ui` o roda numa thread e mostra o progresso com a tela que já existe.

### D11. Tirar o cartão 2 (revista em 2026-12-29: o usuário pediu uma forma segura de pôr e tirar)
**"Remover cartão 2 com segurança"**, no painel Cartão, antes de "Instalar no cartão 2" na lista:
1. Recusa, com o motivo, se um jogo, uma cópia ou o PC (MTP) usa o cartão.
2. O launcher solta a lista dele; o `savesync` e o índice param de abrir arquivos nele.
3. `sync`, desmontagem normal (nunca a forçada, `umount -l`) e a gravação do que resta no aparelho.
4. **Só com a desmontagem concluída** a tela diz "Já pode tirar o cartão 2". Se ela falhar, o cartão continua em uso e a
   tela diz isso.
5. O cartão fica liberado, sem ser montado de novo sozinho, até sair do slot ou o usuário escolher "Usar o cartão 2 de novo".

Desligar e reiniciar desmontam o cartão 2 antes do cartão 1.

**De surpresa** (não dá para impedir, então nada além do último instante se perde):
- **O que já foi salvo está no cartão:** o `savesync` grava cada save e state logo depois de escrito, nas duas raízes.
- **Ordem ao sair:** primeiro o estado diz que o cartão saiu, para ninguém mais gravar; depois o jogo dele é encerrado; só
  então a desmontagem forçada. Um cartão novo só é aceito depois de a montagem antiga sumir.
- **Nunca no lugar errado:** sem o cartão, a pasta `/storage2` é vazia e não aceita gravação do usuário `game`. Um save do
  cartão 2 não cai no sistema nem no cartão 1.
- **Avisos:** no launcher, "Cartão 2 retirado"; com um jogo dele aberto, "O cartão 2 saiu e o jogo foi fechado".
- **Durante uma cópia:** o trabalho para com erro e a origem fica inteira.

### D12. Suspensão
O `lume-sleep` põe os dois cartões só leitura e guarda a impressão dos dois. O `lume-cardid` aprende a usar o `.lume-card`
e o FAT32. Se só o cartão 2 mudou, o console **não reinicia**: o sistema de arquivos dele é parado sem gravar, o jogo
dele é encerrado e o cartão é montado de novo. O cartão 1 mantém a regra atual.

### D13. Versão anterior do `gamelist.xml` (P-111)
Antes de trocar um `gamelist.xml` válido, o `lume-index` guarda o atual como `gamelist.xml.prev`. Um arquivo que não é
XML é posto de lado e a versão anterior volta, com um evento no log. Vale nos dois cartões. A cópia separada de favoritos
e vezes jogadas, prevista na P-111, fica fora: a versão anterior já perde no máximo a última mudança.

### D14. "Instalar no cartão 2" com o cartão em uso
Confirmada a formatação, o `lume-card` desmonta o cartão 2 e segue como hoje. Com um jogo ou uma cópia usando o cartão,
recusa sem gravar. No fim, a `ROMS` nova é montada como cartão 2.

### D15. Telas
O protótipo vem antes do código e precisa da aprovação do usuário: o app (lista, seleção, destino, progresso, erros), o
sufixo na grade, o painel Cartão e os avisos. Toda confirmação tem a ação em cima e Cancelar embaixo, com o foco. O nome
e o ícone do app também saem do protótipo. Textos em inglês, português e espanhol.

### D16. "Formatar cartão 2" (pedido do usuário, 2026-12-29)
Uma ação própria no painel Cartão, separada de "Instalar no cartão 2": quem quer só mais espaço não precisa gastar a
área do sistema nem ter um segundo cartão que dá boot. O pedido novo `format-card2` do `lume-card` usa as mesmas
recusas do `card2` (sem cartão, não é SD, é o cartão do sistema) e a mesma tela de progresso.

- **Resultado:** uma partição só, exFAT, até o fim do cartão, com as pastas da biblioteca e o `.lume-card`. A assinatura
  do disco é nova, nunca a do Lume, para o initramfs não o confundir com um cartão de boot.
- **Formato fixo em exFAT:** aceita arquivos de mais de 4 GB e é o que o sistema sabe verificar.
- **Aparece sempre que há um cartão no slot 2**, também quando ele não pôde ser lido, que é quando mais faz falta.
- **Pergunta:** mostra o tamanho do cartão e, quando dá para ler, quantos jogos e saves serão apagados. "Formatar" em
  cima, Cancelar embaixo com o foco.
- **Conferência:** `fsck.exfat -n` no fim e a montagem como cartão 2. Um corte no meio deixa um cartão que não é lido, e a
  ação continua disponível para repetir.

### D17. BIOS nos dois cartões (usuário, 2026-12-29)
Um core aceita uma pasta de BIOS só, então a escolha é feita a cada abertura, com a lista de BIOS do catálogo:
1. a pasta do cartão 1, se ela tem o que o jogo pede;
2. senão, a do cartão 2, se ela tem;
3. senão, a do cartão 1, com o aviso de BIOS faltando que já existe.

Vale para jogos dos dois cartões, no RetroArch, no `saturn-run`, no aviso de BIOS e nas partidas entre consoles. O
catálogo passa a listar também as BIOS opcionais, para o cartão 2 não ser esquecido quando o core abriria com a livre.

**Recusado:** uma pasta na RAM com atalhos para as duas. Ela diferencia maiúsculas e o exFAT não, então uma BIOS que hoje
é achada deixaria de ser. **Recusado:** copiar a BIOS para o cartão 1, porque o cartão 2 não muda o 1. **Limite aceito:**
um jogo que precisa de dois arquivos, um em cada cartão, não abre; o aviso diz para pôr os dois juntos.

### D18. A coleção inteira no cartão 2 pelo PC
O `lume dev roms push` ganha o destino cartão 2 (`/storage2`), com as regras de hoje: só acrescenta, confere cada arquivo
lido de volta do cartão, junta o `gamelist.xml` e nunca mostra nomes de jogos. As capas já vão dentro de
`roms/<sistema>/`. Ele passa a levar também `saves/`, `states/` e o `system/` da D19, quando a pasta de origem os tem, e
nunca por cima de um que já exista. É o caminho recomendado para o cartão grande, porque o leitor USB do PC corrompe gravações pequenas.

### D19. Configurações e mapeamentos dos jogos no cartão 2 (usuário, 2026-12-29)
A divisão é entre o que é **do jogo**, que viaja com o cartão, e o que é **do aparelho**, que fica no cartão 1.

| No cartão 2 | Só no cartão 1 |
|---|---|
| emulador, aspecto, shader e suavização de cada jogo (`system/lume/games/`) | idioma, tema, brilho, volume, relógio |
| overclock e desempenho de cada jogo | opções de cada sistema (tecla Y na grade) |
| opções dos cores e mapeamento dos botões (`system/retroarch/config/`, com `remaps/`) | `retroarch.cfg` e reconhecimento de controles externos |
| configurações e controles do PPSSPP e do Saturn (dentro de `saves/`) | Wi-Fi, Bluetooth e senhas |
| core de cada state (`system/lume/states/`), índice e miniaturas (`system/lume/cache/`) | logs |

- **Abrir um jogo do cartão 2:** o launcher aponta as pastas de opções e de mapeamentos do RetroArch para o cartão 2, com
  o `--lume-set`. O `lume-persist` continua cuidando só do cartão 1.
- **Primeira vez de um core no cartão 2:** sem arquivo dele lá, começa com uma cópia do que vale no cartão 1. Depois, cada
  cartão segue com o seu.
- **Ordem das opções:** a do jogo (do cartão dele), a do sistema (do cartão 1), a do catálogo.
- **Overclock e desempenho por jogo** ficam hoje no `power.conf`. A 2.9 decide como separar as linhas do cartão 2, sem
  mudar as do cartão 1 e com os limites do console valendo sempre.
- **Cartão do Lume no slot 2:** as opções e os mapeamentos que ele já tem valem para os jogos dele. O resto do `system/`
  dele é ignorado e preservado.
- **O emulador é sempre o do console** (usuário, 2026-12-29): o cartão 2 guarda a escolha e as opções, nunca o programa.
  Cores e `runners.d` que estejam nele não são lidos. O `Options::resolve_layers` já ignora um emulador que o catálogo não
  oferece na arquitetura e usa o seguinte da ordem, sem apagar a escolha; a 2.9 só prova isso com o cartão 2. Jogos que
  são programas (ports e LÖVE) continuam abrindo, porque ali o arquivo é o próprio jogo.
- **Recusado:** guardar isso no cartão 1 com o identificador do cartão 2, porque ao trocar de console tudo se perderia.

### D20. Qual aparelho é o cartão 2
Montar, formatar e instalar usam uma função só, que nunca confia no nome `mmcblk1`. O cartão do sistema é achado pelo que
está **montado** em `/storage` e em `/boot`. Um aparelho é recusado como cartão 2 se **qualquer** sinal o liga ao sistema:
1. é o disco de `/storage` ou de `/boot`;
2. tem o mesmo identificador de fábrica (CID) do cartão do sistema;
3. alguma partição dele está montada fora de `/storage2`;
4. não é um cartão SD (memória interna).

Cartões baratos às vezes repetem o CID: o painel diz esse motivo ("Identificador repetido"), e não "com defeito".

Se não dá para achar o cartão do sistema, ou ler o CID de um dos dois, nada é gravado. A conferência é repetida logo antes da
primeira gravação, com o CID visto quando o usuário confirmou: um cartão trocado durante a pergunta não é formatado.
- **A assinatura e o rótulo não servem como recusa:** o "Instalar no cartão 2" copia a assinatura do cartão do sistema, então
  todo cartão feito por ele a tem igual. Recusar por ela impediria formatar um cartão legítimo. Ela vai só para o log.
- **Teste obrigatório:** os dois aparelhos com os nomes trocados (sistema no `mmcblk1`).

### D21. Pôr o cartão 2
1. **Contato firme:** o aparelho precisa ficar presente, com o mesmo tamanho e CID, por cerca de 1 s. Pôr devagar gera
   entradas e saídas rápidas, que viram uma só.
2. **Só leitura primeiro:** a D20, o formato e a marca de sujo são lidos sem gravar nada.
3. **Sujo:** exFAT passa pelo `fsck.exfat -p`; se o reparo falha, o cartão não é usado e o painel diz que está com defeito.
   Antes, uma passada sem gravar (`-n`) diz o que seria mudado. O log guarda o que mudou, e a lista de `saves/` e `states/`
   de antes e de depois é comparada: um arquivo que sumiu ou mudou de tamanho é registrado e avisado, nunca some calado.
4. **Monta só leitura, lê a raiz e só então libera a gravação.** Um cartão que só aceita leitura não é usado, porque o
   progresso se perderia sem aviso.
5. **Erro de leitura em uso:** o sistema de arquivos passa a só leitura (`errors=remount-ro`), o jogo dele é encerrado e o
   painel diz o motivo. Um cartão falhando nunca trava o launcher.

Durante um jogo do cartão 1, o cartão 2 entra sem interromper: a lista muda na volta ao launcher.

### D22. Cartão 2 falso, para provar sem um cartão
Um arquivo de imagem ligado por `loop` faz o papel do cartão. A chave de teste é um arquivo em `/run`, que só o root
escreve, some ao reiniciar e não existe na imagem. **Ela só aceita `/dev/loopN`**, e um `loop` cujo arquivo tem CID de teste:
com a chave ligada, nenhum cartão real pode ser montado nem formatado por engano.
- **Suspensão:** a imagem fica na RAM (`/run`), pequena. Em `/storage`, o `loop` manteria um arquivo aberto para gravação, e
  o `lume-sleep` não conseguiria deixar o cartão 1 só leitura.
- **Retirada de surpresa:** o aparelho passa a dar erro (alvo `error` do `dm`, com o módulo e o `dmsetup` só do teste) e
  depois some.
- **O que ele não prova:** a detecção elétrica, o contato, a troca física, a velocidade e o gasto da consulta do slot no
  GA36, o boot com um cartão no slot 2, e o GA36 inteiro. Isso continua na 6.2.

## Risks / Trade-offs

- [O cartão 2 sai no meio de uma gravação e o save daquele instante se perde] → "Remover com segurança" e o `savesync`
  gravando logo depois de cada save; os anteriores já estão no cartão, e a verificação na volta conserta o resto.
- [A consulta do slot no GA36 gasta bateria, ou percebe tarde a retirada] → medir na 6.2; ela já está ligada hoje.
- [Duas leituras de cartão deixam a atualização das listas mais lenta] → um sistema sem mudança é pulado, e a lista do
  cartão 1 aparece sem esperar o 2.
- [A impressão em FAT32 lê a tabela inteira] → medir o tempo ao acordar; o exFAT continua sendo o formato recomendado.
- [States podem não abrir no outro console, armv7 contra aarch64] → é o limite de hoje, com um cartão só; o save passa.
- [O leitor USB do PC corrompe gravações pequenas] → não muda; as cópias do app são conferidas no console.

## Migration Plan

Nada muda para quem não usa o slot 2. A imagem anterior ignora o cartão 2 e os campos novos, então voltar atrás é
instalar a anterior; os jogos do cartão 2 só deixam de aparecer. Um cartão do Lume já montado por "Instalar no cartão 2"
funciona como cartão 2 sem mudança.
