"""Aggregates the results of measure.sh by system, and makes the pictures to look at.

    report.py table <out>                      the numbers of each system, no game apart
    report.py sheet <out>/<system> <png>       one line of pictures a game: did it get into play?
    report.py runs <out>/<system> <png> <shortest> <longest>
                                               the A B A B runs of that length, enlarged
    report.py mix <alt1.ppm> <alt2.ppm> <png>  the two frames and half of each
    report.py pair <wide.ppm> <png>            512 columns and the average of each pair

The table names no game and gives shares, not how many games were measured. The pictures are
private: they stay in cache/.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

KINDS = ("checker", "columns", "alone")
CONTRASTS = ("low", "high")
LENGTHS = (3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 32, 64)
# A game "uses" a trick when it is on the screen in this part of the frames of play
USES = (0.01, 0.05, 0.20)


def load(folder: Path, letter: str = "s") -> list[dict]:
    """The results of a system, the seeds of a game added up. `letter`: s, or n for no sprite limit."""
    games: dict[str, dict] = {}
    for path in sorted(folder.glob(f"*-{letter}*.json")):
        run = json.loads(path.read_text())
        game = games.setdefault(path.name.split("-")[0], {})
        for phase in ("play", "other"):
            into = game.setdefault(phase, {})
            for key, value in run[phase].items():
                if isinstance(value, list):
                    into[key] = [a + b for a, b in zip(into.get(key, [0] * len(value)), value)]
                else:
                    into[key] = into.get(key, 0) + value
        for key in ("probe_pseudo", "probe_mode56", "probe_interlace"):
            game[key] = game.get(key, 0) + run[key]
    return list(games.values())


def share(part: float, whole: float) -> float:
    return part / whole if whole else 0.0


def using(games: list[dict], key: str, least: float) -> float:
    """The share of the games in play that have `key` in at least `least` of the frames of play."""
    playing = [g for g in games if g["play"]["frames"]]
    return share(sum(share(g["play"][key], g["play"]["frames"]) >= least for g in playing), len(playing))


def runs_from(games: list[dict], shortest: int, kinds=KINDS, contrasts=CONTRASTS, phase="play") -> int:
    return sum(sum(g[phase][f"{k}_{c}"][shortest:]) for g in games for k in kinds for c in contrasts)


def run_pixels(games: list[dict], shortest: int, kinds=KINDS) -> int:
    """Pixels in runs that long or longer (a run in the last bar counts as the bar)."""
    return sum(n * count for g in games for k in kinds for c in CONTRASTS
               for n, count in enumerate(g["play"][f"{k}_{c}"]) if n >= shortest)


def summary(folder: Path) -> list[str]:
    games = load(folder)
    if not games:
        return []
    play = {key: sum(g["play"][key] for g in games) for key in games[0]["play"]
            if not isinstance(games[0]["play"][key], list)}
    total = play["frames"] + sum(g["other"]["frames"] for g in games)
    out = [f"## {folder.name}",
           f"games that answered to the pad: {share(sum(g['play']['frames'] > 0 for g in games), len(games)):.0%}; "
           f"frames in play: {share(play['frames'], total):.0%}; "
           f"least of a game: {min(share(g['play']['frames'], g['play']['frames'] + g['other']['frames']) for g in games):.0%}"]
    for name, key in (("alternation, 16 pixels", "alt_frames_small"), ("alternation, 64 pixels", "alt_frames_sprite"),
                      ("whole screen in turns", "alt_frames_flash"), ("pairs A A B B", "pair_frames"),
                      ("512 columns", "wide"), ("512 columns with detail", "wide_detail")):
        uses = ", ".join(f"{using(games, key, least):.0%} (>={least:.0%})" for least in USES)
        out.append(f"{name}: {share(play[key], play['frames']):.2%} of the frames; games: {uses}")
    out.append(f"pixels that change and alternate: {share(play['alt_px'], play['alt_px'] + play['moved_px']):.2%}; "
               f"left out as motion: {share(play['motion_px'], play['alt_px'] + play['motion_px']):.1%} of the candidates")
    for name in ("pseudo", "mode56", "interlace"):
        key = f"probe_{name}"
        out.append(f"asked for {name}: {share(sum(g[key] for g in games), total):.2%} of all frames; "
                   f"games {share(sum(g[key] > 0 for g in games), len(games)):.0%}")
    limit = load(folder, "n")
    if limit:
        def alternating(group: list[dict]) -> float:
            return share(sum(g["play"]["alt_px"] for g in group), sum(g["play"]["frames"] for g in group))
        out.append(f"alternating pixels a frame: {alternating(games):.1f}; "
                   f"without the sprite limit of the console: {alternating(limit):.1f}")
        uses = ", ".join(f"{using(limit, 'alt_frames_sprite', least):.0%} (>={least:.0%})" for least in USES)
        out.append(f"without the limit, alternation of 64 pixels: games: {uses}")
    out.append("runs of a line, in play:")
    out.append("| from | checker | columns | alone | high contrast | pixels kept | games with it in 1% of the frames |")
    out.append("|---|---|---|---|---|---|---|")
    pixels = run_pixels(games, 3)
    for n in LENGTHS:
        every = runs_from(games, n)
        kinds = " | ".join(f"{share(runs_from(games, n, (k,)), every):.0%}" for k in KINDS)
        with_it = share(sum(share(g["play"]["run_frames_with"][n], g["play"]["run_frames"]) >= 0.01
                            for g in games), len(games))
        out.append(f"| {n} | {kinds} | {share(runs_from(games, n, contrasts=('high',)), every):.0%} | "
                   f"{share(run_pixels(games, n), pixels):.1%} | {with_it:.0%} |")
    mesh = sum(n * sum(g["play"]["mesh"][n] for g in games) for n in range(7, 65))
    out.append(f"one colour over a picture, pixels against the ones of A B A B runs from 7: "
               f"{share(mesh, run_pixels(games, 7)):.0%}")
    return out


def read_picture(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB"))


def half(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return ((a.astype(np.uint16) + b) // 2).astype(np.uint8)


def pair_average(wide: np.ndarray) -> np.ndarray:
    """512 columns: each pair of columns becomes its average, twice, so that the size is the same."""
    return np.repeat(half(wide[:, 0::2], wide[:, 1::2]), 2, axis=1)


def line_runs(line: np.ndarray) -> list[tuple[int, int]]:
    """(start, length) of the A B A B runs of a line of colours, 3 or longer."""
    runs, x, width = [], 0, len(line)
    while x + 2 < width:
        end = x + 1
        while end < width and line[end] != line[end - 1] and (end == x + 1 or line[end] == line[end - 2]):
            end += 1
        if end - x >= 3:
            runs.append((x, end - x))
        x = end - 1 if end > x + 2 else x + 1
    return runs


def side_by_side(pictures: list[np.ndarray], out: Path, scale: int = 2) -> None:
    gap = np.full((pictures[0].shape[0], 8, 3), 255, np.uint8)
    row = [part for p in pictures for part in (p, gap)][:-1]
    image = Image.fromarray(np.concatenate(row, axis=1))
    image.resize((image.width * scale, image.height * scale), Image.Resampling.NEAREST).save(out)


def sheet(folder: Path, out: Path, columns: int = 12) -> None:
    prefixes = sorted({p.name.rsplit("-", 1)[0] for p in folder.glob("*-s1-*.ppm")})
    image = Image.new("RGB", (columns * 132, len(prefixes) * 104), "white")
    draw = ImageDraw.Draw(image)
    for row, prefix in enumerate(prefixes):
        shots = sorted((p for p in folder.glob(f"{prefix}-[op]*.ppm")), key=lambda p: p.stem[-6:])
        for column in range(columns):
            if not shots:
                continue
            shot = shots[min(len(shots) - 1, column * len(shots) // columns)]
            image.paste(Image.open(shot).convert("RGB").resize((128, 96)), (column * 132, row * 104))
            draw.rectangle((column * 132, row * 104, column * 132 + 26, row * 104 + 10), "black")
            draw.text((column * 132 + 1, row * 104), f"{prefix[:3]}{shot.stem[-7]}", "yellow")
    image.save(out)


def run_crops(folder: Path, out: Path, shortest: int, longest: int, columns: int = 12, rows: int = 10) -> None:
    """Different places with a run of that length, a few of each picture, 40x20 pixels each."""
    found: list[tuple[np.ndarray, int, str]] = []
    seen = set()
    for path in sorted(folder.glob("*-s*-[op]*.ppm"), key=lambda p: (p.stem[-6:], p.name)):
        picture = read_picture(path)
        colours = picture.astype(np.uint32) @ np.array([65536, 256, 1], np.uint32)
        taken = 0
        for y in range(0, colours.shape[0]):
            for start, length in line_runs(colours[y]):
                if not shortest <= length <= longest or taken >= 3:
                    continue
                key = (path.name[:3], colours[y, start:start + length + 3].tobytes())
                if key in seen:
                    continue
                seen.add(key)
                top = min(max(0, y - 10), colours.shape[0] - 20)
                left = min(max(0, start + length // 2 - 20), colours.shape[1] - 40)
                found.append((picture[top:top + 20, left:left + 40], length, path.name[:3]))
                taken += 1
    step = max(1, len(found) // (columns * rows))
    image = Image.new("RGB", (columns * 164, rows * 94), "white")
    draw = ImageDraw.Draw(image)
    for n, (crop, length, game) in enumerate(found[::step][:columns * rows]):
        x, y = n % columns * 164, n // columns * 94
        image.paste(Image.fromarray(crop).resize((160, 80), Image.Resampling.NEAREST), (x, y))
        draw.text((x + 2, y + 80), f"{game} L{length}", "black")
    image.save(out)


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__)
        return 2
    command, first = argv[0], Path(argv[1])
    if command == "table":
        for system in sorted(p for p in first.iterdir() if p.is_dir()):
            print("\n".join(summary(system)), end="\n\n")
    elif command == "sheet":
        sheet(first, Path(argv[2]))
    elif command == "runs":
        run_crops(first, Path(argv[2]), int(argv[3]), int(argv[4]))
    elif command == "mix":
        a, b = read_picture(first), read_picture(Path(argv[2]))
        side_by_side([a, b, half(a, b)], Path(argv[3]))
    elif command == "pair":
        wide = read_picture(first)
        side_by_side([wide, pair_average(wide)], Path(argv[2]), 1 if wide.shape[0] > 300 else 2)
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
