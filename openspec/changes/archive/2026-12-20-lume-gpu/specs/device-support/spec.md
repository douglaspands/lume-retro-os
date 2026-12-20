# Spec Delta

## MODIFIED Requirements

### Requirement: Vídeo no painel interno
O painel interno MUST mostrar imagem a 640x480 desde as mensagens do kernel, com aceleração GLES pelo driver mainline da GPU (Mali-400 com `lima` no GA36, Mali-G31 com `panfrost` no R36S), Vulkan pelo PanVK no R36S, e brilho ajustável. Os drivers MUST vir do Mesa do projeto com os patches `lume-gpu` (ver `gpu-driver`); o GA36 fica só com GLES 2, porque o hardware não tem Vulkan.

#### Scenario: Primeiras mensagens no painel
- **WHEN** o console é ligado
- **THEN** as mensagens do kernel aparecem no painel interno antes da inicialização dos serviços

#### Scenario: GPU disponível para o frontend
- **WHEN** o frontend inicia no console
- **THEN** ele usa renderização GLES acelerada pela GPU, e não renderização por software

#### Scenario: Vulkan no R36S
- **WHEN** um programa Vulkan abre no R36S
- **THEN** ele encontra a Mali-G31 pelo PanVK do Mesa do projeto, e o GLES do `panfrost` continua disponível para os outros programas
