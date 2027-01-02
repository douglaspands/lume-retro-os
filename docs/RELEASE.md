# Baixar e gravar a imagem do Lume Retro OS

Guia para quem só quer usar o sistema, sem compilar nada. Para compilar, ver o [README](../README.md).

## O que é preciso

- Um **R36S "V5"** ou um **GA36** (GA36-MB V1.2, clone do R36S). Outras variantes do R36S são
  experimentais: a tela de escolha do hardware aparece no primeiro boot.
- Um cartão microSD **novo ou que possa ser apagado**, de 16 GB ou mais. **Guarde o cartão original do
  console**: ele é a volta garantida ao sistema de fábrica.
- Um leitor de cartão e um PC com Linux, Windows ou macOS.

## Conferir o download

Baixe a imagem (`lume-retro-os-<data>.img.zip`) e o `SHA256SUMS` para a mesma pasta.

- **Linux:** `sha256sum -c --ignore-missing SHA256SUMS`
- **macOS:** `shasum -a 256 lume-retro-os-<data>.img.zip` e compare com a linha do `SHA256SUMS`
- **Windows (PowerShell):** `Get-FileHash lume-retro-os-<data>.img.zip` e compare com a linha do `SHA256SUMS`

Se o número for diferente, baixe de novo; não grave.

## Gravar o cartão

**Tudo o que estiver no cartão é apagado.** Confira duas vezes o disco escolhido.

- **Com um programa gráfico** (balenaEtcher, Rufus, Raspberry Pi Imager): escolha o `.zip` direto. Se o seu
  programa só aceitar `.img`, abra o `.zip` no próprio sistema, extraia o `.img` (2,2 GB) e grave esse arquivo.
- **No Linux, pelo terminal** (troque `sdX` pelo cartão, conferido com `lsblk`):

  ```sh
  unzip -p lume-retro-os-<data>.img.zip | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress
  ```

## Primeiro uso

1. Ponha o cartão no console desligado e ligue. O primeiro boot cria a partição `ROMS` e demora mais.
2. Desligue pelo menu, ponha o cartão no PC e copie os seus jogos para `ROMS/roms/<sistema>/` e, para os
   sistemas que pedem, a BIOS para `ROMS/bios/`. A imagem **não traz jogos comerciais nem BIOS**.
3. Também dá para copiar pelo cabo USB, sem tirar o cartão: o console aparece no PC como um aparelho de mídia.

O mesmo cartão serve ao GA36 e ao R36S, um de cada vez.

## O cabo USB e a segurança

Pelo cabo, um PC vê os jogos e saves e também entra no console como administrador (`root`), **sem senha**. O
acesso sem senha só existe no cabo; pelo Wi-Fi ele vem desligado e, se ligado, pede o código da tela. Não ligue o console a um PC em que não confia. Para desligar os
dois acessos, ponha `usb_ssh = false` em `ROMS/system/lume/settings.toml`; o cabo continua servindo para jogar com
outro console.

## Jogar com outro console

Dois consoles com a **mesma versão** do Lume jogam juntos por um cabo USB-C para USB-C. Com versões
diferentes, o convite é recusado.

## Licenças

- O Lume é GPL-2.0-only; cada programa da imagem mantém a licença do projeto dele.
- **Distribuição gratuita, sem venda e sem doações.** Há emuladores de arcade (FB Alpha, FBNeo e MAME
  2003-Plus) e de outros sistemas com licença que proíbe uso comercial. Quem repassar a imagem herda a
  restrição, inclusive em cartões ou consoles vendidos com ela.
- A área de boot dos dois consoles é binário fechado da Allwinner e da Rockchip, copiado dos sistemas de
  fábrica. Não está sob a licença do Lume.
- O fonte, com todos os patches, acompanha a versão. Quem divulgar a imagem em outro lugar precisa divulgar
  também onde está o fonte.

## Para quem publica

Uma imagem só é divulgada depois destes passos, nesta ordem:

1. `uv run lume build console` de um commit sem mudanças pendentes, sem `--experiment`.
2. O repositório com esse mesmo commit enviado ao GitHub: os patches das partes GPL estão nele.
3. A imagem gravada num cartão limpo e testada no GA36 e no R36S: boot, criação da `ROMS`, um jogo,
   suspender e desligar.
4. Na pasta pública: a imagem, o `SHA256SUMS`, o `manifest-ga36.txt`, o `manifest-r36s.txt`, as licenças e o
   endereço do commit, mais os fontes dos pacotes compilados pelo projeto.
5. Nada de jogos, BIOS, saves, capas ou logos de marcas, nem fotos que mostrem jogos comerciais.

O comando que fará isso sozinho é a change `release-pipeline`.
