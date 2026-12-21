"""Make a GBA ROM from an ARM ELF object: its one code section at 0xC0, after a
branch and a header (the link harness's test programs, README.md).

usage: mkrom.py <obj.o> <out.gba>
Fails if the code has relocations or the object uses data sections.
"""
import struct
import sys


def main() -> int:
    obj, out = sys.argv[1], sys.argv[2]
    data = open(obj, "rb").read()
    if data[:4] != b"\x7fELF" or data[4] != 1:
        sys.exit("an ELF32 object is expected")
    shoff, = struct.unpack_from("<I", data, 0x20)
    shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x2E)
    secs = [struct.unpack_from("<IIIIII", data, shoff + i * shentsize) for i in range(shnum)]
    strtab = secs[shstrndx][4]

    def name(n: int) -> str:
        return data[strtab + n:data.index(b"\0", strtab + n)].decode()

    text = None
    for n, typ, _flags, _addr, off, size in secs:
        s = name(n)
        if typ in (4, 9) and ".text" in s:  # RELA, REL against the code
            sys.exit(f"relocations in {s}: the code is not position independent")
        if s.startswith((".data", ".bss", ".rodata")) and size:
            sys.exit(f"section {s} in use")
        if (s == ".text" or s.startswith(".text.")) and size:
            if text is not None:
                sys.exit("more than one code section")
            text = data[off:off + size]
    if not text:
        sys.exit("no code")
    rom = bytearray(0xC0)
    struct.pack_into("<I", rom, 0, 0xEA000000 | ((0xC0 - 8) >> 2))  # b 0xC0
    rom[0xA0:0xAC] = b"LINKNORMAL\0\0"
    rom[0xAC:0xB0] = b"LNKN"
    rom[0xB2] = 0x96
    rom += text
    rom += b"\0" * (-len(rom) % 0x8000)
    open(out, "wb").write(rom)
    print(f"{out}: {len(text)} bytes of code")
    return 0


if __name__ == "__main__":
    sys.exit(main())
