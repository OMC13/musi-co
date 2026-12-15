"""AI side of Musi-Co: mix assistant, mastering, the ACE-Step engine and the Hugging Face model hub."""
import json
import os
import shutil
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

import httpx
import numpy as np
import pyloudnorm as pyln

from .paths import DOWNLOADS, ENGINES, LOGS, MODELS, SR, find_uv, load_settings

meter = pyln.Meter(SR)


def lufs(y: np.ndarray) -> float:
    try:
        v = meter.integrated_loudness(y.T.astype(np.float64))
        return float(v) if np.isfinite(v) else -70.0
    except Exception:
        return -70.0


def peak_db(y: np.ndarray) -> float:
    p = float(np.abs(y).max()) if y.size else 0.0
    return 20 * np.log10(p) if p > 0 else -120.0


# ================================================================ mix assistant
VOCAL_WORDS = ("vocal", "vox", "voice", "sing", "rap", "mic", "rec", "صوت", "غناء")


def _frames_db(y: np.ndarray, win=2048) -> np.ndarray:
    mono = y.mean(axis=0)
    n = len(mono) // win
    if n == 0:
        return np.array([-120.0])
    r = np.sqrt((mono[: n * win].reshape(n, win) ** 2).mean(axis=1) + 1e-12)
    return 20 * np.log10(r)


def _band_spectrum(y: np.ndarray, mask: np.ndarray, nfft=4096):
    mono = y.mean(axis=0)
    hop = 2048
    idx = [i for i in range(0, len(mono) - nfft, hop) if mask[min(len(mask) - 1, i // 2048)]]
    if len(idx) > 400:
        idx = idx[:: len(idx) // 400 + 1]
    if not idx:
        return np.fft.rfftfreq(nfft, 1 / SR), np.zeros(nfft // 2 + 1)
    w = np.hanning(nfft)
    spec = np.zeros(nfft // 2 + 1)
    for i in idx:
        spec += np.abs(np.fft.rfft(mono[i:i + nfft] * w)) ** 2
    return np.fft.rfftfreq(nfft, 1 / SR), spec / len(idx)


def _band(freqs, spec, lo, hi) -> float:
    m = (freqs >= lo) & (freqs < hi)
    return 10 * np.log10(spec[m].sum() + 1e-12)


def analyze_stems(stems: dict, meta: dict) -> dict:
    """stems: {insert_index: array[2,n]} (post-fader). meta: {insert: {"name","role","fx":[types]}}"""
    ins = [i for i, y in stems.items() if i != 0 and np.abs(y).max() > 1e-4]
    if not ins:
        return {"summary": "Nothing is playing yet. Add some sound first.", "suggestions": [], "stats": {}}
    m = {i: meta.get(str(i)) or meta.get(i) or {} for i in ins}

    def vocal(i):
        r = m[i].get("role")
        if r in ("vocal", "beat", "music"):
            return r == "vocal"
        return any(w in m[i].get("name", "").lower() for w in VOCAL_WORDS)

    def has(i, t):
        return t in m[i].get("fx", [])

    vocals = [i for i in ins if vocal(i)]
    music = [i for i in ins if i not in vocals]
    total = stems.get(0) if 0 in stems else sum(stems[i] for i in ins)
    stats = {"inserts": {str(i): {"name": m[i].get("name", f"Insert {i}"), "lufs": round(lufs(stems[i]), 1),
                                  "peak_db": round(peak_db(stems[i]), 1), "vocal": i in vocals} for i in ins},
             "mix_lufs": round(lufs(total), 1), "mix_peak_db": round(peak_db(total), 1)}
    sug = []

    def add(sid, title, why, actions):
        sug.append({"id": sid, "title": title, "why": why, "actions": actions})

    nm = lambda i: m[i].get("name", f"Insert {i}")
    if vocals and music:
        v = vocals[0]
        V = sum(stems[i] for i in vocals)
        M = sum(stems[i] for i in music)
        vdb = _frames_db(V)
        active = vdb > (vdb.max() - 35)
        lv, lm = lufs(V), lufs(M)
        fv, sv = _band_spectrum(V, active)
        if not has(v, "eq") and _band(fv, sv, 20, 90) > _band(fv, sv, 90, 300) - 12:
            add("lowcut_vocal", f"Low cut on {nm(v)} at 90 Hz", "Mic rumble and room noise under the voice.",
                [{"op": "add_fx", "insert": v, "fx": {"type": "eq", "params": {"hp": 90}}}])
        act = vdb[active]
        if len(act) > 10 and not has(v, "comp"):
            spread = float(np.percentile(act, 95) - np.percentile(act, 15))
            if spread > 10:
                add("comp_vocal", f"Compress {nm(v)} 4:1", f"Loud and quiet words differ by {spread:.0f} dB; the voice will sit steadier.",
                    [{"op": "add_fx", "insert": v, "fx": {"type": "comp", "params": {"threshold": round(float(np.percentile(act, 60)), 1), "ratio": 4, "attack": 0.005, "release": 0.12, "makeup": 2}}}])
        if lv < lm - 1:
            boost = round(min(9.0, lm - lv + 1.5), 1)
            add("vocal_level", f"Raise {nm(v)} by {boost} dB", f"The voice is {lm - lv:.1f} LU quieter than the music.",
                [{"op": "insert_gain", "insert": v, "db": boost}])
        fm, sm = _band_spectrum(M, active)
        best, score = None, -1e9
        for lo, hi, c in ((200, 500, 320), (800, 1600, 1100), (1600, 3500, 2500), (3500, 6000, 4500)):
            s_ = min(_band(fv, sv, lo, hi), _band(fm, sm, lo, hi))
            if s_ > score:
                best, score = c, s_
        loud = max(music, key=lambda i: lufs(stems[i]))
        if not has(loud, "eq"):
            add(f"carve_{loud}", f"EQ {nm(loud)} -3 dB at {best} Hz", "That band is where the voice and the music compete most.",
                [{"op": "add_fx", "insert": loud, "fx": {"type": "eq", "params": {"mid_freq": best, "mid_gain": -3, "mid_q": 1.2}}}])
        if abs(lv - lm) < 4 and not has(loud, "ducker"):
            add(f"duck_{loud}", f"Duck {nm(loud)} under the voice", "Words get buried when both play at full level.",
                [{"op": "add_fx", "insert": loud, "fx": {"type": "ducker", "params": {"source": v, "amount": 3, "attack": 0.01, "release": 0.3}}}])
        if not has(v, "reverb"):
            add("verb_vocal", f"Light reverb on {nm(v)}", "A dry voice sounds pasted on top of the beat.",
                [{"op": "add_fx", "insert": v, "fx": {"type": "reverb", "params": {"decay": 1.6, "mix": 0.14}}}])
    else:
        ranked = sorted(ins, key=lambda i: -lufs(stems[i]))
        if len(ranked) > 1 and lufs(stems[ranked[0]]) - lufs(stems[ranked[1]]) > 6:
            i = ranked[0]
            add(f"tame_{i}", f"Lower {nm(i)} by 3 dB", "It is much louder than everything else.", [{"op": "insert_gain", "insert": i, "db": -3}])
        for i in ins:
            n = nm(i).lower()
            if not any(k in n for k in ("kick", "808", "bass", "sub")) and not has(i, "eq"):
                fv, sv = _band_spectrum(stems[i], np.ones(10**6, bool))
                if _band(fv, sv, 20, 120) > _band(fv, sv, 120, 2000) - 15:
                    add(f"lowcut_{i}", f"Low cut on {nm(i)} at 120 Hz", "Keeps the low end clear for kick and bass.",
                        [{"op": "add_fx", "insert": i, "fx": {"type": "eq", "params": {"hp": 120}}}])
                    break
    if stats["mix_peak_db"] > -1:
        add("headroom", "Lower the master by 3 dB", f"The mix peaks at {stats['mix_peak_db']} dBFS and may clip.",
            [{"op": "insert_gain", "insert": 0, "db": -3}])
    summary = f"{len(sug)} suggestions" + (f" · {nm(vocals[0])} vs the music" if vocals and music else "")
    return {"summary": summary, "suggestions": sug, "stats": stats}


def apply_actions(d: dict, actions: list[dict]) -> None:
    """Applied by the engine for MCP; the window applies the same actions itself."""
    from .project import uid
    for a in actions:
        ins = d["mixer"][int(a["insert"])]
        if a["op"] == "add_fx":
            ins["fx"].append({"id": uid(), "type": a["fx"]["type"], "params": dict(a["fx"].get("params", {})), "enabled": True})
        elif a["op"] == "insert_gain":
            ins["vol_db"] = round(float(ins.get("vol_db", 0)) + float(a["db"]), 1)


# ================================================================ mastering & export
def finish_export(job, folder, name: str, wav: str, master: bool, target_lufs: float = -14.0, reference: str | None = None) -> dict:
    import pedalboard as pb
    from .vst import read_audio, write_wav
    y = read_audio(wav)
    nz = np.where(np.abs(y).max(axis=0) > 1e-4)[0]
    if len(nz):
        y = y[:, : min(y.shape[1], nz[-1] + SR // 2)]
    before = lufs(y)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out_dir = folder / "exports"
    base = name.replace(" ", "_")
    if not master:
        f = out_dir / f"{base}_mix_{stamp}.wav"
        write_wav(f, y, 24)
        out = y
    else:
        job.update(0.4, "Mastering")
        if reference:
            import matchering as mg
            pre = out_dir / f"_pre_{stamp}.wav"
            write_wav(pre, y, 24)
            f = out_dir / f"{base}_master_{stamp}.wav"
            mg.process(target=str(pre), reference=reference, results=[mg.pcm24(str(f))])
            pre.unlink(missing_ok=True)
            out = read_audio(str(f))
        else:
            z = pb.Pedalboard([pb.HighpassFilter(cutoff_frequency_hz=25),
                               pb.Compressor(threshold_db=-18, ratio=1.6, attack_ms=30, release_ms=250)])(y, SR)
            out = z
            for _ in range(3):
                z = z * 10 ** ((target_lufs - lufs(out)) / 20)
                out = pb.Limiter(threshold_db=-1.0, release_ms=80)(z, SR)
                if abs(lufs(out) - target_lufs) < 0.3:
                    break
            out = np.clip(out, -0.891, 0.891)
            f = out_dir / f"{base}_master_{stamp}.wav"
            write_wav(f, out, 24)
    return {"file": str(f), "rel": f"exports/{f.name}", "before_lufs": round(before, 1),
            "after_lufs": round(lufs(out), 1), "peak_db": round(peak_db(out), 1)}


# ================================================================ ACE-Step engine
ACE_DIR = ENGINES / "ACE-Step-1.5"
ACE_ZIP = "https://codeload.github.com/ACE-Step/ACE-Step-1.5/zip/refs/heads/main"
_ace_proc: subprocess.Popen | None = None
ACE_LOG = LOGS / "ace-step.log"


def ace_port() -> int:
    return int(load_settings().get("ace_port", 8001))


def ace_url(path: str) -> str:
    return f"http://127.0.0.1:{ace_port()}{path}"


def ace_status() -> dict:
    installed = (ACE_DIR / "pyproject.toml").exists() and (ACE_DIR / ".venv").exists()
    running = False
    try:
        running = httpx.get(ace_url("/health"), timeout=1.5).status_code == 200
    except Exception:
        pass
    starting = _ace_proc is not None and _ace_proc.poll() is None and not running
    tail = ""
    if ACE_LOG.exists():
        try:
            tail = ACE_LOG.read_text("utf-8", errors="ignore")[-1500:]
        except Exception:
            pass
    return {"installed": installed, "running": running, "starting": starting, "log": tail,
            "folder": str(ACE_DIR), "uv": bool(find_uv())}


def ace_install(job) -> dict:
    uv = find_uv()
    if not uv:
        raise RuntimeError("uv was not found. Reinstall Musi-Co.")
    if not (ACE_DIR / "pyproject.toml").exists():
        z = DOWNLOADS / "ace-step.zip"
        job.update(0.01, "Downloading ACE-Step code")
        with httpx.stream("GET", ACE_ZIP, follow_redirects=True, timeout=None) as r:
            r.raise_for_status()
            with open(z, "wb") as f:
                for ch in r.iter_bytes(1 << 16):
                    f.write(ch)
        tmp = ENGINES / "_ace_tmp"
        shutil.rmtree(tmp, ignore_errors=True)
        with zipfile.ZipFile(z) as zz:
            zz.extractall(tmp)
        inner = next(tmp.iterdir())
        shutil.rmtree(ACE_DIR, ignore_errors=True)
        shutil.move(str(inner), str(ACE_DIR))
        shutil.rmtree(tmp, ignore_errors=True)
        z.unlink(missing_ok=True)
    job.update(0.1, "Installing PyTorch and ACE-Step (several GB, this takes a while)")
    with open(ACE_LOG, "w", encoding="utf-8") as log:
        p = subprocess.Popen([uv, "sync"], cwd=ACE_DIR, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             text=True, encoding="utf-8", errors="ignore", creationflags=_NO_WINDOW)
        n = 0
        for line in p.stdout:
            log.write(line)
            log.flush()
            n += 1
            job.update(min(0.95, 0.1 + n / 400), line.strip()[:120])
        if p.wait() != 0:
            raise RuntimeError("Installing ACE-Step failed. See the log in Settings › AI engine.")
    return ace_status()


_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0


def ace_start() -> dict:
    global _ace_proc
    if ace_status()["running"]:
        return ace_status()
    uv = find_uv()
    if not uv or not (ACE_DIR / "pyproject.toml").exists():
        raise RuntimeError("Install the AI engine first.")
    env = dict(os.environ)
    env.setdefault("ACESTEP_INIT_LLM", "auto")
    log = open(ACE_LOG, "a", encoding="utf-8")
    _ace_proc = subprocess.Popen([uv, "run", "acestep-api", "--port", str(ace_port())], cwd=ACE_DIR, env=env,
                                 stdout=log, stderr=subprocess.STDOUT, creationflags=_NO_WINDOW)
    return ace_status()


def ace_stop() -> dict:
    global _ace_proc
    if _ace_proc and _ace_proc.poll() is None:
        _ace_proc.terminate()
        try:
            _ace_proc.wait(10)
        except Exception:
            _ace_proc.kill()
    _ace_proc = None
    return ace_status()


def ace_generate(job, store, prompt: str, lyrics: str = "", duration: float = 60, bpm: float | None = None,
                 key: str = "", instrumental: bool = True, language: str = "en", start_beat: float = 0) -> dict:
    if not ace_status()["running"]:
        raise RuntimeError("The AI engine is not running. Start it in the Co-pilot.")
    payload = {"prompt": prompt, "lyrics": "[Instrumental]" if instrumental or not lyrics.strip() else lyrics,
               "audio_duration": float(duration), "audio_format": "wav", "batch_size": 1,
               "thinking": False, "inference_steps": 8, "vocal_language": language}
    if bpm:
        payload["bpm"] = int(bpm)
    if key:
        payload["key_scale"] = key
    job.update(0.03, "Sending to ACE-Step")
    r = httpx.post(ace_url("/release_task"), json=payload, timeout=60).json()
    if r.get("code") not in (200, None) or not r.get("data"):
        raise RuntimeError(r.get("error") or "ACE-Step refused the request")
    tid = r["data"]["task_id"]
    t0 = time.time()
    item = None
    while time.time() - t0 < 1800:
        q = httpx.post(ace_url("/query_result"), json={"task_id_list": [tid]}, timeout=30).json()
        data = q.get("data") or []
        item = data[0] if isinstance(data, list) and data else data
        st = item.get("status") if isinstance(item, dict) else 0
        if st == 1:
            break
        if st == 2:
            raise RuntimeError("Generation failed: " + str(item.get("result") or ""))
        el = time.time() - t0
        job.update(min(0.9, 0.05 + el / (duration * 1.5 + 60)), f"Generating... {int(el)} s")
        time.sleep(2)
    res = item.get("result")
    res = json.loads(res) if isinstance(res, str) else res
    first = res[0] if isinstance(res, list) else res
    url = first["file"]
    job.update(0.93, "Downloading the audio")
    fname = f"gen_{int(time.time())}.wav"
    dest = store.folder / "media" / fname
    with httpx.stream("GET", ace_url(url) if url.startswith("/") else url, timeout=None) as rr:
        rr.raise_for_status()
        with open(dest, "wb") as f:
            for ch in rr.iter_bytes(1 << 16):
                f.write(ch)
    from .project import add_audio
    from .vst import read_audio
    secs = read_audio(str(dest)).shape[1] / SR
    ch = store.edit(lambda d: add_audio(d, "media:" + fname, "AI " + (prompt[:20] or "music"), start_beat, secs))
    return {"channel": ch["id"], "file": fname}


# ================================================================ model hub
CURATED = [
    {"repo": "ACE-Step/Ace-Step1.5", "name": "ACE-Step 1.5 Turbo", "role": "Music generation", "cat": "Generate",
     "vram": "~4.7 GB", "license": "MIT", "note": "The AI engine downloads this one for you on first start."},
    {"repo": "ACE-Step/acestep-v15-xl-turbo", "name": "ACE-Step 1.5 XL Turbo", "role": "Music generation", "cat": "Generate",
     "vram": "12 GB+", "license": "MIT", "note": "Higher quality, needs a 12 GB+ GPU."},
    {"repo": "facebook/musicgen-small", "name": "MusicGen Small", "role": "Instrumental generation", "cat": "Generate",
     "vram": "~2 GB", "license": "CC-BY-NC 4.0", "note": "Non-commercial license."},
    {"repo": "lj1995/VoiceConversionWebUI", "name": "RMVPE pitch model", "role": "Pitch detection (autotune)", "cat": "Vocals",
     "vram": "CPU", "license": "MIT", "allow": ["rmvpe.pt"], "note": "Only the rmvpe.pt file is downloaded."},
]


def model_dir(repo: str) -> Path:
    return MODELS / repo.replace("/", "__")


def _dir_size(p: Path) -> int:
    return sum(f.stat().st_size for f in p.rglob("*") if f.is_file()) if p.exists() else 0


def models_list() -> list[dict]:
    out = []
    seen = set()
    for m in CURATED:
        d = model_dir(m["repo"])
        out.append({**m, "installed": (d / ".musico_done").exists(), "size_bytes": _dir_size(d)})
        seen.add(m["repo"])
    for d in MODELS.iterdir():
        if d.is_dir() and (d / ".musico_done").exists():
            repo = d.name.replace("__", "/")
            if repo not in seen:
                out.append({"repo": repo, "name": repo.split("/")[-1], "role": "Downloaded", "cat": "Other",
                            "vram": "", "license": "", "installed": True, "size_bytes": _dir_size(d)})
    return out


def model_info(repo: str, allow=None) -> dict:
    from huggingface_hub import HfApi
    info = HfApi().model_info(repo, files_metadata=True)
    import fnmatch
    files = [s for s in (info.siblings or []) if not allow or any(fnmatch.fnmatch(s.rfilename, a) for a in allow)]
    lic = (info.card_data or {}).get("license") if info.card_data else None
    return {"repo": repo, "size_bytes": sum((s.size or 0) for s in files), "files": len(files),
            "license": lic, "downloads": info.downloads, "pipeline": info.pipeline_tag}


def model_download(job, repo: str, allow=None) -> dict:
    from huggingface_hub import snapshot_download
    allow = allow or next((m.get("allow") for m in CURATED if m["repo"] == repo), None)
    d = model_dir(repo)
    d.mkdir(parents=True, exist_ok=True)
    try:
        total = model_info(repo, allow)["size_bytes"]
    except Exception:
        total = 0
    err = []

    def run():
        try:
            snapshot_download(repo_id=repo, local_dir=str(d), allow_patterns=allow)
        except Exception as e:
            err.append(e)

    th = threading.Thread(target=run, daemon=True)
    th.start()
    while th.is_alive():
        size = _dir_size(d)
        job.update(size / total if total else 0.0, f"{size / 1e9:.2f} / {total / 1e9:.2f} GB" if total else f"{size / 1e6:.0f} MB")
        th.join(1.0)
    if err:
        raise err[0]
    (d / ".musico_done").write_text(time.ctime())
    return {"repo": repo, "folder": str(d)}


def model_delete(repo: str):
    shutil.rmtree(model_dir(repo), ignore_errors=True)


def model_search(q: str) -> list[dict]:
    from huggingface_hub import HfApi
    res = HfApi().list_models(search=q, limit=25, sort="downloads")
    return [{"repo": m.id, "downloads": m.downloads, "pipeline": m.pipeline_tag, "likes": m.likes} for m in res]
