"""Where a game spends its time in JavaScript: samples.py <file> [seconds to leave out] [name of a function].

How the file is made is in quickjs/profile.md.
"""

import sys
from collections import Counter

# Longer pauses are pictures that were saved, not the game.
LONGEST = 60
ROWS, CALLERS = 45, 12


def short(function):
    name, _, place = function.partition("@")
    return f"{name} {place.split('/')[-1]}" if place else name


def samples(file, leave_out):
    """Milliseconds and functions, the innermost first, only of the game and not of its workers."""
    game, passed = None, 0
    with open(file, encoding="utf8", errors="replace") as lines:
        for line in lines:
            head, *functions = line.rstrip("\n").split(";")
            try:
                runtime, time = head.split()
                time = int(time) / 1000
            except ValueError:
                continue
            if game is None and any(one.startswith("page@") for one in functions):
                game = runtime
            if runtime != game:
                continue
            passed += time
            if passed >= leave_out * 1000 and functions:
                yield min(time, LONGEST), [short(one) for one in functions]


def show(title, times, total, rows):
    print(title)
    for name, time in times.most_common(rows):
        print(f"{time / total * 100:5.1f}% {name}")


def main():
    file, *rest = sys.argv[1:]
    leave_out = float(rest[0]) if rest else 0
    wanted = rest[1] if len(rest) > 1 else None
    own, whole, callers, total = Counter(), Counter(), Counter(), 0
    for time, functions in samples(file, leave_out):
        total += time
        own[functions[0]] += time
        for name in set(functions):
            whole[name] += time
        at = next((i for i, name in enumerate(functions) if wanted and wanted in name), None)
        if at is not None:
            callers[" <- ".join(functions[at : at + 4])] += time
    print(f"{total / 1000:.1f} seconds")
    if wanted:
        show("Called by", callers, total, CALLERS)
    else:
        show("In the function itself", own, total, ROWS)
        show("With what it calls", whole, total, ROWS)


main()
