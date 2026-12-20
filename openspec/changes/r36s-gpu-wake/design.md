# Design

## Context

**A falha** (ramoops do boot 38, cópia em `ROMS/logs/crash/boot-38-panic.txt`): `rockchip-pm-domain: failed to get ack on domain 'gpu', val=0x43644364`, e em seguida `SError` em `panfrost_gpu_soft_reset`, chamado por `panfrost_device_runtime_resume`. A mesma mensagem apareceu nos boots 311 e 312, com um piso de GPU.

**O caminho até ela:** ao voltar de um jogo com overclock, o perfil `menu` baixa o `max_freq` da GPU de 520 para 480 MHz. O núcleo do devfreq chama o driver na hora para reavaliar o relógio, mesmo com a GPU suspensa (ela adormece depois de 50 ms parada) e o domínio de energia desligado. O relógio muda, e na acordada seguinte o domínio não confirma a saída do modo ocioso.

**Medições no R36S (2026-12-20, kernel 7.3.9, sem jogo aberto):**

| Trocas de velocidade | Acordadas | Sem confirmação | Console |
|---|---|---|---|
| nenhuma | 225 | 0 | normal |
| 200 e 480 MHz, com a GPU suspensa | poucas | em todas as contadas | travou |
| uma só, para 520 MHz, com a GPU suspensa | poucas | em todas as contadas | travou |
| 200 e 520 MHz, com a GPU suspensa, duas vezes | 36 na segunda | 36 | travou na primeira, sobreviveu à segunda |
| 200 e 480 MHz, só com a GPU acordada | 2758 | 0 | normal |

## Goals / Non-Goals

**Goals:** nenhuma troca de relógio com o domínio da GPU desligado, venha ela de onde vier (perfil de energia, limite térmico, controle de gargalo).

**Non-Goals:** mudar as velocidades, o overclock ou o tempo até a GPU adormecer; enviar a correção ao upstream (decisão à parte, do usuário).

## Decisions

### D1. Corrigir no driver da GPU, não nos perfis

O `panfrost` guarda a velocidade pedida enquanto está suspenso e a aplica ao acordar, depois do reset. A marca e o valor ficam sob o `devfreq->lock`, que o núcleo já segura quando chama o driver.

Alternativas recusadas:
- **`lume-power` acordar a GPU antes de escrever o limite:** não cobre o limite térmico nem o controle de gargalo.
- **Acordar a GPU dentro do driver antes da troca:** a retomada pega o `devfreq->lock`, que quem chamou já segura: trava em definitivo.
- **Tirar os 520 MHz:** a falha acontece também entre 200 e 480 MHz.
- **Nunca adormecer a GPU:** gasta bateria no menu.

### D2. O roteiro do travamento fica no repositório

Ele alterna a velocidade com a GPU suspensa e conta as acordadas e as faltas de confirmação. Sem a correção, falha em segundos; por isso serve de prova e de teste para as próximas versões do kernel. Só roda a pedido, porque pode travar o console.

## Risks / Trade-offs

- [A velocidade pedida demora a valer] → vale na acordada seguinte, antes do primeiro trabalho da GPU voltar ao ritmo; com a GPU dormindo não há o que acelerar.
- [Outra causa para o mesmo travamento] → a prova repete o roteiro por muito mais tempo que o necessário para a falha, e o ciclo de abrir e fechar jogos que a mostrou.
- [Conflito numa troca de kernel] → patch pequeno e numerado; o roteiro diz se ele ainda é preciso.
