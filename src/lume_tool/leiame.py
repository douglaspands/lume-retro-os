"""Renders LEIA-ME.txt for the ROMS partition from the system catalog.

The text itself is user-facing Portuguese content (one of the translated texts); the
code around it is English like the rest of the project.
"""

from __future__ import annotations

from lume_tool import catalog

_HEAD = """\
LUME RETRO OS - PARTIÇÃO DE JOGOS (ROMS)
=========================================

Copie os jogos para a pasta do sistema dentro de "roms" e ligue o console.
As listas de jogos são montadas a cada boot. Arquivos com extensão fora da
lista do sistema são ignorados.

Pastas:
  roms/<sistema>/   jogos
  bios/             BIOS (veja abaixo)
  saves/            saves dos jogos (uma pasta por sistema)
  states/           save states (uma pasta por sistema)
  screenshots/      capturas de tela
  system/           configuração do sistema. Apague esta pasta para voltar à
                    configuração de fábrica: jogos, saves e states continuam.

Fuso horário e nome do aparelho: crie system/etc/timezone (ex.: America/Sao_Paulo)
e system/etc/hostname com o valor desejado.

Um cartão, dois consoles: o mesmo cartão inicia no GA36 e no R36S, sem regravar.
Os dois usam esta partição: jogos, BIOS, saves e configuração passam de um console
para o outro. Os saves (.srm) funcionam nos dois; os save states podem não
funcionar no outro console (o GA36 é armv7 e o R36S é aarch64). Os logs dos dois
ficam juntos em logs/, e cada log diz em qual console foi gerado.

Sistemas
--------
"""


# Romset accepted by each alternative core offered in the arcade folders.
_ALT_ROMSET = {"fbneo": "FBNeo, da versão do core da imagem",
               # the same FBNeo built with PGO (lume-gpu 5.8): the same romset
               "fbneo_pgo_lume": "FBNeo, da versão do core da imagem",
               "mame2003_plus": "MAME 2003-Plus",
               # the same MAME 2003-Plus built with PGO (lume-gpu 5.8): the same romset
               "mame2003_plus_pgo_lume": "MAME 2003-Plus"}


def _dotted(exts: list[str]) -> str:
    dotted = ["." + e for e in exts]
    return dotted[0] if len(dotted) == 1 else ", ".join(dotted[:-1]) + " e " + dotted[-1]


def _bios_sets(items: list[dict]) -> str:
    """BIOS items with a `set` (msx-core D5, D6): the files of one set are needed together,
    only by the game types in `extensions`, and one complete set is enough."""
    sets: dict[str, list[dict]] = {}
    for b in items:
        sets.setdefault(b["set"], []).append(b)
    every = list(dict.fromkeys(e for b in items for e in b["extensions"]))
    out = [f"  BIOS (obrigatória só para {_dotted(every)}), em bios/.\n",
           "  Basta um destes conjuntos completo:\n"]
    for name, group in sets.items():
        used = {e for b in group for e in b["extensions"]}
        always, some = [], {}
        for b in group:
            if set(b["extensions"]) == used:
                always += b["files"]
            else:
                some.setdefault(_dotted(b["extensions"]), []).extend(b["files"])
        extra = "".join(f"; para {exts}, também {', '.join(f)}" for exts, f in some.items())
        out.append(f"    {name}: {', '.join(always)}{extra}\n")
    return "".join(out)


# the consoles by the architecture of the catalog
_CONSOLES = {"armv7": "GA36", "aarch64": "R36S"}


def _availability(s: dict) -> str:
    """A system that a console does not offer: the folder is on the card for both."""
    on = [name for arch, name in _CONSOLES.items() if catalog.offered(s, arch)]
    if len(on) == len(_CONSOLES):
        return ""
    if not on:
        return "  Em preparação: este sistema ainda não aparece no console, nem com jogos na pasta.\n"
    off = next(name for name in _CONSOLES.values() if name not in on)
    return f"  Por enquanto só no {on[0]}: no {off} este sistema não aparece.\n"


def render(cat: dict | None = None) -> str:
    cat = cat or catalog.load()
    out = [_HEAD]
    for s in cat["systems"]:
        exts = ", ".join("." + e for e in s["extensions"])
        out.append(f"\n{s['name']}\n  pasta:      roms/{s['id']}/\n  extensões:  {exts}\n")
        out.append(_availability(s))
        in_sets = [b for b in s["bios"] if "set" in b]
        if in_sets:
            out.append(_bios_sets(in_sets))
        for b in s["bios"]:
            if "set" in b:
                continue
            names = ", ".join(b["files"])
            need = "obrigatória" if b["required"] else "opcional"
            # The Neo Geo BIOS (neogeo.zip) is looked up next to the games, not in bios/
            where = f"em roms/{s['id']}/" if s["id"] == "neogeo" else "em bios/"
            kind = "este nome" if len(b["files"]) == 1 else "um destes nomes"
            out.append(f"  BIOS ({need}), {where}, {kind}: {names}\n")
            out.append(f"    {b['note']}\n")
        if s["romset"]:
            out.append(f"  Romset: {s['romset']}.\n")
            out.append("  Use o arquivo .zip do jogo sem descompactar, com o nome original.\n")
            for alt in s["alt_cores"]:
                if s["romset"].startswith(_ALT_ROMSET[alt].split(",")[0]):
                    # the same romset (the PGO build of the system's own core)
                    out.append(
                        f"  Core alternativo: {alt} (escolha no menu do RetroArch). Usa o\n"
                        f"  mesmo romset.\n")
                    continue
                out.append(
                    f"  Core alternativo: {alt} (escolha no menu do RetroArch). Ele usa\n"
                    f"  outro romset ({_ALT_ROMSET[alt]}): um jogo que abre num core pode\n"
                    f"  não abrir no outro.\n")
        if s["id"] == "psx":
            out.append("  Jogos de vários discos: crie um .m3u listando os .cue/.chd.\n")
        if s["id"] == "saturn":
            # saturn-emulator D5, D11: CHD first, one entry for a game of several discs
            out.append("  Prefira o disco em .chd. A BIOS original é opcional e não vem com o sistema.\n"
                       "  Jogos de vários discos: crie um .m3u com o nome do jogo, um disco por linha.\n"
                       "  Para o jogo aparecer uma vez só, guarde os discos numa subpasta cujo nome\n"
                       "  começa com ponto (ex.: .discos/) e escreva no .m3u .discos/nome.chd.\n")
        if s["id"] == "n64":
            out.append("  Não precisa de BIOS. Use o arquivo do jogo (.z64, .n64, .v64) ou o\n"
                       "  .zip com um jogo dentro.\n")
        if s["id"] == "psp":
            out.append("  Não precisa de BIOS. Abre no PPSSPP (o emulador próprio, fora do\n"
                       "  RetroArch); saves, states e configurações dele ficam em\n"
                       "  saves/psp/ppsspp/. Fn+Start fecha o jogo.\n")
        if s["id"] == "doom":
            # doom-core D4/D5: prboom.wad is a factory file of bios/, the user brings the IWAD
            out.append("  Traga só o WAD do jogo (doom.wad, doom2.wad, freedoom1.wad...). O\n"
                       "  arquivo do motor, prboom.wad, vem de fábrica em bios/ e não precisa\n"
                       "  ser copiado. Um PWAD solto nesta pasta abre com o IWAD que o core\n"
                       "  achar.\n")
        if s["id"] in ("msx", "msx2"):
            # msx-core D2, D2b, D5: a folder for each list; zipped games; the original BIOS first,
            # the C-BIOS as fallback
            one = s["id"] == "msx"
            out.append(f"  Jogos de {'MSX2 e MSX2+ ficam em msx2/' if one else 'MSX ficam em msx/'}.\n"
                       f"  Cartuchos (.rom, {'.mx1' if one else '.mx2'}) abrem sem copiar BIOS. O console usa primeiro a\n"
                       "  BIOS original, se ela estiver em bios/ (a geração completa mais nova: MSX2+,\n"
                       "  MSX2 ou MSX). Sem ela entra a C-BIOS, livre, que vem com o sistema.\n"
                       "  A C-BIOS só abre cartucho: disquete (.dsk, .m3u) e fita (.cas), soltos ou\n"
                       "  zipados, precisam da BIOS original.\n"
                       "  Os arquivos de BIOS vão soltos em bios/, sem subpasta, com os nomes acima.\n"
                       "  Os jogos podem ficar zipados (.zip ou .7z), um jogo por pacote; um texto\n"
                       "  junto dele não atrapalha.\n"
                       "  Jogos de vários disquetes: de cada pacote abre um arquivo só; crie um .m3u\n"
                       "  listando os .dsk.\n")
        if s["id"] == "colecovision":
            out.append("  Todo jogo precisa da coleco.rom, a BIOS original, solta em bios/: não há uma\n"
                       "  BIOS livre de reserva. Os jogos podem ficar zipados (.zip ou .7z).\n")
        if s["id"] == "wonderswan":
            # wonderswan-core D2, D3: one folder for both models, no BIOS, a screen that turns
            out.append("  Uma pasta só para o WonderSwan e o WonderSwan Color. Não precisa de BIOS.\n"
                       "  Há jogos deitados e em pé: o Select gira a tela.\n")
        if s["id"] == "tamagotchi":
            # tamagotchi-core D3, D4, D5
            out.append("  O primeiro modelo (P1). Não precisa de BIOS. Botões: Y, B e A, ou esquerda, baixo e\n"
                       "  direita. O bichinho é gravado sozinho e vive o tempo em que o jogo ficou fechado.\n"
                       "  Só abre com a hora do console certa.\n")
        if s["id"] in ("ngp", "ngpc"):
            # neogeo-pocket-core D2, D9: a folder for each model, no BIOS, Start is Option
            other = "Color fica em ngpc/" if s["id"] == "ngp" else "preto e branco fica em ngp/"
            out.append(f"  O {other}. Não precisa de BIOS.\n"
                       "  Os botões A e B são os do console, e o Start é o Option.\n")
        if s["id"] == "love":
            out.append("  Jogos LÖVE (11.5) em arquivo .love. Fn+Start fecha o jogo.\n")
        if s["id"] == "ports":
            out.append("  Scripts .sh nativos (Linux, musl), abertos pelo launcher.\n"
                       "  Fn+Start fecha o script e tudo o que ele abriu.\n")
    return "".join(out)
