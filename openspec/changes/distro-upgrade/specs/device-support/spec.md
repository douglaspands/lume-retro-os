# Spec Delta

## MODIFIED Requirements

### Requirement: Kernel mainline
O console MUST usar um kernel Linux mainline de uma série estável do kernel.org, de suporte longo (LTS) ou não, com device trees escritos para esse kernel. A troca de série MUST vir numa change com build de experimento e A/B nos dois consoles. Device trees de kernels de fabricante MUST NOT ser usados pelo kernel do sistema. A única exceção são os DTBs do RG351 do cartão de fábrica do R36S na raiz da `BOOT`, que só o U-Boot de fábrica lê, para identificar a placa antes de carregar o `boot.ini`.

#### Scenario: Origem dos DTBs
- **WHEN** os DTBs da `BOOT` e os anexados às imagens de boot do GA36 são inspecionados
- **THEN** todos os que o kernel carrega foram compilados pelo build a partir dos fontes do repositório, para o kernel do próprio console, e os únicos DTBs de fábrica na imagem são os do RG351 na raiz da `BOOT`, que o kernel não usa

#### Scenario: Série estável, LTS ou não
- **WHEN** o build fixa a versão do kernel
- **THEN** ela é um lançamento estável do kernel.org (nunca um `-rc` nem um ramo de desenvolvimento), e o build baixa o tarball dessa versão conferindo a soma fixada

#### Scenario: Troca de série só com A/B
- **WHEN** uma change muda a série do kernel (por exemplo, do 6.18 para o 7.3)
- **THEN** o kernel novo roda antes como build de experimento fora do `latest` nos dois consoles, com o A/B contra o kernel de antes registrado nos `docs/tuning/<console>.md`, e um `lume push` comum devolve o kernel anterior até a decisão
