"""Online music and voice generators with free tiers, next to the local ACE-Step engine.

Each service needs the user's own API key (made on the service's site and pasted in the Co-pilot).
Keys stay in settings.json on this computer and are only sent to that service.
Free tiers change; the notes below say what each service listed when this was written (December 2026).
"""
import base64
import re
import io
import struct
import time
from pathlib import Path

import httpx

from .jobs import Cancelled
from .paths import load_settings, update_settings

PROVIDERS = {
    "deapi": {
        "name": "deAPI", "kinds": ["music", "voice"], "key_url": "https://app.deapi.ai",
        "music_models": ["AceStep_1_5_XL_Turbo_INT8", "AceStep_1_5_Turbo", "AceStep_1_5_XL_Base_INT8"],
        "voice_models": ["Kokoro"], "voices": ["af_sky", "af_bella", "am_adam", "bf_emma", "bm_george"],
        "free": "ACE-Step 1.5 (also the bigger XL model) on their GPUs, so your laptop does nothing. "
                "$5 of free credit once you verify a card on deAPI's Billing page, then about $0.002 a song. "
                "Free accounts: 1 song a minute and 15 a day; 300 voice lines a day.",
    },
    "elevenlabs": {
        "name": "ElevenLabs", "kinds": ["music", "voice"], "key_url": "https://elevenlabs.io/app/settings/api-keys",
        "music_models": ["music_v1"], "voice_models": ["eleven_multilingual_v2", "eleven_flash_v2_5"],
        "voices": ["JBFqnCBsd6RMkjVDRZzb"],
        "free": "Free plan: about 10,000 characters of speech a month. Music through the API needs a paid ElevenLabs plan.",
        "paid_kinds": ["music"],
    },
    "gemini": {
        "name": "Google Gemini (voice)", "kinds": ["voice"], "key_url": "https://aistudio.google.com/apikey",
        "voice_models": ["gemini-3.8-flash-tts", "gemini-3.1-flash-tts-preview"],
        "voices": ["Kore", "Puck", "Charon", "Fenrir", "Aoede", "Leda", "Orus", "Zephyr"],
        "free": "Speech is in Gemini's free tier, with daily limits. "
                "Google's music model (Lyria) is paid only in the Gemini API, so it is offered here through OpenRouter.",
    },
    "openrouter": {
        "name": "OpenRouter", "kinds": ["music"], "key_url": "https://openrouter.ai/settings/keys",
        "music_models": ["google/lyria-3-pro-preview:free", "google/lyria-3-pro-preview", "google/lyria-3-clip-preview"],
        "model_names": {"google/lyria-3-pro-preview:free": "Lyria 3 Pro (free)",
                        "google/lyria-3-pro-preview": "Lyria 3 Pro (paid, about $0.08 a song)",
                        "google/lyria-3-clip-preview": "Lyria 3 Clip, 30 s (paid)"},
        "free": "Google's Lyria 3 Pro music model through OpenRouter's free model. A free account with no card works. "
                "Limits on free models: 20 songs a minute and 50 a day; 1,000 a day once you have bought $10 of "
                "OpenRouter credit at any time. Free models can be busy or withdrawn by OpenRouter.",
        "note": {"music": "free model, no card"},
    },
    "flora": {
        "name": "FLORA", "kinds": ["music", "voice"], "key_url": "https://app.flora.ai", "key_label": "Open FLORA",
        "music_models": ["t2a-lyria-3-5-t2a", "t2a-stable-audio-3-t2a", "t2a-elevenlabs-music-v2-5-t2a", "t2a-elevenlabs-music-t2a"],
        "voice_models": ["t2a-elevenlabs-v4-turbo-t2a", "t2a-gemini-3-1-flash-tts", "t2a-elevenlabs-v4-t2a", "t2a-elevenlabs-tts"],
        "model_names": {"t2a-lyria-3-5-t2a": "Lyria 3.5 (about $0.11)", "t2a-stable-audio-3-t2a": "Stable Audio 3 (about $0.04)",
                        "t2a-elevenlabs-music-v2-5-t2a": "ElevenLabs Music v2.5 (about $0.19)",
                        "t2a-elevenlabs-music-t2a": "ElevenLabs Music v1 (about $0.36)",
                        "t2a-elevenlabs-v4-turbo-t2a": "Eleven v4 Turbo (about $0.02)",
                        "t2a-gemini-3-1-flash-tts": "Gemini 3.1 Flash TTS (about $0.01)",
                        "t2a-elevenlabs-v4-t2a": "Eleven v4 (about $0.05)", "t2a-elevenlabs-tts": "ElevenLabs Multilingual v2 (about $0.12)"},
        "voices": ["Rachel", "Adam", "Aria", "Charlotte", "Daniel", "George", "Lily", "Sarah",
                   "Zephyr", "Kore", "Puck", "Charon", "Aoede", "Fenrir"],
        "free": "Paid per use from your FLORA workspace balance: the API has no free tier. Prices are FLORA's list "
                "prices in December 2026, before plan discounts. The API key is made in FLORA under Settings, API Keys, "
                "on a plan that includes API access. Songs are saved in a FLORA project called Musi-Co.",
        "note": {"music": "paid per use", "voice": "paid per use"}, "paid_kinds": ["music", "voice"],
    },
}

DEAPI = "https://api.deapi.ai"
ELEVEN = "https://api.elevenlabs.io"
GEMINI = "https://generativelanguage.googleapis.com/v1beta"
OPENROUTER = "https://openrouter.ai/api/v1"
FLORA = "https://app.flora.ai/api/v1"
TIMEOUT = 900  # a cloud job that takes longer than 15 minutes is treated as lost


def _keys() -> dict:
    return dict(load_settings().get("cloud_keys") or {})


def key_for(provider: str) -> str:
    k = (_keys().get(provider) or "").strip()
    if not k:
        raise RuntimeError(f"Add your {PROVIDERS[provider]['name']} API key in the Co-pilot (Generate) first.")
    return k


def set_key(provider: str, key: str | None) -> dict:
    if provider not in PROVIDERS:
        raise KeyError(provider)
    keys = _keys()
    key = (key or "").strip()
    if key:
        keys[provider] = key
    else:
        keys.pop(provider, None)
    update_settings(cloud_keys=keys)
    if provider == "flora":
        update_settings(flora_ids=None)  # another key can belong to another FLORA account
    return providers()


def providers() -> list[dict]:
    """What the UI shows. Keys never go back to the page, only whether one is saved and its last 4 characters."""
    keys = _keys()
    out = []
    for pid, p in PROVIDERS.items():
        k = keys.get(pid) or ""
        out.append({"id": pid, **p, "has_key": bool(k), "key_hint": ("…" + k[-4:]) if len(k) >= 8 else ""})
    return out


_URL = re.compile(r"(\s(see|at|visit|go to|on))?\s*(https?://|www\.)\S+", re.I)
_SWITCH = " You can pick another service under “Make it on”, or Local (this computer) for music."


def _said(r: httpx.Response) -> tuple[str, str]:
    """The service's own code and message, from whichever shape its error JSON has."""
    try:
        j = r.json()
    except Exception:
        return "", ""
    code, msg = "", ""
    if isinstance(j, dict):
        e = j.get("error") if isinstance(j.get("error"), dict) else j
        d = j.get("detail") if isinstance(j.get("detail"), dict) else {}
        code = str(e.get("code") or e.get("status") or d.get("status") or d.get("code") or "")
        msg = str(e.get("message") or d.get("message") or j.get("message") or (j.get("detail") if isinstance(j.get("detail"), str) else "") or "")
    return code, msg


def _short(text: str) -> str:
    text = _URL.sub("", text or "").replace("—", ",").strip(" .,:;-")
    return (text[:140].rsplit(" ", 1)[0] + "…") if len(text) > 140 else text


def _fail(r: httpx.Response, name: str) -> RuntimeError:
    """Turn a service's error into one plain sentence. Links from the answer are never shown."""
    st = r.status_code
    code, msg = _said(r)
    words = f"{code} {msg} {r.text[:500] if not msg else ''}".lower()
    money = ("insufficient_balance", "balance", "credit", "quota_exceeded", "payment", "billing", "verify your card",
             "subscription", "upgrade your plan", "out of tokens")
    if "paid_plan_required" in words or "not available for free users" in words:
        what = "music" if "music" in words else "this"
        if name == "FLORA":
            return RuntimeError("FLORA says your plan doesn't include this. The API works on FLORA plans that include "
                                "API access." + _SWITCH)
        return RuntimeError(f"{name} {what} needs a paid {name} plan: the free plan doesn't include it."
                            + (" ElevenLabs voices still work on the free plan." if name == "ElevenLabs" and what == "music" else "")
                            + _SWITCH)
    if "missing_permissions" in words or "missing the permission" in words:
        m = re.search(r"missing the permissions? ([a-z_]+)", words)
        perm = m.group(1) if m else "needed"
        return RuntimeError(f"Your {name} API key is missing the “{perm}” permission. Turn it on for this key in the "
                            f"API key settings on the {name} website (or make a new key with it), then try again.")
    if "location is not supported" in words or "user location" in words:
        return RuntimeError(f"{name} does not offer its API in your country, so it can't be used from here." + _SWITCH)
    if st == 429 or "resource_exhausted" in words or "rate limit" in words or "too many requests" in words:
        wait = r.headers.get("Retry-After")
        if name == "OpenRouter":
            return RuntimeError("OpenRouter's limit for free models is reached for now (20 songs a minute, 50 a day on "
                                "an account that has not bought $10 of credit)"
                                + (f". Try again in {wait} s" if wait else ". Try again later, or tomorrow") + "." + _SWITCH)
        return RuntimeError(f"{name}'s free limit is reached for now" + (f". Try again in {wait} s" if wait else ". Try again later")
                            + "." + _SWITCH)
    if st == 402 or any(w in words for w in money):
        if name == "deAPI" and "card" in words:
            why = "deAPI gives its free $5 only after you verify a card in the Billing page of your deAPI account."
        else:
            why = f"{name} says your account has no credit left, or needs billing set up on its website."
        return RuntimeError(f"Your {name} account has no credit for this, so nothing was made. {why}" + _SWITCH)
    if st in (401, 403) or "api key not valid" in words or "invalid_api_key" in words or "invalid api key" in words \
            or "unauthorized" in words or "permission_denied" in words:
        return RuntimeError(f"{name} refused the API key. Check that it is copied whole in the Co-pilot (Generate), "
                            "or make a new key on its website." + _SWITCH)
    if st >= 500:
        return RuntimeError(f"{name} has a problem on its side right now (HTTP {st}). Try again in a few minutes." + _SWITCH)
    said = _short(msg)
    return RuntimeError(f"{name} did not accept the request (HTTP {st})" + (f": {said}." if said else ".")
                        + " Try a shorter text or other settings.")


def _check(job, what="Stopped. Nothing was added."):
    if job.cancelled:
        raise Cancelled(what)


# ---------------------------------------------------------------- deAPI
def _deapi_wait(job, client: httpx.Client, rid: str, lo: float, hi: float, label: str) -> str:
    t0 = time.time()
    while True:
        _check(job, "Stopped. deAPI may still finish it on their side, but nothing was added.")
        r = client.get(f"{DEAPI}/api/v2/jobs/{rid}")
        if r.status_code >= 400:
            raise _fail(r, "deAPI")
        d = (r.json() or {}).get("data") or {}
        st = d.get("status")
        if st == "done":
            if not d.get("result_url"):
                raise RuntimeError("deAPI finished but gave no file.")
            return d["result_url"]
        if st == "error":
            raise RuntimeError("deAPI could not make it: " + str(d.get("error_reason") or d.get("error_code") or "no reason given")
                               + (" (you can try again)" if d.get("retryable") else ""))
        p = float(d.get("progress") or 0) / 100
        el = int(time.time() - t0)
        job.update(lo + (hi - lo) * p, f"{label} on deAPI: {st or 'queued'} · {el} s")
        if el > TIMEOUT:
            raise RuntimeError("deAPI took more than 15 minutes, so Musi-Co stopped waiting.")
        time.sleep(3)


def _deapi_music(job, client, prompt, lyrics, duration, bpm, key, instrumental, language, model) -> bytes:
    model = model or PROVIDERS["deapi"]["music_models"][0]
    base = "Base" in model
    form = {"caption": prompt or "music", "model": model,
            "lyrics": "[Instrumental]" if instrumental or not lyrics.strip() else lyrics,
            "duration": str(int(max(30 if base else 10, min(300, duration)))),
            "inference_steps": "30" if base else "8", "guidance_scale": "7" if base else "1",
            "seed": "-1", "format": "mp3"}
    if bpm and 50 <= float(bpm) <= 200:
        form["bpm"] = str(int(bpm))
    if key:
        form["keyscale"] = key
    if language and not instrumental:
        form["vocal_language"] = language
    r = client.post(f"{DEAPI}/api/v2/audio/music", data=form)
    if r.status_code >= 400:
        raise _fail(r, "deAPI")
    rid = ((r.json() or {}).get("data") or {}).get("request_id")
    if not rid:
        raise RuntimeError("deAPI did not start the job: " + r.text[:200])
    url = _deapi_wait(job, client, rid, 0.08, 0.88, "Making the music")
    return _download(job, url)


def _deapi_voice(job, client, text, voice, model, language) -> bytes:
    lang = {"en": "en-us", "fr": "fr-fr", "es": "es", "it": "it", "pt": "pt-br", "ja": "ja", "zh": "zh", "hi": "hi"}.get(language or "en", "en-us")
    form = {"text": text, "model": model or "Kokoro", "lang": lang, "speed": "1", "format": "mp3",
            "sample_rate": "24000", "voice": voice or "af_sky"}
    r = client.post(f"{DEAPI}/api/v2/audio/speech", data=form)
    if r.status_code >= 400:
        raise _fail(r, "deAPI")
    rid = ((r.json() or {}).get("data") or {}).get("request_id")
    if not rid:
        raise RuntimeError("deAPI did not start the job: " + r.text[:200])
    return _download(job, _deapi_wait(job, client, rid, 0.08, 0.88, "Making the voice"))


def _download(job, url: str) -> bytes:
    job.update(0.9, "Downloading the audio")
    buf = io.BytesIO()
    with httpx.stream("GET", url, timeout=120, follow_redirects=True) as r:
        if r.status_code >= 400:
            raise RuntimeError(f"The finished file could not be downloaded (HTTP {r.status_code}).")
        for ch in r.iter_bytes(1 << 16):
            _check(job)
            buf.write(ch)
    return buf.getvalue()


# ---------------------------------------------------------------- ElevenLabs
def _eleven_music(job, key, prompt, lyrics, duration, instrumental, model) -> bytes:
    text = prompt or "music"
    if lyrics.strip() and not instrumental:
        text += "\nLyrics:\n" + lyrics.strip()
    job.update(0.1, "Making the music on ElevenLabs (the bar moves when it is done)")
    with httpx.Client(timeout=TIMEOUT) as c:
        r = c.post(f"{ELEVEN}/v1/music", params={"output_format": "mp3_44100_128"}, headers={"xi-api-key": key},
                   json={"prompt": text[:4000], "music_length_ms": int(max(3, min(600, duration)) * 1000),
                         "model_id": model or "music_v1", "force_instrumental": bool(instrumental)})
    if r.status_code >= 400:
        raise _fail(r, "ElevenLabs")
    return r.content


def _eleven_voice(job, key, text, voice, model) -> bytes:
    job.update(0.2, "Making the voice on ElevenLabs")
    vid = voice or PROVIDERS["elevenlabs"]["voices"][0]
    with httpx.Client(timeout=300) as c:
        r = c.post(f"{ELEVEN}/v1/text-to-speech/{vid}", params={"output_format": "mp3_44100_128"},
                   headers={"xi-api-key": key}, json={"text": text, "model_id": model or "eleven_multilingual_v2"})
    if r.status_code >= 400:
        raise _fail(r, "ElevenLabs")
    return r.content


# ---------------------------------------------------------------- Gemini speech
def _pcm_to_wav(pcm: bytes, rate: int = 24000) -> bytes:
    head = b"RIFF" + struct.pack("<I", 36 + len(pcm)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16)
    return head + b"data" + struct.pack("<I", len(pcm)) + pcm


def _gemini_voice(job, key, text, voice, model, style) -> bytes:
    model = model or PROVIDERS["gemini"]["voice_models"][0]
    voice = voice or "Kore"
    spoken = f"{style.strip()}: {text}" if style and style.strip() else text
    job.update(0.2, "Making the voice with Gemini")
    bodies = [  # the newer form first, then the older one some models still expect
        {"contents": [{"parts": [{"text": spoken}]}],
         "generationConfig": {"responseModalities": ["AUDIO"], "speechConfig": {"voiceConfig": {"voice": voice}}}},
        {"contents": [{"parts": [{"text": spoken}]}],
         "generationConfig": {"responseModalities": ["AUDIO"],
                              "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice}}}}},
    ]
    r = None
    with httpx.Client(timeout=300) as c:
        for body in bodies:
            _check(job)
            r = c.post(f"{GEMINI}/models/{model}:generateContent", headers={"x-goog-api-key": key}, json=body)
            if r.status_code != 400:
                break
    if r.status_code >= 400:
        raise _fail(r, "Gemini")
    try:
        part = r.json()["candidates"][0]["content"]["parts"][0]["inlineData"]
        data = base64.b64decode(part["data"])
    except Exception:
        raise RuntimeError("Gemini answered without audio: " + r.text[:200])
    if data[:4] == b"RIFF":
        return data
    rate = 24000
    mime = part.get("mimeType", "")
    if "rate=" in mime:
        try:
            rate = int(mime.split("rate=")[1].split(";")[0])
        except ValueError:
            pass
    return _pcm_to_wav(data, rate)


# ---------------------------------------------------------------- OpenRouter (Lyria 3)
def _music_text(prompt, lyrics, duration, bpm, key, instrumental, language) -> str:
    parts = [prompt.strip() or "An instrumental track"]
    extra = []
    if duration:
        extra.append(f"about {int(duration)} seconds long")
    if bpm:
        extra.append(f"{int(float(bpm))} BPM")
    if key:
        extra.append(f"in {key}")
    if extra:
        parts.append("The track is " + ", ".join(extra) + ".")
    if instrumental or not lyrics.strip():
        parts.append("Instrumental only, no vocals.")
    else:
        parts.append(f"Sung in {language or 'en'}. Lyrics:\n{lyrics.strip()}")
    return "\n".join(parts)


def _stream_error(err, name: str) -> RuntimeError:
    """An error that arrives inside the stream, read like an HTTP error so the words stay plain."""
    err = err if isinstance(err, dict) else {"message": str(err)}
    try:
        st = int(err.get("code"))
    except (TypeError, ValueError):
        st = 400
    return _fail(httpx.Response(st if 400 <= st < 600 else 400, json={"error": err}), name)


def _openrouter_music(job, key, prompt, lyrics, duration, bpm, keysig, instrumental, language, model) -> bytes:
    import json
    model = model or PROVIDERS["openrouter"]["music_models"][0]
    body = {"model": model, "modalities": ["audio", "text"], "stream": True,
            "messages": [{"role": "user", "content": _music_text(prompt, lyrics, duration, bpm, keysig, instrumental, language)}]}
    head = {"Authorization": f"Bearer {key}", "X-Title": "Musi-Co"}
    chunks, fmt, t0 = [], "", time.time()
    job.update(0.08, "Making the music on OpenRouter (Lyria 3)")
    with httpx.Client(timeout=httpx.Timeout(TIMEOUT, connect=30)) as c:
        with c.stream("POST", f"{OPENROUTER}/chat/completions", json=body, headers=head) as r:
            if r.status_code >= 400:
                r.read()
                raise _fail(r, "OpenRouter")
            for line in r.iter_lines():
                _check(job, "Stopped. Nothing was added.")
                if not line.startswith("data:"):
                    continue
                data = line[5:].strip()
                if data == "[DONE]":
                    break
                try:
                    d = json.loads(data)
                except ValueError:
                    continue
                if d.get("error"):
                    raise _stream_error(d["error"], "OpenRouter")
                for ch in d.get("choices") or []:
                    if ch.get("finish_reason") == "error":
                        raise _stream_error(ch.get("error") or {"message": "the model stopped with an error"}, "OpenRouter")
                    a = (ch.get("delta") or {}).get("audio") or {}
                    if a.get("data"):
                        chunks.append(base64.b64decode(a["data"]))
                        fmt = a.get("format") or fmt
                got = sum(map(len, chunks))
                job.update(min(0.85, 0.1 + got / 4e6), f"Making the music on OpenRouter · {int(time.time() - t0)} s"
                           + (f" · {got / 1e6:.1f} MB" if got else ""))
    audio = b"".join(chunks)
    if not audio:
        raise RuntimeError("OpenRouter answered without music. The free model may be busy: try again in a minute.")
    if fmt in ("pcm16", "pcm") and audio[:4] != b"RIFF":
        return _pcm_to_wav(audio, 24000)
    return audio


# ---------------------------------------------------------------- FLORA
_ELEVEN_VOICES = {"rachel": "21m00Tcm4TlvDq8ikWAM", "adam": "pNInz6obpgDQGcFmaJgB", "aria": "9BWtsMINqrJLrRacOk9x",
                  "callum": "N2lVS1w4EtoT3dr4eOWO", "charlie": "IKne3meq5aSn9XLyUdCD", "charlotte": "XB0fDUnXU5powFXDhCwa",
                  "chris": "iP95p4xoKVk53GoZ742B", "daniel": "onwK4e9ZLuTAKqWW03F9", "george": "JBFqnCBsd6RMkjVDRZzb",
                  "jessica": "cgSgspJ2msm6clMCkdW9", "liam": "TX3LPaxmHKxFdv7VOQHJ", "lily": "pFZP5JQG7iQjIQuC4Bku",
                  "matilda": "XrExE9yKIg1WjnnlVkGX", "sarah": "EXAVITQu4vr4xnSDxMaL", "thomas": "GBv7mTt0atIp3Br8iCZE"}
_GEMINI_VOICES = {"zephyr", "kore", "puck", "charon", "aoede", "fenrir", "leda", "orus", "achernar", "algenib",
                  "despina", "enceladus", "gacrux", "iapetus", "schedar", "sulafat", "umbriel"}
_BCP47 = {"en": "en-US", "ar": "ar-001", "fr": "fr-FR", "es": "es-ES", "ja": "ja-JP", "ko": "ko-KR", "zh": "cmn-CN",
          "it": "it-IT", "pt": "pt-BR", "hi": "hi-IN", "de": "de-DE"}


def _flora_ids(c: httpx.Client) -> tuple[str, str]:
    """The workspace that pays and a project called Musi-Co, found once and remembered on this computer."""
    saved = load_settings().get("flora_ids") or {}
    if saved.get("workspace_id") and saved.get("project_id"):
        return saved["workspace_id"], saved["project_id"]
    r = c.get(f"{FLORA}/workspaces")
    if r.status_code >= 400:
        raise _fail(r, "FLORA")
    ws = (r.json() or {}).get("workspaces") or []
    if not ws:
        raise RuntimeError("FLORA shows no workspace for this API key.")
    wid = ws[0]["workspace_id"]
    r = c.get(f"{FLORA}/projects", params={"workspace_id": wid})
    if r.status_code >= 400:
        raise _fail(r, "FLORA")
    pid = next((p["project_id"] for p in (r.json() or {}).get("projects") or [] if p.get("name") == "Musi-Co"), None)
    if not pid:
        r = c.post(f"{FLORA}/projects", json={"workspace_id": wid, "name": "Musi-Co"})
        if r.status_code >= 400:
            raise _fail(r, "FLORA")
        pid = r.json()["project_id"]
    update_settings(flora_ids={"workspace_id": wid, "project_id": pid})
    return wid, pid


def _flora(job, key, kind, prompt, lyrics, duration, bpm, keysig, instrumental, language, model, text, voice) -> tuple[bytes, float | None]:
    p = PROVIDERS["flora"]
    model = model or p[f"{kind}_models"][0]
    params: dict = {}
    if kind == "music":
        words = _music_text(prompt, lyrics, duration, bpm, keysig, instrumental, language)
        d = int(max(10, min(300, duration or 30)))
        if "stable-audio" in model:
            params = {"duration": d}
            if instrumental:
                params["negative_prompt"] = "vocals, singing"
        elif "music-v2-5" in model:
            params = {"duration": str(min((10, 15, 30, 60, 90, 120, 180, 240, 300), key=lambda x: abs(x - d))),
                      "instrumental": bool(instrumental)}
    else:
        words = text
        v = (voice or "").strip()
        if "gemini" in model:
            params = {"voice_name": v.capitalize() if v.lower() in _GEMINI_VOICES else "Zephyr",
                      "language_code": _BCP47.get(language or "en", "en-US")}
        else:
            params = {"voice_id": _ELEVEN_VOICES.get(v.lower(), v if len(v) >= 15 else _ELEVEN_VOICES["rachel"])}
    name = p["model_names"].get(model, model)
    with httpx.Client(timeout=120, headers={"Authorization": f"Bearer {key}"}) as c:
        wid, pid = _flora_ids(c)
        _check(job)
        r = c.post(f"{FLORA}/generate", json={"type": "audio", "prompt": words[:4000], "model": model, "params": params,
                                              "workspace_id": wid, "project_id": pid, "add_to_canvas": False})
        if r.status_code == 404 and load_settings().get("flora_ids"):
            update_settings(flora_ids=None)  # the project was deleted in FLORA: find or make it again next time
        if r.status_code >= 400:
            raise _fail(r, "FLORA")
        run = r.json() or {}
        cost = run.get("charged_cost")
        url = run.get("poll_url") or f"{FLORA}/runs/{run.get('run_id')}"
        t0 = time.time()
        while True:
            _check(job, "Stopped. FLORA may still finish it (and charge for it) on its side, but nothing was added.")
            el = int(time.time() - t0)
            job.update(0.08 + 0.8 * min(1.0, float(run.get("progress") or 0)),
                       f"Making it on FLORA with {name}" + (f" (about ${cost:.3f})" if isinstance(cost, (int, float)) else "")
                       + f" · {run.get('status') or 'queued'} · {el} s")
            if run.get("status") == "completed":
                break
            if run.get("status") == "failed":
                raise RuntimeError("FLORA could not make it: " + (_short(run.get("error_message") or "") or run.get("error_code") or "no reason given")
                                   + "." + _SWITCH)
            if el > TIMEOUT:
                raise RuntimeError("FLORA took more than 15 minutes, so Musi-Co stopped waiting.")
            time.sleep(4 if el < 60 else 10)
            r = c.get(url)
            if r.status_code >= 400:
                raise _fail(r, "FLORA")
            run = r.json() or {}
        if isinstance(run.get("charged_cost"), (int, float)):
            cost = run["charged_cost"]
        outs = [o for o in run.get("outputs") or [] if o.get("type") == "audioUrl" and o.get("url")]
        if not outs:
            raise RuntimeError("FLORA finished but gave no audio file.")
    return _download(job, outs[0]["url"]), cost


# ---------------------------------------------------------------- the job
def generate(job, store, provider: str, kind: str, prompt: str = "", lyrics: str = "", duration: float = 60,
             bpm: float | None = None, key: str = "", instrumental: bool = True, language: str = "en",
             start_beat: float = 0, voice: str = "", model: str = "", text: str = "", style: str = "") -> dict:
    job.allow_cancel()
    if provider not in PROVIDERS:
        raise RuntimeError(f"Unknown online service: {provider}")
    p = PROVIDERS[provider]
    if kind not in p["kinds"]:
        raise RuntimeError(f"{p['name']} does not make {kind} here.")
    api_key = key_for(provider)
    if kind == "voice" and not (text or "").strip():
        raise RuntimeError("Type the words to speak first.")
    job.update(0.03, f"Sending to {p['name']}")
    cost = None
    if provider == "deapi":
        with httpx.Client(timeout=120, headers={"Authorization": f"Bearer {api_key}", "Accept": "application/json"}) as c:
            data = (_deapi_music(job, c, prompt, lyrics, duration, bpm, key, instrumental, language, model)
                    if kind == "music" else _deapi_voice(job, c, text, voice, model, language))
    elif provider == "openrouter":
        data = _openrouter_music(job, api_key, prompt, lyrics, duration, bpm, key, instrumental, language, model)
    elif provider == "flora":
        data, cost = _flora(job, api_key, kind, prompt, lyrics, duration, bpm, key, instrumental, language, model, text, voice)
    elif provider == "elevenlabs":
        data = (_eleven_music(job, api_key, prompt, lyrics, duration, instrumental, model)
                if kind == "music" else _eleven_voice(job, api_key, text, voice, model))
    else:
        data = _gemini_voice(job, api_key, text, voice, model, style)
    _check(job)
    out = _add_to_project(job, store, data, (prompt if kind == "music" else text), provider, kind, start_beat)
    if provider == "flora" and isinstance(cost, (int, float)):
        out["cost_usd"] = round(cost, 4)
    return out


def _add_to_project(job, store, data: bytes, title: str, provider: str, kind: str, start_beat: float) -> dict:
    """Save as WAV in the project's media folder and put it on the playlist, like a local generation."""
    from .project import add_audio
    from .vst import SR, read_audio, write_wav
    if len(data) < 200:
        raise RuntimeError("The service sent back an empty file.")
    job.update(0.95, "Adding it to the project")
    media = store.folder / "media"
    media.mkdir(parents=True, exist_ok=True)
    stamp = int(time.time())
    raw = media / f".{provider}_{stamp}.{'wav' if data[:4] == b'RIFF' else 'mp3'}"
    fname = f"{'gen' if kind == 'music' else 'voice'}_{provider}_{stamp}.wav"
    dest = media / fname
    try:
        raw.write_bytes(data)
        y = read_audio(str(raw))
        write_wav(dest, y)
    except BaseException:
        dest.unlink(missing_ok=True)
        raise
    finally:
        raw.unlink(missing_ok=True)
    secs = y.shape[1] / SR
    label = ("AI " if kind == "music" else "Voice ") + (title[:20] or PROVIDERS[provider]["name"])
    ch = store.edit(lambda d: add_audio(d, "media:" + fname, label, start_beat, secs))
    return {"channel": ch["id"], "file": fname, "provider": provider}
