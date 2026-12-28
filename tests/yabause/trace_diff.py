"""Names the first block of the test disc that two runs did differently, and lists its code.

usage: trace_diff.py RAM_A RAM_B [--seed N] [--blocks N] [--length N]

RAM_A and RAM_B are written by `host --ram` with a disc made by `make_disc.py --trace`.
"""

import argparse
import struct
import sys

import make_disc

HIGH = 0x100000  # work RAM high in the file, after work RAM low


def read(ram, address):
    at = HIGH + (address & 0xFFFFF)
    # 16-bit words of the console, in the order of the PC
    high, low = struct.unpack_from("<HH", ram, at)
    return high << 16 | low


def name(word):
    for table, mask in ((make_disc.NM, 0xF00F), (make_disc.N, 0xF0FF), (make_disc.FIXED, 0xFFFF)):
        for text, opcode in table.items():
            if word & mask == opcode:
                n, m = word >> 8 & 15, word >> 4 & 15
                return text + {0xF00F: f" r{m},r{n}", 0xF0FF: f" r{n}", 0xFFFF: ""}[mask]
    return ""


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("a")
    parser.add_argument("b")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--blocks", type=int, default=40)
    parser.add_argument("--length", type=int, default=48)
    args = parser.parse_args()
    a, b = open(args.a, "rb").read(), open(args.b, "rb").read()
    program = make_disc.build_program(args.seed, args.blocks, length=args.length, trace=True)
    count = args.blocks
    found = 0
    for cpu, base in (("master", make_disc.MASTER_DATA), ("slave", make_disc.SLAVE_DATA)):
        start = make_disc.TRACE[base]
        entries = (min(read(a, base + 0x1040), read(b, base + 0x1040)) - start) // (
            4 * make_disc.TRACE_WORDS)
        print(f"{cpu}: {entries} blocks traced")
        for i in range(entries):
            at = start + i * 4 * make_disc.TRACE_WORDS
            one, two = ([read(r, at + 4 * k) for k in range(make_disc.TRACE_WORDS)] for r in (a, b))
            if one == two:
                continue
            found = 1
            print(f"{cpu}: call {i}, block {i % count}")
            for k, reg in enumerate(make_disc.TRACE_NAMES):
                if one[k] != two[k]:
                    print(f"  {reg}: {one[k]:08x}, then {two[k]:08x}")
            if i:
                before = at - 4 * make_disc.TRACE_WORDS
                print("  before:", " ".join(f"{read(a, before + 4 * k):08x}" for k in range(8)))
            first = (program.labels[f"block{i % count}"] - make_disc.LOAD) // 2
            block = program.words[first + 8:first + 170]
            block = block[:block.index(0x0C29)]  # movt r12: the end of the random part
            print("  " + "; ".join(f"{word:04x} {name(word)}".strip() for word in block))
            break
    return found


if __name__ == "__main__":
    sys.exit(main())
