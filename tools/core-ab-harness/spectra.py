"""Objective comparison of WAVs dumped by runner.c against a reference dump of the same frames.

usage: spectra.py <folder>   (numpy; files <game>-<n>-<variant>.wav, the reference of each
game is the one with "reference" or "fm-nuked" in its name, else the first)

Per file: level (RMS dBFS), log-spectral distance to the reference (LSD, dB, 50 Hz-16 kHz,
level-matched), energy above 12 kHz relative to the whole (dB, aliasing and hiss show up
here), and the quiet floor (10th percentile of 20 ms RMS, dBFS; a DC offset shows up here).
"""
import struct
import sys
from pathlib import Path

import numpy as np


def load(path):
    b = Path(path).read_bytes()
    rate = struct.unpack_from("<I", b, 24)[0]
    data = np.frombuffer(b[44:], dtype="<i2").astype(np.float64) / 32768.0
    st = data.reshape(-1, 2)
    return rate, st.mean(axis=1)


def psd(rate, x):
    n = 1 << int(round(np.log2(rate * 0.093)))
    hop = n // 2
    w = np.hanning(n)
    frames = [x[i:i + n] * w for i in range(0, len(x) - n, hop)]
    p = np.mean([np.abs(np.fft.rfft(f)) ** 2 for f in frames], axis=0)
    f = np.fft.rfftfreq(n, 1.0 / rate)
    return f, p


GRID = np.geomspace(50, 16000, 300)


def on_grid(f, p):
    return np.interp(GRID, f, 10 * np.log10(p + 1e-20))


def hf_ratio(f, p):
    tot = p[(f > 20) & (f < 20000)].sum()
    hf = p[(f >= 12000) & (f < 20000)].sum()
    return 10 * np.log10(hf / tot + 1e-20)


def floor_db(rate, x):
    n = int(rate * 0.02)
    r = [np.sqrt(np.mean(x[i:i + n] ** 2)) for i in range(0, len(x) - n, n)]
    return 20 * np.log10(np.percentile(r, 10) + 1e-6)


def main():
    folder = Path(sys.argv[1])
    for prefix in sorted({p.name.split("-")[0] for p in folder.glob("*.wav")}):
        files = sorted(folder.glob(f"{prefix}-*.wav"))
        ref = next((p for p in files if "reference" in p.name or "fm-nuked" in p.name), files[0])
        rr, rx = load(ref)
        rf, rp = psd(rr, rx)
        rg = on_grid(rf, rp)
        band = (GRID > 100) & (GRID < 4000)
        print(f"{prefix} (reference: {ref.name.split('-', 1)[1]})")
        for p in files:
            r, x = load(p)
            f, pw = psd(r, x)
            g = on_grid(f, pw)
            g_matched = g - (g[band].mean() - rg[band].mean())
            lsd = np.sqrt(np.mean((g_matched - rg) ** 2))
            rms = 20 * np.log10(np.sqrt(np.mean(x ** 2)) + 1e-9)
            print(f"  {p.name.split('-', 1)[1]:<26} rate {r:>5}  rms {rms:6.1f} dBFS  "
                  f"LSD {lsd:5.2f} dB  >12k {hf_ratio(f, pw):6.1f} dB  floor {floor_db(r, x):6.1f} dBFS")


if __name__ == "__main__":
    main()
