"""Writes scene and prefab files."""

from pathlib import Path

GAME = Path(__file__).resolve().parents[2] / "glyph_mine"


def text(value):
    """A text as RON wants it."""
    value = value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return f'"{value}"'


def number(value):
    return f"{round(value, 4):g}"


def vector(*values):
    return "(" + ", ".join(number(value) for value in values) + ")"


def linear(color, alpha=1.0):
    """A color such as "#ffb02e" as the engine wants it."""
    parts = [int(color[at : at + 2], 16) / 255 for at in (1, 3, 5)]
    parts = [part / 12.92 if part <= 0.04045 else ((part + 0.055) / 1.055) ** 2.4 for part in parts]
    return vector(*parts, alpha)


def script(name, **values):
    """The component that runs scripts/<name>.lua."""
    kinds = {bool: "Bool", str: "Text"}
    pairs = [
        f"{text(key)}: {kinds.get(type(value), 'Number')}({text(value) if isinstance(value, str) else str(value).lower()})"
        for key, value in values.items()
    ]
    more = f", values: {{{', '.join(pairs)}}}" if pairs else ""
    return f'[(file: "scripts/{name}.lua"{more})]'


class File:
    """Objects one after the other, which name their parents by number."""

    def __init__(self):
        self.objects = []

    def add(self, name, parent=None, prefab=None, **components):
        lines = [f"            name: Some({text(name)}),"]
        if parent is not None:
            lines.append(f"            parent: Some({parent}),")
        if prefab:
            lines.append(f'            prefab: Some("prefabs/{prefab}.prefab.ron"),')
        lines.append("            components: {")
        lines += [f'                "{key}": {value},' for key, value in components.items()]
        lines.append("            },")
        self.objects.append("        (\n" + "\n".join(lines) + "\n        ),\n")
        return len(self.objects) - 1

    def save(self, name, environment=""):
        path = GAME / name
        path.parent.mkdir(parents=True, exist_ok=True)
        content = f"(\n    version: 1,\n{environment}    entities: [\n{''.join(self.objects)}    ],\n)\n"
        path.write_text(content, encoding="utf8", newline="\n")
