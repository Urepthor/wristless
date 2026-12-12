"""Make Wristless's built-in alarm sounds.

They are synthesized from scratch here (no samples), so they're ours to share under the project's
MIT license. Run `python assets/sounds/make.py` to regenerate the .wav files next to this script.
"""
import math, os, random, struct, wave

RATE = 16000  # all overtones stay below 8 kHz, so this keeps the files small
HERE = os.path.dirname(os.path.abspath(__file__))


def note(freq, start, length, partials, decay, out):
    """Add a struck note: sine partials as (ratio, gain, decay multiplier), with a soft attack."""
    s0 = int(start * RATE)
    for i in range(int(length * RATE)):
        t = i / RATE
        attack = min(1.0, t / 0.004)
        v = sum(g * math.sin(2 * math.pi * freq * r * t) * math.exp(-t * decay * d) for r, g, d in partials)
        if s0 + i < len(out):
            out[s0 + i] += attack * v


def save(name, out):
    peak = max(abs(v) for v in out) or 1
    fade = int(0.02 * RATE)
    frames = bytearray()
    for i, v in enumerate(out):
        if i > len(out) - fade:
            v *= (len(out) - i) / fade
        frames += struct.pack('<h', int(v / peak * 0.85 * 32767))
    with wave.open(os.path.join(HERE, f'{name}.wav'), 'wb') as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(bytes(frames))


def buf(seconds):
    return [0.0] * int(seconds * RATE)


# Chime: two bell-like notes, high then low, like a doorbell.
out = buf(1.7)
bell = [(1, 1.0, 1.0), (2.0, 0.35, 1.6), (3.0, 0.18, 2.4), (4.2, 0.08, 3.5)]
note(1318.5, 0.0, 1.7, bell, 2.6, out)   # E6
note(1046.5, 0.38, 1.32, bell, 2.4, out)  # C6
save('chime', out)

# Bell: one struck bell with inharmonic overtones and a long ring.
out = buf(2.2)
note(880, 0.0, 2.2, [(1, 1.0, 1.0), (2.76, 0.45, 1.8), (5.40, 0.25, 2.8), (8.93, 0.1, 4.0)], 1.8, out)
save('bell', out)

# Digital: the classic four quick beeps of a digital watch alarm.
out = buf(1.25)
for k in range(4):
    note(2048, k * 0.14, 0.09, [(1, 1.0, 1.0), (3, 0.2, 1.0)], 4.0, out)
save('digital', out)

# Marimba: three warm wooden notes going up.
out = buf(1.5)
wood = [(1, 1.0, 1.0), (4.0, 0.25, 3.0), (10.0, 0.05, 6.0)]
for k, f in enumerate([523.25, 659.25, 783.99]):  # C5 E5 G5
    note(f, k * 0.16, 1.5 - k * 0.16, wood, 5.0, out)
save('marimba', out)

# Soft: a gentle, low two-note glow for quiet rooms.
out = buf(1.8)
pad = [(1, 1.0, 1.0), (2, 0.15, 1.5)]
note(587.33, 0.0, 1.8, pad, 1.9, out)   # D5
note(880.0, 0.22, 1.58, pad, 2.1, out)  # A5
save('soft', out)

print('ok')
