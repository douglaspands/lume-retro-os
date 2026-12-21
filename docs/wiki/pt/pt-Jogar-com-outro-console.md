# Jogar com outro console

> **Em teste.** O jogo com outro console está pronto no sistema e ainda está sendo provado nos consoles. Algumas telas e mensagens podem mudar.

Dois consoles com o Lume, ligados por um **cabo USB-C para USB-C** na porta OTG de cada um, jogam juntos. Para quem joga, o jeito é um só, qualquer que seja o console emulado:

- **Game Boy, Game Boy Color e Game Boy Advance**: o cabo faz o papel do cabo link de antigamente. Cada console roda o **seu** jogo e o **seu** save; podem ser jogos diferentes que conversam (as trocas entre versões de uma mesma série, por exemplo). A ligação acontece quando o jogo entra no modo de link dele.
- **Os outros (NES, Super Nintendo, Mega Drive, PC Engine, PlayStation, arcade, Nintendo 64...)**: os dois rodam o **mesmo** jogo; cada console é um jogador (quem hospeda é o jogador 1). O save do segundo console não muda.

As telas dizem só "jogar com outro console".

## Os passos

1. **Ligue o cabo USB-C** nas portas OTG dos dois consoles. O R36S alimenta o cabo; com dois R36S, o primeiro que procurar. O GA36 não alimenta o cabo.
2. **Abra o jogo e chame o outro console**, de um destes jeitos:
   - no launcher, no [menu do jogo](pt-Menu-do-jogo): **Jogar com outro console** (aparece com o modelo do outro console à direita);
   - com o jogo aberto, no [menu do Fn](pt-Menu-do-Fn-durante-o-jogo): **Chamar outro console** (ou **Procurar outro console**, se o outro ainda não foi achado no cabo).
3. **O outro console recebe o convite** e escolhe **Aceitar**. Se ele tiver mais de um jogo que se liga, escolhe com qual.
4. **Os dois guardam uma cópia do save** e a partida começa. Durante a partida, os consoles ficam no modo desempenho.
5. **Para terminar**, feche o jogo ou tire o cabo: cada um segue sozinho, com um aviso.

No Game Boy Advance, a ligação também acontece **sozinha**: com o jogo aberto nos dois, ligar o cabo e entrar no modo de link do jogo basta.

## Pelo launcher

![Jogar com outro console no menu do jogo](images/pt/link-game-menu.png)

Quem convida vê **Convite enviado**, com Cancelar:

![Convite enviado](images/pt/link-waiting.png)

O outro console vê o convite por cima de qualquer tela, com o foco em **Recusar** (B também recusa):

![Convite recebido](images/pt/link-invite.png)

Com mais de um jogo que se liga, ele escolhe:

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

## Durante a partida

- O menu do Fn **não pausa** o jogo (o outro jogador continua) e não tem Reiniciar nem Carregar estado. Gravar estado continua valendo.
- Carregar estado e o menu do RetroArch não valem na partida: aparece o aviso "Não vale na partida".
- Se o outro console sair ou o cabo cair, o aviso diz isso e o jogo continua só no seu console.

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

## O que é preciso

- Os dois consoles com a mesma versão do Lume.
- Nos sistemas que não são Game Boy, o mesmo jogo nos dois, com o mesmo emulador.
- Mega Drive, Master System, SG-1000 e Sega CD, por enquanto, só entre dois consoles do mesmo modelo (dois GA36 ou dois R36S).

Se o seu progresso estragar, volte o save pelas [cópias do save](pt-Save-states-e-copias-do-save).

Sem um cabo entre os consoles, dá para jogar pelos cabos de um PC: ver [Jogar com outro console pelo PC](pt-Jogar-com-outro-console-pelo-PC).
