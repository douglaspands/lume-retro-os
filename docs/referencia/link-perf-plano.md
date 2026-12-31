# Desempenho das partidas: plano da visita e melhorias (2026-12-30)

Feito só com leitura de código e dos registros antigos. **Nada aqui foi medido nesta rodada.** "Lido" é o que está no
código; "estimado" é conta minha.

## Os dois consoles jogam juntos com as imagens de hoje?

Pelo código, sim (falta a prova no aparelho). O netplay compara a versão 1.22.2 e o protocolo, iguais no r142 e no r143,
e uma diferença só gera aviso. Os cores que trocam estado têm as mesmas fontes nas duas imagens: onde o número do
pacote difere (Mega Drive, MSX, N64, 32X), os dois foram compilados depois do último patch daquele core.
**Risco para depois:** o convite compara a versão do core escrita no `.info`, não a do pacote; dois consoles com imagens
de dias diferentes e estados diferentes passariam pelo convite. Fica como melhoria 6.

## Visita aos dois no cabo do PC: ~45 min (estimado: 19 min de partida e ~1,5 min por troca de jogo)

1. 2 min: nenhum jogo aberto, cartões conferidos, temperatura.
2. ~40 min: `link_suite.py run` com a configuração de 23/12, **sem o PS1**. Sai por sistema: velocidade real dos dois
   (quadros do jogo, não os repetidos), quadros refeitos, paradas, ida e volta e falhas de som. Comparar com 9.7 e 11.12.
3. 3 min: repetir o que ficar abaixo de 98% e conferir que nenhum save ou estado mudou.

A suíte foi corrigida antes: a partida usa cópias na RAM (o cartão só é lido), nunca fecha jogo do usuário, e para tudo
se alguém abrir um jogo ou apertar um botão. Provado só no PC, com o script de abertura real e um RetroArch de mentira.

**PS1: não medir com o GA36**, nem como membro. Sobram ~298 MB com um jogo de PS1 aberto (4 amostras dos registros)
e o netplay reserva 62 estados de 4,25 MB, 264 MB: ficam ~34 MB. Só depois da melhoria 3.

**Cabo direto (~10 min, com o usuário):** `tests/device/link_direct.sh` no R36S mede a ida e volta com e sem a espera da
melhoria 1 (A, B, B, A) e devolve o valor original.

## Melhorias, por ganho provável

| # | O quê | Lido no código | Ganho (estimado) | Risco | Desfazer |
|---|---|---|---|---|---|
| 1 | Console que dá energia manda o pacote na hora: `cdc_ncm/tx_timer_usecs` em 0, no `usb-gadget` | pacote sozinho espera 3 × 400 µs | ida e volta de ~1,7 para ~0,5 ms; ajuda GBA e Game Boy, que esperam uma por transferência | mais pacotes USB e interrupções: medir CPU | uma linha; volta ao tirar o cabo |
| 2 | O outro lado também: `f_ncm`, espera de 300 µs | constante sem ajuste, embutida no kernel | mais ~0,3 ms | **kernel novo: decisão do usuário** | tirar o patch |
| 3 | Fila de estados do netplay menor quando o estado é grande (PS1) | 62 estados, 124 no centro | libera ~200 MB no membro e o dobro no centro; abre o PS1 no GA36 | espera menor antes de parar numa falha longa do cabo | tirar o patch |
| 3b | Estado do centro recebido enquanto o membro espera: o quadro avança (patch 0042) | o membro ficava um quadro deslocado do centro | acaba com a dessincronia logo na entrada, nos estados grandes | baixo; muda só esse caso | tirar o patch |
| 4 | Não zerar a memória do estado antes de gravá-lo no quadro refeito | `memset` do estado inteiro a cada quadro refeito | pequeno; PS1 e arcade | core que não preenche tudo daria falsa dessincronia | tirar o patch |
| 5 | Esperar o pacote com `poll()` no lugar de dormir 50 a 200 µs (GBA, N64, MSX) | `usleep` + leitura | até ~0,1 ms por espera | baixo | tirar o patch |
| 6 | Convite compara também o formato do estado | só a versão do `.info` | nenhum em velocidade; evita dessincronia | contrato do `lume-link` muda | voltar o campo |

**Decisões da coordenadora (30/12):** 1 aprovada se a medida no cabo direto confirmar; 2 vai ao usuário depois dela;
3 e 6 aprovadas para o PC; 4 recusada.

**3 e 3b, feitas e provadas só no PC** (`tests/retroarch/netplay.py`: dois RetroArch, estado de 4,25 MB, cabo que
atrasa 40 ms ou para 0,7 s a cada 4 s):

- Memória do processo: centro de 540 para 81 MB, membro de 276 para 81 MB. Com estado de 256 KB, nada muda.
- Diferença entre os dois logo após a entrada: 8 de 8 partidas antes, 0 de 8 depois. Sem o 0042, uma partida inteira
  chegou a correr diferente. Com o membro atualizado, todas as conferências deram igual, também com o centro antigo.
- O preço: numa parada longa do cabo, o jogo espera depois de 14 quadros (0,23 s), e não de 60. Com as paradas acima,
  o centro rodou ~1330 quadros em 25 s, contra ~1480 antes.
- Membro **sem** o 0042 com centro novo pode ficar diferente: atualizar os dois consoles juntos.
- Falta no aparelho: memória livre do GA36, velocidade e som. O PS1 continua pausado.

**6, feita de outro jeito:** o projeto já marca a mudança de emulação na versão do core (`-lumeN`, que o convite
compara). Um campo novo preenchido à mão seria a mesma coisa, e um automático recusaria partidas boas a cada build. O
que faltava era não esquecer: um teste agora falha quando um patch de core de partida muda, até alguém decidir se o
número sobe. O convite não muda.

Já está bom, não mexer: `TCP_NODELAY` ligado nos dois lados, botões enviados na hora. O atraso dos sistemas por botões
é escolhido (1 a 2 quadros, 17 a 33 ms), dez vezes a ida e volta: a melhoria 1 quase não muda esses jogos.
Não estudado ainda: em que núcleo caem as interrupções do USB e o clock durante a espera; a visita mostra se vale.

**Pedido:** aprovar a visita e a melhoria 1 (código só depois da medida no cabo direto, se ela confirmar o ganho).
