"""All sounds of the game, made of waves and noise."""

import wave

import numpy as np

from ron import GAME

RATE = 22050
chance = np.random.default_rng(7)


def time(seconds):
    return np.arange(int(RATE * seconds)) / RATE


def noise(seconds, low, high):
    """Noise between two pitches, in Hertz."""
    count = int(RATE * seconds)
    parts = np.fft.rfft(chance.standard_normal(count))
    pitch = np.fft.rfftfreq(count, 1 / RATE)
    parts *= 1 / (1 + (low / np.maximum(pitch, 1)) ** 4) / (1 + (pitch / high) ** 4)
    out = np.fft.irfft(parts, count)
    return out / np.abs(out).max()


def tone(pitch, seconds, bend=1.0, rich=0.0):
    """A sine whose pitch glides to `bend` times its start."""
    t = time(seconds)
    phase = 2 * np.pi * np.cumsum(pitch * bend ** (t / seconds)) / RATE
    return np.sin(phase) + rich * np.sin(2 * phase) + rich * 0.6 * np.sin(3 * phase)


def fall(sound, speed, attack=0.004):
    t = np.arange(len(sound)) / RATE
    return sound * np.exp(-t * speed) * np.minimum(t / attack, 1)


def together(*parts):
    """Sounds that start at some second: (start, sound, volume)."""
    out = np.zeros(max(int(start * RATE) + len(sound) for start, sound, _ in parts))
    for start, sound, volume in parts:
        first = int(start * RATE)
        out[first : first + len(sound)] += sound * volume
    return out


def save(name, sound, loudest, rate=RATE):
    sound = sound / np.abs(sound).max() * loudest
    # The very end is faded, so that it does not click.
    if name != "music":
        sound[-200:] *= np.linspace(1, 0, 200)
    path = GAME / "sounds" / f"{name}.wav"
    path.parent.mkdir(exist_ok=True)
    with wave.open(str(path), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(rate)
        file.writeframes((sound * 32767).astype("<i2").tobytes())


def bell(pitch, seconds=0.9):
    parts = [(1, 1, 5), (2.01, 0.45, 8), (3.9, 0.25, 12), (5.4, 0.12, 18)]
    return sum(fall(tone(pitch * by, seconds), speed) * volume for by, volume, speed in parts)


def music():
    """A low hum with drops of water and far bells, which starts over without a seam."""
    length = 20.0
    t = time(length)
    whole = lambda pitch: round(pitch * length) / length
    out = np.zeros(len(t))
    for pitch, volume, slow in ((55, 1, 0.1), (82.4, 0.55, 0.15), (110, 0.35, 0.05), (130.8, 0.2, 0.2), (164.8, 0.12, 0.1)):
        swell = 0.65 + 0.35 * np.sin(2 * np.pi * whole(slow) * t + pitch)
        out += np.sin(2 * np.pi * whole(pitch) * t) * swell * volume
        out += np.sin(2 * np.pi * whole(pitch * 1.004) * t + 1) * swell * volume * 0.6
    air = noise(length, 90, 420)
    out += air * (0.35 + 0.2 * np.sin(2 * np.pi * whole(0.1) * t))

    def put(start, sound, volume):
        # What rings over the end goes on at the start.
        for echo in range(5):
            where = (int((start + echo * 0.41) * RATE) + np.arange(len(sound))) % len(out)
            out[where] += sound * volume * 0.5**echo

    for start, pitch in ((1.2, 659.3), (4.8, 523.3), (8.1, 784.0), (11.7, 440.0), (12.6, 659.3), (16.4, 587.3)):
        put(start, bell(pitch, 1.6), 0.13)
    for start in (2.9, 6.6, 10.2, 14.1, 18.3):
        put(start, fall(tone(1100, 0.12, 1.9), 40), 0.16)
    return out


def build():
    save("step", fall(noise(0.09, 180, 1300), 45), 0.35)
    notes = [(at * 0.055, bell(pitch, 0.7), 1) for at, pitch in enumerate((784, 988, 1175, 1568))]
    save("gem", together(*notes), 0.55)
    save("hurt", together((0, fall(tone(330, 0.35, 0.3, 0.5), 9), 1), (0, fall(noise(0.25, 300, 4000), 18), 0.9)), 0.7)
    save("light", together((0, fall(noise(0.9, 150, 1800), 4.5, 0.06), 1), (0.05, bell(392, 0.9), 0.35)), 0.6)
    save("shade", fall(noise(0.9, 500, 1500) * (1 + 0.8 * np.sin(2 * np.pi * 9 * time(0.9))), 3.5, 0.25), 0.4)
    save("gone", together((0, fall(tone(700, 0.8, 0.25), 4), 0.7), (0, fall(noise(0.8, 800, 5000), 5), 0.7)), 0.5)
    save("wake", together((0, fall(tone(98, 0.4, 1.35, 0.7), 5, 0.02), 1), (0, fall(noise(0.4, 60, 500), 6), 0.7)), 0.6)
    save("crash", together((0, fall(tone(70, 0.5, 0.5), 8), 1), (0, fall(noise(0.5, 60, 1600), 9), 1)), 0.8)
    snaps = [(at, fall(noise(0.12, 700, 5000), 40), 0.8) for at in (0, 0.03, 0.075, 0.13, 0.17)]
    save("wood", together(*snaps, (0, fall(tone(140, 0.25, 0.6), 14), 0.9)), 0.7)
    save("spikes", together((0, fall(noise(0.16, 2500, 8000), 30), 1), (0, fall(tone(1900, 0.2, 0.8), 28), 0.5)), 0.3)
    grind = noise(1.2, 60, 700) * (1 + 0.5 * np.sin(2 * np.pi * 13 * time(1.2)))
    chord = [(0.35 + at * 0.09, bell(pitch, 1.3), 0.5) for at, pitch in enumerate((392, 494, 587, 784))]
    save("door", together((0, fall(grind, 2.2, 0.1), 1), *chord), 0.7)
    chest = [(0.12 + at * 0.07, bell(pitch, 0.6), 0.5) for at, pitch in enumerate((587, 740, 880))]
    save("chest", together((0, fall(noise(0.2, 200, 1500), 20), 0.8), *chest), 0.55)
    win = [(at * 0.13, bell(pitch, 1.4), 1) for at, pitch in enumerate((523, 659, 784, 1047, 1319))]
    save("win", together(*win), 0.6)
    lose = [(at * 0.24, fall(tone(pitch, 0.9, 0.97, 0.3), 4), 1) for at, pitch in enumerate((311, 262, 208, 156))]
    save("lose", together(*lose), 0.55)
    save("tick", fall(tone(620, 0.06, 1.25, 0.3), 60), 0.35)
    # Nothing in it is high enough to need more.
    save("music", music()[::2], 0.5, RATE // 2)
