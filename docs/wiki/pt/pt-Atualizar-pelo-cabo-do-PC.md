# Atualizar pelo cabo do PC

Uma versão nova do Lume vai para o console pelo cabo USB, sem tirar o cartão. Jogos, saves e configurações ficam.

## O que é preciso

- Um PC com Linux e o projeto do Lume, com o [`uv`](https://docs.astral.sh/uv/), e uma versão gerada (ver [Desenvolvimento](pt-Desenvolvimento)).
- Um cabo USB na porta **OTG** do console (não na de carga), sem adaptador.
- Bateria acima de 20%.
- Em **Configurações → USB**, **Acesso do PC pelo cabo** ligado (de fábrica).

## Os passos

1. Ligue o console e conecte o cabo. No PC ele aparece como "Lume GA36" ou "Lume R36S".
2. Na pasta do projeto, rode:

   ```sh
   uv run lume push
   ```

3. O comando lê o console (versão, modelo, bateria, espaço), mostra o que vai mudar e pede confirmação.
4. Ele manda só os arquivos que mudaram, confere cada um **no console** e, se algum chegar diferente, não troca nada.
5. O console mostra a tela da atualização e reinicia com a versão nova. O comando espera o console voltar e confere o boot.

![Recebendo uma atualização](images/pt/task-update.png)

Se o cabo cair ou a energia acabar no meio, o próximo `lume push` manda tudo de novo, e o console continua iniciando com a versão anterior. Se nada mais funcionar, o cartão se regrava pelo PC com `lume flash console /dev/sdX --update`, que preserva os jogos.

Com o `lume push --build <versão>` vai uma versão específica; o `lume push` sozinho volta à mais recente.

## Arquivos pelo cabo

Com o mesmo cabo, o PC também vê a partição de jogos do console:

- **No gerenciador de arquivos** (MTP): o console aparece como um aparelho, com a `ROMS` (jogos, BIOS, saves, fotos, logs). Copie os jogos para `roms/<sistema>/` e use **Configurações → Games → Atualizar listas**.
  Com o cartão 2 no console, ele aparece ao lado como `ROMS SD2`, também quando entra com o cabo já ligado. Um arquivo só ganha o nome no cartão 2 depois de copiado inteiro. Durante uma cópia, **Remover com segurança** é recusado: espere a cópia acabar. Depois de copiar, use **Atualizar listas** ou tire o cabo.
- **Pela rede do cabo** (para quem usa o terminal): `sftp://root@<endereço>/storage` no gerenciador de arquivos, ou `scp` e `rsync`. O endereço aparece em **Configurações → USB**.
