#!/usr/bin/env python3
"""Promail's notification sounds, made from sums of decaying sines (no recordings, no samples).
Run in this folder: writes each .wav beside it (32 kHz, 16 bits, mono)."""
import math, struct, wave

R = 32000


def note(buf, at, f, partials, gain=1.0, attack=0.004):
    """partials: (ratio, level, seconds to fall to 1/e)"""
    for ratio, level, fall in partials:
        w = 2 * math.pi * f * ratio / R
        if f * ratio > 11000:
            continue
        start = int(at * R)
        for i in range(start, len(buf)):
            t = (i - start) / R
            if t > fall * 8:
                break
            a = min(1.0, t / attack)
            a = a * a * (3 - 2 * a)
            buf[i] += gain * level * a * math.exp(-t / fall) * math.sin(w * (i - start))


def room(buf, wet=0.22, fall=0.45):
    """A small soft room: a few combs, each dulled, then two all-passes."""
    out = [0.0] * len(buf)
    for ms in (29.7, 37.1, 41.1, 43.7):
        d = int(ms * R / 1000)
        g = 10 ** (-3 * ms / 1000 / (fall * 2))
        line, low = [0.0] * d, 0.0
        for i, x in enumerate(buf):
            y = line[i % d]
            low = y * 0.55 + low * 0.45
            line[i % d] = x + low * g
            out[i] += y / 4
    for ms in (5.0, 1.7):
        d = int(ms * R / 1000)
        line = [0.0] * d
        for i, x in enumerate(out):
            y = line[i % d]
            v = x + y * 0.6
            line[i % d] = v
            out[i] = y - v * 0.6
    return [a * (1 - wet) + b * wet for a, b in zip(buf, out)]


def save(name, buf, peak=0.5):
    n = len(buf)
    tail = int(0.25 * R)
    for i in range(tail):
        buf[n - 1 - i] *= 0.5 - 0.5 * math.cos(math.pi * i / tail)
    top = max(abs(x) for x in buf)
    pcm = struct.pack("<%dh" % n, *(int(round(x / top * peak * 32767)) for x in buf))
    w = wave.open(name + ".wav", "wb")
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(R)
    w.writeframes(pcm)
    w.close()


def new(secs):
    return [0.0] * int(secs * R)


C5, D5, E5, G5, A5, B5, C6, D6, E6, G6 = 523.25, 587.33, 659.26, 783.99, 880.0, 987.77, 1046.5, 1174.66, 1318.51, 1567.98

# The quissange, Angola's thumb piano: warm tongues of metal over wood.
tongue = [(1, 1.0, 0.42), (2.0, 0.16, 0.20), (5.4, 0.12, 0.05), (8.9, 0.04, 0.02), (0.5, 0.10, 0.12)]
b = new(1.7)
for at, f, g in ((0.0, G5, 0.8), (0.11, C6, 0.85), (0.24, E6, 0.9)):
    note(b, at, f, tongue, g)
save("quissange", room(b))

# Glass: two clear bells, a fourth apart.
glass = [(1, 1.0, 0.55), (2.002, 0.35, 0.35), (3.01, 0.12, 0.20), (4.2, 0.07, 0.10), (1.003, 0.4, 0.6)]
b = new(1.9)
note(b, 0.0, B5, glass, 0.75)
note(b, 0.14, E6, glass, 0.9)
save("cristal", room(b, 0.28, 0.6))

# A harp's rising chord, plucked lightly.
string = [(k, 1.0 / k ** 1.7, 0.6 / k ** 0.7) for k in range(1, 8)]
b = new(1.9)
for i, f in enumerate((C5, E5, G5, B5, D6)):
    note(b, i * 0.065, f, string, 0.65 + 0.07 * i, 0.003)
save("harpa", room(b, 0.25, 0.55))

# Breeze: two rounded tones that swell in, the quietest.
soft = [(1, 1.0, 0.5), (2, 0.10, 0.25), (1.004, 0.5, 0.5)]
b = new(1.7)
note(b, 0.0, E5, soft, 0.8, 0.045)
note(b, 0.17, A5, soft, 0.9, 0.045)
save("brisa", room(b, 0.3, 0.6), 0.42)

# Marimba: wood, short and round.
wood = [(1, 1.0, 0.22), (3.93, 0.22, 0.05), (9.2, 0.06, 0.015)]
b = new(1.2)
note(b, 0.0, C5, wood, 0.8)
note(b, 0.10, G5, wood, 0.85)
note(b, 0.20, D6, wood, 0.75)
save("marimba", room(b, 0.2, 0.4))
