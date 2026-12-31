from lume_tool import catalog, leiame


def test_every_system_in_leiame():
    text = leiame.render()
    for s in catalog.load()["systems"]:
        assert s["name"] in text
        assert f"roms/{s['id']}/" in text
        for e in s["extensions"]:
            assert f".{e}" in text


def test_psx_bios_names_and_hle():
    text = leiame.render()
    for name in ("scph5500.bin", "scph5501.bin", "scph5502.bin", "scph1001.bin"):
        assert name in text
    assert "HLE" in text
    assert "bios/" in text


def _section(text: str, folder: str) -> str:
    """The LEIA-ME block of one system (from its `pasta:` line to the next system)."""
    start = text.index(f"pasta:      roms/{folder}/")
    end = text.find("\n\n", start)
    return text[start:] if end < 0 else text[start:end]


def test_arcade_folders_say_the_romset():
    # catalog-arcade-sega: each arcade folder names the romset of the default core
    text = leiame.render()
    for sid in ("arcade", "cps1", "cps2", "neogeo"):
        block = _section(text, sid)
        assert "Romset: FB Alpha v0.2.97.29" in block
        assert "Core alternativo: fbneo" in block and "outro romset (FBNeo" in block
    # game-experience-tuning 10.5: MAME 2003-Plus is the arcade folder's other alternative
    assert "Core alternativo: mame2003_plus" in _section(text, "arcade")
    assert "outro romset (MAME 2003-Plus)" in _section(text, "arcade")
    assert "mame2003_plus" not in _section(text, "cps1")
    # the other systems do not get a romset line
    assert "Romset" not in _section(text, "nes")


def test_neogeo_bios_goes_in_the_game_folder():
    block = _section(leiame.render(), "neogeo")
    assert "BIOS (obrigatória), em roms/neogeo/, este nome: neogeo.zip" in block
    assert "em bios/, " not in block


def test_segacd_bios_in_bios_folder():
    block = _section(leiame.render(), "segacd")
    for name in ("bios_CD_U.bin", "bios_CD_E.bin", "bios_CD_J.bin"):
        assert name in block
    assert "BIOS (obrigatória), em bios/" in block


def test_new_systems_in_leiame():
    # game-experience-tuning D8: TurboGrafx-16/CD and CPS-3
    text = leiame.render()
    assert "TurboGrafx-16\n  pasta:      roms/pcengine/" in text
    assert "TurboGrafx-CD\n  pasta:      roms/pcenginecd/" in text
    cd = _section(text, "pcenginecd")
    assert "BIOS (obrigatória), em bios/, este nome: syscard3.pce" in cd
    block = _section(text, "cps3")
    assert "Romset: FBNeo" in block
    # the only alternative is the PGO build of fbneo (lume-gpu 5.8): the same romset
    assert "Core alternativo: fbneo_pgo_lume" in block and "mesmo romset" in block
    assert "outro romset" not in block


def test_n64_and_psp_in_leiame():
    # psp-n64-portmaster 2.4: no BIOS on either; D9: the PSP on the PPSSPP standalone app, its
    # files under saves/psp/ppsspp/
    text = leiame.render()
    assert "Nintendo 64\n  pasta:      roms/n64/" in text
    assert "PlayStation Portable\n  pasta:      roms/psp/" in text
    n64, psp = _section(text, "n64"), _section(text, "psp")
    assert "Não precisa de BIOS" in n64 and "BIOS (" not in n64
    assert "Não precisa de BIOS" in psp and "saves/psp/ppsspp/" in psp
    assert "bios/PPSSPP/" not in psp
    assert "experimental" not in n64 + psp


def test_doom_in_leiame():
    # doom-core: the folder, .wad, and the factory prboom.wad the user does not copy
    text = leiame.render()
    assert "Doom\n  pasta:      roms/doom/\n  extensões:  .wad\n" in text
    doom = _section(text, "doom")
    assert "prboom.wad" in doom and "vem de fábrica em bios/" in doom
    assert "BIOS (" not in doom


def test_msx_in_leiame():
    # msx-core D2b, D5, D6: cartridges need no BIOS (the free C-BIOS), disk and tape one complete
    # original set; the files loose in bios/; zipped games
    text = leiame.render()
    assert "MSX\n  pasta:      roms/msx/\n" in text
    msx = _section(text, "msx")
    assert "BIOS (obrigatória só para .dsk, .cas e .m3u), em bios/." in msx
    assert "BIOS (obrigatória)," not in msx    # not mandatory for cartridges
    assert "MSX2+: MSX2P.rom, MSX2PEXT.rom; para .dsk e .m3u, também PANASONICDISK.rom\n" in msx
    assert "MSX2: MSX2.rom, MSX2EXT.rom; para .dsk e .m3u, também PHILIPSDISK.rom\n" in msx
    assert "MSX: MSX.rom; para .dsk e .m3u, também PHILIPSDISK.rom\n" in msx
    assert "BIOS (opcional), em bios/, este nome: MSX2PMUS.rom" in msx
    assert "C-BIOS só abre cartucho" in msx and "primeiro a\n  BIOS original" in msx
    assert "vão soltos em bios/" in msx
    assert "zipados (.zip ou .7z)" in msx and "crie um .m3u" in msx
    # a list for each (D2): the text says where the other games go
    assert "MSX2 e MSX2+ ficam em msx2/" in msx and "MSX2\n  pasta:      roms/msx2/\n" in text
    two = _section(text, "msx2")
    assert "Jogos de MSX ficam em msx/" in two and ".mx2) abrem sem copiar BIOS" in two
    assert "    MSX2: MSX2.rom, MSX2EXT.rom" in two and "    MSX: MSX.rom" not in two


def test_colecovision_in_leiame():
    # msx-core D10: coleco.rom is required by every game and has no free replacement
    text = leiame.render()
    assert "ColecoVision\n  pasta:      roms/colecovision/\n  extensões:  .col, .zip, .7z\n" in text
    col = _section(text, "colecovision")
    assert "BIOS (obrigatória), em bios/, este nome: coleco.rom" in col
    assert "não há uma\n  BIOS livre" in col and "zipados" in col


def test_tamagotchi_in_leiame():
    tama = _section(leiame.render(), "tamagotchi")
    assert "Não precisa de BIOS" in tama and "vive o tempo em que o jogo ficou fechado" in tama
    assert "hora do console certa" in tama and "BIOS (" not in tama


def test_wonderswan_in_leiame():
    # wonderswan-core D2, D3: one folder for both models, no BIOS, Select turns the screen
    text = leiame.render()
    assert "WonderSwan\n  pasta:      roms/wonderswan/\n  extensões:  .ws, .wsc, .zip, .7z\n" in text
    ws = _section(text, "wonderswan")
    assert "WonderSwan Color" in ws and "Não precisa de BIOS" in ws
    assert "o Select gira a tela" in ws and "BIOS (" not in ws


def test_neo_geo_pocket_in_leiame():
    # neogeo-pocket-core D2, D9: a folder for each model, no BIOS, Start is Option
    text = leiame.render()
    assert "Neo Geo Pocket\n  pasta:      roms/ngp/\n  extensões:  .ngp, .zip, .7z\n" in text
    assert ("Neo Geo Pocket Color\n  pasta:      roms/ngpc/\n"
            "  extensões:  .ngc, .ngpc, .npc, .zip, .7z\n") in text
    assert "fica em ngpc/" in _section(text, "ngp") and "fica em ngp/" in _section(text, "ngpc")
    for system in ("ngp", "ngpc"):
        part = _section(text, system)
        assert "Não precisa de BIOS" in part and "o Start é o Option" in part and "BIOS (" not in part


def test_saturn_in_leiame():
    # saturn-emulator 3.1: CHD first, discs by .m3u, optional BIOS
    saturn = _section(leiame.render(), "saturn")
    assert ".chd, .cue, .ccd, .mds, .m3u" in saturn
    assert "Prefira o disco em .chd" in saturn and "crie um .m3u" in saturn
    assert "BIOS (opcional), em bios/" in saturn and "BIOS (obrigatória" not in saturn
    assert "Em preparação" not in saturn and "não aparece" not in saturn
    assert "Em preparação" not in _section(leiame.render(), "sega32x")


def test_leiame_of_a_system_on_one_console():
    cat = catalog.load()
    saturn = next(s for s in cat["systems"] if s["id"] == "saturn")
    saturn.update(core_by_arch={}, emulators_by_arch={})
    assert "Em preparação" in _section(leiame.render(cat), "saturn")
    saturn["emulators_by_arch"] = {"aarch64": [{"runner": "saturn"}]}
    block = _section(leiame.render(cat), "saturn")
    assert "só no R36S: no GA36 este sistema não aparece" in block and "Em preparação" not in block
    saturn["emulators_by_arch"]["armv7"] = [{"runner": "saturn"}]
    assert "não aparece" not in _section(leiame.render(cat), "saturn")


def test_factory_reset_explained():
    assert "Apague esta pasta" in leiame.render()


def test_single_card_explained():
    # r36s-single-card, task 5.4: the same card on both consoles; .srm saves carry over,
    # save states may not (armv7 and aarch64)
    text = leiame.render()
    assert "o mesmo cartão inicia no GA36 e no R36S" in text
    assert "saves (.srm) funcionam nos dois" in text
    assert "save states podem não" in text and "armv7" in text and "aarch64" in text
    assert "cada log diz em qual console" in text
