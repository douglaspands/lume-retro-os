# Lume Retro OS: manual de instruções

> **Por que o Lume existe**
>
> - **Um sistema para todos os R36S.** O R36S tem muitas variantes de hardware (outras telas, outras placas, clones como o GA36). O Lume quer ser um sistema só para todas elas, com **um cartão que inicia nos dois consoles** (GA36 e R36S) sem regravar.
> - **Feito para jogar, para que toda criança possa jogar.** Um sistema leve e otimizado de verdade para jogos, que tira o máximo de um console barato e gasta pouca bateria.
>
> O Lume Retro OS foi criado por inteligência artificial (Claude, da Anthropic), sob a supervisão do desenvolvedor Douglas Panhota. Cada parte foi pedida, revisada e testada nos consoles por ele.

O Lume Retro OS é o sistema dos consoles portáteis R36S e GA36. Liga direto na lista de consoles, abre cada jogo no emulador certo e volta para o mesmo lugar quando o jogo termina.

![A lista de consoles](images/pt/dock.png)

As imagens deste manual saem do protótipo das telas, a 640x480, com jogos de exemplo. No console, os detalhes (números, nomes, cores do tema) podem ser um pouco diferentes.

## O que é o Lume

O Lume Retro OS é um sistema operacional livre para consoles portáteis de jogos retrô baratos, os da família do R36S. Ele substitui o sistema que vem de fábrica no cartão: liga rápido, mostra os seus jogos por console, escolhe sozinho o melhor emulador para cada sistema e deixa o aparelho pronto para jogar, sem menus técnicos. Por baixo é um Linux leve (Alpine estável) com o RetroArch e emuladores ajustados para o processador de cada console.

**O que ele traz:**

- uma lista de consoles e jogos com capas, busca, favoritos e recentes;
- um emulador por sistema, escolhido e ajustado para o seu console (o arcade tem alternativas, porque algumas placas só abrem num deles);
- save states, cópias do save, fotos (Fn+Y) e o menu do Fn durante o jogo;
- energia pensada para a bateria, com modo desempenho para os jogos pesados (PSP e N64 já vêm nele);
- jogar com outro console por um cabo USB-C: o cabo link do GB, GBC e GBA, e a partida em dupla dos outros sistemas;
- atualização pelo cabo do PC, sem tirar o cartão, e manutenção do cartão pelo próprio console.

**Consoles compatíveis:**

| Console | Processador | Situação |
|---|---|---|
| R36S "V5" | Rockchip RK3326 | compatível, testado no aparelho |
| GA36 (placa GA36-MB V1.2, clone do R36S) | Allwinner A33 | compatível, testado no aparelho (as duas variantes de tela) |
| Outras variantes do R36S (outros painéis e placas com RK3326) | Rockchip RK3326 | em teste: o sistema traz as configurações de tela de fábrica dessas variantes e escolhe sozinho a que funciona (ver "Boot e escolha da tela", abaixo) |

O **mesmo cartão** liga em qualquer um deles: dá para tirar o cartão de um console e pôr no outro.

## Para quem joga

1. [Primeiros passos e botões](pt-Primeiros-passos-e-botoes): ligar, desligar, suspender, os botões e os atalhos do Fn.
2. [Boot e escolha da tela (DTB)](pt-Boot-e-escolha-da-tela-DTB): o que aparece ao ligar e como escolher a tela do seu modelo.
3. [Lista de consoles e jogos](pt-Lista-de-consoles-e-jogos): o Dock, a grade de jogos, a busca e os favoritos.
4. [Tamagotchi](pt-Tamagotchi): cuidar do bichinho, a hora do console e o Paradise.
5. [Menu do jogo](pt-Menu-do-jogo): iniciar, save states, emulador, aspecto, suavização e desempenho de cada jogo.
6. [Menu do Fn durante o jogo](pt-Menu-do-Fn-durante-o-jogo): encerrar, reiniciar, gravar e carregar estado, controles, barra de status.
7. [Efeitos que os jogos usavam](pt-Efeitos-que-os-jogos-usavam): transparências e telas lentas, e como desligar.
8. [Save states e cópias do save](pt-Save-states-e-copias-do-save): os slots e as cópias guardadas antes de cada partida.
9. [Fotos](pt-Fotos): as fotos tiradas com Fn+Y.
10. [Armazenamento](pt-Armazenamento): copiar, mudar de cartão e apagar jogos, saves e save states.
11. [Configurações](pt-Configuracoes): cada item, de Wi-Fi a Games.
12. [Jogar com outro console](pt-Jogar-com-outro-console): dois consoles num cabo USB-C.
13. [Jogar com outro console pelo PC](pt-Jogar-com-outro-console-pelo-PC): os dois consoles nos cabos de um PC.
14. [Atualizar pelo cabo do PC](pt-Atualizar-pelo-cabo-do-PC): uma versão nova sem tirar o cartão.
15. [Changelog](Changelog) (em inglês): o que já foi feito, mês a mês.

## Para quem desenvolve

16. [Desenvolvimento](pt-Desenvolvimento): como gerar a imagem, o que ela contém e todos os comandos `lume`.
17. [Drivers de vídeo](pt-Drivers-de-video): o que o driver de um console novo precisa ter, e como conferir.

Outros idiomas: [English](en-Home) · [Español](es-Home)
