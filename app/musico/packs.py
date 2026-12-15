"""Built-in sample packs, synthesized on first start (no copyrighted samples)."""
import numpy as np
import pedalboard as pb
from pedalboard.io import AudioFile

from .paths import DATA, SR

PACKS = DATA / "packs"
PACKS_VERSION = "3"


def T(sec):
    return np.arange(int(sec * SR), dtype=np.float32) / SR


def noise(n, seed):
    return np.random.default_rng(seed).uniform(-1, 1, n).astype(np.float32)


def sweep(f0, f1, rate, t):
    f = f1 + (f0 - f1) * np.exp(-t * rate)
    return np.sin(2 * np.pi * np.cumsum(f) / SR)


def fx(y, *chain):
    return pb.Pedalboard(list(chain))(y[None, :].astype(np.float32), SR)[0]


def env(t, decay, attack=0.001):
    return np.minimum(1, t / attack) * np.exp(-t * decay)


def norm(y, peak=0.6):
    return (y / (np.abs(y).max() + 1e-9) * peak).astype(np.float32)


def kick(seed=0, f0=160, f1=45, rate=25, dec=7, click=0.3, length=0.6):
    t = T(length)
    y = sweep(f0, f1, rate, t) * env(t, dec)
    y[:240] += noise(240, seed) * click
    return y


def snare(seed=1, tone=185, ndec=14, tdec=25, length=0.35, hp=180):
    t = T(length)
    y = 0.5 * np.sin(2 * np.pi * tone * t) * env(t, tdec) + noise(len(t), seed) * env(t, ndec)
    return fx(y, pb.HighpassFilter(cutoff_frequency_hz=hp))


def clap(seed=3, length=0.4, tail=18, freq=1200):
    t = T(length)
    e = np.zeros_like(t)
    for k, d in enumerate((0, 0.011, 0.023, 0.034)):
        e += (t >= d) * np.exp(-(t - d).clip(0) * (70 if k < 3 else tail))
    return fx(noise(len(t), seed) * e, pb.PeakFilter(cutoff_frequency_hz=freq, gain_db=9, q=0.8), pb.HighpassFilter(cutoff_frequency_hz=400))


def hat(seed=4, length=0.08, dec=60, hp=7000):
    t = T(length)
    return fx(noise(len(t), seed) * env(t, dec), pb.HighpassFilter(cutoff_frequency_hz=hp))


def tone(f, length, dec, harm=(1,), seed=0, nz=0.0):
    t = T(length)
    y = sum(np.sin(2 * np.pi * f * h * t) / (i + 1) for i, h in enumerate(harm))
    if nz:
        y = y + noise(len(t), seed) * nz * env(t, dec * 4)
    return y * env(t, dec)


def b808(f=49, length=1.4, dec=2.2, drive=1.8):
    t = T(length)
    return np.tanh(drive * sweep(f + 60, f, 35, t)) * env(t, dec, 0.002)


def riser(length=2.0, seed=9):
    t = T(length)
    y = noise(len(t), seed) * (t / length) ** 2
    out = np.zeros_like(y)
    for i in range(8):  # stepped filter sweep
        a, b = int(i * len(y) / 8), int((i + 1) * len(y) / 8)
        c = min(16000.0, 150.0 * 2 ** i)
        out[a:b] = fx(y[a:b], pb.HighpassFilter(cutoff_frequency_hz=c * 0.6), pb.LowpassFilter(cutoff_frequency_hz=min(19000.0, c * 1.8)))
    return out


def impact(seed=10):
    t = T(2.5)
    return sweep(120, 30, 6, t) * env(t, 2) + fx(noise(len(t), seed) * env(t, 3), pb.LowpassFilter(cutoff_frequency_hz=2000)) * 0.5


def darbuka_doum():
    t = T(0.7)
    return sweep(140, 90, 18, t) * env(t, 5.5) + 0.15 * noise(len(t), 21) * env(t, 60)


def darbuka_tak(seed=22, f=720):
    t = T(0.18)
    y = (np.sin(2 * np.pi * f * t) + 0.6 * np.sin(2 * np.pi * f * 1.52 * t) + 0.4 * np.sin(2 * np.pi * f * 2.3 * t)) * env(t, 38)
    return y + noise(len(t), seed) * env(t, 90) * 0.8


def darbuka_ka(seed=23):
    t = T(0.12)
    return fx(noise(len(t), seed) * env(t, 55), pb.PeakFilter(cutoff_frequency_hz=2400, gain_db=8, q=1.2), pb.HighpassFilter(cutoff_frequency_hz=900))


def darbuka_roll():
    t = T(0.6)
    y = np.zeros_like(t)
    for i, d in enumerate(np.arange(0, 0.5, 0.045)):
        n = darbuka_tak(30 + i, 700 + 25 * (i % 3)) * (0.5 + 0.5 * (i % 2))
        a = int(d * SR)
        m = min(len(n), len(y) - a)
        y[a:a + m] += n[:m] * (0.4 + 0.6 * d / 0.5)
    return y


def bendir():
    t = T(1.2)
    buzz = fx(noise(len(t), 24) * env(t, 4), pb.HighpassFilter(cutoff_frequency_hz=1100), pb.LowpassFilter(cutoff_frequency_hz=3000))
    return sweep(95, 70, 10, t) * env(t, 3.5) + 0.35 * buzz


def riq(seed=25):
    t = T(0.45)
    jing = sum(np.sin(2 * np.pi * f * t) for f in (4200, 5600, 7100, 8900)) / 4
    return jing * env(t, 9) * (1 + 0.3 * noise(len(t), seed)) + 0.3 * hat(seed, 0.45, 12, 6000)


def shaker(seed=26):
    t = T(0.18)
    e = np.sin(np.pi * np.clip(t / 0.12, 0, 1)) ** 2
    return fx(noise(len(t), seed) * e, pb.HighpassFilter(cutoff_frequency_hz=5000))


def ride(seed=27):
    t = T(1.6)
    y = sum(np.sin(2 * np.pi * f * t + i) for i, f in enumerate((3150, 4730, 5911, 7340, 8800))) / 5
    return (y * 0.6 + fx(noise(len(t), seed), pb.HighpassFilter(cutoff_frequency_hz=6000)) * 0.4) * env(t, 2.5)


def crash(seed=28):
    t = T(2.4)
    return fx(noise(len(t), seed) * env(t, 1.6), pb.HighpassFilter(cutoff_frequency_hz=3500))


def vinyl_snare():
    y = snare(31, 200, 11, 22, 0.4, 150)
    return fx(y, pb.LowpassFilter(cutoff_frequency_hz=7000), pb.Distortion(drive_db=6))


PACK_DEFS = {
    "Musi Trap": {
        "Kick": lambda: kick(0, 170, 48, 28, 6),
        "808 Long": lambda: b808(49, 1.8, 1.5),
        "808 Short": lambda: b808(52, 0.7, 4.5, 2.4),
        "Snare": lambda: snare(1, 200, 15, 28),
        "Clap": lambda: clap(3),
        "Hat": lambda: hat(4, 0.07, 70),
        "Hat Open": lambda: hat(5, 0.45, 8, 6500),
        "Rim": lambda: tone(1700, 0.08, 80, (1,), 6, 0.4),
        "Perc": lambda: tone(520, 0.25, 22, (1, 1.7), 7, 0.1),
    },
    "Musi Boom Bap": {
        "Kick": lambda: fx(kick(11, 120, 52, 18, 8, 0.5, 0.5), pb.LowpassFilter(cutoff_frequency_hz=4000)),
        "Snare": vinyl_snare,
        "Hat": lambda: fx(hat(12, 0.09, 45, 5000), pb.LowpassFilter(cutoff_frequency_hz=9000)),
        "Hat Open": lambda: hat(13, 0.35, 10, 5000),
        "Ride": ride,
        "Shaker": shaker,
        "Crash": crash,
    },
    "Musi House": {
        "Kick": lambda: kick(14, 140, 50, 22, 9, 0.35, 0.45),
        "Clap": lambda: clap(15, 0.5, 12, 1500),
        "Hat": lambda: hat(16, 0.05, 90, 8000),
        "Hat Open": lambda: hat(17, 0.3, 12, 7500),
        "Shaker": shaker,
        "Snare": lambda: snare(18, 210, 18, 30, 0.3, 250),
        "Tom": lambda: sweep(130, 90, 15, T(0.5)) * env(T(0.5), 8),
    },
    "Musi Arabic Perc": {
        "Darbuka Doum": darbuka_doum,
        "Darbuka Tak": lambda: darbuka_tak(22, 720),
        "Darbuka Tak Hi": lambda: darbuka_tak(29, 860),
        "Darbuka Ka": darbuka_ka,
        "Darbuka Roll": darbuka_roll,
        "Bendir": bendir,
        "Riq": riq,
        "Hand Clap": lambda: clap(33, 0.3, 30, 1000),
        "Finger Snap": lambda: fx(noise(int(0.08 * SR), 34) * env(T(0.08), 70), pb.PeakFilter(cutoff_frequency_hz=2500, gain_db=12, q=2)),
    },
    "Musi FX": {
        "Riser": riser,
        "Impact": impact,
        "Reverse Crash": lambda: crash(40)[::-1].copy(),
        "Noise Sweep": lambda: fx(noise(int(1.5 * SR), 41) * np.sin(np.pi * T(1.5) / 1.5), pb.HighpassFilter(cutoff_frequency_hz=1500)),
    },
}


# ---------------------------------------------------------------- building blocks for the 0.3 packs
def mtof(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def saw(f, t, vib=0.0, vib_rate=5.5, detune=0.0, phase=0.0):
    """Band-limited sawtooth (additive), with optional vibrato in cents."""
    fr = f * 2 ** (detune / 1200) * 2 ** ((vib * np.sin(2 * np.pi * vib_rate * t)) / 1200)
    ph = 2 * np.pi * np.cumsum(fr) / SR + phase
    n = max(1, int(16000 / max(f, 20)))
    return sum(np.sin(k * ph) / k for k in range(1, min(n, 60) + 1)) * 0.6


def square(f, t, vib=0.0, vib_rate=5.5):
    fr = f * 2 ** ((vib * np.sin(2 * np.pi * vib_rate * t)) / 1200)
    ph = 2 * np.pi * np.cumsum(fr) / SR
    n = max(1, int(16000 / max(f, 20)))
    return sum(np.sin(k * ph) / k for k in range(1, min(n, 60) + 1, 2)) * 0.8


def adsr_env(t, a=0.01, d=0.1, s=0.8, length=None, r=0.1):
    length = length if length is not None else t[-1]
    e = np.where(t < a, t / max(a, 1e-4), s + (1 - s) * np.exp(-(t - a) / max(d, 1e-4)))
    rel = np.clip((t - (length - r)) / max(r, 1e-4), 0, 1)
    return (e * (1 - rel)).astype(np.float32)


def place(length, hits):
    """Mix one-shots at times (sec): hits = [(sec, array, gain)]."""
    y = np.zeros(int(length * SR), np.float32)
    for sec, x, g in hits:
        a = int(sec * SR)
        if a >= len(y):
            continue
        m = min(len(x), len(y) - a)
        y[a:a + m] += x[:m] * g
    return y


def loop(bpm, beats, pattern):
    """pattern = [(beat, array, gain)] -> loop of exactly `beats` beats."""
    spb = 60.0 / bpm
    return place(beats * spb, [(b * spb, x, g) for b, x, g in pattern])


def room(y, size=0.35, wet=0.2):
    return fx(y, pb.Reverb(room_size=size, wet_level=wet, dry_level=1 - wet * 0.5, width=1.0))


def stereoize(y):
    return y


def guitar_chord(root, intervals=(0, 7, 12), length=1.6, mute=False, drive=28, seed=50):
    t = T(length)
    y = sum(saw(mtof(root + iv), t, detune=(i - 1) * 6) for i, iv in enumerate(intervals))
    pick = noise(len(t), seed) * env(t, 120) * 0.6
    dec = 18 if mute else 1.6
    y = (y + pick) * env(t, dec, 0.003)
    y = fx(y, pb.HighpassFilter(cutoff_frequency_hz=90), pb.Distortion(drive_db=drive), pb.LowpassFilter(cutoff_frequency_hz=1500 if mute else 4800),
           pb.PeakFilter(cutoff_frequency_hz=1100, gain_db=4, q=0.8), pb.PeakFilter(cutoff_frequency_hz=350, gain_db=-4, q=1))
    return y


def bass_note(m, length=0.9, bright=1800, dec=3.0, seed=51):
    t = T(length)
    f = mtof(m)
    y = np.sin(2 * np.pi * f * t) + 0.35 * saw(f, t)
    y = y * env(t, dec, 0.004) + noise(len(t), seed) * env(t, 150) * 0.15
    return fx(y, pb.LowpassFilter(cutoff_frequency_hz=bright))


def upright(m, length=1.2, seed=52):
    t = T(length)
    f = mtof(m)
    y = (np.sin(2 * np.pi * f * t) + 0.4 * np.sin(4 * np.pi * f * t) + 0.12 * np.sin(6 * np.pi * f * t)) * env(t, 3.2, 0.006)
    thump = sweep(f * 3, f, 60, t) * env(t, 40) * 0.5
    return fx(y + thump + noise(len(t), seed) * env(t, 90) * 0.1, pb.LowpassFilter(cutoff_frequency_hz=1400))


def epiano(notes, length=2.6, lofi=False, seed=53):
    t = T(length)
    y = np.zeros_like(t)
    for i, m in enumerate(notes):
        f = mtof(m)
        mod = np.sin(2 * np.pi * f * t) * (2.2 * np.exp(-t * 2.5))
        y += np.sin(2 * np.pi * f * t + mod) * np.exp(-t * (0.9 + i * 0.05)) * (1 + 0.15 * np.sin(2 * np.pi * 4.5 * t))
    y = y * np.minimum(1, t / 0.004)
    chain = [pb.Chorus(rate_hz=0.6, depth=0.15, mix=0.35)]
    if lofi:
        chain += [pb.LowpassFilter(cutoff_frequency_hz=3200), pb.Resample(target_sample_rate=11025), pb.Distortion(drive_db=4)]
    return fx(y, *chain)


def strings_chord(notes, length=3.2, attack=0.6, seed=54):
    t = T(length)
    y = np.zeros_like(t)
    for m in notes:
        for d in (-9, 0, 8):
            y += saw(mtof(m), t, vib=10, vib_rate=5.2 + d * 0.02, detune=d, phase=d)
    y = y * adsr_env(t, attack, 0.6, 0.85, length, 0.6)
    return room(fx(y, pb.LowpassFilter(cutoff_frequency_hz=5200), pb.PeakFilter(cutoff_frequency_hz=450, gain_db=3, q=1)), 0.7, 0.35)


def pizz(m, seed=55):
    t = T(0.6)
    f = mtof(m)
    y = (saw(f, t) * 0.6 + np.sin(2 * np.pi * f * t)) * env(t, 9, 0.002)
    return room(fx(y, pb.LowpassFilter(cutoff_frequency_hz=2600), pb.PeakFilter(cutoff_frequency_hz=500, gain_db=5, q=1.4)), 0.5, 0.25)


def timpani(m=41, length=2.5, seed=56):
    t = T(length)
    f = mtof(m)
    y = sum(np.sin(2 * np.pi * f * r * t) * a * np.exp(-t * d) for r, a, d in ((1, 1, 1.4), (1.5, 0.5, 2.2), (1.98, 0.3, 3.0), (2.44, 0.2, 4.0)))
    y = y * np.minimum(1, t / 0.003) + noise(len(t), seed) * env(t, 35) * 0.35
    return room(fx(y, pb.LowpassFilter(cutoff_frequency_hz=3000)), 0.8, 0.3)


def harp_gliss(seed=57):
    notes = [55, 57, 59, 60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83, 84]
    hits = []
    for i, m in enumerate(notes):
        t = T(2.0)
        f = mtof(m)
        hits.append((i * 0.045, (np.sin(2 * np.pi * f * t) + 0.3 * np.sin(4 * np.pi * f * t)) * env(t, 2.5, 0.002), 0.5))
    return room(place(2.8, hits), 0.7, 0.3)


def orch_hit(seed=58):
    t = T(1.6)
    y = sum(saw(mtof(m), t, detune=d) for m in (48, 55, 60, 64, 67, 72) for d in (-7, 7)) * env(t, 3.2, 0.004)
    y = y + kick(seed, 90, 40, 12, 4, 0.6, 1.6) * 1.5 + noise(len(t), seed) * env(t, 8) * 0.4
    return room(fx(y, pb.LowpassFilter(cutoff_frequency_hz=7000)), 0.85, 0.4)


def triangle_inst(seed=59):
    t = T(2.5)
    y = sum(np.sin(2 * np.pi * f * t) * np.exp(-t * d) for f, d in ((3800, 1.0), (5650, 1.4), (7900, 2.0), (10300, 2.6))) / 3
    return room(y * np.minimum(1, t / 0.001), 0.5, 0.2)


def snare_roll(seed=60, length=1.6, bpm_hits=28):
    hits = [(i / bpm_hits, snare(seed + i, 190, 30, 40, 0.12, 300), 0.35 + 0.65 * i / (length * bpm_hits)) for i in range(int(length * bpm_hits))]
    return room(place(length + 0.3, hits), 0.4, 0.2)


def brush(seed=61, length=0.5):
    t = T(length)
    e = np.abs(np.sin(np.pi * np.clip(t / (length * 0.8), 0, 1))) ** 1.5
    return fx(noise(len(t), seed) * e * 0.7, pb.BandpassFilter(cutoff_frequency_hz=3500, q=0.4) if hasattr(pb, "BandpassFilter") else pb.HighpassFilter(cutoff_frequency_hz=1500), pb.LowpassFilter(cutoff_frequency_hz=9000))


def brush_tap(seed=62):
    t = T(0.25)
    return fx(noise(len(t), seed) * env(t, 25) + 0.4 * np.sin(2 * np.pi * 220 * t) * env(t, 30), pb.HighpassFilter(cutoff_frequency_hz=700))


def hh_foot(seed=63):
    t = T(0.12)
    return fx(noise(len(t), seed) * env(t, 50), pb.PeakFilter(cutoff_frequency_hz=7000, gain_db=6, q=1.5), pb.HighpassFilter(cutoff_frequency_hz=3500))


def vibes(m, seed=64):
    t = T(2.5)
    f = mtof(m)
    y = (np.sin(2 * np.pi * f * t) + 0.25 * np.sin(2 * np.pi * f * 4 * t) * np.exp(-t * 3)) * np.exp(-t * 1.3) * (1 + 0.3 * np.sin(2 * np.pi * 5 * t))
    return room(y * np.minimum(1, t / 0.002), 0.5, 0.2)


def crackle(length=4.0, seed=65):
    rng = np.random.default_rng(seed)
    n = int(length * SR)
    y = np.zeros(n, np.float32)
    idx = rng.integers(0, n - 50, int(length * 40))
    for i in idx:
        y[i:i + 30] += rng.uniform(-1, 1) * np.exp(-np.arange(30) / 5)
    hiss = fx(noise(n, seed + 1) * 0.04, pb.LowpassFilter(cutoff_frequency_hz=5000), pb.HighpassFilter(cutoff_frequency_hz=800))
    return fx(y * 0.5, pb.LowpassFilter(cutoff_frequency_hz=7000)) + hiss


def lofi(y, sr=12000):
    return fx(y, pb.LowpassFilter(cutoff_frequency_hz=6000), pb.Resample(target_sample_rate=sr), pb.Distortion(drive_db=3))


def china(seed=66):
    t = T(1.6)
    y = fx(noise(len(t), seed), pb.PeakFilter(cutoff_frequency_hz=4200, gain_db=10, q=2), pb.HighpassFilter(cutoff_frequency_hz=2500)) * env(t, 2.2)
    ring = sum(np.sin(2 * np.pi * f * t) for f in (2900, 3610, 4470)) / 3 * env(t, 3)
    return fx(y + 0.3 * ring, pb.Distortion(drive_db=6))


def metal_kick(seed=67):
    y = kick(seed, 190, 52, 40, 11, 0.9, 0.35)
    click = fx(noise(int(0.01 * SR), seed) * env(T(0.01), 300), pb.HighpassFilter(cutoff_frequency_hz=3000))
    y[: len(click)] += click * 1.2
    return y


def drill_808(m1=43, m2=46, length=1.6, glide_at=0.55):
    t = T(length)
    f = np.where(t < glide_at, mtof(m1), mtof(m1) + (mtof(m2) - mtof(m1)) * np.clip((t - glide_at) / 0.08, 0, 1))
    f = f + 50 * np.exp(-t * 40)
    y = np.tanh(2.0 * np.sin(2 * np.pi * np.cumsum(f) / SR)) * env(t, 1.2, 0.002)
    return fx(y, pb.LowpassFilter(cutoff_frequency_hz=5000))


def drill_snare(seed=68):
    y = snare(seed, 240, 20, 35, 0.3, 400)
    t = T(0.3)
    ring = np.sin(2 * np.pi * 330 * t) * env(t, 18) * 0.4
    return fx(y + ring, pb.PeakFilter(cutoff_frequency_hz=1800, gain_db=5, q=1))


# Tunisian sounds
def tn_doum(seed=70):
    t = T(0.75)
    y = sweep(150, 92, 22, t) * env(t, 5.0) + 0.25 * sweep(240, 150, 22, t) * env(t, 9)
    return y + 0.18 * noise(len(t), seed) * env(t, 70)


def tn_tek(seed=71, f=760):
    t = T(0.16)
    y = (np.sin(2 * np.pi * f * t) + 0.7 * np.sin(2 * np.pi * f * 1.48 * t) + 0.45 * np.sin(2 * np.pi * f * 2.21 * t)) * env(t, 42)
    return fx(y + noise(len(t), seed) * env(t, 95) * 0.9, pb.PeakFilter(cutoff_frequency_hz=3200, gain_db=4, q=1))


def tn_sak(seed=72):
    t = T(0.1)
    return fx(noise(len(t), seed) * env(t, 70), pb.PeakFilter(cutoff_frequency_hz=2800, gain_db=9, q=1.4), pb.HighpassFilter(cutoff_frequency_hz=1200))


def tbal(seed=73):
    t = T(1.0)
    y = sweep(110, 62, 14, t) * env(t, 4.2) + 0.3 * noise(len(t), seed) * env(t, 45)
    return fx(y, pb.LowpassFilter(cutoff_frequency_hz=2500))


def tbal_stick(seed=74):
    t = T(0.2)
    y = noise(len(t), seed) * env(t, 60) + 0.6 * np.sin(2 * np.pi * 900 * t) * env(t, 50)
    return fx(y, pb.HighpassFilter(cutoff_frequency_hz=600), pb.PeakFilter(cutoff_frequency_hz=2200, gain_db=6, q=1))


def chkachek_clack(seed=75):
    t = T(0.16)
    y = sum(np.sin(2 * np.pi * f * t) for f in (2900, 4300, 6100, 7900)) / 4 * env(t, 45)
    return fx(y + noise(len(t), seed) * env(t, 120) * 0.7, pb.HighpassFilter(cutoff_frequency_hz=1500))


def chkachek(seed=76):
    """Three fast clacks, like the metal castanets of stambeli."""
    return place(0.35, [(0, chkachek_clack(seed), 0.7), (0.045, chkachek_clack(seed + 1), 0.55), (0.09, chkachek_clack(seed + 2), 1.0)])


def tar_frame(seed=77):
    t = T(0.9)
    jing = fx(noise(len(t), seed), pb.HighpassFilter(cutoff_frequency_hz=5000), pb.PeakFilter(cutoff_frequency_hz=8200, gain_db=8, q=2)) * env(t, 7)
    return sweep(180, 120, 18, t) * env(t, 6) * 0.8 + 0.5 * jing


def reed_note(m, length=1.4, kind="mezwed", seed=78):
    """Tunisian reeds: mezwed (nasal bagpipe), zokra (shawm), gasba (breathy cane flute)."""
    t = T(length)
    f = mtof(m)
    if kind == "gasba":
        y = sum(np.sin(2 * np.pi * f * k * t + np.sin(2 * np.pi * 5.2 * t) * 0.02 * k) / (k * k) for k in (1, 2, 3, 4))
        y = y + fx(noise(len(t), seed), pb.LowpassFilter(cutoff_frequency_hz=min(9000.0, f * 4)), pb.HighpassFilter(cutoff_frequency_hz=f * 0.8)) * 0.55
        y = y * adsr_env(t, 0.09, 0.3, 0.85, length, 0.2)
        return room(y, 0.4, 0.2)
    gr = np.where(t < 0.04, 2 ** (2 / 12), np.where((t > 0.09) & (t < 0.12), 2 ** (-1 / 12), 1.0))
    base = saw if kind == "mezwed" else square
    y = base(f * 1.0, t, vib=14, vib_rate=6) * 0.5 + base(f * 2 ** (7 / 1200), t, vib=14, vib_rate=6.1) * 0.5
    if kind == "mezwed":
        ph = 2 * np.pi * np.cumsum(f * gr) / SR
        y = sum(np.sin(k * ph) / k for k in range(1, 40)) * 0.6 * (1 + 0.05 * np.sin(2 * np.pi * 6 * t))
    y = np.tanh(1.8 * y) * adsr_env(t, 0.025, 0.2, 0.9, length, 0.12)
    form = 1300 if kind == "mezwed" else 2200
    return room(fx(y, pb.PeakFilter(cutoff_frequency_hz=form, gain_db=10, q=2.5), pb.PeakFilter(cutoff_frequency_hz=form * 2.1, gain_db=6, q=3),
                   pb.LowpassFilter(cutoff_frequency_hz=7000), pb.HighpassFilter(cutoff_frequency_hz=200)), 0.35, 0.18)


def mezwed_riff():
    seq = [(62, 0.25), (63, 0.25), (66, 0.5), (67, 0.25), (66, 0.25), (63, 0.25), (62, 0.75)]
    hits, at, spb = [], 0.0, 60 / 110
    for m, d in seq:
        hits.append((at, reed_note(m, d * spb + 0.08), 0.8))
        at += d * spb
    return place(at + 0.5, hits)


def fazzani_loop():
    """A Tunisian 4/4 groove (doum-tek pattern) at 100 BPM, 2 bars."""
    D, T_, K = tn_doum(), tn_tek(), tn_sak()
    pat = []
    for bar in (0, 4):
        pat += [(bar + 0, D, 1), (bar + 0.75, T_, 0.6), (bar + 1, K, 0.5), (bar + 1.5, D, 0.9), (bar + 2, T_, 0.9), (bar + 2.5, K, 0.45), (bar + 3, D, 0.8), (bar + 3.5, T_, 0.7), (bar + 3.75, K, 0.5)]
    return loop(100, 8, pat)


def stambeli_loop():
    """Stambeli feel: chkachek in triplets over tbal, 120 BPM, 2 bars."""
    C, B = chkachek_clack(80), tbal()
    pat = [(b / 3, C, 0.9 if b % 3 == 0 else 0.55) for b in range(24)]
    pat += [(0, B, 1), (1.33, B, 0.7), (2, B, 0.9), (4, B, 1), (5.33, B, 0.7), (6, B, 0.9)]
    return loop(120, 8, pat)


def rock_loop():
    K, S, Hh, C = kick(90, 150, 50, 22, 8, 0.6, 0.5), room(snare(91, 190, 12, 22, 0.4, 140), 0.4, 0.25), hat(92, 0.09, 45, 6000), crash(93)
    pat = [(0, C, 0.6), (0, K, 1), (2, K, 0.9), (2.5, K, 0.7), (1, S, 1), (3, S, 1)] + [(i * 0.5, Hh, 0.6 if i % 2 else 0.8) for i in range(8)]
    return loop(120, 4, pat)


def metal_loop():
    K, S, Ch = metal_kick(), snare(94, 230, 25, 35, 0.25, 300), china(95)
    pat = [(i * 0.25, K, 0.85) for i in range(16)] + [(1, S, 1), (3, S, 1), (0, Ch, 0.6), (2, Ch, 0.5)]
    return loop(180, 4, pat)


def drill_loop():
    H = hat(96, 0.06, 80)
    pat = []
    for b in range(8):
        if b in (3, 7):
            pat += [(b + i / 6, H, 0.5 + 0.08 * i) for i in range(6)]
        else:
            pat += [(b, H, 0.8), (b + 0.5, H, 0.55)]
    pat += [(2, drill_snare(), 1), (6.5, drill_snare(97), 1)]
    return loop(140, 8, pat)


def lofi_loop():
    K, S, Hh = lofi(kick(98, 110, 48, 16, 8, 0.3, 0.5)), lofi(vinyl_snare()), lofi(hat(99, 0.08, 40, 5000))
    pat = [(0, K, 1), (1.5, K, 0.7), (2.25, K, 0.6), (1, S, 0.9), (3, S, 0.9)] + [(i * 0.5 + (0.08 if i % 2 else 0), Hh, 0.5) for i in range(8)]
    return loop(85, 4, pat) + crackle(4 * 60 / 85, 100)[: int(4 * 60 / 85 * SR)] * 0.6


PACK_DEFS.update({
    "Musi Drill": {
        "Kick": lambda: kick(110, 180, 50, 30, 7, 0.4),
        "808 Slide Up": lambda: drill_808(43, 46),
        "808 Slide Down": lambda: drill_808(46, 41),
        "808 Long": lambda: drill_808(43, 43, 2.2, 9),
        "Snare": drill_snare,
        "Snare Rim": lambda: drill_snare(111),
        "Hat": lambda: hat(112, 0.06, 80),
        "Hat Open": lambda: hat(113, 0.35, 10, 7000),
        "Perc Rim": lambda: tone(1900, 0.06, 90, (1,), 114, 0.5),
        "Hat Roll Loop 140": drill_loop,
    },
    "Musi Rock": {
        "Kick": lambda: kick(120, 150, 50, 22, 8, 0.6, 0.5),
        "Snare": lambda: room(snare(121, 190, 12, 22, 0.4, 140), 0.4, 0.25),
        "Hat": lambda: hat(122, 0.09, 45, 6000),
        "Hat Open": lambda: hat(123, 0.4, 9, 5500),
        "Crash": lambda: crash(124),
        "Ride": lambda: ride(125),
        "Tom Hi": lambda: room(sweep(260, 190, 14, T(0.6)) * env(T(0.6), 7), 0.4, 0.2),
        "Tom Mid": lambda: room(sweep(190, 135, 14, T(0.7)) * env(T(0.7), 6), 0.4, 0.2),
        "Tom Floor": lambda: room(sweep(130, 85, 12, T(0.9)) * env(T(0.9), 5), 0.4, 0.2),
        "Power Chord E5": lambda: guitar_chord(40),
        "Power Chord A5": lambda: guitar_chord(45),
        "Power Chord D5": lambda: guitar_chord(50),
        "Power Chord G5": lambda: guitar_chord(43),
        "Palm Mute E": lambda: guitar_chord(40, (0, 7), 0.4, True),
        "Bass E": lambda: bass_note(28 + 12),
        "Bass A": lambda: bass_note(33 + 12),
        "Rock Beat Loop 120": rock_loop,
    },
    "Musi Metal": {
        "Kick": metal_kick,
        "Snare": lambda: snare(130, 230, 25, 35, 0.25, 300),
        "China": china,
        "Crash": lambda: crash(131),
        "Hat": lambda: hat(132, 0.07, 60, 7000),
        "Chug D": lambda: guitar_chord(38, (0, 7), 0.3, True, 40),
        "Power Chord D5 (drop)": lambda: guitar_chord(38, (0, 7, 12), 1.8, False, 40),
        "Power Chord F5": lambda: guitar_chord(41, (0, 7, 12), 1.8, False, 40),
        "Power Chord G#5": lambda: guitar_chord(44, (0, 7, 12), 1.8, False, 40),
        "Dissonant Stab": lambda: guitar_chord(38, (0, 6, 13), 1.2, False, 40),
        "Blast Loop 180": metal_loop,
    },
    "Musi Orchestra": {
        "Timpani Low": lambda: timpani(38),
        "Timpani High": lambda: timpani(45),
        "Timpani Roll": lambda: place(2.4, [(i * 0.06, timpani(40, 1.2, 140 + i), 0.25 + 0.03 * i) for i in range(25)]),
        "Orchestra Hit": orch_hit,
        "Strings Cmaj Swell": lambda: strings_chord((48, 55, 64, 72)),
        "Strings Amin Swell": lambda: strings_chord((45, 57, 60, 64)),
        "Pizzicato C": lambda: pizz(60), "Pizzicato E": lambda: pizz(64), "Pizzicato G": lambda: pizz(67), "Pizzicato A": lambda: pizz(69),
        "Harp Glissando": harp_gliss,
        "Triangle": triangle_inst,
        "Cymbal Crash": lambda: room(crash(141), 0.8, 0.35),
        "Snare Roll": snare_roll,
    },
    "Musi Jazz": {
        "Kick (soft)": lambda: fx(kick(150, 110, 50, 14, 9, 0.15, 0.45), pb.LowpassFilter(cutoff_frequency_hz=2500)),
        "Brush Swish": brush,
        "Brush Tap": brush_tap,
        "Rimshot": lambda: room(tone(1500, 0.1, 60, (1, 1.8), 151, 0.6), 0.3, 0.2),
        "Ride Ping": lambda: ride(152),
        "Hi-Hat Foot": hh_foot,
        "Upright Bass C": lambda: upright(36), "Upright Bass F": lambda: upright(41), "Upright Bass G": lambda: upright(43),
        "Rhodes Cmaj9": lambda: epiano((48, 55, 59, 62, 64)),
        "Rhodes Dm9": lambda: epiano((50, 57, 60, 64, 65)),
        "Rhodes G13": lambda: epiano((43, 53, 59, 64, 69)),
        "Vibes C": lambda: vibes(72), "Vibes E": lambda: vibes(76),
    },
    "Musi Lo-fi": {
        "Kick (dusty)": lambda: lofi(kick(160, 110, 48, 16, 8, 0.3, 0.5)),
        "Snare (dusty)": lambda: lofi(vinyl_snare()),
        "Hat (dusty)": lambda: lofi(hat(161, 0.08, 40, 5000)),
        "Rim (dusty)": lambda: lofi(tone(1600, 0.08, 70, (1,), 162, 0.4)),
        "Vinyl Crackle": lambda: crackle(4.0, 163),
        "Tape Hiss": lambda: fx(noise(int(4 * SR), 164) * 0.08, pb.LowpassFilter(cutoff_frequency_hz=6000), pb.HighpassFilter(cutoff_frequency_hz=1500)),
        "Keys Fmaj7": lambda: epiano((53, 57, 60, 64), 3.0, True),
        "Keys Em7": lambda: epiano((52, 55, 59, 62), 3.0, True),
        "Keys Dm9": lambda: epiano((50, 57, 60, 64, 65), 3.0, True),
        "Guitar Chord (lo-fi)": lambda: lofi(guitar_chord(52, (0, 4, 7, 11), 2.2, False, 0)),
        "Lo-fi Beat Loop 85": lofi_loop,
    },
    "Musi Tunisia": {
        "Darbouka Doum": tn_doum,
        "Darbouka Tek": lambda: tn_tek(71, 760),
        "Darbouka Tek Hi": lambda: tn_tek(79, 900),
        "Darbouka Sak": tn_sak,
        "Bendir": lambda: bendir() * 0.9,
        "Tar": tar_frame,
        "Tbal": tbal,
        "Tbal Stick": tbal_stick,
        "Chkachek": chkachek,
        "Chkachek Clack": lambda: chkachek_clack(81),
        "Mezwed D": lambda: reed_note(62), "Mezwed Eb": lambda: reed_note(63), "Mezwed F#": lambda: reed_note(66), "Mezwed G": lambda: reed_note(67), "Mezwed A": lambda: reed_note(69),
        "Mezwed Riff 110": mezwed_riff,
        "Zokra A": lambda: reed_note(69, 1.3, "zokra"), "Zokra D": lambda: reed_note(74, 1.3, "zokra"),
        "Gasba A": lambda: reed_note(69, 1.8, "gasba"), "Gasba D": lambda: reed_note(74, 1.8, "gasba"),
        "Fazzani Loop 100": fazzani_loop,
        "Stambeli Loop 120": stambeli_loop,
    },
})

_lock = __import__("threading").Lock()


def ensure_packs():
    with _lock:
        _ensure()


def _ensure():
    marker = PACKS / f".v{PACKS_VERSION}"
    if marker.exists():
        return
    PACKS.mkdir(parents=True, exist_ok=True)
    for pack, sounds in PACK_DEFS.items():
        d = PACKS / pack
        d.mkdir(parents=True, exist_ok=True)
        for name, fn in sounds.items():
            f = d / f"{name}.wav"
            if f.exists():
                continue
            try:
                y = norm(np.nan_to_num(np.asarray(fn(), dtype=np.float32)))
            except Exception as e:  # one broken sound must not stop the others
                print("pack sound failed:", pack, name, e, flush=True)
                continue
            with AudioFile(str(f), "w", SR, 1, bit_depth=24) as w:
                w.write(y[None, :])
    marker.write_text("ok")


def list_packs(extra_folders=()) -> list[dict]:
    ensure_packs()
    out = []
    for d in sorted(PACKS.iterdir()):
        if d.is_dir():
            out.append({"name": d.name, "kind": "pack", "files": [f"pack:{d.name}/{f.name}" for f in sorted(d.glob("*.wav"))]})
    from pathlib import Path
    for folder in extra_folders:
        p = Path(folder)
        if p.is_dir():
            files = [str(f) for f in sorted(p.rglob("*")) if f.suffix.lower() in (".wav", ".mp3", ".flac", ".ogg", ".aif", ".aiff")][:2000]
            out.append({"name": p.name, "kind": "folder", "path": str(p), "files": [f"user:{f}" for f in files]})
    return out
