# Spec Delta

## Purpose

Define o driver de vídeo aberto do Lume: a pilha do Mesa com os patches numerados `lume-gpu` por
console, o Vulkan do R36S, o corpus de shaders, a comparação com o compilador da ARM só pela saída
e o portão de qualidade de cada patch.

## ADDED Requirements

### Requirement: Mesa próprio com patches numerados
Os consoles MUST usar o Mesa do `aports/mesa`, com o fonte do upstream fixado por versão e
checksum e intacto, e as mudanças do projeto MUST vir só como patches numerados `lume-gpu`. Os
drivers MUST ser os mainline: `lima` no GA36 e `panfrost` no R36S.

#### Scenario: Origem do Mesa na imagem
- **WHEN** a imagem `console` é inspecionada
- **THEN** os pacotes do Mesa vêm do repositório local do projeto, na versão fixada do `aports/mesa`, e a lista de patches aplicados é a da série `lume-gpu`

#### Scenario: Fonte do upstream intacto
- **WHEN** o fonte do Mesa é baixado no build
- **THEN** o checksum confere com o fixado no `aports/mesa` antes de qualquer patch

### Requirement: APIs gráficas por console
O R36S MUST oferecer GLES pelo `panfrost` e Vulkan pelo PanVK. O GA36 MUST oferecer só GLES 2
pelo `lima`, porque a Mali-400 não tem o que o Vulkan exige, e MUST NOT anunciar um driver Vulkan.

#### Scenario: Vulkan no R36S
- **WHEN** o `vulkaninfo` roda no R36S
- **THEN** ele lista o dispositivo da Mali-G31 pelo PanVK

#### Scenario: Sem Vulkan no GA36
- **WHEN** um programa procura um dispositivo Vulkan no GA36
- **THEN** nenhum dispositivo de hardware é encontrado e o GLES 2 do `lima` continua disponível

### Requirement: Mesmo Mesa na base glibc
A base glibc da `psp-n64-portmaster` MUST usar o mesmo Mesa do `aports/mesa`, na mesma versão e com
os mesmos patches `lume-gpu`, para cada arquitetura.

#### Scenario: Port glibc no R36S
- **WHEN** um port glibc abre no R36S
- **THEN** ele carrega o Mesa da base glibc na mesma versão e com a mesma série de patches do Mesa da imagem

### Requirement: Corpus de shaders reais
O projeto MUST manter um corpus de shaders reais capturados no uso do Lume (cores do RetroArch,
PPSSPP, ports e a interface do Lume), agrupados por origem e por classe. O corpus MUST NOT trazer
nome de jogo nem caminho de ROM e MUST ficar fora do git; o repositório MUST guardar só o método
de captura e um manifesto com hashes e origens.

#### Scenario: Corpus capturado
- **WHEN** o corpus é capturado no R36S
- **THEN** cada shader tem a origem (core, PPSSPP, port ou interface) e a classe, e nenhum identifica o jogo

### Requirement: Comparação com o compilador da ARM só pela saída
O corpus MAY ser compilado também pelo compilador da ARM, e a comparação MUST usar só a saída dele
(assembly e estatísticas). O código da ARM MUST NOT ser descompilado, copiado ou distribuído, e o
blob (`libmali`, `libMali.so`) MUST NOT entrar na imagem nem no git, assim como as saídas dele.

#### Scenario: Diff de um shader
- **WHEN** um shader do corpus é comparado entre o Mesa e a ARM
- **THEN** a comparação usa o assembly desmontado e as estatísticas dos dois, e nenhum arquivo da ARM é versionado

#### Scenario: Imagem sem blob
- **WHEN** a imagem `console` e o repositório são inspecionados
- **THEN** não há `libmali`, `libMali.so` nem `mali.ko` em nenhum deles

### Requirement: Portão de cada patch
Um patch `lume-gpu` MUST entrar só se passar, em ordem: (1) shader-db sobre o corpus com ganho e
sem piora em nenhum shader além da tolerância registrada; (2) conformidade, dEQP no GLES e CTS no
Vulkan, sem regressão contra o Mesa sem o patch; (3) medição no aparelho pelo `factory-benchmark`,
com ganho acima do ruído. A energia MUST ser medida e registrada, mas MUST NOT impedir a entrada;
um patch aceito que aumente a energia além do ruído MUST ser anotado na P-137.

#### Scenario: Patch que passa
- **WHEN** um patch do compilador da Bifrost reduz as instruções no corpus, não muda o resultado da conformidade e melhora uma classe no R36S acima do ruído
- **THEN** o patch entra na série `lume-gpu`

#### Scenario: Patch mais rápido que gasta mais energia
- **WHEN** um patch passa nas etapas 1 e 2 e melhora uma classe acima do ruído, mas a potência média sobe além do ruído
- **THEN** o patch entra, e a potência a mais fica registrada e anotada na P-137

#### Scenario: Patch com regressão de conformidade
- **WHEN** um patch ganha no shader-db mas um teste do dEQP que passava sem ele passa a falhar
- **THEN** o patch não entra

#### Scenario: Patch sem ganho no aparelho
- **WHEN** um patch ganha no shader-db e na conformidade, mas a medição no aparelho fica dentro do ruído
- **THEN** o patch não entra e o resultado fica registrado

### Requirement: Cache de shaders persistente
O cache de disco do Mesa MUST ficar no cartão, com teto de tamanho, para todo processo gráfico dos
consoles, e MUST sobreviver ao reboot. Ligar o cache MUST NOT acrescentar trabalho ao caminho do
boot. Uma troca do build do Mesa MUST invalidar as entradas antigas.

#### Scenario: Segundo lançamento depois do reboot
- **WHEN** um jogo já aberto uma vez é aberto de novo depois de reiniciar o console
- **THEN** os shaders dele vêm do cache do cartão e nenhum é recompilado

#### Scenario: Mesa atualizado
- **WHEN** a imagem traz um build novo do Mesa
- **THEN** as entradas do build anterior não são usadas

### Requirement: Pré-compilação sob demanda
O console MAY pré-compilar o corpus capturado (GLES e, no R36S, os pipelines Vulkan do Fossilize)
pelo driver real para encher o cache antes do jogo. A pré-compilação MUST rodar só sob demanda ou
com o console parado, nunca no boot, e MUST poder ser cancelada.

#### Scenario: Depois de atualizar o Mesa
- **WHEN** o usuário pede a pré-compilação depois de uma atualização do Mesa
- **THEN** o corpus é compilado com progresso na tela e, no jogo seguinte, os shaders dele vêm do cache

### Requirement: Registro de cada patch
Cada patch avaliado MUST ter registrado o console, a hipótese, os números do shader-db, o resultado
da conformidade, o resultado no aparelho e a decisão (aceito ou recusado), agregados por classe e
sem nome de jogo.

#### Scenario: Patch recusado
- **WHEN** um patch é recusado no portão
- **THEN** o registro diz em qual etapa e por quê, e o patch não aparece na série aplicada
