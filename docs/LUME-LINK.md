# lume-link: consoles ligados entre si

Change `openspec/changes/lume-link` (2026-12-20). Em construção: por enquanto existem o proxy de desenvolvimento, a opção USB-SSH (sem a tela) e os formatos da sessão.

## Opção USB-SSH

Chave `usb_ssh` em `ROMS/system/lume/settings.toml`. Quem obedece é o `usb-gadget`, na hora, sem reiniciar.

| | `usb_ssh = true` (de fábrica) | `usb_ssh = false` |
|---|---|---|
| SSH, `scp`, `sftp`, `rsync` | sim | não; as sessões abertas caem |
| Arquivos por MTP | sim | não |
| Rede do cabo (`.1` e `.2`) | sim | sim |
| SSH pelo Wi-Fi | conforme a `ssh_wifi` | conforme a `ssh_wifi` |

- **Na dúvida, ligada.** Só um arquivo bem formado, com uma única linha `usb_ssh = false` fora de qualquer tabela, desliga. Chave ausente, arquivo ausente, cortado, inválido ou com erro de leitura valem ligado. O launcher e o `usb-gadget` leem do mesmo jeito: os casos estão em `tests/usb/usb_ssh_cases.txt`, usados pelos testes dos dois.
- **A troca refaz o gadget:** o PC vê o cabo sair e voltar. Uma cópia por MTP em andamento é cortada.
- **Para religar sem a tela:** ponha o cartão num leitor do PC, mude a linha para `usb_ssh = true` (ou apague-a) e ligue o console.
- **Uma sessão que cai não mata tudo:** um programa que ela deixou rodando pode continuar no console, sem conexão com o PC.
- No `events.log`: `usb OK usb-ssh: turned off in the settings (no SSH, no file copy, no MTP)` e `usb OK usb-ssh: turned on in the settings`.

## Proxy no PC (`lume link-proxy`)

Liga dois ou mais consoles através do PC, sem cabo entre eles. Serve só para desenvolvimento.

```
 R36S (.1) --cabo-- (.2) PC (.2) --cabo-- (.1) GA36
 centro                 proxy                  membro
```

1. Ligue os consoles no PC pela porta **OTG**, sem adaptador.
2. Rode no PC, com o console que vai hospedar como centro:

   ```
   uv run lume link-proxy --center r36s
   ```

3. Abra a partida no centro como servidor. No outro console, conecte ao endereço que o comando mostra: é o `.2` da rede dele, ou seja, o PC.

| Opção | Efeito |
|---|---|
| `--center` | `ga36`, `r36s` ou o endereço do console (necessário com dois do mesmo modelo) |
| `--port N` | porta TCP a repassar, repetível; sem ela, 55435 (netplay do RetroArch) e 56400 (cabo link do GB) |
| `--delay MS` | atraso a mais em cada sentido |
| `--loss P` | porcentagem dos dados que espera mais 200 ms, como depois de um pacote perdido |
| `--cut-after S` | corta cada conexão depois de S segundos |

Cada conexão aparece na tela, com a duração, os bytes nos dois sentidos e como terminou.

**O que ele não prova:** o papel da porta, a energia, o driver do lado host e o atraso do cabo direto. O proxy soma dois trechos de USB, então a velocidade medida por ele não vale como resultado. O `--cut-after` encerra a conexão com erro; um cabo arrancado é silêncio até o tempo esgotar, e isso só o cabo mostra.
