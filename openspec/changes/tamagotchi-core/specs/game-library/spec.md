# Spec Delta

## ADDED Requirements

### Requirement: Sistema Tamagotchi no RetroArch
A distro MUST ter o sistema Tamagotchi com a pasta `roms/tamagotchi/` e pelo menos as extensões `.b`, `.bin`, `.rom`, `.zip` e `.7z`, nos dois consoles, com cor própria nos temas coloridos. O Tamagotchi P1 MUST funcionar. Nenhum arquivo de BIOS MUST ser exigido. A imagem MUST ter um só core de Tamagotchi. A pasta MUST ser criada no boot, e o sistema MUST NOT aparecer no launcher sem nenhum jogo.

#### Scenario: P1 zipado
- **WHEN** o usuário põe um `.zip` com a ROM do Tamagotchi P1 em `roms/tamagotchi/`
- **THEN** o Tamagotchi aparece no launcher e abre com imagem, som e controle, sem configuração

### Requirement: Lista de modelos de Tamagotchi testados
O `LEIA-ME.txt` e o catálogo MUST dizer, por modelo de aparelho e por console, o que foi aprovado, o que falhou e o que não foi testado. Um modelo sem prova MUST NOT aparecer como aprovado.

#### Scenario: Modelo não testado
- **WHEN** o usuário procura no `LEIA-ME.txt` um modelo que não foi testado
- **THEN** o texto diz que ele não foi testado

### Requirement: Progresso do Tamagotchi gravado sozinho
O progresso MUST ser gravado sem ação do usuário, pelo menos a cada minuto e ao fechar, e o jogo MUST voltar desse ponto ao abrir. Um save estragado MUST NOT impedir o jogo de abrir nem ser apagado.

#### Scenario: Fechar e abrir
- **WHEN** o usuário fecha o Tamagotchi pelo menu do sistema e o abre de novo
- **THEN** o bichinho volta do ponto em que estava ao fechar

#### Scenario: Bateria acaba
- **WHEN** o console perde a energia com o Tamagotchi aberto há mais de dois minutos
- **THEN** ao abrir de novo, o bichinho volta de um ponto no máximo um minuto antes da queda

### Requirement: O Tamagotchi vive pelo relógio do console
De fábrica, ao abrir, o jogo MUST processar o tempo em que ficou fechado, numa etapa da tela de abertura, antes de aparecer. O tempo parado no menu ou com o console suspenso MUST ser processado ao voltar, antes de aceitar os botões. De uma ausência de mais de dois dias, MUST valer um dia inteiro mais o resto do último. Uma opção MUST permitir parar o tempo. Um relógio que voltou no tempo MUST NOT mudar o bichinho, e uma hora acertada MUST NOT fazer o mesmo tempo ser vivido duas vezes.

#### Scenario: Uma hora fora
- **WHEN** o usuário fecha o Tamagotchi P1 e o abre uma hora depois
- **THEN** o bichinho passou por uma hora de vida

#### Scenario: Hora acertada com o jogo aberto
- **WHEN** a hora do console estava atrasada e o Wi-Fi a acerta com o jogo aberto
- **THEN** o bichinho vive só o que faltava

### Requirement: Tamagotchi só abre com a hora certa
Com a hora do console nunca acertada, ou perdida porque a bateria acabou, o launcher MUST mostrar um aviso no lugar do jogo e MUST NOT abri-lo. O aviso MUST oferecer o acerto da hora. Acertada a hora por qualquer fonte, o jogo MUST abrir. Os outros sistemas MUST NOT ser afetados.

#### Scenario: Bateria acabou
- **WHEN** o console liga depois de a bateria acabar, sem Wi-Fi, e o usuário abre o Tamagotchi
- **THEN** o aviso aparece, com "Acertar a hora" e "Agora não", e o jogo não abre

### Requirement: Controle e velocidade do Tamagotchi
Os três botões do aparelho MUST ficar em Y, B e A, da esquerda para a direita. Os modelos aprovados MUST rodar em velocidade cheia, sem falha de som, sem frequência mínima fixa do processador.

#### Scenario: Botões do aparelho
- **WHEN** o usuário aperta Y, B e A
- **THEN** o Tamagotchi recebe o botão da esquerda, o do meio e o da direita

#### Scenario: Velocidade cheia
- **WHEN** um modelo aprovado roda por 5 minutos no console em que foi aprovado
- **THEN** a velocidade fica em pelo menos 95% da nominal e o som não falha
