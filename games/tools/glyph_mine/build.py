"""Builds the game Glyph Mine from its letters, its maps and this folder.

    python games/tools/glyph_mine/build.py

writes the prefabs, scenes, sounds and the picture of flying letters in
games/glyph_mine. The scripts there are written by hand. After a change to a map
in games/glyph_mine/levels, or to a picture in games/glyph_mine/art, run it again.
Needs Python with Pillow and NumPy.
"""

import levels
import menus
import prefabs
import sounds


def main():
    prefabs.build()
    menus.build()
    sounds.build()
    for known in menus.levels():
        level = levels.Level(known["scene"])
        word = known["word"]
        assert level.gems() == len(word), f"{level.name} has {level.gems()} gems, but its word is {word}"
        levels.add_scene(level)


if __name__ == "__main__":
    main()
