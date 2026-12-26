# Banco de testes do cabo serial comum dos cores no PC

`seriallink.c` testa a peça comum dos cabos do Neo Geo Pocket e do WonderSwan
(`aports/_lume_shared/serial-link/`, tarefa 4.1 da `neogeo-pocket-core`, docs/LUME-LINK.md) sem core
e sem jogo. O programa faz o papel do RetroArch 1.22.2 (as chamadas do `netpacket`, o buffer de envio
de 128 KiB que bloqueia quando enche) e das duas portas seriais. O anfitrião e o convidado são dois
processos ligados por um *socket* que atrasa cada pacote.

O que ele confere:

1. o formato no fio, byte a byte, e pacotes quebrados ou de outro jogador ignorados;
2. o terceiro console recusado, e um console mudo há 3 s que dá o lugar a um novo;
3. `link-want` com o pid, os 180 quadros de folga e a saída ao fechar o jogo; o custo sem sessão;
4. 12.000 bytes em cada sentido, na ordem, com o tempo e as marcas de cada um, com 0, 2 e 10 ms de ida;
5. o mesmo com o convidado parado por 700 ms;
6. o convidado morto no meio: o anfitrião segue, lê o que já tinha chegado, e outro entra na sessão;
7. o anfitrião que sai;
8. versão do core ou protocolo diferente: os dois lados recusam e nenhum byte passa;
9. fila cheia com o convidado parado: entram 2.048 bytes, o resto é recusado e contado, nada bloqueia;
10. os dois em passo pelas promessas de tempo, e um só quadro lento quando o outro para.

## Compilar e rodar

No container, com avisos como erro e com o ASan e o UBSan (~40 s):

```
podman run --rm --network=none -v "$PWD":/repo:z localhost/lume-builder:3.25-x86_64 sh /repo/tools/serial-link-harness/run_tests.sh
```

Com `-e RETROARCH=/repo/<fonte do RetroArch>` o banco usa o `libretro.h` do RetroArch, o que confere a
cópia das definições dentro da peça.

Entre 32 e 64 bits (o convidado em armv7, o anfitrião em aarch64, pela QEMU do PC):

```
podman run --rm --network=none -v "$PWD":/repo:z localhost/lume-builder:3.25-armv7 sh /repo/tools/serial-link-harness/run_tests.sh build /repo/cache/tmp/seriallink-armv7
podman run --rm --network=none -v "$PWD":/repo:z localhost/lume-builder:3.25-aarch64 sh /repo/tools/serial-link-harness/run_tests.sh peer /repo/cache/tmp/seriallink-armv7
```

A suíte de unidade compila e roda o banco com o compilador do PC (`tests/unit/test_serial_link.py`).
Saída 0 e `seriallink: all checks passed` quando tudo passou; cada conferência sai numa linha
`seriallink: ok: ...` ou `seriallink: FAILED: ...`.
