# Banco de testes do cabo link do GB e do GBC no PC

> O banco fala o protocolo do cabo pela rede. Desde o patch `0007`, o core usa as duas máquinas em cada
> console: rodar com `LUME_GB_PAIR=0`.

`gblink.c` é um frontend libretro mínimo que roda o `gambatte` com os patches do cabo
(`aports/_lume_patches/libretro-gambatte/*.patch`) e confere, sozinho, o lado do sistema do cabo
(tarefa 8.3, docs/LUME-LINK.md): o `link-want` e o `link-cable`. O jogo é uma ROM mínima feita pelo
próprio programa (escreve no registrador serial e fica lendo), então nenhum jogo é preciso.

O que ele confere:

1. uma transferência armada no relógio externo grava `link-want` com o pid já no primeiro quadro;
2. `link-cable` com `server 127.0.0.1 <porta>` sobe o cabo com o jogo rodando: o programa
   conecta, manda uma transferência e recebe a resposta do lado armado;
3. `link-cable` apagado derruba o cabo;
4. `link-cable` com `client 127.0.0.1 <porta+1>` faz o core conectar no programa;
5. um `link-cable` inválido também tira o cabo;
6. descarregar o jogo apaga o `link-want`;
7. uma transferência no relógio interno grava `link-want`, que sai ~3 s (180 quadros) depois do
   último uso da porta; sem `link-want`, o `link-cable` não é lido.

## Compilar e rodar

O core: a fonte do `gambatte` no commit fixado com os dois patches, compilada para o PC
(`make -f Makefile.libretro`, que liga `HAVE_NETWORK` no Linux).

```
gcc -O2 -Wall -o cache/tmp/gblink tools/gb-link-harness/gblink.c -ldl
cache/tmp/gblink <gambatte_libretro.so> cache/tmp/gblink-run 56431
```

A pasta faz o papel de `XDG_RUNTIME_DIR` (os arquivos ficam em `<pasta>/lume/`); as portas
`<porta>` a `<porta>+2` do *loopback* precisam estar livres. Saída 0 e `gblink: all checks passed`
quando tudo passou; cada conferência sai numa linha `gblink: ok: ...` ou `gblink: FAILED: ...`,
no meio das linhas `[Gambatte] link: ...` do core. As partes com rede rodam a 60 Hz (o core olha
os sockets algumas vezes por segundo de relógio); o resto roda o mais rápido possível.
