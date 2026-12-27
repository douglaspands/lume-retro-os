# Jogar com outro console

> **Em teste.** O jogo com outro console está pronto no sistema e ainda está sendo provado nos consoles. Algumas telas e mensagens podem mudar.

Dois consoles com o Lume, ligados por um **cabo USB-C para USB-C** na porta OTG de cada um, jogam juntos. Para quem joga, o jeito é um só, qualquer que seja o console emulado:

- **Game Boy, Game Boy Color e Game Boy Advance**: o cabo faz o papel do cabo link de antigamente. Cada console roda o **seu** jogo e o **seu** save; podem ser jogos diferentes que conversam (as trocas entre versões de uma mesma série, por exemplo). A ligação acontece quando o jogo entra no modo de link dele.
- **Os outros (NES, Super Nintendo, Mega Drive, PC Engine, arcade, Nintendo 64...)**: os dois rodam o **mesmo** jogo; cada console é um jogador (quem hospeda é o jogador 1). O save do segundo console não muda. O Super Nintendo também funciona entre um GA36 e um R36S.

As telas dizem só "jogar com outro console".

## Os passos

1. **Ligue o cabo USB-C** nas portas OTG dos dois consoles. O R36S alimenta o cabo; com dois R36S, o primeiro que procurar. O GA36 não alimenta o cabo. O R36S também procura o outro console sozinho, de tempos em tempos (em teste).
2. **Abra o jogo e chame o outro console**, de um destes jeitos:
   - no launcher, no [menu do jogo](pt-Menu-do-jogo): **Jogar com outro console** (aparece com o modelo do outro console à direita);
   - com o jogo aberto, no [menu do Fn](pt-Menu-do-Fn-durante-o-jogo): **Chamar outro console** (ou **Procurar outro console**, se o outro ainda não foi achado no cabo).
3. **O outro console recebe o convite** e escolhe **Aceitar**. Se ele tiver mais de um jogo que se liga, escolhe com qual.
4. **Os dois guardam uma cópia do save** e a partida começa. Toda partida roda no **modo desempenho** nos dois consoles, e o modo volta à sua escolha quando ela acaba.
5. **Para terminar**, feche o jogo ou tire o cabo: cada um segue sozinho, com um aviso.

## Game Boy, Game Boy Color e Game Boy Advance: a ligação é automática

Nesses sistemas não precisa convidar ninguém: com o jogo aberto nos dois consoles e o cabo ligado, a partida **começa sozinha** quando **os dois jogos entram no menu de link** (a sala de ligação do próprio jogo). Não aparece tela nenhuma e o jogo não reinicia; o aviso "Ligado" confirma.

- Alguns jogos pedem para escolher o modo de ligação. Escolha o de vários cartuchos (em alguns jogos, a opção se chama **Multipak link**); o modo de um cartucho só é o da próxima seção.
- Se a ligação demorar, a linha **Procurar outro console** do [menu do Fn](pt-Menu-do-Fn-durante-o-jogo) procura o outro console no cabo na hora.
- Os sistemas que não são Game Boy usam o convite dos passos acima.

## Os consoles novos

> **Em teste.**

| Console | Como se liga |
|---|---|
| Neo Geo Pocket e Neo Geo Pocket Color | pelo cabo link do portátil: cada um com o seu jogo, e a ligação começa sozinha quando o jogo entra no menu de ligação. Um preto e branco se liga com um Color |
| WonderSwan e WonderSwan Color | o mesmo, pelo cabo do WonderSwan |
| MSX, MSX2 e ColecoVision | pelo convite, os dois com o mesmo jogo; o jogo reabre para a partida e cada um joga com o seu controle (e o seu [mapa de botões](pt-Menu-do-Fn-durante-o-jogo)) |

No MSX e no ColecoVision, os dois consoles também precisam ter as mesmas BIOS (ou nenhum dos dois ter) e as mesmas opções do emulador; senão aparece **BIOS diferentes** ou **Opções diferentes**. O Tamagotchi não se liga a outro console.

## Convite com um jogo aberto

O convite chega mesmo que o outro console esteja no meio de um jogo, qualquer que seja. O jogo dele pausa e a pergunta aparece por cima:

![Convite por cima de um jogo](images/pt/ingame-link-invited.png)

**Recusar** (com o foco; B também) continua o jogo. **Aceitar** fecha esse jogo, como pelo menu, e abre o jogo do convite. Se não houver um jogo que se ligue, aparece **Nenhum jogo para esta partida**.

## Pelo launcher

No [menu do jogo](pt-Menu-do-jogo), **Jogar com outro console** aparece mesmo antes de o outro console ser achado: aí o Lume procura pelo cabo por até 25 segundos e convida sozinho quando o outro responde. No GA36, procure também no outro console, porque o GA36 não alimenta o cabo.

![Jogar com outro console no menu do jogo](images/pt/link-game-menu.png)

Quem convida vê **Convite enviado**, com Cancelar:

![Convite enviado](images/pt/link-waiting.png)

O outro console vê o convite por cima de qualquer tela, com o foco em **Recusar** (B também recusa):

![Convite recebido](images/pt/link-invite.png)

Se ele tem um jogo com o mesmo nome, **Aceitar** entra direto nele. Só quando não tem, escolhe entre os jogos que se ligam:

![Com qual jogo](images/pt/link-pick.png)

Se o outro não aceitar, **Convidar de novo** ou **Voltar**:

![Convite não aceito](images/pt/link-refused.png)

## Com o jogo aberto, pelo menu do Fn

Com outro console no cabo, o menu do Fn tem **Chamar outro console**, com o modelo dele:

![Chamar outro console](images/pt/ingame-call.png)

![Esperando a resposta](images/pt/ingame-call-wait.png)

Sem outro console achado, a linha é **Procurar outro console**: o console procura pelo cabo por até 20 segundos.

![Procurar outro console](images/pt/ingame-find.png)

![Procurando pelo cabo](images/pt/ingame-find-wait.png)

Aceito, o aviso confirma e o jogo segue (em alguns sistemas o jogo reabre no mesmo ponto):

![Ligado](images/pt/ingame-link-on.png)

## Entrar sem o jogo (Game Boy Advance, um cartucho só)

Alguns jogos de Game Boy Advance têm o modo de **um cartucho só**: um console tem o jogo e o outro recebe o programa pelo cabo, como um GBA sem cartucho. Aqui o segundo console **não precisa ter o jogo**.

1. No console que **tem** o jogo: menu do jogo, **Jogar com outro console** (ou **Chamar outro console**, no menu do Fn).
2. No outro console: **Aceitar** e, na pergunta, **Entrar sem o jogo** (se ele tiver outros jogos de GBA, a opção vem na lista, antes de Recusar).
3. No console que tem o jogo, quando ele abrir, entre no modo de um cartucho só do jogo e inicie o envio.
4. Espere: o jogo vem pelo cabo em uns **2 minutos**, e então os dois jogam.

![Entrar sem o jogo?](images/pt/link-no-game.png)

- O console sem o jogo precisa do arquivo **`gba_bios.bin`** na pasta `bios` do cartão dele (só ele). Sem a BIOS, nada abre: aparece o aviso **Falta a BIOS do GBA** e o console que convidou vê a recusa.
- Os dois consoles ficam no modo desempenho desde que o jogo abre, porque o envio é longo.
- O console sem o jogo não guarda nada no cartão: o programa que ele recebeu some quando o jogo fecha.

![Falta a BIOS do GBA](images/pt/link-no-bios.png)

## Durante a partida

- O menu do Fn **não pausa** o jogo (o outro jogador continua) e não tem Reiniciar nem Carregar estado. Gravar estado continua valendo.
- Carregar estado e o menu do RetroArch não valem na partida: aparece o aviso "Não vale na partida".
- Se o outro console sair ou o cabo cair, o aviso diz isso e o jogo continua só no seu console, **em velocidade normal** (o modo desempenho da partida acaba junto com ela).

![Menu na partida](images/pt/ingame-link-menu.png)

![O outro console desconectou](images/pt/ingame-link-lost.png)

## Mensagens que podem aparecer

| Mensagem | O que fazer |
|---|---|
| **O … está em outro jogo** | convide de novo quando o outro jogador voltar ao menu |
| **Estes jogos não se ligam** | o outro console não tem um jogo que se ligue a este |
| **Cartão cheio** | libere espaço: a partida não abre sem a cópia do save |
| **O … precisa ser atualizado** | os dois consoles precisam da mesma versão do Lume |
| **O cabo está sem energia** | passe o adaptador USB para o outro console ou ligue um hub com fonte |
| **Falta a BIOS do GBA** | copie `gba_bios.bin` para a pasta `bios` do cartão do console que entra sem o jogo |

## O que é preciso

- Os dois consoles com a mesma versão do Lume.
- Nos sistemas que não são Game Boy, o mesmo jogo nos dois, com o mesmo emulador.
- Sega CD e PlayStation estão com a partida **pausada**: o console que hospeda ainda não chega à velocidade cheia, então a opção não aparece nesses jogos.
- Um jogo LÖVE que tenha partida em rede usa o mesmo convite.
- Se você escolheu para um jogo um emulador que não faz partida, a partida usa o emulador do sistema; jogando sozinho, vale a sua escolha.

Se o seu progresso estragar, volte o save pelas [cópias do save](pt-Save-states-e-copias-do-save).

Sem um cabo entre os consoles, dá para jogar pelos cabos de um PC: ver [Jogar com outro console pelo PC](pt-Jogar-com-outro-console-pelo-PC).
