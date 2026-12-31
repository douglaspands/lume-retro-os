# Configurações

Abra pelo ícone da engrenagem no fim do Dock, ou pelo **menu do sistema** (toque no Fn → Configurações).

A lista fica à esquerda; à direita, o painel do item em foco mostra o valor ou o que o item faz. Na lista, ▲ ▼ escolhem o item e **A** ou ▶ entram no painel; no painel, ▲ ▼ trocam a linha, ◀ ▶ mudam o valor, **A** executa e **B** volta à lista. **B** na lista volta à tela de onde as Configurações foram abertas.

Desligar, Reiniciar e Suspender não ficam aqui: estão no [menu do sistema](pt-Primeiros-passos-e-botoes) e no botão de energia.

## Wi-Fi

O Wi-Fi precisa de um adaptador USB de Wi-Fi na porta OTG; sem ele, o painel diz "Nenhum adaptador Wi-Fi" e aparece sozinho quando você conecta um.

![Wi-Fi](images/pt/settings-wifi.png)

- **Wi-Fi**: liga e desliga.
- **Conectado**: a rede atual, com o sinal e o endereço.
- **Redes salvas** e **Redes próximas**: **A** numa rede conecta (pede a senha numa rede protegida), desconecta ou esquece.
- **Adicionar rede**: por **Botão WPS do roteador** (aperte o botão do roteador; o Lume espera até 2 min) ou por **Arquivo no cartão**.
- **Esquecer todas as redes**: apaga as senhas salvas.

A senha se digita com o teclado na tela; um teclado USB ou Bluetooth também digita.

![Teclado da senha](images/pt/settings-wifi-keyboard.png)

**Pelo cartão, sem digitar:** no PC, crie um arquivo `.txt` na pasta `ROMS/system/network/` com duas linhas, `rede = NomeDaRede` e `senha = asenha`. O Lume lê o arquivo ao abrir o painel e ao ligar o Wi-Fi, salva a rede, conecta e apaga o arquivo.

![Adicionar pelo cartão](images/pt/settings-wifi-card.png)

**SSH pela rede** (para quem usa o terminal, desligado de fábrica): no painel do Wi-Fi, ligado, mostra o comando e um código para entrar no console pelo PC na mesma rede.

## Bluetooth

Também precisa de um adaptador USB. Feito para fones e controles.

![Bluetooth](images/pt/settings-bluetooth.png)

- **Bluetooth**: liga e desliga. Ao ligar, reconecta sozinho o último fone e os controles.
- **Parear fone** / **Parear controle**: ponha o aparelho em modo de pareamento (em geral, segure o botão até a luz piscar) e o Lume pareia o primeiro que achar, sem escolher na lista.
- **Pareados**: **A** conecta, desconecta ou esquece.
- **Procurar aparelhos**: a busca dura 15 s, com os fones primeiro; **A** num aparelho encontrado pareia.
- **Esquecer todos os aparelhos**: recomeça do zero.

![Aparelhos encontrados](images/pt/settings-bluetooth-found.png)

Com um fone conectado, o som vai para ele. Um controle conectado vira o próximo jogador. Os pareamentos ficam no cartão.

## Idioma

Português (Brasil), English ou Español. Vale para o launcher, para o RetroArch e para as mensagens do sistema na tela.

![Idioma](images/pt/settings-language.png)

## Tema

**Lume** (o padrão), **Lume Marcas** (cada console na cor da marca, com os logos que você puser em `ROMS/system/lume/themes/lume-marcas/icons/<sistema>.color.png`), **Escuro** e **Claro**.

![Tema](images/pt/settings-theme.png)

## Tela

- **Modo leve**: sem animações nem transparência.
- **Mostrar relógio**: mostra a hora no topo. O relógio só aparece depois que a hora for acertada.

![Tela](images/pt/settings-display.png)

## Acertar a hora

Acerte a data e a hora do console aqui. Enquanto a hora não for acertada, o relógio não aparece.

![Acertar a hora](images/pt/settings-time.png)

**A** abre os campos de data e hora: **▲ ▼** mudam o valor, **◀ ▶** trocam de campo, **L1 / R1** saltam. **A** pede a confirmação ("Acertar" em cima, Cancelar com o foco).

![Mudando a hora](images/pt/settings-time-set.png)

## Volume

◀ ▶ ajustam. Os botões de volume fazem o mesmo em qualquer tela.

![Volume](images/pt/settings-volume.png)

## Brilho

◀ ▶ ajustam (Fn + Volume faz o mesmo em qualquer tela). **Recomeçar o aprendizado** apaga o limite de brilho que este aparelho aprendeu. No GA36, a faixa mais alta aparece em âmbar: ali o painel pode quebrar a imagem.

![Brilho](images/pt/settings-brightness.png)

## Energia

![Energia](images/pt/settings-energy.png)

| Linha | O que faz |
|---|---|
| **Proteção da bateria** | ligada (de fábrica), a carga para no nível escolhido com o console ligado, e um pouco antes do cheio com ele desligado; desligada, carrega até 100% |
| **Parar a carga em** | o nível em que a carga para |
| **Desligar com bateria crítica** | ligado, desliga sozinho com a bateria quase no fim |
| **Overclock** | mais desempenho nos jogos (os clocks de fábrica), mais calor e menos bateria; desligado de fábrica. Cada jogo pode ter o seu no [menu do jogo](pt-Menu-do-jogo) |
| **Modo desempenho** | processador sempre no máximo nos jogos: mais calor e bem menos bateria |
| **Suspender sem uso** | suspende sozinho com o launcher parado (nunca num jogo nem com o cabo do PC) |
| **Suspender depois de** | 5, 10, 15 ou 30 min |

![Suspender sem uso](images/pt/settings-energy-idle.png)

## Sistema

Modelo, CPU (clock e temperatura), memória, a memória do próprio launcher e o espaço do cartão. Só mostra valores.

![Sistema](images/pt/settings-system.png)

## Sobre

O sistema, a versão (o build), o modelo, o kernel, as versões das bibliotecas principais (SDL, Mesa, RetroArch, Alpine) e da base dos ports. **Todos os pacotes** abre a lista de todos os pacotes instalados (▲ ▼, L1 / R1 de 10 em 10, B volta).

![Sobre](images/pt/settings-about.png)

![Todos os pacotes](images/pt/settings-about-packages.png)

## Cartão

![Cartão](images/pt/settings-card.png)

- **Espaço livre** na partição dos jogos.
- **Última otimização** e **Última verificação**: o boot em que aconteceram e o quanto foi liberado.
- **Otimizar agora**: o console reinicia, otimiza o cartão e repara a partição do sistema antes de abrir os jogos. Pede confirmação.

![Otimizar agora](images/pt/settings-card-optimize.png)

- **Expandir até o fim do cartão**: aparece quando sobra espaço sem uso depois da partição dos jogos (por exemplo, ao passar o Lume para um cartão maior). O console reinicia e a partição dos jogos cresce até o fim; jogos e saves continuam como estão.

![Expandir](images/pt/settings-card-expand.png)

![Confirmação de expandir](images/pt/settings-card-expand-confirm.png)

### Cartão 2 (slot 2)

Com um cartão exFAT ou FAT32 no **slot 2**, os jogos de `roms/<console>/` dele entram na mesma lista, e o painel mostra o cartão 2:

- **Livre no cartão 2**: o espaço livre dele.
- **Remover cartão 2 com segurança**: grava o que falta e libera o cartão. **Só tire quando aparecer "Já pode tirar o cartão 2".** Com um jogo aberto, uma cópia ou o PC usando o cartão, ele continua em uso e o aviso diz o motivo. Se uma gravação falhou, o aviso pede para **gravar de novo** no jogo antes de remover. Desligar o console também libera o cartão.
- **Usar o cartão 2 de novo**: para quem liberou e não tirou.
- Quando o cartão não pode ser usado, a linha "Cartão 2" diz o motivo ("Formato não aceito", "Tamanho errado", "Com defeito", "Identificador repetido", "Só leitura", "Erro de leitura", "Cheio"...) e a nota do pé diz o que fazer. Nada é apagado sem você pedir. Num cartão cheio, libere pelo menos 100 MB num PC.

**Avisos.** Ao pôr o cartão, o console diz quantos jogos entraram na lista. Um cartão tirado sem remover é avisado; se havia um jogo dele aberto, o jogo fecha e **vale o último save gravado no cartão**.

**Cartão com defeito.** Depois de cada jogo do cartão 2, o console confere se o cartão ainda grava e lê. Se não, os jogos dele saem da lista e o aviso diz que o **último save pode não ter sido gravado**. Se o cartão falhar só por um instante numa gravação, o jogo continua e o aviso pede para **gravar de novo**. Com um cartão que já deu um desses avisos, copie os saves para outro lugar e troque o cartão.

**Reparo.** Um cartão tirado sem remover é verificado na volta. Se o reparo tirar ou mudar arquivos de saves ou states, o aviso diz quantos e onde está a cópia feita antes, na pasta `recovery/` do cartão 1, ou que não há cópia. A cópia só é apagada por você.

### Formatar cartão 2

- **Formatar cartão 2**: deixa o cartão do **slot 2** vazio e pronto para receber jogos, em exFAT. Serve também para um cartão que o console não leu. **Apaga tudo** nele, e não dá para recuperar. A pergunta diz quantos jogos e saves há no cartão ("Formatar e apagar tudo" em cima, Cancelar com o foco). No fim, o cartão já fica em uso, com as pastas `roms/`, `bios/`, `saves/` e `states/`.
- O cartão formatado assim **não liga o console**: para isso, use "Instalar no cartão 2".
- Se a formatação parar no meio, o cartão pode ficar sem leitura até ser formatado de novo. Nada muda no cartão do sistema.

### Instalar no cartão 2

- **Instalar no cartão 2**: aparece com um cartão no **slot 2**, em uso ou não (menos com o identificador repetido). **Apaga tudo** no cartão 2 e instala nele o Lume dos dois consoles, com uma partição de jogos vazia até o fim. Nada dos jogos, saves ou configurações do cartão do sistema vai junto. Pede confirmação ("Formatar e instalar" em cima, Cancelar com o foco) e mostra o progresso. No fim, o cartão 2 já dá boot no slot 1 do GA36 e do R36S.

![Instalar no cartão 2](images/pt/settings-card2.png)

![Confirmação do cartão 2](images/pt/settings-card2-confirm.png)

![Progresso](images/pt/task-card2.png)

![Cartão 2 pronto](images/pt/settings-card2-ok.png)

Se der errado ("Cartão 2 pequeno demais", "Cartão 2 em uso", "Falha ao gravar no cartão 2"...), nada muda no cartão do sistema.

## USB

- **Acesso do PC pelo cabo**: ligado (de fábrica), um PC no cabo USB vê os arquivos e entra no sistema deste console. Desligado, o cabo serve só para jogar com outro console. Muda na hora, sem confirmação.
- **Endereço**: o endereço do console na rede do cabo.

![USB](images/pt/settings-usb.png)

Para religar sem a tela: ponha o cartão no PC e apague a linha `usb_ssh = false` de `ROMS/system/lume/settings.toml`.

## Games

- **Atualizar listas**: lê de novo as pastas dos jogos (depois de copiar jogos pelo cabo, por exemplo).
- **Menu completo**: desligado, o menu do RetroArch fica escondido durante o jogo. Ligar pede confirmação e avisa que uma mudança errada no RetroArch afeta todos os jogos; vale a partir do próximo jogo e libera **Abrir o RetroArch** (o menu do RetroArch sem jogo) e os avisos do RetroArch.

![Games](images/pt/settings-games.png)

![Ligar o menu completo](images/pt/settings-games-full-menu.png)

## Configuração de fábrica

Para voltar tudo ao de fábrica, apague pelo PC a pasta `ROMS/system/` do cartão. Os jogos e os saves ficam.
