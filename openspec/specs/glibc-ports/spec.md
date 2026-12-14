# glibc-ports Specification

## Purpose

Isolar os ports glibc do PortMaster das bibliotecas musl do sistema: no namespace do `lume-glibc`, o loader glibc só acha a base glibc, os runtimes montados e a pasta do port, e uma biblioteca que falte faz o port sair com a mensagem do loader no log, em vez de cair com SIGSEGV por carregar uma biblioteca musl (P-139, change `glibc-port-isolation`).

## Requirements

### Requirement: Port glibc nunca carrega biblioteca musl
No namespace de um port glibc, o loader glibc MUST achar só as bibliotecas da base glibc, dos
runtimes montados e da pasta do port. As bibliotecas musl do sistema MUST continuar visíveis
para os programas musl do mesmo port, como o shell do script, as ferramentas e o runtime.

#### Scenario: Biblioteca que falta à base
- **WHEN** um programa glibc do port pede uma biblioteca que não está na base, nem no runtime, nem na pasta do port, e o Alpine tem uma com o mesmo nome
- **THEN** o programa não a carrega: sai com a mensagem do loader que diz qual biblioteca não foi achada, sem SIGSEGV

#### Scenario: Programa musl do port
- **WHEN** o script do port roda o shell e as ferramentas do sistema no mesmo namespace
- **THEN** eles abrem com as bibliotecas musl do Alpine, como fora do namespace

#### Scenario: Ports que já abrem
- **WHEN** um port glibc que já abria (Apotris, Starcatcher com o runtime `frt`, GZDoom em OpenGL e em Vulkan) é aberto
- **THEN** ele abre e roda como antes, nos dois consoles em que existe

### Requirement: Biblioteca ausente vira evento
Quando um port glibc sai porque o loader não achou uma biblioteca, o sistema MUST gravar uma
linha no log de eventos. A linha MUST trazer o nome da biblioteca e MUST NOT trazer o nome do
jogo nem o caminho do port.

#### Scenario: Evento da biblioteca ausente
- **WHEN** um port glibc sai pela falta de uma biblioteca
- **THEN** o `events.log` tem uma linha `ports FAIL` com o nome da biblioteca, e nenhum nome de jogo
