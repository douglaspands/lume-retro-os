# Inventário e coleta no sistema de fábrica (tarefa 1.3)

Coleta só de leitura no EmuELEC (GA36, kernel 3.4, `libMali.so`) e no ArkOS (R36S, kernel 4.4,
`libmali`), conforme a spec `factory-benchmark` ("Coleta só de leitura no sistema de fábrica") e
os itens D9, D12 e D13 do `design.md` da change `lume-gpu`.

- Script do aparelho: `src/lume_tool/factory_collect.sh` (shell POSIX; roda no `sh` do busybox,
  no `dash` e no `bash`).
- Lado do PC: `src/lume_tool/factory_inventory.py` (comando `lume factory`).
- Testes: `tests/unit/test_factory_collect.py` (o script contra uma árvore falsa de cada kernel,
  em `tests/fixtures/factory_trees.py`, e a varredura do texto) e
  `tests/unit/test_factory_inventory.py` (inventário, amostras, ssh falso, CLI).

## Como roda

O PC manda o script inteiro pela entrada da SSH a cada chamada (`ssh <usuário@ip> sh -s -- <modo>`).
Nada é copiado nem instalado no cartão. A SSH usa as opções do `lume push`, sem o canal
compartilhado (que identifica consoles do Lume) e sem `BatchMode`, porque os sistemas de fábrica
pedem senha (digitada no terminal). Usuário padrão: `ark` no ArkOS, `root` no EmuELEC.

```
lume factory inventory ark@<ip> [--irq-window 2] [--console r36s] [--out ARQ]
lume factory sample    ark@<ip> 70          # amostras por segundo pela própria conexão
lume factory start     ark@<ip> 70 run1     # o mesmo, destacado, num arquivo em tmpfs
lume factory fetch     ark@<ip> run1        # lê e apaga o arquivo (só depois do fim)
lume factory clean     ark@<ip> run1        # para a coleta e apaga o arquivo
```

O inventário vai para `var/lume-gpu/factory/<console>-<os>-inventory-<data>.json` (fora do git).

## O que o script lê

| item | kernel 3.4 (EmuELEC, A33) | kernel 4.4 (ArkOS, RK3326) |
|------|---------------------------|----------------------------|
| kernel | `/proc/sys/kernel/osrelease`, `version` | igual |
| sistema | `/etc/os-release`, `/etc/release` | `/etc/os-release` (Ubuntu) e o `title=` do tema `text.plymouth` |
| CPU | `cpufreq` da `cpu0` (`cpuinfo_max_freq`, `scaling_max_freq`) | igual, mais `scaling_available_frequencies` |
| GPU (núcleo) | `/sys/module/mali` (parâmetros, `srcversion`), `/proc/modules`, debugfs `mali/version` | `devfreq` `ff400000.gpu` (`max_freq`, `available_frequencies`, `load`), `gpuinfo` do kbase, linhas do `dmesg` (versão do DDK) |
| GPU (biblioteca) | `libMali.so`: nome, versão `rNpN-…` e símbolos (`fbdev_window`) lidos das cadeias do binário | `libmali-*-gbm.so` nas pastas multiarch, ligações de `libEGL`/`libgbm` |
| DRAM | `devfreq` `sunxi-ddrfreq` | `devfreq` `dmc` |
| clocks (debugfs) | `/sys/kernel/debug/clk/<clk>/rate` | `clk_summary` |
| painel | `fps:` do `/sys/class/disp/disp/attr/sys`; `fb0` | resumo do VOP no debugfs `dri/0/summary` (clock de pixel e totais H/V); conectores DRM |
| tempo de quadro | interrupção do LCD e da Mali no `/proc/interrupts` | interrupção do VOP, do DSI e da GPU; eventos `drm_vblank_event*` do tracefs |
| glibc | nome `libc-2.N.so` ou o maior `GLIBC_2.N` de `libc.so.6` | igual |
| rede | `/sys/class/net` (Wi-Fi), UDC e gadget USB | igual |
| energia | `power_supply` (`current_now`, `voltage_now`, `power_now`) | igual |
| RetroArch | chaves `network_cmd_*`, `fps_show`, `video_*` do `retroarch.cfg` | igual, também o `retroarch32` |

Para o tempo de quadro, cada método do enum congelado ganha um estado: `ready`, `needs-root`
(debugfs sem leitura para o usuário da SSH), `needs-menu-option` (por exemplo, os comandos de
rede do RetroArch desligados), `needs-kernel-write` (o evento existe no tracefs mas está
desligado) ou `absent`. O mesmo vale para a carga da GPU (`fdinfo`, `devfreq`, `debugfs`).

## Garantias de só leitura

- Só lê `procfs`, `sysfs`, debugfs e tracefs, as cadeias das bibliotecas e algumas chaves do
  `retroarch.cfg`. O `dmesg` é lido, nunca limpo.
- **tracefs: só relatado, nunca ligado.** Ligar um evento é escrita no kernel, e a spec só aceita
  opção ligada pelo menu do próprio sistema. O inventário diz se `drm_vblank_event` existe e se
  já está ligado; ligar ou não fica para a janela com o usuário (2.1 e 2.2).
- O único arquivo gravado é o da coleta destacada (`start`), e só numa pasta que o
  `/proc/mounts` diz ser `tmpfs` (`/dev/shm`, `/run`, `/tmp`, nessa ordem). No ArkOS o `/tmp`
  fica no cartão e nunca é usado. `fetch` (depois do fim) e `clean` apagam esse arquivo e nada
  mais.
- Um teste varre o texto do script e falha com redirecionamento para arquivo (fora o do tmpfs),
  `mount`, `cp`, `mv`, `rm` de outra coisa, `sed -i`, `sudo` ou gerenciador de pacotes; outro
  roda o script nas árvores falsas e confere que nada nelas mudou.

## Limites conhecidos

- O login pela SSH faz o próprio `sshd` do sistema de fábrica gravar o que ele sempre grava
  (`wtmp`, `lastlog`, journal); isso não vem do coletor. A soma do cartão antes e depois (2.1 e
  2.2) deve comparar só o que o coletor poderia tocar, ou aceitar esses arquivos do sistema.
- A contagem de interrupções do vblank mede a taxa do painel, não os quadros entregues; a
  interrupção de trabalho da GPU é só um indício. O método final de cada lado é decidido nas
  tarefas 2.1 e 2.2 com o inventário real.
- Os nomes de caminhos do sunxi (clock da GPU no debugfs, `disp/attr/sys`) e do kbase do ArkOS
  (`utilisation`, versão do módulo) foram escritos a partir da documentação; o primeiro
  inventário real confirma ou corrige.
