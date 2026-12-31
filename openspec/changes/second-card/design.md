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
antes de uma partida entre consoles usa a raiz do jogo. O LÖVE guarda os saves na pasta de dados do usuário: para um jogo do
cartão 2, essa pasta (`XDG_DATA_HOME`) fica no cartão 2. Os ports estão na D19.

### D6. Repetidos e sufixo
Repetido: mesmo sistema e mesmo nome de arquivo, sem diferença de maiúsculas, nos dois cartões. Com subpastas diferentes,
o nome mostrado também tem de ser o mesmo: dois jogos podem guardar um `disc.cue` cada um na sua pasta. O sufixo é só de tela e
fica visível mesmo com o nome cortado. SD1 vem antes do SD2. As cópias numeradas mostram sempre o cartão.

- **Onde aparece (3.1):** grade, busca, Favoritos, Recentes, menu do jogo, save states, partidas, telas de carregamento e menu
  Fn. Não aparece nas capturas de tela, cujo arquivo não diz o cartão, nem vai para o outro console numa partida.
- **Arquivos:** `mark=1|2` em `loading-game`, só para um jogo repetido; `near_system=` e `near_path=` no `state` do launcher, só
  com o foco num jogo do cartão 2. Com um cartão só, os dois arquivos ficam iguais aos de antes.
- **Quando o cartão 2 sai com o foco num jogo dele:** o foco vai para a cópia do SD1; sem ela, para o próximo jogo do cartão 1;
  sem próximo, para o anterior. Um console que só o cartão 2 tinha cede o foco ao seguinte no Dock.
- **Etiqueta na capa:** medida a partir da borda da capa do launcher, cerca de 3,5 px abaixo do protótipo.

### D7. Como a cópia numerada é feita
- **Arquivo único:** "Jogo X (USA).ext" vira "Jogo X (USA) 2.ext", e save, states e fotos são renomeados junto.
- **Número livre:** um número só serve se nenhum jogo, save ou state do sistema usa aquele nome. Sem isso, a cópia de um
  jogo poderia cair sobre a continuação dele, que se chama "... 2". Como o RetroArch usa só a última pasta do caminho, o
  nome de uma subpasta é conferido em todos os sistemas, em `saves/` e em `states/`, e nunca é o id de um sistema (1.2).
- **Disco com vários arquivos (`cue`, `m3u`):** a cópia vai inteira para uma subpasta "Jogo X 2", sem renomear nada
  dentro. Como o RetroArch separa os saves pela pasta, ela já fica com os seus.
- **Marca:** a entrada nova do `gamelist.xml` diz que é uma cópia, para a tela não confundir com uma continuação.
- **No mesmo cartão, só onde a 1.2 provou que abre e separa o save** (tabela dela). Nos outros o app recusa e explica (decisão
  do usuário, 2026-12-29, para os casos em que não dá). Depois da 1.4 recusam só: arcade, CPS e Neo Geo, Sega CD, Saturn do
  R36S, PSP, ports, LÖVE, e MSX e ColecoVision em `.zip`. De um cartão para o outro sem repetição, o nome não muda e a cópia vale.

### D8. O que acompanha um jogo
Uma função única responde quais arquivos são de um jogo: a ROM e os arquivos que ela cita, a capa e a entrada do
`gamelist.xml`, o save (com as extensões de cada core), os states e as fotos deles, e as opções e o mapeamento próprios
do jogo (D19). O PSP entra pelo código do jogo. A linha do core de cada state vai junto, com a chave nova na cópia numerada;
o `.ldci` nunca vai. No arcade, se faltar no destino o zip pai ou o de BIOS, o app avisa.

**Arquivos de saves comuns a vários jogos:** o `backup.bin` do Saturn não é o único. O Sega CD, o memory card 2 do PlayStation e
as máquinas do MSX seguem a mesma regra dele: vão só se o destino não tem; senão, o app avisa antes.

**Saturn no R36S:** o `backup.bin` é de todos os jogos. Se o destino não tem um, ele vai inteiro; se tem, o save não
pode ser levado sem apagar o de outro jogo, e o app avisa **antes** de copiar. A 1.2 verifica se dá para extrair só os
saves do jogo: tecnicamente dá, mas o save não diz de qual jogo é, então o app não extrai sozinho.

### D9. Copiar e mover sem risco
1. Confere o espaço livre e o limite de 4 GB por arquivo do FAT32.
2. Copia para nomes temporários ocultos, que o índice ignora, e grava no cartão.
3. Lê de volta do cartão, sem o cache do kernel, e compara com a origem.
4. Troca os nomes temporários pelos definitivos; o save e os arquivos ao lado dele
   entram juntos, e a ROM é a última, então a lista nunca mostra uma cópia incompleta.
5. Só ao mover, e só depois de **todos** os arquivos conferidos: apaga a origem, com a ROM primeiro. Se a conferência falha (cartão
   falso ou com leitura ruim), a cópia é apagada e a origem fica.

Um diário em `system/lume/` guarda o trabalho em andamento. Depois de um corte, o launcher apaga os temporários ou
termina a remoção do que já foi conferido. Durante o trabalho, o console não suspende (como no `card2`), e B cancela.

**Como ficou na 4.1** (`lume-core/src/cardjob.rs` e `gamefiles.rs`, `lume-index/src/entry.rs`):
- Os temporários ficam em `system/lume/work/` do destino, e o diário (`work-journal`) também. Os dois lados são relidos do cartão,
  com o cache solto, e comparados byte a byte, com uma segunda leitura se diferirem. Ficam sempre livres 16 MB.
- Ao mover, a origem guarda o número do trabalho (`work-origin`). O destino pode voltar em outro console: sem o mesmo número na
  origem, nada é apagado lá. Depois de um corte, a origem é comparada de novo antes de ser apagada.
- As opções do jogo e a entrada do `gamelist.xml` são gravadas entre a conferência e os nomes: sem a ROM, elas não aparecem.
- **Destino sem o jogo, mas com um save dele:** o save de lá vai para a pasta de cópias (`saves/.link-copies/`) e é trocado; o app
  avisa. Um state nunca é trocado: vai para o primeiro slot livre.
- **Destino com o jogo**, ou com outro arquivo do mesmo nome (que usaria o mesmo save): cópia numerada, ou a recusa da D7.
- **Disco citado por uma lista (`m3u`):** não pode ser movido nem excluído sozinho; o app diz qual lista o usa. Uma lista que cita um
  arquivo fora da pasta é recusada.
- **PSP e Saturn do R36S:** o código do disco só é conhecido depois que o jogo foi aberto uma vez (`system/lume/codes/`). Antes disso
  o jogo vai sem o save, e o app avisa.
- Um overclock ligado no cartão 2 não vai para o cartão 1 (D19). A cópia numerada começa sem estrela e sem tempo de jogo.

**Depois da 1ª leitura da 6.9:**
- **Save de dois jogos.** O nome do save vem só da última pasta e do nome do jogo (ou do código do disco), então dois arquivos com
  o mesmo nome dividem o save. O motor procura o outro jogo nas ROMs do cartão. Achou: ao mover, o save é copiado e fica também
  na origem; ao apagar tudo, fica; no destino, a cópia ganha um número; o save ou state sozinho é recusado, com o nome do outro.
- **Original que mudou durante a cópia:** nenhum original é apagado. Antes dos nomes, a cópia é desfeita; depois deles, ela fica e o
  app diz "Copiado, mas não movido". Até 4 MB o arquivo é relido inteiro; acima disso valem o tamanho e a data.
- **Remoção cortada:** a recuperação só termina os arquivos do jogo (`roms/`), e só se nada voltou ao lugar. Save e state nunca
  são apagados por uma recuperação.
- **Nome tomado no meio do trabalho:** um arquivo que chegou depois da pergunta nunca é trocado (`RENAME_NOREPLACE`), e a cópia é
  desfeita. Um nome que o cartão não aceita também desfaz, em vez de travar o cartão.
- **Gravação perdida:** o cartão fica aberto do começo ao fim, para o erro do `syncfs` chegar a quem copia, e a montagem é conferida.
- **Bichinho virtual que não para em 10 s:** o trabalho não começa.
- **Limite aceito:** se a origem não está no console na recuperação, o que faltava apagar nela fica lá. Sobra, nunca falta.

**Depois da 2ª leitura da 6.9:**
- **Quem divide o save:** no MSX e no ColecoVision também contam o jogo de dentro do `.zip` e os discos de uma lista. No PSP e no
  Saturn, uma imagem já jogada mas ainda sem o código gravado é uma dúvida: o save fica até ela ser aberta uma vez.
- **Antes de apagar cada arquivo** ele é conferido de novo, porque apagar um disco demora: um save gravado nesse meio tempo fica.
- **O que mudou desde a pergunta não é trocado:** o plano guarda o tamanho e a data exatos do arquivo que vai dar lugar. A folga de
  2 s do FAT só vale depois de um corte.
- **Nome tomado no meio:** os nomes novos já dados são desfeitos. O arquivo do jogo é sempre o último a ganhar nome.
- **Outro cartão no mesmo lugar:** o motor apaga pela pasta do cartão que abriu no começo, nunca pela que está montada agora.
- **Original que não lê depois de um corte:** fica onde está e não trava mais o outro cartão.
- **Tabela estragada** (códigos dos discos, cores dos states): é guardada como `.bad`, e uma nova começa.

**Prova em sistemas de arquivos de verdade** (`tests/card/realfs_vm.py`: uma máquina virtual com o exFAT e o FAT32 do kernel do PC,
em arquivos de imagem, e a energia cortada em cada passo). Vale para o motor, não para os consoles.
- **Resultado (2026-12-31):** exFAT para exFAT, exFAT para FAT32 e FAT32 para exFAT, com 32 cortes ao mover e 6 ao remover em cada par:
  sempre um dos cartões com o jogo inteiro, e o save trocado guardado. Nenhum precisou de conserto no PC.
- **O que ela achou, só no FAT32:** o nome novo só vale depois que o próprio arquivo é gravado, e uma pasta nova só depois que a
  pasta de cima é gravada. O motor agora grava cada um antes de seguir (`atomic::settle`, `made_folder`).
- **Limite do FAT32:** ele é montado sem conferência depois de um corte (D2). Um corte no meio da gravação de um nome, que esta prova
  não alcança (ela corta entre os passos), pode deixar dois nomes para os mesmos dados. O exFAT é conferido pelo `lume-card` antes
  de montar, mais um motivo para ele ser o recomendado.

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

**O `lume-card` parado não é o cartão retirado** (coordenadora, 2026-12-29). Sem o `state`, o `lume-run` confere o cartão
direto: a montagem, o dispositivo dela no kernel e uma leitura da raiz, com tempo limite. Com o cartão no lugar o jogo segue, com
um evento no log, e a conferência se repete de tempos em tempos até o serviço voltar. Sem ele, vale a retirada sem aviso.

**O cartão que falha sem sair do slot** (6.8, passo 12; coordenadora, 2026-12-29). O kernel não avisa: o `slot2` seguia
`ready`, o painel mostrava o espaço livre e o launcher não dizia nada do save perdido. Agora o `lume-card` examina o cartão
depois de cada jogo dele, quando um state falha, quando o `sync` do `savesync` dá erro e quando o painel Cartão abre (uma vez por minuto): grava, lê de volta e
apaga um arquivo pequeno do Lume. Nada roda no boot, na partida nem com o slot vazio.
- **Cartão menor do que diz** (coordenadora, 2026-12-29; o primeiro cartão real era falso na etiqueta e no formato: 50,0 GiB, que parecem existir, com um FAT32 de 58,4 GiB). O kernel corta a partição no fim do cartão, avisa só no log dele e monta; o que passar dali se perde. Antes de montar, o `slot2` compara o tamanho do FAT32 ou do exFAT e o fim da partição na tabela com o tamanho do cartão. Passou, por um setor que seja: `refused size`, sem gravar nada e sem oferecer reparo. Isso não acha um cartão falso que minta nos dois lugares: só gravar tudo acha. "Instalar no cartão 2" já usa o tamanho que o cartão declara, não o da tabela.
- **Só a segunda falha vale**, com 2 s entre as duas: encerrar um jogo por uma falha de um instante perderia mais.
- **Aviso do último save** só com falha de verdade: erro na gravação final, ou o exame de depois do jogo reprovado.
- **Cartão travado:** o `lume-run` espera no máximo 10 s pela gravação final e 2 s pelo jogo morto, e volta ao launcher.
- **Falha de um instante numa gravação** (coordenadora, 2026-12-29): o arquivo aparece na memória e o jogo o dá por salvo; quem
  vê o erro é o `sync` do `savesync`. O cartão é examinado e, se responde, o jogo continua e um aviso curto diz que o save
  pode não ter sido gravado, uma vez por falha. O aviso de state gravado não espera o `sync`. Cartão cheio diz "cheio".
- **O `sync -f` do busybox não serve** (R36S, 2026-12-29): com a gravação perdida ele sai com 0, porque não olha a resposta do
  `syncfs`. O cartão 2 usa o `lume-cardid --sync`, que olha. O kernel conta cada perda uma vez só, então quem recebe a
  resposta a guarda, com a identidade do cartão, até o jogador ser avisado.
- **"Pode tirar" nunca com uma perda que o jogador não sabe:** a remoção é recusada, o cartão é examinado e o aviso manda
  gravar de novo; pedida outra vez, ela segue. A marca não dura até o cartão sair: quem gravasse de novo nunca mais poderia
  remover. O desligamento só registra a perda e desmonta.
- **Limite:** uma gravação que o próprio cartão dá por boa, e perde, não tem como ser vista.

### D12. Suspensão
O `lume-sleep` põe os dois cartões só leitura e guarda a impressão dos dois. O `lume-cardid` aprende a usar o `.lume-card`
e o FAT32. Se só o cartão 2 mudou, o console **não reinicia**: o sistema de arquivos dele é parado sem gravar, o jogo
dele é encerrado e o cartão é montado de novo. O cartão 1 mantém a regra atual.

- **Impressão (2.5):** `.lume-card`, setor de boot, alocação e as entradas da raiz, de `saves`, `states`, `logs` e `system`. O
  conteúdo das ROMs não entra. Na dúvida (sem impressão, ou sem resposta em 10 s de tentativas com o jogo parado), o cartão conta como trocado e o jogo dele termina.
- **Trava:** o `lume-sleep` segura a trava do `slot2` de antes do pedido aos programas até o fim do `wake`.
- **Trabalho em andamento** (reparo, montagem, remoção): espera 5 s; depois o pedido fica guardado, a tela diz que o cartão 2 está em uso, e o
  console dorme sozinho quando o trabalho termina. Desligar, pelo botão ou por bateria fraca, passa na frente. Se o mesmo trabalho ainda está lá
  30 min depois, está preso, e o console dorme sem proteger o cartão 2, que na volta conta como trocado. O reparo mais longo, com a cópia da 2.14, leva até 28.
- **Depois de uma troca**, o disco é relido antes de montar; se algo ainda segura a montagem antiga, `refused busy`.
- **Cartão já liberado:** continua liberado, mesmo que o kernel crie outro disco para ele nos 10 s depois de acordar.
- **Limite:** no FAT32 a impressão lê até 64 MiB da FAT ao dormir e ao acordar; o tempo no console ainda não foi medido.
- **Cancelar o sono que espera um trabalho no cartão 2:** um toque no mesmo segundo do aviso não cancela, porque o busybox compara os horários em segundos inteiros; outro toque, depois, cancela. Fica assim (coordenadora, 2026-12-30).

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
- **Conferência:** o começo do cartão e a tabela relidos, `fsck.exfat -n`, e só então a montagem como cartão 2, que cria as
  pastas. Até a conferência passar, o cartão tem uma assinatura própria de "não terminou", que o `slot2` recusa. Um corte no
  meio deixa um cartão que não é lido, e a ação continua disponível para repetir.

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
- **Overclock e desempenho por jogo** ficam em `system/lume/power.conf` do cartão 2, no formato do cartão 1. O `lume-run`
  lê só as duas linhas daquele jogo e as manda na mensagem `game`; o `lume-power`, que é root, nunca abre o cartão 2. O
  cartão 2 pode **desligar** o overclock de um jogo, nunca ligar: um cartão de outro console não sobe um clock que este
  não permitiu. O Desempenho pode ser ligado ou desligado, sob o teto do console.
- **Teclas do MSX e do ColecoVision** (achado da 2.9): vão em `system/lume/keys/` do cartão do jogo.
- **Padrões de fábrica no cartão 2:** o registro do que já foi aplicado é `system/retroarch/config/.lume-applied`.
- **"Limpar opções dos jogos"** limpa a lista que está na tela: os dois cartões com o cartão 2 em uso, senão só o 1.
- **Cartão do Lume no slot 2:** as opções e os mapeamentos que ele já tem valem para os jogos dele. O resto do `system/`
  dele é ignorado e preservado.
- **O emulador é sempre o do console** (usuário, 2026-12-29): o cartão 2 guarda a escolha e as opções, nunca o programa.
  Cores e `runners.d` que estejam nele não são lidos. O `Options::resolve_layers` já ignora um emulador que o catálogo não
  oferece na arquitetura e usa o seguinte da ordem, sem apagar a escolha; a 2.9 só prova isso com o cartão 2. Um
  jogo LÖVE abre do cartão 2, porque ali o arquivo é o próprio jogo.
- **Ports do PortMaster, 1ª entrega: só abrem do cartão 1** (coordenadora, 2026-12-29, pelo achado da 1.2). Hoje os caminhos do
  cartão 1 são fixos neles, e um port do cartão 2 poderia gravar na cópia do cartão 1. Ele aparece na lista e, ao abrir, a
  tela diz para copiá-lo para o cartão 1. A recusa vem antes de qualquer gravação. O suporte é a tarefa 2.12.
- **Ports do PortMaster, 2ª entrega (2.12):** o port do cartão 2 joga e salva só no cartão 2.
  - O `port-run` descobre o cartão pelo caminho real do script e diz ao `control.txt` qual é a pasta de jogos (`$directory`). O
    `pm_launch.txt` e o `lume-glibc` seguem o mesmo cartão. Um runtime que só existe no cartão 1 é lido de lá.
  - O `~` do port do cartão 2 é outra pasta da memória, guardada em `system/home/` do cartão 2. Ela vale para um cartão posto uma
    vez (`slot2-id`): com outro cartão no lugar, o que está na memória é descartado, nunca gravado.
  - **Um script com `/storage/` escrito dentro é recusado**, com aviso na tela, porque gravaria no cartão 1.
  - Um script simples (`sh`) continua só no cartão 1. O app Armazenamento segue sem copiar nem apagar ports (D7).
  - O `lume-glibc` roda como root: aceita duas pastas fixas, `/storage/roms/ports/` e `/storage2/roms/ports/`, e nada mais.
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
6. **Cartão que não responde (revisão da 6.6):** nada que valha para o console inteiro espera por ele.
   - Desligar, reiniciar e dormir: o `sync` é só do cartão 1. Se um comando no cartão 2 não volta (`slot2 stop` com `124`),
     o fim é pedido direto ao kernel (`poweroff -n -f`), sem o `sync` de tudo do `init`, e só com o cartão 1 já só leitura.
     Se ele não fica, vale o desligamento comum: esperar é melhor que cortar uma gravação do cartão 1. Um comando ainda
     dentro do limite dele não conta como travado, nem um que passou dele com o disco ainda lendo ou gravando. Falta ver num console se o kernel desliga com o slot 2 travado.
   - Launcher: as listas têm até 500 ms na abertura, e depois chegam sozinhas. As capas são lidas por uma linha própria, e um
     quadro espera por elas no máximo 30 ms. As opções dos jogos e o `power.conf` ficam na memória. Ainda leem o cartão na hora, por ação do
     jogador: gravar uma opção, abrir o menu de um jogo dele (o tamanho do arquivo, em alguns
     sistemas) e a lista de saves e states.
   - O `sync` dos saves do cartão 2 roda à parte dos do cartão 1.

Durante um jogo do cartão 1, o cartão 2 entra sem interromper: a lista muda na volta ao launcher.

### D22. Cartão 2 falso, para provar sem um cartão
Um arquivo de imagem ligado por `loop` faz o papel do cartão. A chave de teste é a pasta `/run/lume/card2-fake/`, que só o
root escreve, some ao reiniciar e não existe na imagem; o arquivo `switch` dela diz qual `loop` é o cartão. **Ela só aceita `/dev/loopN`**, e um `loop` cujo arquivo tem CID de teste:
enquanto a pasta existir, mesmo com defeito, o slot 2 real não é olhado, e nenhum cartão real pode ser montado nem formatado por engano.
- **Suspensão:** a imagem fica na RAM (`/run`), pequena. Em `/storage`, o `loop` manteria um arquivo aberto para gravação, e
  o `lume-sleep` não conseguiria deixar o cartão 1 só leitura.
- **Retirada de surpresa:** o arquivo da imagem é cortado a zero num tmpfs cheio, então toda leitura e gravação dá erro, e
  depois o `loop` é solto. Não precisa de módulo nem de programa a mais na imagem.
- **O que ele não prova:** a detecção elétrica, o contato, a troca física, a velocidade e o gasto da consulta do slot no
  GA36, o boot com um cartão no slot 2, e o GA36 inteiro. Isso continua na 6.2.

### D23. Os dois slots do R36S em 3,3 V
Os dois slots do R36S têm a mesma alimentação (`vcc_sd`) e o mesmo nível de sinal (`vccio_sd`, LDO5). O modo rápido UHS-I de um cartão pede 1,8 V, e o
outro cartão, em 3,3 V, passa a falhar na gravação. O kernel só protege pela metade: quem pede primeiro ganha. Se o cartão 1 já pediu 3,3 V, o cartão 2 fica no
modo comum; se o cartão 2 já está em 1,8 V, um reinício do cartão 1 tenta 3,3 V, é recusado e cai para 1,8 V (`mmc_set_initial_signal_voltage`).
- **Decisão:** nenhum `sd-uhs-*` nos dois nós, e o regulador fixo em 3,3 V. O teto passa a ser 25 MB/s por slot (50 MHz, 4 bits).
- **Custo medido:** nenhum em relação ao que foi medido: os 11 a 13 MiB/s de gravação e 16 MiB/s de leitura do cartão 2 já eram nesse modo.
- **Só o cartão 1 com UHS-I** não serve: basta um dos dois mudar o nível.
- **GA36:** não tem o problema; os slots ficam em 3,3 V fixos, sem regulador de sinal nem UHS-I no device tree.
- **Árvores convertidas de outras placas:** incluem a nossa e perdem o UHS-I também, mas mantêm a faixa do regulador da placa de origem. Onde ela for só 1,8 V, falta avaliar.

### D24. A imagem de boot do GA36 num cartão feito por "Instalar no cartão 2"
O GA36 não inicia pela `BOOT`: o U-Boot de fábrica carrega a imagem do setor 172032, que tem uma cópia do `ga36/zImage` e o device
tree. O `lume push` no R36S atualiza `ga36/` e não esse setor, e a instalação copiava o setor do cartão em uso. O cartão novo saía
com um kernel do GA36 mais antigo do que os módulos dele, e podia não ligar lá. Visto no cartão 1 do R36S em 2026-12-30.
- **Decisão (coordenadora, 2026-12-30: é defeito desta change):** a instalação não copia mais esse setor. Ela **monta a imagem** com o
  `ga36/zImage` da própria `BOOT`, que é a mesma que vai para o cartão novo (`ga36img.sh`). Então ela sempre combina com `ga36/`,
  qualquer que tenha sido o último `push`.
- **Painel:** o device tree é o da imagem antiga, se a `BOOT` ainda o tem; senão, o do painel 1, como no build. Se for o errado, o
  primeiro boot no GA36 troca sozinho.
- **Recusa antes de apagar o cartão** (`source`): sem o `ga36/zImage`, sem device tree, ou imagem maior que a partição dela.
- **Conferência:** a imagem é relida do cartão 2 com o resto da área de boot, antes da assinatura. O cartão do sistema só é lido.
- **Prova no PC:** com o kernel e os device trees do build `20261230-011100`, o resultado é igual byte a byte às duas imagens do build.

### D25. O `lume push` no R36S e a imagem do GA36
Um `push` completo no R36S deixa `ga36/` novo e o setor 172032 velho: o cartão pode não ligar no GA36.
- **Já valendo (coordenadora, 2026-12-30):** a releitura do setor depois de gravar, no GA36, é feita direto do cartão (`iflag=direct`);
  antes passava pelo cache e podia aprovar uma gravação ruim. O `--own-only` avisa em que build o outro console ficou. O `push` completo
  no R36S avisa que a imagem do GA36 não foi gravada.
- **`--ga36-boot`, desligado por padrão:** no R36S, grava também o setor 172032, depois do `ga36/zImage` e antes de trocar os conjuntos,
  e relê do cartão. **Ligar por padrão e a primeira gravação num cartão real esperam o OK do usuário:** é área de boot do GA36 dele.
- **Recusa antes de enviar qualquer coisa:** se não houver ali uma imagem `ANDROID!`, se ela passar da partição (65536 setores) ou do
  início da `BOOT`, com `--own-only`, ou no GA36, que já grava a sua.
- **Se a releitura falhar no R36S:** ele continua ligando com o conjunto que tinha. O `push` para com erro e diz para não usar o cartão
  no GA36. A cadeia do R36S fica nos setores 64 a 405 e 16384 a 32767, longe dali.
- **Painel 2:** a imagem do painel 2 do mesmo build conta como certa.

### D26. O que acontece com `system/` quando o cartão muda de console
Lido no código em 2026-12-30, não provado nos aparelhos. Nada ali impede o outro console de ligar.
**Ao preparar um cartão, nunca copiar o `system/` inteiro de outro console** (coordenadora, 2026-12-30): nome, chave do SSH e pares ficam do console.
| Vale só para um console | Como |
|---|---|
| device tree do painel | um arquivo por aparelho (`etc/dtb-<soc>-<serial>.conf`) |
| estado da carga da bateria | `lume/charge-<console>.state` |
| pares do Bluetooth | pasta por adaptador: no outro console é preciso parear de novo |
| RetroArch (taxa da tela, atalhos) e motor gráfico do PSP | aplicados pelo console a cada abertura |

| Vai junto com o cartão | Efeito no outro console |
|---|---|
| brilho e volume | a mesma porcentagem; o volume tem a escala de cada placa, o brilho pode parecer diferente |
| cor da tela | a mesma, em outro painel: pode precisar de novo ajuste |
| overclock e Desempenho | **ligado num, fica ligado no outro**, cada um com o seu ponto de fábrica (muda com o D27: cada console com o seu) |
| hora | só anda para a frente: uma hora adiantada no cartão adianta o outro console, até o PC, o Wi-Fi ou a mão acertar |
| nome, Wi-Fi, código e chave do SSH, idioma, tema | iguais; com dois cartões copiados um do outro, os dois consoles ficam com o mesmo nome e a mesma chave |
| tempos das barras de progresso | errados no começo; aprendem de novo |
| opções e botões dos jogos | iguais |

### D27. Overclock e modo de energia por console
Pedido e aprovação da coordenadora (2026-12-30): o que se liga num console não deve valer no outro. O `power.conf` guarda overclock, Desempenho,
proteção da bateria, suspensão e perfis escritos à mão, que já são de um console só (os clocks são diferentes).
- **Decisão: o arquivo ativo continua `power.conf`, e o `lume-power` o troca no início.** `power.console` diz de quem ele é.
  Com outro console: `power.conf` vira `power-<dono>.conf`, o dono passa a ser este, e `power-<este>.conf` volta a ser `power.conf`.
- **Cartão de hoje, sem o dono anotado:** o arquivo é do primeiro console que iniciar com a imagem nova. Desde 2026-12-18 cada console tem
  o seu cartão, então ele acerta. Se não for o caso, o usuário liga de novo.
- **Console sem arquivo:** começa de fábrica, com overclock desligado e bateria protegida.
- **Tamanho:** só o `lume-power` muda (`pw_own_conf`). Launcher, `lume-run` e os testes de medida continuam no mesmo arquivo e formato.
- **Queda de energia:** o dono é gravado por último, e o arquivo deste console é copiado, não movido, até lá. Assim o original de cada
  um sempre existe, e um corte em qualquer passo termina certo no início seguinte, em qualquer um dos dois.
- **Dono desconhecido ou troca que falha:** vale o `power.conf` atual, e nenhum arquivo é apagado.
- **Custo no boot:** ler um arquivo pequeno, 0,6 ms no GA36 (média de mil leituras). Só o boot da troca grava no cartão.
- **Voltar à imagem anterior:** ela lê o `power.conf` do último console, como hoje.
- **Descartado, chave por console no mesmo arquivo:** a gramática muda no shell e no Rust, e toda linha (`overclock`, `overclock_system`,
  `overclock_game`, `performance*`) precisa dela. Mais código para o mesmo resultado, e a imagem anterior recusaria as linhas novas.
- **Fica de fora o cartão 2:** ele só pode desligar o overclock. O Desempenho de um jogo dele continua indo junto, sem passar do clock normal.
- **Prova:** `test_power_own_conf.py`, com ida e volta, corte e falha em cada passo; nos aparelhos, com os cartões novos.

## Onde cada emulador guarda saves e states (tarefa 1.2)

Níveis de prova: **[T]** testado no PC com os binários das duas imagens (qemu-user, armv7 e aarch64); **[C]** lido no
código; **[?]** em aberto. Nada aqui foi provado num console. Um sistema cuja cópia renomeada nunca foi aberta no teste
fica **recusado até ser provado**. Nos permitidos, o que a coluna Prova marca como **[C]** não foi exercitado: os jogos de
teste não gravavam aquele arquivo, e a 4.2 precisa de um teste para cada um. As decisões acima não foram mudadas; as
diferenças estão no fim da seção.

### Regras do RetroArch, para todos os cores
`<pasta>` é só o nome da pasta **imediata** da ROM, sem o sistema e sem o caminho. `<nome>` é o do arquivo aberto (o do
`.zip`, não o de dentro) até o último ponto.

- **[T]** Save em `saves/<pasta>/<nome>.srm`, state em `states/<pasta>/<nome>.state.auto`, foto com `.png` a mais. Direto em
  `roms/gba/`, `<pasta>` é `gba`; em `roms/gba/Box 2/`, é `Box 2`.
- **[C]** Os outros states são `.state` (posição 0) e `.stateN`. O que o core grava sozinho vai para a mesma `saves/<pasta>/`.
- **[T]** Arquivo único renomeado junto com save, state e foto: abre, usa os seus e não toca nos do original.
- **[T]** Conjunto `m3u` copiado inteiro para uma subpasta, sem renomear: abre, tem save e state próprios.
- **[T]** **Colisão:** duas subpastas de mesmo nome em sistemas diferentes dividem saves e states. O segundo jogo leu o save
  do primeiro.
- **[C]** O core de cada state fica em `system/lume/states/<sistema>.toml`, com o caminho relativo da ROM como chave. A cópia
  numerada precisa de uma chave nova, e a cópia entre cartões leva a linha.
- **[C]** O `<nome>.ldci` (último disco de um `m3u`, ao lado do save) guarda o caminho **absoluto** do disco. **Não copiar**:
  noutro cartão ou pasta ele só causa um aviso de erro. Sem ele, o jogo começa no disco 1.

### Tabela por sistema
"Padrão" quer dizer: `.srm`, states e fotos pelas regras acima. Entre cartões, `<pasta>` e `<nome>` nunca mudam. Um save ou
state avulso vai para a mesma `<pasta>` com o mesmo `<nome>`, e nunca por cima de um que já exista sem perguntar.

| Sistema | Arquivos além do padrão | Entre cartões | Cópia numerada no mesmo cartão | Save ou state avulso | Prova |
|---|---|---|---|---|---|
| NES, Mega Drive, GBA, PC Engine | nenhum | padrão | **permitir**, renomeando | padrão | [T] |
| SNES, GB, GBC | `.rtc` (relógio) | levar o `.rtc` | **permitir**, renomeando | `.srm` e `.rtc` juntos | [T]; `.rtc` [C] |
| Master System, Game Gear, SG-1000 | nenhum | padrão | **permitir**, renomeando | padrão | states [T]; `.srm` [C], mesmo core do Mega Drive |
| WonderSwan | `.rtc` | levar o `.rtc` | **permitir**, renomeando | `.srm` e `.rtc` juntos | states [T]; `.srm` e `.rtc` [C] |
| Neo Geo Pocket, Color | `<nome>.flash` no lugar do `.srm` | levar o `.flash` | **permitir**, renomeando | `.flash` | states e nome do `.flash` [T]; gravação [C] |
| Atari 2600 | só states | padrão | **permitir**, renomeando | só state | [T] |
| Tamagotchi | `<nome>.` + `tama`, `pdzsav`, `tgo`, `cnv`, `colsav`, `mtsav` ou `smsav`; reservas `.before`, `.damaged1` a `9` | levar o save e o `<rom>.key` | **permitir**, renomeando; o `.key` também | o save, sem as reservas | `.tama` e state [T]; resto [C] |
| Doom | pasta `saves/<pasta>/<nome>/` (`prboom.cfg`, `*.dsg`) | a pasta inteira | **permitir**, renomeando a pasta | a pasta inteira | pasta e state [T]; `.dsg` [C] |
| PlayStation | `pcsx-card2.mcd`: memory card 2, **de todos os jogos da pasta**; `.ldci` | padrão; o card 2 só se o destino não tem | **permitir**: arquivo único renomeado, conjunto em subpasta | `.srm`; nunca o card 2 | [T] |
| MSX, MSX2, ROM solta | `<nome>.sram`; `.cmos`, `S1985.SRAM` e outros **da máquina, de todos** | `.sram`; os da máquina só se o destino não tem | **permitir**, renomeando | `.sram` | `.sram`, `.cmos` e state [T]; outros [C] |
| MSX, MSX2, ROM em `.zip` | `.sram` com o nome do arquivo **de dentro** do zip | `.sram` pelo nome de dentro | **recusar**: o zip renomeado divide o `.sram` | `.sram` pelo nome de dentro | [T] |
| MSX, MSX2, disquete | `<disco com extensão>.sav` (o que o jogo gravou no disco) | levar o `.sav` | **permitir**: imagem solta renomeada com o `.sav`, conjunto em subpasta; em `.zip`, **recusar** | `.sav` | [T]; gravação pelo jogo [C] |
| ColecoVision | `.sram`, só nos cartuchos com memória; `SaveRam` não existe na máquina que usamos | como o MSX | **permitir**, renomeando; em `.zip`, **recusar**, como o MSX | como o MSX | [T]; `.zip` [C] |
| Mega 32X | nenhum | padrão | **permitir**, renomeando | padrão | [T] |
| Nintendo 64 | tudo num `.srm`; `<rom GB>.portN.sav` (Transfer Pak) | padrão | **permitir**, renomeando | padrão | [T]; Transfer Pak [C] |
| PC Engine CD | `.ldci` | padrão | **permitir**: arquivo único renomeado, conjunto em subpasta | `.srm` | [T] |
| Sega CD | `scd_U.brm`, `scd_E.brm`, `scd_J.brm` e `<N>bit_cart.brm`, **de todos os jogos da pasta** | `.brm` só se o destino não tem; senão, avisar | **recusar**: renomear divide a memória; a subpasta separa, mas falta provar | só states; nunca o `.brm` | [C] |
| Arcade, CPS1, CPS2, CPS3, Neo Geo | ver abaixo | com os zips pai e de BIOS | **recusar** | por romset | [T] e [C] |
| Saturn, GA36 | `<nome>.srm` de 64 KiB, um por jogo | padrão, **só entre GA36** | **permitir**: arquivo único renomeado, conjunto em subpasta | `.srm` | [T] |
| Saturn, R36S | `backup.bin` de todos; states por código do disco | ver Saturn | **recusar** | ver Saturn | [C] |
| PSP | por código do jogo | ver PSP | **recusar** | ver PSP | [C] |
| Ports, LÖVE | do próprio programa | ver Ports | **recusar** | não oferecer | [C]; LÖVE [T] |

**Os seis sistemas da 1.4 (2026-12-31).** Provados com os programas das duas imagens (Saturn só no GA36), com jogos e BIOS mínimos
feitos por nós e um disco livre. Em cada um: o jogo grava, a cópia recebe os arquivos renomeados e um save marcado, abre, mantém a
marca e carrega o próprio state; nenhum arquivo do original muda, nem quando o original é aberto de novo. A lista de arquivos que
o emulador abre em `saves/` e `states/` só tem os da cópia. No MSX sobram os da máquina (`.cmos` e `Pac.sram`), que já eram de
todos os jogos da pasta. Nada disso prova a imagem na tela de um jogo real, que fica para a 6.3.

### Arcade, CPS e Neo Geo
O nome do zip é o do romset, e o save usa o nome do romset **[C]**:

- **FBAlpha 2012:** `saves/<pasta>/<romset>.fs` e `.nv`.
- **FBNeo:** `saves/<pasta>/fbneo/<romset>` com `.fs`, `.nv`, `.hi`, `.memcard`, e o `shared.memcard`, de todos.
- **MAME 2003-Plus:** `saves/<pasta>/mame2003-plus/` com `nvram/`, `hi/`, `cfg/`, `memcard/`, `diff/`. O `cfg/default.cfg` é de
  todos.

**[T]** O zip renomeado não abre em nenhum dos três. Numa subpasta, com o nome original, abre e tem arquivos próprios, mas
o Neo Geo só abre com o `neogeo.zip` junto (e um clone precisa do zip pai **[C]**). **Recusar mesmo assim:** os zips
auxiliares apareceriam como jogos, o app não tem a tabela de pais, e o FBAlpha corta o caminho do `.fs` em 127
caracteres, o que grava com o nome errado **[T]**. Entre cartões vale o mesmo cuidado: sem o zip pai ou o de BIOS no
destino, o jogo não abre, e o app deve avisar.

### Saturn
- **Onde:** no R36S, `saves/saturn/.yabasanshiro/backup.bin` (8 MiB, todos os jogos) e, na mesma pasta, os states
  `<código>_<n>.yss` com `.png`. No GA36, `saves/<pasta>/<nome>.srm` (64 KiB, um por jogo).
- **Formato: o mesmo nos dois, muda o tamanho.** Só os bytes ímpares valem. Blocos de 64 bytes; o 0 tem o texto "BackUpRam
  Format" e o 1 não é usado. O primeiro bloco de um save tem o bit 7 ligado, o nome (11 letras), o idioma, o comentário
  (10), a data, o tamanho e a lista dos blocos dele. Não há índice, mapa de livres nem soma de verificação.
- **Dá para levar um save sem tocar nos outros? Sim, tecnicamente [T].** Um protótipo moveu 373 saves entre imagens feitas
  por nós, nos dois tamanhos e nos dois sentidos, e o código do próprio emulador leu todos. Regras: gravar num arquivo
  novo, reler e trocar no fim; usar **blocos seguidos**; recusar se faltar espaço ou se o nome já existir.
- **De qual jogo é cada save? Não dá para saber com certeza.** O save não tem o código do jogo. O nome é livre, um jogo pode
  ter vários, e discos e regiões podem usar o mesmo. Adivinhar pelo nome pode levar o save errado ou deixar um para trás.
- **Recomendação para a 4.2:** não extrair sozinho. Manter a D8 (inteiro se o destino não tem; senão, avisar antes). Se
  valer a pena, há dois caminhos gerais: o `saturn-run` anotar quais saves mudaram em cada sessão (não cobre os antigos),
  ou um `backup.bin` por jogo, como no GA36 (perde a leitura do save de outro jogo da série).
- **Nunca trocar o arquivo entre os consoles.** O core do GA36 recusa um maior que 64 KiB, formata e **grava por cima** [C].
- **Defeito nos dois emuladores:** com a memória fragmentada, um save de mais de uns 15 blocos pode ser gravado sobre outro,
  porque a continuação da lista é lida no bloco vizinho [C], confirmado com o código deles no PC [T]. A correção seria geral.

### PSP
Tudo em `saves/psp/ppsspp/PSP/`, lido no código **[C]**:

- **States:** `PPSSPP_STATE/<DISC_ID>_<DISC_VERSION>_<n>.ppst`, com a foto `.jpg`; `.undo.ppst` e `.undo.jpg` não precisam ir. O
  `load_undo.ppst` é de todos: não copiar.
- **Saves:** pastas `SAVEDATA/<nome do jogo><nome do save>`. O primeiro nome costuma ser o `DISC_ID`, e pode haver várias. Mas
  quem escolhe é o jogo: um pode usar outro prefixo ou ler o de outro título. Levar todas as que começam pelo código
  e, se não houver nenhuma, dizer que o save não foi achado.
- **Código:** `DISC_ID` do `PARAM.SFO`: em ISO, CSO e CHD, `PSP_GAME/PARAM.SFO` dentro do disco; em PBP, o SFO do arquivo. Um
  homebrew sem código válido recebe um inventado a partir do nome do arquivo ou da pasta.
- **Cópia numerada: recusar.** O código é o mesmo, então a cópia divide saves e states. No homebrew, renomear muda o código
  dos states, mas não a pasta do save.

### Ports e LÖVE
- **Um port do PortMaster não abre do cartão 2 hoje [C].** O `control.txt` fixa `/storage/roms`: o script procura a pasta dele no
  cartão 1, e não a acha ou, pior, abre e **grava** na cópia do cartão 1. Os ports glibc são recusados fora de
  `/storage/roms/ports` pelo `lume-glibc`. Também fixam o cartão 1 o `port-run`, o `pm_launch.txt` e o `port-home`.
- Só abre um programa que use a própria pasta. O cartão 2 precisa das opções de montagem do 1 (execução permitida).
  exFAT e FAT32 não têm links; os que o PortMaster cria ficam na RAM e apontam para o cartão, o que funciona.
- **Saves:** na pasta do port (vão com ela) ou em `~/.local/share` e `~/.config`, que o `port-home` guarda em
  `/storage/system/home`, no cartão 1, sem dizer de qual port são. Esses não podem acompanhar o jogo.
- **LÖVE:** abre de qualquer pasta. O save fica em `~/.local/share/love/<identidade>`; a cópia de um jogo que declara a
  identidade **divide** o save **[T]**. Pelo código, só o `port-run` liga a guarda do `~`, então o save do LÖVE pode se perder ao
  desligar se nenhum port foi aberto antes **[?]**: provar no console.
- **Cópia numerada: recusar.** Script, pasta e `port.json` citam o nome.

### Onde isto contradiz as decisões
- **D7, número livre:** não basta olhar o sistema. Para uma subpasta, o nome não pode existir em `saves/` nem em `states/`, em
  nenhuma pasta de ROM de **outro sistema**, nem ser igual ao id de um sistema.
- **D7, arquivo único:** renomear não separa o save no Sega CD nem no MSX em `.zip`. No PlayStation, o memory card 2 continua
  de todos os jogos da pasta.
- **D7, entre cartões:** "a cópia vale" depende dos zips auxiliares no arcade e não vale para ports.
- **D8:** o `backup.bin` não é o único arquivo de todos. O Sega CD, o memory card 2 e as máquinas do MSX precisam da mesma
  regra. Faltam também a pasta do Doom, o `.flash`, o `.sav` de disquete e a chave do core do state.
- **D5:** as pastas de saves por cartão não alcançam os saves de ports e LÖVE que ficam no `~`.
- **D9:** o `.srm` e os arquivos ao lado dele são um conjunto; trocar os nomes de todos antes de pôr a ROM.
- **D19:** "ports continuam abrindo" é falso hoje para os do PortMaster e os glibc.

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
