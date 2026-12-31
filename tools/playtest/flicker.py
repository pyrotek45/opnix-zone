"""Finds what flickers: pixels that change and come straight back (A B A), which nothing that moves does.

    flicker.py watch OUT FRAMES      takes the pictures of a running game as they come (see record.sh)
    flicker.py heat OUT FROM TO      paints red where it flickers between two frames: OUT_heat_FROM.png
    flicker.py strip OUT FRAME...    puts frames side by side: OUT_strip.png
"""
import os
import subprocess
import sys
import time

import numpy as np

WIDE, HIGH, RATE = 640, 360, 30
SIZE = WIDE * HIGH * 3
# How many steps of 256 a pixel has to jump to be seen, and how near to where it was it has to come back.
JUMPS, BACK = 14, 0.35
# Seconds without a new picture, after the game has ended, until the film is closed.
PATIENCE = 4


def there_and_back(before, now, after):
    """Which pixels left and came back."""
    jump = np.minimum(abs(now - before), abs(now - after))
    return (jump > JUMPS) & (abs(before - after) < jump * BACK) & ((now - before) * (now - after) > 0)


def grey(picture):
    return picture.astype(np.int16).mean(2)


def writer(path, wide, high, *more):
    return subprocess.Popen(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{wide}x{high}",
         "-r", str(RATE), "-i", "-", *more, path], stdin=subprocess.PIPE)


def frames(out, choose):
    raw = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-i", out + ".mp4", "-vf", f"select={choose}", "-vsync", "0",
         "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, HIGH, WIDE, 3)


def watch(out, last):
    film = writer(out + ".mp4", WIDE, HIGH, "-c:v", "libx264", "-preset", "veryfast", "-crf", "20")
    seen, n = [], 0
    with open(out + ".flick", "w") as told:
        while n < last:
            path = out + ("" if n == 0 else f"_{n}") + ".ppm"
            if not os.path.exists(path) or os.path.getsize(path) < SIZE:
                done = out + ".done"
                if os.path.exists(done) and time.time() - os.path.getmtime(done) > PATIENCE:
                    break
                time.sleep(0.05)
                continue
            with open(path, "rb") as f:
                picture = np.frombuffer(f.read()[-SIZE:], np.uint8).reshape(HIGH, WIDE, 3)
            os.remove(path)
            film.stdin.write(picture.tobytes())
            seen = (seen + [grey(picture)])[-3:]
            if len(seen) == 3:
                a, b, c = seen
                jump = b.mean() - (a.mean() + c.mean()) / 2
                told.write(f"{n - 1} {there_and_back(a, b, c).sum()} {b.mean():.2f} {jump:.2f}\n")
            n += 1
    film.stdin.close()
    film.wait()
    print(n, "frames in", out + ".mp4")


def heat(out, first, last):
    film = frames(out, f"between(n\\,{first}\\,{last})")
    g = [grey(p) for p in film]
    hits = np.zeros((HIGH, WIDE))
    for a, b, c in zip(g, g[1:], g[2:]):
        hits += there_and_back(a, b, c)
    middle = film[len(film) // 2]
    dim = (middle * 0.45).astype(np.uint8)
    dim[..., 0] = np.minimum(255, dim[..., 0] + hits * 255 / max(2, len(g) * 0.25))
    path = f"{out}_heat_{first}.png"
    w = writer(path, WIDE * 2, HIGH, "-frames:v", "1")
    w.communicate(np.concatenate([middle, dim], 1).tobytes())
    print(path)


def strip(out, which):
    film = frames(out, "+".join(f"eq(n\\,{n})" for n in which))
    w = writer(out + "_strip.png", WIDE, HIGH * len(film), "-frames:v", "1")
    w.communicate(film.tobytes())
    print(out + "_strip.png")


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    what, base, numbers = sys.argv[1], sys.argv[2], [int(n) for n in sys.argv[3:]]
    {"watch": lambda: watch(base, *numbers), "heat": lambda: heat(base, *numbers), "strip": lambda: strip(base, numbers)}[what]()
