#!/usr/bin/env python3
"""Has the game photograph everything the guide shows: photos.py <facts.json> <where to> [names...]"""
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

from PIL import Image, ImageEnhance

ROOT = Path(__file__).resolve().parents[3]
GAME = Path(os.environ.get("BIN", ROOT / "target/debug/hush"))
AT_ONCE = 2
FRAMES = 45
# Where the figure stands on the page of what is worn, as shares of the whole window.
FIGURE = (0.2725, 0.1390, 0.4660, 0.6840)
# The floor a side stair leads to, for the floor it leaves from.
ASIDE = {4: 601, 10: 611, 16: 621, 22: 631}
FACING, TURNED = "0.35", "2.6"
DREAD = 3
# What guardians do before everybody, each by one who does it, and frames until it is at its height.
FEATS = {"Fall": (3, 85), "Rain": (6, 70), "Rings": (9, 70), "Spokes": (12, 70), "Slices": (15, 70), "Beams": (21, 70)}


@dataclass
class Photo:
    name: str
    scene: str
    size: str = "1280x720"
    env: dict = field(default_factory=dict)
    figure: bool = False
    frames: int = FRAMES
    brighter: float = 1.1


def figure(name, suit, quality=DREAD, turn=FACING, size="1920x1080"):
    env = {"HUSH_SUIT": f"{suit.replace(' ', '')}:{quality}", "HUSH_TURN": turn}
    return Photo(name, "you:9", size, env, figure=True)


def wanted(facts):
    photo = {"HUSH_PHOTO": "1"}
    names = {s["id"]: s["name"] for s in facts["suits"]}
    for suit in ("Redhand", "Quiet", "Crowfather", "Drowned"):
        yield figure(f"big_{suit}", names[suit], size="3840x2160")
    for id, name in names.items():
        yield figure(f"suit_{id}", name)
    yield figure("back_Crowfather", names["Crowfather"], turn=TURNED)
    for quality in range(5):
        yield figure(f"state_{quality}", names["Gravewarden"], quality)
    worn = {"HUSH_SUIT": "REDHAND:3"}
    for name, scene, env in [
        ("ui_you", "you:9:6", worn), ("ui_cast", "cast", {}), ("ui_fight", "heavy", {}), ("ui_mark", "pack:8", {}), ("ui_gore", "gore:2", {}), ("ui_block", "block", {}), ("ui_swing", "swing", {}),
        ("ui_shop", "shop", {}), ("ui_offer", "offer", {}), ("ui_asked", "asked", {}), ("ui_box", "box:2", {}), ("ui_friends", "friends:3:FIGHT", {}),
        ("ui_strange", "strange:8:REDHOUR", {}), ("ui_stairs", "stairs:2:DOWN", {}), ("ui_tree", "tree:9", {}), ("ui_map", "map:5:MARK", {}), ("ui_stand", "stand:5", {}),
        ("ui_vigil", "vigil:8:WAVE", {}), ("ui_doors", "camp:6:DOORS", {}), ("ui_goals", "camp:6:GOALS", {}), ("ui_camp", "camp:6", {}),
    ]:
        yield Photo(name, scene, env=env)
    for feat, (lord_floor, frames) in FEATS.items():
        yield Photo(f"feat_{feat}", f"lord:{lord_floor}:{feat.upper()}", env=photo, frames=frames)
    yield Photo("town", "town:0", "1600x900", photo)
    floor = {}
    for p in facts["places"]:
        at = ASIDE[p["stair"]] if p["aside"] else p["first"]
        yield Photo(f"place_{p['first']}{'a' if p['aside'] else ''}", f"look:{at + (not p['aside'])}", "1600x900", photo, brighter=1.18)
        for foe in [*p["foes"], p["lord"]]:
            floor.setdefault(foe, at)
    for foe in facts["foes"]:
        yield Photo(f"foe_{foe['id']}", f"row:{floor.get(foe['name'], 3)}:{foe['name'].replace(' ', '')}", "1000x900", photo, brighter=1.18)


def take(photo, screen, to):
    with tempfile.TemporaryDirectory() as home:
        raw = Path(home) / "shot.png"
        env = {**os.environ, **photo.env, "HUSH_HOME": home, "HUSH_SHOW": photo.scene, "OPNIX_SHOT": str(raw), "OPNIX_FRAMES": str(photo.frames), "OPNIX_SIZE": photo.size, "DISPLAY": f":{screen}"}
        env.pop("WAYLAND_DISPLAY", None)
        subprocess.run([GAME], env=env, timeout=240, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        shot = next((p for p in (raw, raw.with_suffix(".ppm")) if p.exists()), None)
        if shot is None:
            print("no picture of", photo.name)
            return
        image = Image.open(shot).convert("RGB")
        if photo.figure:
            (w, h), (a, b, c, d) = image.size, FIGURE
            image = image.crop((int(w * a), int(h * b), int(w * c), int(h * d)))
        ImageEnhance.Brightness(image).enhance(photo.brighter).save(to / f"{photo.name}.jpg", quality=84)
        print(photo.name, flush=True)


def main():
    facts, to, only = json.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2]), tuple(sys.argv[3:])
    to.mkdir(parents=True, exist_ok=True)
    left = [p for p in wanted(facts) if (p.name.startswith(only) if only else not (to / f"{p.name}.jpg").exists())]
    screens = [90 + os.getpid() % 100 * 2 + i for i in range(AT_ONCE)]
    servers = [subprocess.Popen(["Xvfb", f":{s}", "-screen", "0", "4000x2400x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for s in screens]
    try:
        with ThreadPoolExecutor(AT_ONCE) as pool:
            for i in range(AT_ONCE):
                pool.submit(lambda i=i: [take(p, screens[i], to) for p in left[i::AT_ONCE]])
    finally:
        for server in servers:
            server.terminate()


if __name__ == "__main__":
    main()
