<p align="center"><img src="docs/icon.png" width="120" alt="Musi-Co logo"></p>
<h1 align="center">Musi-Co</h1>
<p align="center"><b>A free, open-source music studio for Windows, with an FL Studio-style workflow.</b><br>
Channel rack · playlist · piano roll · mixer · drum pad · 14 built-in instruments · 12 sample packs · 31 beat templates · mic recording · VST3 · ASIO · AI mixing &amp; mastering · built-in MCP for AI agents.</p>

<p align="center">
  <a href="https://github.com/OMC13/musi-co/releases/latest"><img src="https://img.shields.io/github/v/release/OMC13/musi-co?label=download&color=FF5A3C" alt="Latest release"></a>
  <a href="https://github.com/OMC13/musi-co/releases"><img src="https://img.shields.io/github/downloads/OMC13/musi-co/total?color=E8B04B" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-2FD3B5" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/license-GPL--3.0-green" alt="GPL-3.0 license">
  <img src="https://img.shields.io/badge/MCP-built--in-8C9BFF" alt="Built-in MCP server">
  <a href="https://ba9chich.com/en/omarcherifx33"><img src="https://img.shields.io/badge/support-Ba9chich-e8557a" alt="Support on Ba9chich"></a>
</p>

## ⬇️ Download

<table align="center">
  <tr><th>Version</th><th>Download</th><th>Requirements</th></tr>
  <tr>
    <td><b>⭐ Installer (recommended)</b><br><sub>No admin rights, Start menu and desktop icons, updates itself</sub></td>
    <td align="center"><a href="https://github.com/OMC13/musi-co/releases/latest/download/Musi-Co-Setup-x64.exe"><img src="https://img.shields.io/badge/Download-Setup%20.exe-FF5A3C?style=for-the-badge&logo=windows&logoColor=white" alt="Download the installer"></a></td>
    <td>Windows 10 / 11 (64-bit)<br><sub>Internet on first start (about 40 MB)</sub></td>
  </tr>
  <tr>
    <td><b>Source code</b><br><sub>For developers only</sub></td>
    <td align="center"><a href="https://github.com/OMC13/musi-co/archive/refs/heads/main.zip"><img src="https://img.shields.io/badge/Download-Source%20.zip-555E6B?style=flat-square&logo=github&logoColor=white" alt="Download the source code"></a></td>
    <td>Python 3.12 + <a href="https://docs.astral.sh/uv/">uv</a></td>
  </tr>
</table>

<p align="center"><sub>Not sure? Take the <b>orange button</b>, open the file and follow the steps.<br>
Windows may say <i>“Windows protected your PC”</i> the first time, because Musi-Co isn't signed with a paid certificate: click <b>More info → Run anyway</b>.<br>
The first start downloads Python once; Musi-Co then offers to add its audio components (sample packs, VST3, recording, export, AI) from inside the app.</sub></p>

<p align="center"><img src="docs/hero.png" width="100%" alt="Musi-Co with the playlist, channel rack and mixer"></p>

<p align="center">Created by <b>Omar Chereef</b>, a designer and motion designer from Tunisia who builds tools with AI.</p>

---

## ✨ What's inside

### 🎛️ The workflow you know
**Channel rack (F6)**, **playlist (F5)**, **piano roll (F7)** and **mixer (F9)**, with PAT / SONG mode, patterns, the typing keyboard and the same shortcuts as FL Studio. Windows move from anywhere on their title bar, resize from **every edge and corner**, stick to each other, and **snap like Windows 11**: drop one on a side to fill half the screen, on a corner for a quarter, or on the top to maximize.

<p align="center">
  <img src="docs/rack.png" width="49%" alt="Channel rack with multi-selection and the channel menu">
  <img src="docs/piano.png" width="49%" alt="Piano roll">
</p>

### 🎻 Real instruments (recorded, free)
**32 sampled instruments** recorded from real players: solo violin, violin/viola/cello sections, contrabass, harps, flute, clarinet, oboe, bassoon, **tenor and soprano saxophone**, harmonica, trumpet, horn, trombone, tuba, **clean, jazz and distorted electric guitar**, Steinway grand and upright piano, vibraphone, marimba, dan tranh, **darbuka, bendir (frame drum)**, congas and orchestral percussion. Each downloads once (a few MB) the first time you play it, then works offline. Open them from the F8 picker or **Tools › Sound library**.

The **Sound library** also searches **Freesound** (free API key) for thousands of CC0 recordings, such as mezwed, zokra, gasba and oud, and drops them into a sampler with one click.

<p align="center"><img src="docs/soundlib.png" width="80%" alt="Sound library with real instruments"></p>

### 🥁 Drum pad (F3) and loop recording
A 4×4 grid of square pads that keep their shape at any window size. Each pad plays any channel or a sample you drop on it, with its own note, color, velocity and **keyboard key** (1–4, Q–R, A–F, Z–V by default). Load a whole kit from a pack in one click.

**Loop record** (drum pad and piano roll): arm it, and the first pad or note you hit starts a fresh pattern; recording stops by itself when the loop (1, 2, 4 or 8 bars) ends, and the take is saved as its own pattern. Pressing **Record** asks what you want to record, like FL Studio: audio, notes, drums, or notes into the current pattern.

<p align="center">
  <img src="docs/drumpad.png" width="49%" alt="Drum pad with pad settings">
  <img src="docs/templates.png" width="49%" alt="Pattern templates">
</p>

### 🧩 Four beats ready, 31 templates
Every new song starts with four drum patterns (Basic, Trap, Boom Bap, House). **Patterns › From a template** adds ready-made beats in many styles: Trap, Drill, Boom Bap, Lo-fi, House, Techno, Disco, UK Garage, Rock, Funk, Pop, Metal, Jazz, Reggaeton, Afrobeat, Dancehall, Drum & Bass, Dubstep, **Tunisian (Fazzani, Stambeli, Mezoued)** and **Arabic (Maqsum, Baladi, Saidi, Malfuf)**. Musi-Co picks the right sounds from the packs.

### 🎙️ Record your voice
The **Record audio** window walks you through it: choose the microphone, check the level, hear yourself (monitoring), pick the mixer track and press Record. The take lands in the playlist at the playhead. A 3-second **mic check** records and plays you back.

<p align="center">
  <img src="docs/recorder.png" width="49%" alt="Record audio window">
  <img src="docs/audio.png" width="49%" alt="Audio settings with output and input meters">
</p>

### 🎤 Voice Live (beatbox and hum into instruments, live)
Press the **microphone button next to the Drum pad** (or **Shift + F3**). As you make a sound, Musi-Co plays it: there is no recording step and no waiting.

- **One Play page**: trigger pads on the left, a pitch wheel in the middle and your voice (input level, stickiness and live rings) on the right, with octave, key, scale, chords and a keyboard along the bottom. Beatbox and hum at the same time; tabs **Triggers**, **Key**, **Chords** and **Assign** hold the details.
- **Triggers**: each kick, snare, hat and open hat from your mouth fires a drum sound the moment you make it, louder hits play louder. Add up to 8 sounds (bass, clap, rim, tom, crash or your own, renamed as you like) and pick which channel each plays. Kick, snare and hat work straight away; press **Train** and make a sound 10 times so it learns *your* sounds; add more takes any time. Samples play straight from the audio thread, so there is no extra delay. A hummed bass is no longer taken for a kick: with Pitch on it plays the melody, or train a **Bass** pad to play it as a drum. Response: Fast (6 ms), Balanced (12 ms) or Precise (20 ms); a clear kick or snare plays as soon as it is sure, before that time is up. Two sounds made at once (like a kick and a hat) play both pads.
- **Pitch**: hum, sing or whistle and the chosen instrument follows your pitch: a new note starts about 35 ms after you sing it, and quick runs (16th notes at 160 to 180 BPM) come through note by note. It holds a note through vibrato, plays a repeated note again ("da-da") and changes only when you clearly move. Lock it to a **key and scale** (Auto detects the key from what you sing; major, minor, Hijaz, Dorian, pentatonic, blues), click notes on the wheel or keyboard to turn them on or off, or let it keep **only the notes you sang**. Move it up or down an octave.
- **Record into pattern** plays the pattern and writes what you perform: beats on the step grid, notes in the piano roll, snapped to 1/16 or 1/8 or kept as you played them.
- Use headphones so the instruments don't get back into the microphone. Runs on your computer in the audio engine, with nothing to download.

### 🔁 Looper (five-track loop station)
Press the **loop button next to Voice Live** (or **Shift + F2**). It works like a hardware loop station, on your computer:

- **Five synced tracks**: REC, overdub and PLAY on one pad per track, STOP, CLEAR, a fader each, and undo/redo (a cleared track comes back with UNDO). The first loop sets the tempo and the rest lock to it.
- **BOUNCE**: mix any tracks into one track, as you hear them, and empty the others to record more.
- **INPUT FX and TRACK FX**: four bank buttons of four effects, from about 60 effects (filters, wahs, slicer, beat roll, scatter, beat shift, delays, reverse delay, reverbs, octaves, pitch bend, hard tune, vocoder, granular, freeze, tape stop, vinyl and more), on a toggle or held. Every effect's settings can be changed (EDIT or right-click).
- **Rhythm** with 15 patterns, Arabic rhythms included, and a count-in. **Tap tempo**, **99 memories**, reverse, one shot, half or double speed, fades.
- Put every button on your own key or MIDI pad or pedal (**KEYS & MIDI**), and send your loops to the playlist when you're done.

### 💾 Save the way you expect
Changes are kept in a working copy until you press **Ctrl + S**. Closing Musi-Co with unsaved changes asks **Save / Don't save / Cancel**, and after a crash Musi-Co offers to recover your work. Turn on **auto-save** (every 1, 2, 5 or 10 minutes) in Settings.

### 🖱️ Right-click everywhere
Channels, steps (fill every 2 / 4 / 8, shift, reverse, randomize), clips (make unique, split, duplicate), notes (chords, legato, transpose, velocity), tracks, mixer strips, effect slots, browser items, knobs and window titles. Right-drag erases clips and notes. Drag on empty space in the channel rack to **select several channels** and delete them at once.

### 🎻 14 built-in instruments, each with its own look
| Family | Instruments |
| --- | --- |
| Synths | Musi 3xOsc, Musi 808, Musi Supersaw |
| Keys | Musi Keys (FM electric piano, bells), Musi Organ |
| Plucked | Musi Pluck (guitar, oud, harp) |
| Orchestra | **Musi Winds** (flute, clarinet, oboe, sax, ney), **Musi Brass** (trumpet, trombone, horn, sections), **Musi Strings** (violin, viola, cello, ensembles, Arabic violin) |
| Percussion | **Musi Mallets** (marimba, vibraphone, kalimba, steel drum, bells), **Musi Percussion** (darbuka, Tunisian darbouka, bendir, riq, tabla, taiko, timpani) |
| 🇹🇳 Tunisian | **Musi Mezwed** (mezwed with drone and ornaments, zokra, gasba) |
| Layers | **Musi Citra**: up to four instruments in one channel |
| Samples | Sampler |

Every instrument has presets, a live visual and a playable keyboard.

<p align="center">
  <img src="docs/mezwed.png" width="49%" alt="Musi Mezwed, the Tunisian reed instrument">
  <img src="docs/strings.png" width="49%" alt="Musi Strings with its vibrating-string visual">
</p>
<p align="center">
  <img src="docs/citra.png" width="49%" alt="Musi Citra layering four instruments">
  <img src="docs/library.png" width="49%" alt="The plugin picker (F8)">
</p>

### 🧰 Plugin picker (F8)
Like FL Studio: a full-screen library of every generator and effect, grouped by category, with search. **Click to preview** the sound in a window with a keyboard and its presets; add it by dragging onto the channel rack or a mixer slot, or with right-click. Presets in the browser preview the same way.

### 🥁 12 sample packs
| Pack | What's in it |
| --- | --- |
| 🇹🇳 **Musi Tunisia** | darbouka doum / tek / sak, bendir, tar, tbal, chkachek, mezwed, zokra, gasba, Fazzani and Stambeli loops |
| Musi Trap · Drill | kicks, 808s (with slides), snares, hats, rolls |
| Musi Boom Bap · Lo-fi | dusty drums, vinyl crackle, tape hiss, lo-fi keys |
| Musi House | four-on-the-floor kit |
| Musi Rock · Metal | drums, toms, power chords, palm mutes, chugs, beat loops |
| Musi Orchestra | timpani, orchestra hit, string swells, pizzicato, harp, snare roll |
| Musi Jazz | brushes, ride, upright bass, Rhodes chords, vibes |
| Musi Arabic Perc · FX | darbuka, bendir, riq, risers, impacts |

Add your own sample folders in the browser. Every browser folder has its own **folder icon, color and symbol**, which you can change in the icon library.

### 🎚️ Mixer
Insert tracks with pan, volume, mute, solo, routing and recording, and **10 FL-style effect slots** per track, each with its own mix knob. Built-in effects: EQ, compressor, reverb, delay, chorus, drive, filter, limiter, sidechain ducker and stereo width.

<p align="center"><img src="docs/mixer.png" width="100%" alt="Mixer with effect slots"></p>

### 🔌 VST3 and audio
- **Plugins open inside Musi-Co**: a VST's own interface shows in its channel window, like in FL Studio (or floats above Musi-Co with **Float**). The piano roll, the playlist and the keyboard play it live through its mixer track, and what you change in its window is kept as you go.
- **One-click open-source plugins**: Surge XT, Vaporizer2, Dexed, OB-Xf, Odin 2, Cardinal, sfizz, Ninjas 2, Dragonfly Reverb, ChowMatrix, BYOD, Wolf Shaper, LSP, Airwindows, CHOW Tape.
- **Free plugins** from their official sites: Vital, Spitfire LABS, Decent Sampler, TAL-NoiseMaker, Tyrell N6, OTT, Supermassive, TDR Nova, Kilohearts Essentials, Youlean, Melda Free Bundle, Ample Guitar. Any other VST3 is found after **Rescan**.
- **Audio settings**: output device, volume, level meter and a left/right speaker test; microphone with gain, live level meter, monitoring and mic check; sample rate and latency; **ASIO** output (ASIO4ALL, FL Studio ASIO or your interface's driver) with a buffer size; and a list of every audio device by driver (MME, DirectSound, WASAPI, ASIO).

### 🤖 AI and MCP
- **Co-pilot (F11)**: generate music locally with ACE-Step 1.5, a mix assistant that renders every track and suggests fixes, and mastering to −14 LUFS or to match a reference song.
- **Local generation that tells you what it does**: the AI models (about 10 GB) download once with their size, speed and time left; a check of your computer shows the GPU, its memory and system memory, with a **Repair engine** button when PyTorch can't use your NVIDIA card. The bar follows the engine's real steps, and a stuck, failed or closed engine is said in plain words with its log.
- **Stop and Free memory**: every generation has a **Stop** button that ends it and cleans what it left. Generations run one at a time, so two never fight for memory. **Free memory** releases what Musi-Co holds (and, if you tick it, the AI engine with its models) and lists the programs using the most memory, without closing any of them. On a small GPU or when memory is short, the engine moves the models to the GPU one at a time and decodes the audio in smaller pieces (Memory use: Automatic, Low memory or Normal).
- **Online generators**: make music or a voice on [OpenRouter](https://openrouter.ai) (Google's Lyria 3 Pro on a free model, no card needed: 20 songs a minute and 50 a day on a free account), [deAPI](https://deapi.ai) (ACE-Step 1.5 XL in the cloud; its free $5 needs a verified card), [ElevenLabs](https://elevenlabs.io) (voice on the free plan, music on a paid plan), [Google Gemini](https://ai.google.dev) (voice, free tier) or [FLORA](https://flora.ai) (Lyria 3.5, Stable Audio 3, ElevenLabs Music and voices, paid per use). Use your own key. Your computer does no work; the result lands on a new playlist track. Keys stay on your computer and go only to that service, and its errors are told in plain words with what to do next.
- **Models**: Settings › Models shows the space they use, opens their folders, checks every file against Hugging Face, repairs only broken files and deletes a model. A download that stops goes on by itself where it stopped, and Stop keeps what arrived. Download more models from Hugging Face there too.
- **Built-in MCP server**: Claude, Cursor and other AI agents can read your song, add channels, write beats and notes, arrange, mix, master, export and generate while Musi-Co is open. The **MCP** button shows the config to paste.

<p align="center">
  <img src="docs/mcp.png" width="49%" alt="MCP window">
  <img src="docs/themes.png" width="49%" alt="Themes and accent colors">
</p>

### 🎨 Themes
Musi-Co, Studio Slate, Midnight, **Tunis**, Neon, Sand (light) and Graphite, plus any accent color.

<p align="center">
  <img src="docs/tunis-theme.png" width="49%" alt="Tunis theme">
  <img src="docs/light.png" width="49%" alt="Sand light theme">
</p>

### 🔄 Always up to date
Musi-Co checks this repository's releases once a day. Settings › Updates downloads and installs a new version in one click. Your songs and settings stay.

---

## ⌨️ Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Play / stop | Space |
| Pattern / song mode | L |
| Playlist · channel rack · piano roll · drum pad · mixer | F5 · F6 · F7 · F3 · F9 |
| Plugin picker · browser · patterns | F8 · Alt + F8 · Shift + F4 |
| Settings · AI co-pilot · shortcuts | F10 · F11 · F1 |
| New pattern · rename pattern | F4 · F2 |
| Typing keyboard on / off | Ctrl + T |
| Delete selected channels · select all channels | Del · Ctrl + A (in the channel rack) |
| Move the selected channel | Alt + ↑ / Alt + ↓ |
| Duplicate the selected clip | Ctrl + B |
| Undo · redo · save · export | Ctrl + Z · Ctrl + Y · Ctrl + S · Ctrl + R |
| Move a window without snapping | Alt + drag |

---

## 💜 Support Musi-Co
Musi-Co is free and open source, and I build it in my spare time. If it helps your music, you can support its development with a small tip on **[Ba9chich](https://ba9chich.com/en/omarcherifx33)**. Every bit helps me keep improving it and building more free tools.

You can also ⭐ **star this repository**, report bugs, suggest ideas in [Issues](https://github.com/OMC13/musi-co/issues), follow on [Instagram](https://www.instagram.com/omar_chereef/) and [TikTok](https://www.tiktok.com/@omar_chereef), and share Musi-Co with a friend.

---

## 🛠️ Build from source
Requirements: Python 3 and [NSIS](https://nsis.sourceforge.io/) (`makensis`).

```bash
./build.sh         # → dist/Musi-Co-Setup-x.y.z.exe
```

Run without installing (Windows):

```bat
cd app
uv sync --extra full
uv run musico
```

**Releasing:** raise `version` in `app/pyproject.toml` (and `app/musico/__init__.py`), write the changes in `RELEASE_NOTES.md` and push to `main`. The GitHub Action builds the installer, creates the tag and publishes the release. Every installed copy of Musi-Co then gets an update notification.

```
app/musico/          Python engine: FastAPI server, project store, MCP server, VST3 hosting (pedalboard),
                     sample packs, ASIO bridge, AI mixing/mastering, updater
app/musico/web/      the interface: channel rack, playlist, piano roll, mixer, instruments (Web Audio), themes
installer/           NSIS installer and the Musi-Co.exe launcher
```

## Credits
Real instrument samples (CC0, public domain): [VSCO 2 Community Edition](https://github.com/sgossner/VSCO-2-CE) and [VCSL](https://github.com/sgossner/VCSL) by Versilian Studios, and [FreePats](https://freepats.zenvoid.org/) FSBS electric guitars. Freesound sounds keep their own licenses; Musi-Co writes the credits to `sounds/freesound/CREDITS.txt`.

VST3 hosting: [pedalboard](https://github.com/spotify/pedalboard) (GPL-3.0). Mastering: [matchering](https://github.com/sergree/matchering). Loudness: [pyloudnorm](https://github.com/csteinmetz1/pyloudnorm). Audio I/O: [python-sounddevice](https://github.com/spatialaudio/python-sounddevice) / PortAudio. Music generation: [ACE-Step 1.5](https://github.com/ace-step/ACE-Step). Window: [pywebview](https://github.com/r0x0r/pywebview). Environments: [uv](https://github.com/astral-sh/uv).

FL Studio is a trademark of Image-Line. Musi-Co follows a similar workflow and shortcuts but is not affiliated with Image-Line.

## License
[GPL-3.0-or-later](LICENSE) © Omar Chereef. Third-party plugins and models keep their own licenses.
