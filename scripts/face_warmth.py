"""Objective porcelain-skin check on a run's video frames.

Porcelain skin is pale and grey: a face that should be warm loses its
redness. Pass a folder of frames per run (crops around one face, the same
moment of a cutscene in each run) and their names:

    ffmpeg -ss 100 -t 16 -i run.mkv -vf "fps=2,crop=420:420:1200:200" run/f%02d.png
    python -I scripts/face_warmth.py <folder> run1 run2 ...

For each run it prints the redness (R - G) of skin-coloured pixels
(R > G > B, which leaves out a magenta shirt), median, 90th percentile
and maximum over the frames. On the boat-save bench's baby scene, the
maximum separated 12 of 12 runs judged by eye: porcelain 40.8-49.3, clean
56.5-59.0 (docs/runs/2026-11-27.md).
"""
import glob
import os
import sys

import numpy as np
from PIL import Image


def score(path):
    a = np.asarray(Image.open(path).convert("RGB")).astype(np.float32)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    lum = (r + g + b) / 3
    skin = (r > g) & (g > b) & (lum > 60) & (lum < 240)
    if skin.sum() < 3000:
        return None
    return float((r - g)[skin].mean())


def main():
    root = sys.argv[1]
    for run in sys.argv[2:]:
        s = sorted(x for x in (score(p) for p in sorted(glob.glob(os.path.join(root, run, "*.png")))) if x is not None)
        if not s:
            print(f"{run:8s} no frame with enough skin")
            continue
        print(f"{run:8s} n={len(s):2d} redness median={s[len(s)//2]:5.1f} p90={s[int(.9*(len(s)-1))]:5.1f} max={s[-1]:5.1f}")


if __name__ == "__main__":
    main()
