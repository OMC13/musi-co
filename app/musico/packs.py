"""Built-in sample packs, synthesized on first start (no copyrighted samples)."""
import numpy as np
import pedalboard as pb
from pedalboard.io import AudioFile

from .paths import DATA, SR

PACKS = DATA / "packs"
PACKS_VERSION = "2"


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


def ensure_packs():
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
            y = norm(np.asarray(fn(), dtype=np.float32))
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
