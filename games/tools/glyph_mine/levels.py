"""Turns the maps in levels/*.txt into scenes.

The first lines of a map name its settings, the others draw it: one letter is
one meter.

    #  rock               .  floor              P  the hero
    T  torch on a wall    D  the door           g  gem, with a letter of the word
    c  crab, from side to side   C  crab, up and down   s  shade
    o  spiked ball that rolls from side to side         O  up and down
    ^  spikes, two meters wide   x  crate       h  chest with a gem and a heart
    b  bowl for a fire    B  one that burns     U  barrel    r  glowing stones

Rooms and ways are at least two meters wide, and there are three meters of rock
above them, because their walls are two meters high.
"""

import math
import random

from art import SIZE, Picture, hexed, read, rgb, text_2d, times
from ron import GAME, File, linear, number, script, vector

COLUMNS, ROWS = 8, 4  # letters in a meter
WALL = 2  # how high the walls are
CHUNK = (12, 6)  # what is one text, in meters
ROCK = "#TD"
#: Rock is shown this far around rooms, in meters.
SEEN = 2.2
BEHIND = -5  # the Z of the ground


class Level:
    def __init__(self, name):
        lines = (GAME / "levels" / f"{name}.txt").read_text(encoding="utf8").splitlines()
        self.name, self.settings = name, {}
        while lines and lines[0][0] not in ROCK:
            key, value = lines.pop(0).split()
            self.settings[key] = value
        self.map = lines
        self.width, self.height = len(lines[0]), len(lines)
        self.check()

    def tile(self, x, y):
        inside = 0 <= x < self.width and 0 <= y < self.height
        return self.map[y][x] if inside else "#"

    def is_rock(self, x, y):
        return self.tile(x, y) in ROCK

    def wall_row(self, x, y):
        """How far below the top of a wall this is, or None on top of the rock."""
        for below in range(1, WALL + 1):
            if self.is_rock(x, y) and not self.is_rock(x, y + below):
                return WALL - below if all(self.is_rock(x, y + step) for step in range(below)) else None
        return None

    def check(self):
        for y, row in enumerate(self.map):
            assert len(row) == self.width, f"{self.name}: line {y} has another length"
            for x, letter in enumerate(row):
                if letter in ROCK:
                    top = not self.is_rock(x, y + 1)
                    thick = all(self.is_rock(x, y - step) for step in range(1, WALL + 1))
                    assert not top or thick, f"{self.name}: too little rock at {x}, {y}"
                    assert letter == "#" or top, f"{self.name}: {letter} at {x}, {y} is not on a wall"
                else:
                    wide = any(
                        all(not self.is_rock(x + dx + i, y + dy + j) for i in (0, 1) for j in (0, 1))
                        for dx in (-1, 0) for dy in (-1, 0)
                    )
                    assert wide, f"{self.name}: too narrow at {x}, {y}"

    def gems(self):
        return sum(row.count("g") + row.count("h") for row in self.map)


# --------------------------------------------------------------------- ground

def ground(level):
    """All letters of the rock, the walls and the floor."""
    pick = random.Random(level.name)
    wall, rock = read("wall")[0], read("rock")[0]
    stone, earth = level.settings["stone"], level.settings["earth"]
    letters, colors = [], []
    for row in range(level.height * ROWS):
        line, tints = [], []
        for column in range(level.width * COLUMNS):
            x, y = column // COLUMNS, row // ROWS
            letter, color = " ", None
            if not level.is_rock(x, y):
                letter, color = floor(pick, column, row, earth)
            elif (part := level.wall_row(x, y)) is not None:
                at, across = part * ROWS + row % ROWS, column % wall.columns
                letter = wall.letters[at][across]
                color = times(wall.colors[at][across] or "#000000", stone, brick(at, column))
            else:
                far = distance(level, column, row)
                if pick.random() < 1.35 - far / SEEN * 1.5:
                    at, across = row % rock.rows, (column + row // rock.rows * 31) % rock.columns
                    letter = rock.letters[at][across]
                    # The rim of a hole catches some light.
                    strength = 1.1 if far < 0.26 else 0.62
                    color = times(rock.colors[at][across] or "#000000", stone, strength)
            line.append(letter)
            tints.append(color if letter != " " else None)
        letters.append("".join(line))
        colors.append(tints)
    return letters, colors


def brick(row, column):
    """How bright a letter of the wall is. The stones along its top are lighter,
    and below them each brick has a shade of its own."""
    if row < 2:
        return 1.2
    layer = (row - 2) // 2
    wide = 9
    across = column + layer % 2 * (wide // 2)
    if across % wide == 0:
        return 0.35
    return random.Random(f"{layer} {across // wide}").uniform(0.55, 1.0)


def floor(pick, column, row, earth):
    """Slabs with some grit on them. The dots show where light falls."""
    slab = (row // (2 * ROWS), (column + (row // (2 * ROWS)) % 2 * COLUMNS) // (2 * COLUMNS))
    joint = (column + slab[0] % 2 * COLUMNS) % (2 * COLUMNS) == 0 or row % (2 * ROWS) == 0
    chance = pick.random()
    # Every slab has a shade of its own.
    shade = random.Random(f"{slab}").uniform(0.55, 0.85)
    if joint:
        return (pick.choice(":;.") if chance < 0.6 else " "), times("#8f8a80", earth, 0.95)
    if chance < 0.03:
        return pick.choice(",;`'o"), times("#a39d92", earth, 1.0)
    if (column + row) % 2 == 0 and chance < 0.8:
        return ".", times("#a39d92", earth, shade)
    return " ", None


def distance(level, column, row):
    """Meters from a letter on the rock to the closest thing that is not."""
    x, y = (column + 0.5) / COLUMNS, (row + 0.5) / ROWS
    closest = 9.0
    for ty in range(int(y) - 3, int(y) + 4):
        for tx in range(int(x) - 3, int(x) + 4):
            if not level.is_rock(tx, ty) or level.wall_row(tx, ty) is not None:
                across = max(tx - x, 0, x - tx - 1)
                closest = min(closest, math.hypot(across, max(ty - y, 0, y - ty - 1)))
    return closest


def add_ground(file, level):
    letters, colors = ground(level)
    wide, high = CHUNK[0] * COLUMNS, CHUNK[1] * ROWS
    for top in range(0, len(letters), high):
        for left in range(0, len(letters[0]), wide):
            part = Picture(
                [line[left : left + wide] for line in letters[top : top + high]],
                [line[left : left + wide] for line in colors[top : top + high]],
            )
            if any(color for line in part.colors for color in line):
                place = vector(left / COLUMNS, level.height - top / ROWS, BEHIND)
                component = text_2d([part], anchor="TopLeft", backing=False)
                file.add("Ground", Transform=f"(translation: {place})", Text2d=component)


def add_rock(file, level):
    """Few large boxes that stop the hero and the light."""
    free = {(x, y) for y in range(level.height) for x in range(level.width) if level.is_rock(x, y)}
    near = lambda x, y: any(not level.is_rock(x + dx, y + dy) for dx in range(-3, 4) for dy in range(-3, 4))
    free = {place for place in free if near(*place)}
    while free:
        x, y = min(free, key=lambda place: (place[1], place[0]))
        best = (1, 1)
        for wide_first in (True, False):
            wide = high = 1
            for across in (wide_first, not wide_first):
                while across and all((x + wide, y + step) in free for step in range(high)):
                    wide += 1
                while not across and all((x + step, y + high) in free for step in range(wide)):
                    high += 1
            best = max(best, (wide, high), key=lambda size: size[0] * size[1])
        wide, high = best
        free -= {(x + dx, y + dy) for dx in range(wide) for dy in range(high)}
        middle = vector(x + wide / 2, level.height - y - high / 2, 0)
        file.add(
            "Rock", Transform=f"(translation: {middle})", Dimension="D2",
            Collider=f"(shape: Box(size: {vector(wide, high, 1)}), friction: 0)",
            Shadow2d=f"(size: Some({vector(wide, high)}))",
        )


# --------------------------------------------------------------------- things

def add_things(file, level):
    gems = 0
    last = level.gems()
    for y, row in enumerate(level.map):
        for x, letter in enumerate(row):
            middle, center, bottom = x + 0.5, level.height - y - 0.5, level.height - y - 1.0
            values = {}
            if letter == "P":
                add(file, "hero", middle, center, z=0, hero={"lamp": float(level.settings["lamp"])})
            elif letter == "T":
                add(file, "torch", middle, bottom)
            elif letter == "D":
                add(file, "door", middle, bottom)
            elif letter == "g":
                gems += 1
                add(file, "gem", middle, center, gem=gems)
            elif letter == "h":
                add(file, "chest", middle, bottom + 0.05, chest=last)
            elif letter in "cC":
                add(file, "crab", middle, center, crab={"upright": letter == "C"})
            elif letter == "s":
                add(file, "shade", middle, center, shade={})
            elif letter in "oO":
                add(file, "ball", x + 1, bottom, ball={"upright": letter == "O"})
            elif letter == "^":
                # Those above each other come out together.
                add(file, "spikes", x + 1, center, z=-0.01 * (center + 0.5), spikes={"wait": round(x * 0.7 % 2.6, 2)})
            elif letter in "bB":
                add(file, "brazier", middle, bottom + 0.2, brazier={"lit": letter == "B"})
            elif letter in "xUr":
                add(file, {"x": "crate", "U": "drum", "r": "ruin"}[letter], middle, bottom)
            elif letter not in "#.":
                raise ValueError(f"{level.name}: what is {letter} at {x}, {y}?")


def add(file, prefab, x, y, z=None, **scripts):
    """What is lower on the screen is in front."""
    z = z if z is not None else -0.01 * y + (x % 2) * 0.001
    components = {"Transform": f"(translation: {vector(x, y, z)})"}
    for name, values in scripts.items():
        values = values if isinstance(values, dict) else {"letter": values}
        components["Scripts"] = script(name, **values)
    file.add(prefab.capitalize(), prefab=prefab, **components)


# --------------------------------------------------------------------- scenes

ENVIRONMENT = """    environment: Some((
        ambient: 1,
        look: (exposure: 1, contrast: 1.04, saturation: 1.1, temperature: 0, bloom: 0.55, bloom_threshold: 0.55, vignette: 0.3, fade: 0, grain: 0),
    )),
"""


def add_scene(level):
    file = File()
    file.add(
        "Camera", Transform="(translation: (0, 0, 10))", AudioListener="(ignore_z: true, pan_strength: 0.7)",
        Camera="(projection: Orthographic(height: 11), sky: false, clear: Some((0.0012, 0.0012, 0.002, 1)))",
        Scripts=script("camera", wide=level.width, high=level.height),
    )
    dark = linear(level.settings["night"]).rsplit(",", 1)[0] + ")"
    file.add("Darkness", Light2d=f"(kind: Surroundings, color: {dark}, intensity: {level.settings['dark']})")
    add_ground(file, level)
    add_rock(file, level)
    add_things(file, level)
    file.add("Interface", prefab="interface")
    file.save(f"scenes/{level.name}.scene.ron", ENVIRONMENT)
    print(f"{level.name}: {len(file.objects)} objects, {level.gems()} gems")
