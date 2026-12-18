# Design

## Context

Motivação e decisões do usuário: ver `proposal.md`. Requisitos: ver as specs `lume-boot`, `boot-menu`, `dtb-selection`, `vendor-dtb-compat`, `system-image`, `device-support` e `boot-runtime`.

Estado de hoje (lido em 2026-12-17):
- **R36S:** BROM lê o `idbloader` só no setor 64; U-Boot de fábrica (Hardkernel 2017.09) no setor 16384; BL31 no 24576 (`src/lume_tool/r36s_vendor.py`). O U-Boot mede a revisão pelo ADC, exige um DTB do RG351 na raiz da `BOOT`, lê o nosso `boot.ini`, que carrega `r36s/Image` (initramfs embutido, linha de comando fixa em `CONFIG_CMDLINE_FORCE`) e o DTB padrão, e chama `booti`. O U-Boot de fábrica já desenha o logo e inicia o painel. O BL31 de fábrica funciona com o kernel mainline (medido em 2026-11-12).
- **GA36:** boot0 e U-Boot Allwinner de fábrica, kernel com o DTB anexado no setor 172032, fora da `BOOT`.
- **Escolha do DTB:** `lume-bootsel` no initramfs (`aports/lume-bootsel`, C): regras dentro de cada DTB, ID do painel, aprendizado, confirmação na tela e volta ao último bom; troca por `kexec` no R36S (dois kernels, ~6 s) e por regravação do setor 172032 no GA36. Estado por aparelho em `ROMS/system/etc/dtb-<soc>-<serial>.conf`.
- **Área reservada:** 128 MiB antes da `BOOT` (`src/lume_tool/bootarea.py`), com as cadeias dos dois consoles e uma checagem de que nenhuma sobrescreve a outra.
- **Sem serial:** o usuário não tem o adaptador USB-serial. O primeiro nó do grafo é obtê-lo; até lá, tudo que der se prova em testes de unidade e na `vm`.

## Goals / Non-Goals

**Goals:**
- R36S inicia por um primeiro estágio do Lume que escolhe o DTB antes do kernel e inicia só um kernel.
- Menu e configuração na tela, no estilo de bootloader Android / BIOS.
- Um DTB novo entra copiando para `BOOT/dtbs/`; o de fábrica entra por `lume dtb-import` e por um build.
- O desenho aceita um console novo como dados.

**Non-Goals:**
- U-Boot próprio no GA36 (P-19), clones com eMMC, perfis de userland (P-33) e o mapa completo de hardware (P-40).
- Trocar o kernel, o initramfs ou o sistema de slots.

## Decisions

### D1. Base: U-Boot mainline, em duas fases

Base: **U-Boot mainline** a partir do `odroid-go2_defconfig` (mesmo RK3326), com patches numerados em `aports/lume-uboot` e o upstream fixado (regra "mudanças como patches"). Traz `bootmenu`/`expo` (menu gráfico), leitura de FAT, ADC, GPIO, I2C e `fdt`, e o P-34 já aponta esse caminho.

Alternativas: manter o U-Boot de fábrica e só mexer no `boot.ini` (não desenha menu, não lê o ID do painel nem os ADCs que quisermos, e o `kexec` continua); um bootloader do zero (custo enorme, sem DM, DSI e USB prontos); `barebox` (menos usado nesse SoC); `kexec`/LinuxBoot (é o que temos).

**Duas fases**, porque sem serial a gravação direta nos setores crus é cega:
- **Fase 1, encadeado:** o `boot.ini` do U-Boot de fábrica carrega o nosso U-Boot como payload (`load` + `go`, a confirmar na primeira prova) e o executa. Nada nos setores crus muda, o DDR e o BL31 continuam os de fábrica e o cartão se recupera tirando o `boot.ini`. Dá para desenvolver o menu, a escolha do DTB e o índice vendo só a tela e o log gravado.
- **Fase 2, substituição:** o `idbloader`, o nosso U-Boot e o BL31 passam para os setores crus, no lugar da cadeia de fábrica. Só depois da fase 1 provada e com o adaptador serial.

A fase 1 já entrega o que o usuário pediu (menu, DTB automático, um só kernel); a fase 2 entrega layout sem blobs de fábrica no repositório e boot mais curto. Risco da fase 1: o segundo U-Boot reinicia drivers que o primeiro já ligou (clocks, DSI). Medido na primeira prova; se não for viável, a fase 1 cai e a fase 2 vira o único caminho, com serial.

### D2. A escolha do DTB e o kernel único

O primeiro estágio varre `dtbs/`, avalia as regras (as mesmas dos DTBs de hoje, no nó do Lume) e carrega `Image` e o DTB escolhido; o `initramfs` do kernel continua embutido, então não há `uInitrd`. O U-Boot acrescenta ao DTB o que o `lume-bootsel` e o U-Boot de fábrica acrescentam hoje (número de série em `/serial-number`, memória). A lógica de regras, de prioridade e de assinatura é uma biblioteca em C sem dependência do U-Boot, reaproveitada do `lume-bootsel` (já testada em `tests/unit/test_lume_bootsel.py`): o GA36 continua usando o `lume-bootsel`, o U-Boot a usa por um adaptador, e os testes de unidade rodam no PC.

### D3. Reconhecimento de DTB sem regra: assinaturas, não adivinhação

A ordem é a da precedência de `dtb-selection`. Para um DTB sem regra, o primeiro estágio deriva sondas do que ele declara (compatible do painel, endereços de I2C, faixas de ADC) e compara com a tabela de assinaturas (`dtbs/signatures`, dados): ID devolvido pelo painel, ligado ao DTB. Não há sonda que escreva em barramento. Sem correspondência, DTB padrão. Cada DTB confirmado num aparelho vira uma assinatura aprendida (D5 da `boot-dtb-select`, D15).

### D4. Estado, índice e log numa região crua, sem escrever na FAT

O U-Boot não escreve na FAT da `BOOT` nem lê a exFAT da `ROMS` (onde está hoje o estado por aparelho). Escrever na FAT pelo U-Boot arrisca corromper a `BOOT` num corte de energia, e a `BOOT` fica somente leitura no Linux. Por isso:
- **Estado** (confirmados, descartados, aprendidos, escolha manual, pendente) numa **região crua** da área reservada, em duas cópias com CRC, escrita pelo U-Boot e pelo Linux (`dd` do initramfs). Migra uma vez do `ROMS/system/etc/dtb-*.conf`.
- **Log do primeiro estágio** num anel cru na mesma região; o initramfs o copia para `ROMS/logs/boot/` quando a `ROMS` monta, mesmo que o boot pare depois.
- **Índice** (`BOOT/dtbs/.index`): o U-Boot só o lê. Um DTB fora dele é analisado em RAM naquele boot, e o initramfs grava a linha nova no índice quando remonta a `BOOT` para escrever (já permitido em `boot-runtime`). Apagar o índice pelo PC só o reconstrói no boot seguinte.

A região entra em `bootarea.py` com a mesma checagem de não sobreposição. O setor exato é decisão da tarefa que congela o formato.

### D5. Confirmação continua no Linux; a volta é um reinício comum

O pedido de confirmação de 15 s precisa do `lume-ui`/initramfs com a tela e os botões do Linux, então ele fica onde está. O U-Boot grava `pendente` no estado e arma o watchdog do RK3326 antes do `booti` de um DTB novo; o initramfs desarma e grava `confirmado`. Sem resposta, ou se o kernel travar, o reinício (comum, não `kexec`) leva ao U-Boot, que lê `pendente`, descarta o DTB e usa o último bom. Custa um boot só no caso de falha, nunca no caso normal.

### D6. Interface: `expo`/`bootmenu` do U-Boot e painel padrão primeiro

O menu usa o que o U-Boot já oferece, com os botões lidos por ADC/GPIO do DTB do console e o painel iniciado com a configuração do R36S V5 (ST7703). O ID do painel só se lê com o painel funcionando; ele é lido e, se for outro, o painel é reconfigurado e as telas seguintes saem nele (D15 da `boot-dtb-select`). O driver do ST7703 e a sequência de inicialização entram como patch do U-Boot a partir do DTB nativo. Idioma: o bootloader não monta a `ROMS`, então o idioma vem de um arquivo pequeno na `BOOT` escrito pelo sistema quando o usuário escolhe, com inglês como padrão.

### D7. Formato de configuração e layout da BOOT

A configuração de boot é um arquivo de pares `chave=valor`, lido com `env import -t`, em `BOOT/lume/boot.env`: caminhos do kernel por console, endereços de carga, tecla do menu por console. O U-Boot não lê TOML; o texto simples já é o formato usado no env do GA36. A pasta `dtbs/` é plana, filtrada por `compatible`. Nada do R36S fica na raiz da `BOOT`: o `boot.ini` e os DTBs `rg351*` saem quando o `lume-boot` está gravado (a fase 1 ainda precisa do `boot.ini` e dos DTBs do RG351 na raiz, porque o U-Boot de fábrica continua sendo o primeiro).

### D8. Conversão no PC e entrega como update

`lume dtb-import` grava o DTB convertido em `dtbs/` do build; `lume push` e `lume flash --update` o levam ao console de forma atômica (`system-update`). O DTB nativo vai direto por cópia. O U-Boot não converte nada. O bootloader em si tem comando à parte (D9).

### D9. Gravação do bootloader fora dos slots

`lume bootloader` (nome a fixar na tarefa) grava a fase 1 (arquivo na `BOOT`, trivial) ou a fase 2 (setores crus), sempre guardando a cadeia anterior, conferindo por leitura de volta e mostrando como regravar o cartão. `lume push` e `--update` não tocam nos setores do primeiro estágio. Com a fase 2 gravada no cartão único, o GA36 não pode perder o boot0 nem a FAT interna: a checagem de `bootarea.py` continua valendo.

### D10. Testes sem o aparelho e sem serial

- Regras, índice, assinaturas e o formato do estado e do log: testes de unidade no PC (biblioteca em C D2 e `lume_tool`).
- Compilação do U-Boot: no container, com o `sandbox` do U-Boot para os comandos e o menu onde der.
- No aparelho, sem serial: o log vai para o anel cru e a tela; a fase 1 não altera os setores crus. A prova da fase 2 espera o adaptador.
- A `vm` não cobre o `lume-boot` (outro bootloader, x86); o que a `vm` cobre fica como está.

## Risks / Trade-offs

- [Fase 1 não funciona (o segundo U-Boot reinicia mal o que o primeiro ligou)] → provar primeiro com um payload mínimo; plano B é a fase 2 com serial.
- [DDR e BL31 abertos não existem para o RK3326] → continuar com o blob `rkbin` (redistribuível, com SHA256) para a DDR e o BL31 de fábrica ou do TF-A mainline; é o P-34 (b).
- [Painel de um clone que não acende no U-Boot] → começar pelo padrão do R36S V5 e, se o painel não acender, o Linux ainda tem o log no anel e na `ROMS`; um clone com painel diferente já usa o DTB certo no kernel.
- [Estado cru corrompido num corte de energia] → duas cópias com CRC e escrita alternada; estado inválido vale como "nada gravado" e o boot usa o padrão.
- [O GA36 no mesmo cartão] → a checagem de não sobreposição de `bootarea.py` e o teste com a imagem `console` completa; o GA36 não é alterado pela fase 2.
- [Mover o estado de `ROMS/system/etc` para a região crua] → importar uma vez, manter o arquivo antigo como leitura; o GA36, que não usa a região, continua nos arquivos.
- [Clones com eMMC] → fora do escopo (`vendor-dtb-compat` os documenta).

## Migration Plan

1. Fase 1: o `boot.ini` carrega o payload; se o payload falta ou falha, o boot segue como hoje (o `boot.ini` testa o arquivo antes). Rollback: apagar o arquivo da `BOOT`.
2. Fase 2: só depois da prova da fase 1 e com o adaptador serial; a cadeia anterior fica guardada pela ferramenta e o cartão se regrava pelo PC.
3. Cartões antigos continuam iniciando pela cadeia de fábrica; `flash --update` os migra para o layout novo.
4. O estado migra uma vez de `ROMS/system/etc/dtb-*.conf` para a região crua.

## Open Questions

- Tecla de entrada no menu de cada console e o botão de confirmar (dados em `board/*/bootsel-keys`, mesma origem das teclas de hoje).
- Setor exato da região crua de estado e do anel de log (tarefa que congela o formato).
- Como o idioma das telas é gravado para o bootloader ler (arquivo pequeno na `BOOT` vs. região crua).
