## ADDED Requirements

### Requirement: Ligação estável com o PC
Com um cabo e uma porta que passam sem erro no teste de referência, a ligação USB entre o console e o PC MUST se
manter sem desconexão e sem parar de responder, tanto parada quanto com tráfego.

#### Scenario: Ligado e parado
- **WHEN** o console fica 10 minutos ligado ao PC sem tráfego
- **THEN** o PC não registra desconexão nem `NETDEV WATCHDOG`, e o console responde ao primeiro acesso

#### Scenario: Cópia de arquivos
- **WHEN** 500 MB são copiados em cada sentido pela rede do cabo
- **THEN** a cópia termina com checksum igual e sem desconexão

#### Scenario: Cabo retirado e ligado de novo
- **WHEN** o cabo é retirado e ligado de novo 10 vezes, com o console ligado
- **THEN** o PC alcança o console em até 10 s em todas as vezes, sem reiniciar o console

### Requirement: Recuperação do USB travado
Quando o controlador USB parar de responder com um PC ligado, o console MUST tentar recuperar a ligação sozinho,
sem reiniciar o sistema nem fechar o jogo. As tentativas MUST ter espera crescente e limite. A recuperação
MUST NOT agir com a rede do cabo funcionando, durante uma partida ou procura entre consoles, no papel host nem com o
console dormindo.

#### Scenario: Controlador travado
- **WHEN** o controlador trava com o PC ligado na porta OTG
- **THEN** o console volta a aparecer no PC em até 30 s, sem reiniciar

#### Scenario: Só o carregador ligado
- **WHEN** só o carregador está ligado, na porta DC
- **THEN** as tentativas param no limite, e o jogo e o launcher não são afetados

#### Scenario: Partida entre consoles
- **WHEN** há uma partida ou procura em andamento pelo cabo
- **THEN** a recuperação não mexe na porta

### Requirement: Registro das falhas do USB
O console MUST registrar no `events.log`, em inglês, cada travamento percebido, cada tentativa de recuperação e o
resultado, sem repetir a mesma linha enquanto nada muda.

#### Scenario: Travamento recuperado
- **WHEN** o USB trava e a recuperação funciona
- **THEN** o `events.log` mostra o travamento, a tentativa que funcionou e o tempo sem ligação

#### Scenario: Travamento sem recuperação
- **WHEN** todas as tentativas falham
- **THEN** o `events.log` registra uma linha `usb FAIL` com o estado do controlador
