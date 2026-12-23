"""Fits generated models into the games.

    python games/tools/fit.py <folder with the models> [name ...]

URage Now makes every model about two meters large, looking along +Z, with
large pictures. This turns each one, brings it to the size its place in the
game has, makes its pictures smaller and writes it next to the game, together
with its low-poly version `<name>_low.glb`. Needs Pillow and NumPy.
"""

import io
import json
import struct
import sys
from pathlib import Path

import numpy
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
COIN_RUSH = ["games/coin_rush/models", "games/coin_rush_csharp/models"]
DEMOS = ["crates/real_demos/models"]
LANDSCAPE = ["crates/real_engine/examples/landscape"]
PRESETS = ["crates/real_editor/templates/models"]

# A name, the box it fills (lowest and highest corner), degrees around the
# vertical axis, the size of its pictures, metal, roughness, and its places.
PLACES = [
    ("coin", (-0.44, -0.44, -0.07), (0.44, 0.44, 0.07), 0, 256, 0.55, 0.3, COIN_RUSH),
    ("rock", (-0.63, -0.34, -0.59), (0.62, 0.58, 0.59), 0, 512, 0, 0.9, COIN_RUSH),
    ("block_flat", (-1.6, 0, -1.6), (1.6, 1.56, 1.6), 0, 1024, 0, 0.9, COIN_RUSH),
    ("block_tall", (-1.6, 0, -1.6), (1.6, 2.56, 1.6), 0, 1024, 0, 0.9, COIN_RUSH),
    ("chaser", (-0.56, -0.56, -0.56), (0.56, 0.56, 0.56), 0, 512, 0, 0.4, COIN_RUSH),
    ("chaser_face", (-0.31, 0, -0.62), (0.31, 0.45, -0.26), 180, 256, 0, 0.3, COIN_RUSH),
    ("jetty", (0, -2.6, -0.96), (6.13, 0.04, 0.96), -44, 512, 0, 0.85, COIN_RUSH),
    ("tree", (-1.25, 0, -1.25), (1.25, 3.1, 1.25), 0, 512, 0, 0.85, COIN_RUSH),
    ("tree_gold", (-1.25, 0, -1.25), (1.25, 2.95, 1.25), 0, 512, 0, 0.85, COIN_RUSH),
    ("crate", (-0.35,) * 3, (0.35,) * 3, 0, 512, 0, 0.8, DEMOS),
    ("crate", (-0.5,) * 3, (0.5,) * 3, 0, 512, 0, 0.8, PRESETS),
    ("chest", (-0.3, -0.25, -0.25), (0.3, 0.25, 0.25), 0, 512, 0, 0.7, DEMOS),
    ("drum", (-0.34, -0.5, -0.34), (0.34, 0.5, 0.34), 0, 512, 0.3, 0.5, DEMOS),
    ("domino", (-0.28, -0.5, -0.07), (0.28, 0.5, 0.07), 0, 256, 0, 0.35, DEMOS),
    ("torch", (-0.35, 0, -0.45), (0.35, 0.95, 0.45), 0, 512, 0, 0.8, DEMOS),
    ("bush", (-0.8, -0.2, -0.8), (0.8, 0.9, 0.8), 0, 512, 0, 0.8, LANDSCAPE),
    ("ice_block", (-0.5,) * 3, (0.5,) * 3, 0, 512, 0, 0.15, LANDSCAPE),
    # A kart from its parts, in meters from the road below its middle. Wheels and
    # the steering wheel are around the point that they turn around.
    ("kart_body", (-1.0, 0.049, -1.1), (1.0, 1.0, 1.1), 180, 1024, 0, 0.35, PRESETS),
    ("kart_wheel", (-0.2, -0.27, -0.27), (0.2, 0.27, 0.27), 90, 512, 0, 0.7, PRESETS),
    ("kart_steering_wheel", (-0.2, -0.2, -0.326), (0.2, 0.2, 0.029), 0, 256, 0, 0.5, PRESETS),
    ("kart_spoiler", (-0.5, 0, -0.5), (0.5, 1.0, 0.5), 180, 256, 0, 0.35, PRESETS),
    ("kart_seat", (-0.29, 0, -0.5), (0.29, 1.0, 0.5), 180, 512, 0, 0.75, PRESETS),
    ("kart_engine", (-0.21, 0, -0.5), (0.21, 1.0, 0.5), -90, 512, 0.35, 0.4, PRESETS),
    ("hero", (-1.0, 0, -1.0), (1.0, 1.97, 1.0), 180, 1024, 0, 0.75, COIN_RUSH),
    ("figure", (-1.0, -1.0, -1.0), (1.0, 1.0, 1.0), 180, 512, 0, 0.75, PRESETS),
]
# Stretched to fill the box, because the game stands on them or packs them.
FILLING = {"block_flat", "block_tall", "jetty", "crate", "chest", "domino", "coin", "drum", "ice_block"}
# Models that move: where their joints are in the model as it was made (x of
# the right side, y), and the depth of the middle of the body.
RIGS = {
    "hero": {"neck": 0.30, "shoulder": (0.24, 0.15), "elbow": 0.47, "hips": -0.28, "leg": 0.12, "knee": (0.23, -0.62), "middle": 0.0, "pack": -0.13},
    "figure": {"neck": 0.31, "shoulder": (0.24, 0.16), "elbow": 0.49, "hips": -0.33, "leg": 0.11, "knee": (0.21, -0.66), "middle": -0.08, "pack": -9.0},
}
# The hero that was drawn by hand. Its bones and animations are reused.
MOVES = ROOT / "games/tools/moves.glb"
BONES = ["Hips", "Chest", "Head", "Arm left", "Hand left", "Arm right", "Hand right", "Leg left", "Foot left", "Leg right", "Foot right"]
HANGING = numpy.radians(72)

# Pictures that came out too dark: how much lighter each color gets.
LIGHTER = {"jetty": (1.45, 1.6, 1.5)}

# What looked along +Z looks up.
TIPPED = {"bush"}


def read(path):
    data = path.read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20 : 20 + length]), bytearray(data[28 + length :])


def numbers(model, binary, index):
    accessor = model["accessors"][index]
    view = model["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    kind = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[accessor["type"]]
    assert view.get("byteStride", 0) in (0, width * numpy.dtype(kind).itemsize), "woven buffers"
    return numpy.frombuffer(binary, kind, accessor["count"] * width, start).reshape(-1, width)


def smaller(data, size, paint):
    picture = Image.open(io.BytesIO(data))
    if max(picture.size) <= 64:
        return data, "image/png"
    picture = picture.convert("RGB").resize((size, size), Image.LANCZOS)
    out = io.BytesIO()
    # Slopes need whole colors, or the light on them gets blocky.
    picture.save(out, "JPEG", quality=88 if paint else 92, subsampling=2 if paint else 0)
    return out.getvalue(), "image/jpeg"


def smooth(value, start, end):
    along = numpy.clip((value - start) / (end - start), 0, 1)
    return along * along * (3 - 2 * along)


def rig(rules, points, normals):
    """Poses a figure with spread arms as it stands, and says which bones move
    each point: points, normals, a weight per bone, and the joints. The figure
    looks along +Z here, so its left is where x is positive."""
    points, normals = points.copy(), normals.copy()
    x, y, z = points.T
    side, out = numpy.where(x < 0, -1, 1), numpy.abs(x)
    (shoulder, tall), (knee_x, knee_y) = rules["shoulder"], rules["knee"]
    pack = (z < rules["pack"]) & (y < 0.42) & (out < 0.4)
    level = (numpy.abs(y - tall) < 0.17) | ((out > 0.41) & (numpy.abs(y - tall) < 0.26))
    arm = smooth(out, shoulder - 0.04, shoulder + 0.09) * (level & ~pack)
    fore = arm * smooth(out, rules["elbow"] - 0.06, rules["elbow"] + 0.06)
    head = smooth(y, rules["neck"] - 0.04, rules["neck"] + 0.04) * ~pack * (arm == 0)
    leg = smooth(-y, -rules["hips"] - 0.02, -rules["hips"] + 0.14) * ~pack
    shin = leg * smooth(-y, -knee_y - 0.07, -knee_y + 0.07)
    left = smooth(x, -0.05, 0.05)
    trunk = (1 - arm) * (1 - head) * (1 - leg)
    chest = numpy.where(pack, 1, smooth(y, rules["hips"] + 0.02, rules["hips"] + 0.2))
    weights = numpy.zeros((len(points), len(BONES)))
    weights[:, 0], weights[:, 1], weights[:, 2] = trunk * (1 - chest), trunk * chest, head
    for own, first in ((side > 0, 3), (side < 0, 5)):
        weights[:, first] = (arm - fore) * own
        weights[:, first + 1] = fore * own
    for share, first in ((left, 7), (1 - left, 9)):
        weights[:, first] = (leg - shin) * share
        weights[:, first + 1] = shin * share

    # Arms down, turned around the shoulder.
    angle = -HANGING * arm * side
    cos, sin = numpy.cos(angle), numpy.sin(angle)
    from_x, from_y = x - shoulder * side, y - tall
    points[:, 0] = shoulder * side + from_x * cos - from_y * sin
    points[:, 1] = tall + from_x * sin + from_y * cos
    normals[:, 0], normals[:, 1] = normals[:, 0] * cos - normals[:, 1] * sin, normals[:, 0] * sin + normals[:, 1] * cos
    # Legs closer together, with the soles still flat.
    lean = (knee_x - rules["leg"]) / (rules["hips"] - knee_y) * 0.75
    points[:, 0] -= lean * numpy.maximum(rules["hips"] - y, 0) * (left * 2 - 1) * (leg > 0)

    middle = rules["middle"]
    reach = rules["elbow"] - shoulder
    elbow = (shoulder + reach * numpy.cos(HANGING), tall - reach * numpy.sin(HANGING))
    knee = (knee_x - lean * (rules["hips"] - knee_y), knee_y)
    joints = [(0, rules["hips"]), (0, rules["hips"] + 0.12), (0, rules["neck"])]
    for own in (1, -1):
        joints += [(shoulder * own, tall), (elbow[0] * own, elbow[1])]
    for own in (1, -1):
        joints += [(rules["leg"] * own, rules["hips"]), (knee[0] * own, knee[1])]
    return points, normals, weights, numpy.array([(a, b, middle) for a, b in joints], float)


def joined(first, second):
    """Two turns as quaternions: the second, and then the first."""
    (a, b, c, d), (x, y, z, w) = first, second
    return numpy.array([d * x + a * w + b * z - c * y, d * y - a * z + b * w + c * x, d * z + a * y - b * x + c * w, d * w - a * x - b * y - c * z])


def turned_by(up, aside=0):
    """A turn around X, and then one around Y, in degrees."""
    (up, tall), (aside, wide) = ((numpy.sin(half), numpy.cos(half)) for half in numpy.radians([up / 2, aside / 2]))
    return joined([0, aside, 0, wide], [up, 0, 0, tall])


def clean_cap(data, uvs, triangles, heights):
    """Paints skin colored spots on the yellow cap yellow."""
    picture = Image.open(io.BytesIO(data)).convert("RGB")
    wide, tall = picture.size
    cap = Image.new("L", picture.size)
    draw = ImageDraw.Draw(cap)
    for corners in triangles[heights[triangles].min(1) > 0.76]:
        draw.polygon([(u * wide, v * tall) for u, v in uvs[corners]], fill=255)
    cap = numpy.asarray(cap.filter(ImageFilter.MaxFilter(5))) > 0
    colors = numpy.asarray(picture).astype("f4")
    red, green, blue = colors[..., 0], colors[..., 1], colors[..., 2]
    yellow = cap & (red > 150) & (green > 0.7 * red) & (blue < 0.45 * red)
    spots = Image.fromarray((cap & (red > 212) & ((blue > 0.4 * red) | (green < 0.745 * red))).astype("u1") * 255)
    spots = numpy.asarray(spots.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(3))) / 255
    spots = (spots * cap)[..., None]
    colors = colors * (1 - spots) + numpy.median(colors[yellow], axis=0) * spots
    out = io.BytesIO()
    Image.fromarray(colors.round().astype("u1")).save(out, "PNG")
    return out.getvalue()


def fit(source, name, place, box=None):
    low, high, turn, size, metal, rough, _ = place
    model, binary = read(source)
    assert len(model["meshes"]) == 1 and len(model["meshes"][0]["primitives"]) == 1, "one mesh"
    assert not any(set(node) & {"rotation", "scale", "translation", "matrix"} for node in model["nodes"])
    part = model["meshes"][0]["primitives"][0]
    points = numbers(model, binary, part["attributes"]["POSITION"]).astype("f8")
    uvs = numbers(model, binary, part["attributes"]["TEXCOORD_0"]).astype("<f4")
    corners = numbers(model, binary, part["indices"]).astype("<u4")
    if "NORMAL" in part["attributes"]:
        normals = numbers(model, binary, part["attributes"]["NORMAL"]).astype("f8")
    else:
        first, second, third = (points[corners[index::3, 0]] for index in range(3))
        normals = numpy.zeros_like(points)
        for index in range(3):
            numpy.add.at(normals, corners[index::3, 0], numpy.cross(second - first, third - first))
    rules, joints = RIGS.get(name), None
    if rules:
        points, normals, weights, joints = rig(rules, points, normals)
    angle = numpy.radians(turn)
    spin = numpy.array([[numpy.cos(angle), 0, numpy.sin(angle)], [0, 1, 0], [-numpy.sin(angle), 0, numpy.cos(angle)]])
    if name in TIPPED:
        spin = numpy.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]]) @ spin
    points, normals = points @ spin.T, normals @ spin.T
    # The low-poly version gets the scale of the full one, so both match.
    old_low, old_high = box or (points.min(0), points.max(0))
    low, high = numpy.array(low, float), numpy.array(high, float)
    scale = (high - low) / (old_high - old_low)
    stretch = scale.max() / scale.min()
    if name not in FILLING:
        scale[:] = scale.min()
    middle = (old_low + old_high) / 2
    # Stands on the bottom of its box.
    middle[1] = old_low[1]
    if rules:
        middle = numpy.array([0, old_low[1], -rules["middle"]])
    target = (low + high) / 2
    target[1] = low[1]
    points = (points - middle) * scale + target
    if rules:
        joints = (joints @ spin.T - middle) * scale + target
    normals /= scale
    normals /= numpy.maximum(numpy.linalg.norm(normals, axis=1, keepdims=True), 1e-9)

    pictures = []
    material = model["materials"][part["material"]]
    surface = material["pbrMetallicRoughness"]
    slopes = material.get("normalTexture", {}).get("index")
    for index, texture in enumerate(model.get("textures", [])):
        view = model["bufferViews"][model["images"][texture["source"]]["bufferView"]]
        start = view.get("byteOffset", 0)
        data = bytes(binary[start : start + view["byteLength"]])
        if name == "figure" and index == surface["baseColorTexture"]["index"] and len(data) > 100_000:
            data = clean_cap(data, uvs, corners.reshape(-1, 3), points[:, 1])
        if name in LIGHTER and index != slopes:
            colors = numpy.asarray(Image.open(io.BytesIO(data)).convert("RGB")) / 255
            colors = (colors ** (1 / numpy.array(LIGHTER[name])) * 255).round().astype("u1")
            lighter = io.BytesIO()
            Image.fromarray(colors).save(lighter, "PNG")
            data = lighter.getvalue()
        pictures.append(smaller(data, size, index != slopes))
    surface.update(metallicFactor=metal, roughnessFactor=rough)
    material.update(name=name, doubleSided=False)

    out, views = bytearray(), []

    def add(data, **more):
        out.extend(bytes(-len(out) % 4))
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(data), **more})
        out.extend(data)
        return len(views) - 1

    points = points.astype("<f4")
    small = len(points) < 65536
    accessors = [
        {"bufferView": add(points.tobytes(), target=34962), "componentType": 5126, "count": len(points), "type": "VEC3", "min": points.min(0).tolist(), "max": points.max(0).tolist()},
        {"bufferView": add(normals.astype("<f4").tobytes(), target=34962), "componentType": 5126, "count": len(points), "type": "VEC3"},
        {"bufferView": add(uvs.tobytes(), target=34962), "componentType": 5126, "count": len(points), "type": "VEC2"},
        {"bufferView": add(corners.astype("<u2" if small else "<u4").tobytes(), target=34963), "componentType": 5123 if small else 5125, "count": len(corners), "type": "SCALAR"},
    ]
    images = [{"bufferView": add(data), "mimeType": kind} for data, kind in pictures]
    done = {
        "asset": {"version": "2.0", "generator": "A Real Engine"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": name, "mesh": 0}],
        "meshes": [{"name": name, "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [material],
        "textures": [{"source": index, "sampler": 0} for index in range(len(images))],
        "samplers": [{"magFilter": 9729, "minFilter": 9987}],
        "images": images,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(out)}],
    }
    if rules:
        strongest = numpy.argsort(-weights, axis=1)[:, :4]
        shares = numpy.take_along_axis(weights, strongest, 1)
        shares /= shares.sum(1, keepdims=True)

        def put(array, kind, width, **more):
            code = {"f4": 5126, "u1": 5121}[kind]
            accessors.append({"bufferView": add(array.astype("<" + kind).tobytes()), "componentType": code, "count": len(array), "type": width, **more})
            return len(accessors) - 1

        shape = done["meshes"][0]["primitives"][0]["attributes"]
        shape["JOINTS_0"], shape["WEIGHTS_0"] = put(strongest, "u1", "VEC4"), put(shares, "f4", "VEC4")
        parents = [None, 0, 1, 1, 3, 1, 5, 0, 7, 0, 9]
        nodes = []
        for index, parent in enumerate(parents):
            place = joints[index] - (joints[parent] if parent is not None else 0)
            nodes.append({"name": BONES[index], "translation": place.tolist()})
            if parent is not None:
                nodes[parent].setdefault("children", []).append(index)
        inverse = numpy.tile(numpy.eye(4), (len(joints), 1, 1))
        inverse[:, 3, :3] = -joints
        done["nodes"] = nodes + [{"name": name, "mesh": 0, "skin": 0}]
        done["scenes"] = [{"nodes": [0, len(nodes)]}]
        done["skins"] = [{"joints": list(range(len(joints))), "inverseBindMatrices": put(inverse.reshape(-1, 16), "f4", "MAT4")}]
        old, moves = read(MOVES)
        done["animations"] = []
        for animation in old["animations"]:
            samplers = []
            for channel in animation["channels"]:
                sampler = animation["samplers"][channel["sampler"]]
                times, values = numbers(old, moves, sampler["input"]), numbers(old, moves, sampler["output"])
                # The hero they were made for looks along +Z. They are turned
                # with the model, or knees and elbows bend the wrong way.
                if channel["target"]["path"] == "translation":
                    values = (values - old["nodes"][0]["translation"]) @ spin.T + joints[0]
                else:
                    values = numpy.concatenate([values[:, :3] @ spin.T, values[:, 3:]], axis=1)
                kind = "VEC4" if values.shape[1] == 4 else "VEC3"
                samplers.append({
                    "input": put(times, "f4", "SCALAR", min=times.min(0).tolist(), max=times.max(0).tolist()),
                    "output": put(values, "f4", kind),
                    "interpolation": sampler.get("interpolation", "LINEAR"),
                })
            channels = [{"sampler": index, "target": channel["target"]} for index, channel in enumerate(animation["channels"])]
            done["animations"].append({"name": animation["name"], "samplers": samplers, "channels": channels})
        if name == "figure":
            # At the wheel of a kart: legs and arms to the front, in degrees.
            # The hands come together at the steering wheel.
            sitting = {7: turned_by(86), 9: turned_by(86), 8: turned_by(-30), 10: turned_by(-30)}
            for arm, hand, inward in ((3, 4, -1), (5, 6, 1)):
                sitting[arm] = turned_by(62, 8 * inward)
                back = sitting[arm] * [-1, -1, -1, 1]
                sitting[hand] = joined(back, turned_by(86, 32 * inward))
            samplers, channels = [], []
            for bone, turn in sitting.items():
                turned = numpy.tile(turn, (2, 1))
                times = put(numpy.array([[0.0], [1.0]]), "f4", "SCALAR", min=[0.0], max=[1.0])
                samplers.append({"input": times, "output": put(turned, "f4", "VEC4"), "interpolation": "LINEAR"})
                channels.append({"sampler": len(samplers) - 1, "target": {"node": bone, "path": "rotation"}})
            done["animations"].append({"name": "Sit", "samplers": samplers, "channels": channels})
        done["buffers"][0]["byteLength"] = len(out)
    text = json.dumps(done, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    out.extend(bytes(-len(out) % 4))
    file = b"glTF" + struct.pack("<II", 2, 28 + len(text) + len(out))
    file += struct.pack("<I", len(text)) + b"JSON" + text + struct.pack("<I", len(out)) + b"BIN\0" + out
    return file, (old_low, old_high), stretch, points, len(corners) // 3


def main():
    folder, wanted = Path(sys.argv[1]), sys.argv[2:]
    for name, *place in PLACES:
        if wanted and name not in wanted:
            continue
        source = folder / f"{name}.glb"
        if not source.exists():
            print(f"{name}: not there yet")
            continue
        file, box, stretch, points, triangles = fit(source, name, place)
        text = f"{name}: {len(file) // 1024} KB, {triangles} triangles, {points.min(0).round(2)} to {points.max(0).round(2)}"
        if name in FILLING and stretch > 1.15:
            text += f", stretched by {stretch:.2f}"
        files = {name: file}
        # A domino has so few triangles that it needs no lighter version.
        if name != "domino" and (light := folder / f"{name}_low.glb").exists():
            files[f"{name}_low"], *_, triangles = fit(light, name, place, box)
            text += f", low poly {triangles}"
        for target in place[-1]:
            (ROOT / target).mkdir(parents=True, exist_ok=True)
            for own, data in files.items():
                (ROOT / target / f"{own}.glb").write_bytes(data)
        print(text)


main()
