# Proposta

## Por quê

Hoje o boot dos dois consoles é uma cadeia de fábrica remendada. Depois do U-Boot do fabricante, o initramfs sobe o kernel com o DTB padrão, o `lume-bootsel` escolhe o DTB certo, e só então o kernel certo sobe: no R36S por `kexec` (dois kernels em todo boot de um clone que usa outro DTB, cerca de 6 s a mais, P-58), no GA36 regravando a imagem de boot e reiniciando. O usuário chamou isso de gambiarra e quer um bootloader próprio, universal e organizado (P-43, P-34, P-33, P-40).

Decisões do usuário em 2026-12-17:
- **escopo A:** o R36S é o primeiro a ganhar o primeiro estágio próprio (U-Boot mainline, P-34); o GA36 continua na cadeia de fábrica, já com o layout e o formato novos, e o U-Boot próprio dele (P-19) fica como etapa condicionada;
- **a cara do bootloader:** parecida com a de um bootloader do Android (fastboot) ou com a BIOS de um PC: menu inicial e tela de configuração, navegados pelos botões do console;
- **uma pasta só para os DTBs**, `BOOT/dtbs/`, onde basta colocar um DTB novo para o boot reconhecê-lo, e o bootloader escolhe sozinho o ideal para o hardware e inicia **só o kernel necessário**, sem `kexec` nem regravação;
- **DTB nativo entra só copiando; DTB de fábrica ou do (d)ArkOS passa por um comando no PC** (o `lume dtb-import`, que já existe), que o converte para o nosso formato ideal; o resultado vai para um build novo e chega ao console como update da imagem;
- **sem adaptador USB-serial** (o usuário não tem): obtê-lo é o primeiro nó do grafo, e a prova do U-Boot mainline no aparelho só acontece com ele;
- **guarda no git:** a change é commitada e enviada ao branch `feature/lume-boot` assim que os artefatos ficam prontos; o usuário só lança o projeto ao público depois desta funcionalidade.

## O que muda

- **Primeiro estágio próprio no R36S (`lume-boot`):** U-Boot mainline (`odroid-go2_defconfig` como base) com o `idbloader` e o BL31 abertos ou do `rkbin`, no lugar do `uboot.img` e do `trust.img` de fábrica. Lê a `BOOT` e a configuração do Lume no lugar do `boot.ini`, carrega o kernel, o DTB escolhido e o initramfs, e desenha o `BOOT/logo.bmp` (P-43 item 5).
- **Escolha do DTB dentro do bootloader (R36S):** varre `BOOT/dtbs/`, avalia as regras de cada candidato com leituras só de leitura (ADC, GPIO, I2C, ID do painel), escolhe o de maior prioridade e carrega só ele. O `kexec` e o `lume-bootsel` no initramfs saem do R36S.
- **Índice de DTBs:** um índice em `BOOT/dtbs/.index` (nome, tamanho, SoC, regras) mantido pelo bootloader; só um DTB ainda fora do índice é lido e analisado, uma vez. O boot normal não lê centenas de DTBs (P-58). Um DTB sem regra própria é avaliado pelo que ele declara (compatible do painel, endereços I2C, faixas de ADC) contra uma tabela de assinaturas em arquivo de dados, o aprendido por aparelho e o padrão.
- **Pasta única `BOOT/dtbs/`:** plana, ou com subpastas livres lidas recursivamente, com os DTBs dos dois consoles; o bootloader descarta os de outro SoC pelo `compatible`. Deixam de existir `dtbs/a33/`, `dtbs/rk3326/` e o `vendor/`. O `lume dtb-import` grava o convertido na mesma pasta.
- **Interface estilo bootloader Android / BIOS:** menu inicial (iniciar, escolher o DTB, ver o hardware e o log, desligar) e tela de configuração (DTB em uso e candidatos, informações do aparelho, logo), com o painel padrão do R36S V5 até o ID do painel ser lido, e confirmação na tela e volta ao último DTB que funcionou como hoje.
- **Log e identificação desde o primeiro passo:** o bootloader registra o que leu do hardware e a escolha, e entrega ao `ROMS/logs/` (P-40, só a parte do primeiro estágio).
- **Atualização:** DTBs e slots seguem o fluxo atômico de hoje (`lume push`, `flash --update`). O bootloader, que mora em setores crus fora dos slots, tem uma etapa à parte, explícita, com cópia de reserva da cadeia de fábrica; um bootloader ruim se recupera regravando o cartão pelo PC.
- **GA36:** sem U-Boot próprio nesta change. Ele ganha a pasta única de DTBs e o formato novo, mantém o `lume-bootsel` e a regravação do setor 172032 até o P-19; a etapa do P-19 só abre se houver um jeito de depurar (serial ou FEL pela OTG, `sunxi-fel`).
- **BREAKING:** o layout da `BOOT` muda (`dtbs/` plana, sem `boot.ini` nem DTBs do RG351 na raiz do R36S, que o U-Boot de fábrica exigia). Um cartão antigo continua iniciando pela cadeia de fábrica enquanto o `flash --update` não gravar o bootloader novo.

Fora do escopo:
- clones com eMMC (o RK3326 inicia pelo eMMC antes do cartão; só seria alcançado gravando no eMMC do clone, invasivo e arriscado);
- U-Boot mainline no GA36 (P-19), exceto o registro da condição para abrir a etapa;
- perfis de userland por variante (P-33, parte restante): mixer, autoconfiguração e taxa do painel;
- o relatório completo de hardware do P-40 (varredura de I2C, pinmux, registradores): aqui só o log do primeiro estágio;
- conversão de DTBs de fábrica dentro do boot (continua no PC).

## Capacidades

### Novas capacidades

- `lume-boot`: o primeiro estágio próprio de boot do Lume: o que ele carrega, o formato de configuração e o layout da `BOOT` comum aos consoles, a escolha do kernel e do DTB, o logo, o log, a proteção contra DTB ruim, a atualização do bootloader com cópia de reserva e como um aparelho novo entra como dados.
- `boot-menu`: a interface do bootloader, como a de um bootloader do Android ou a BIOS de um PC: o menu inicial, a tela de configuração, a navegação pelos botões e as mensagens, em inglês nos logs e no idioma do usuário nas telas.

### Capacidades modificadas

- `dtb-selection`: a escolha automática, a lista, o `force`, a confirmação e a volta passam a viver no bootloader no R36S (um só kernel, sem `kexec`); a pasta passa a ser única e com índice; o GA36 mantém o caminho de hoje até o P-19.
- `vendor-dtb-compat`: o DTB convertido vai para a pasta única e é carregado pelo bootloader; a conversão continua no PC e chega ao console como update da imagem.
- `system-image`: o conteúdo da `BOOT` (pasta única de DTBs, sem `boot.ini` e DTBs do RG351 na raiz do R36S), o bootloader na área reservada (R36S com o `lume-boot`) e o logo de boot nos dois.
- `device-support`: o "Bootloader de fábrica do R36S" passa a ser o `lume-boot`, e a serial de debug deixa de ser só observação.
- `boot-runtime`: o boot não escolhe mais o DTB no initramfs do R36S, e o log de boot passa a trazer o que o bootloader registrou.

## Impacto

- **Novo:** aport do U-Boot mainline do R36S (`aports/lume-uboot`, `idbloader` e BL31), configuração do boot do Lume, interface do menu, `BOOT/dtbs/.index` e a tabela de assinaturas em dados.
- **Código:** `src/lume_tool/bootarea.py`, `r36s_vendor.py`, `image.py`, `fdt.py`, `initramfs.py` e o `lume dtb-import`; o `initramfs/init` e o `aports/lume-bootsel` (a parte do R36S sai); `board/*/bootsel-keys`.
- **Documentação:** `docs/BRINGUP-R36S.md`, `docs/BRINGUP-GA36.md`, `docs/LOGS.md`, `docs/NOMES.md`, `docs/PENDENCIAS.md` (P-43 ganha o nome desta change; P-34, P-19, P-33, P-40 e P-58 recebem a ligação).
- **Builds:** imagem do R36S e o bootloader; GA36 só o layout. Sem kernel novo, a menos que o bootloader peça algo ao kernel. Provas: R36S com o adaptador serial e uma janela de aparelho, GA36 só o layout.
- **Risco:** o bootloader mora em setores crus; um erro deixa o cartão sem iniciar, recuperável regravando. Sem serial a depuração é cega, por isso o adaptador é o primeiro nó do grafo.
- **Outras changes ativas do branch:** `launcher-adjustments`, `lume-gpu`, `sdl3-runtime`, `overclock-and-factory-settings`, `psp-n64-portmaster`, `battery-tracking` e `r36s-usb-proof` dividem os recursos exclusivos e as janelas de aparelho; o grafo desta change lista isso.
