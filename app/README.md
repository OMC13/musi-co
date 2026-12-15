# Musi-Co

Free, open-source music studio for Windows with an FL Studio-style workflow: browser, channel rack, playlist, piano roll and mixer; built-in instruments, effects and sample packs; VST3 plugins; ASIO; a built-in MCP server for AI agents; and local AI music generation, mixing and mastering.

Made by Omar Cherif in Tunisia. Musi-Co is an independent project. FL Studio is a trademark of Image-Line; Musi-Co follows a similar workflow and shortcuts but is not affiliated with it.

## Install

1. Download `Musi-Co-Setup-<version>.exe` from [Releases](https://github.com/OMC13/musi-co/releases) and run it (no admin rights; installs to `%LOCALAPPDATA%\Programs\Musi-Co`).
2. The first time you open Musi-Co, a small window downloads Python 3.12 (about 40 MB). Then Musi-Co offers to install its audio components (sample packs, VST3, recording, export, AI, MCP) from inside the app.
3. Updates: Musi-Co checks the GitHub releases once a day and installs new versions from Settings › Updates.

If nothing opens, run `Musi-Co (debug).cmd` in the install folder to see the error.

## What's inside

- **Channel rack (F6)**: FL-style rows with mute, pan, volume, mixer track, step buttons and a select light. Drag on empty space to select several channels; Del deletes them; each row has its own delete button. Right-click empty steps for fill, shift, reverse and randomize.
- **Patterns**: the pattern box in the top bar and the Patterns window (Shift+F4) with previews, colors, clone and drag-to-playlist.
- **Piano roll (F7)**, **Playlist (F5)**, **Mixer (F9)** with 10 FL-style effect slots per track, each with its own mix knob.
- **Right-click everywhere**: channels, steps, clips, notes (chords, legato, transpose), tracks, mixer strips, effect slots, browser items, knobs and window titles. Right-drag erases clips and notes.
- **Windows** move from anywhere on their title bar and snap to each other and to the edges (Alt+drag moves freely; right-click a title to snap to half the screen).
- **Plugin library (F8)**: every instrument and effect as a visual tile; click, right-click for presets, or drag.
- **Browser (Alt+F8)**: folder icons with their own color and symbol; change them in the icon library.
- **Themes**: Musi-Co, Studio Slate, Midnight, Tunis, Neon, Sand (light) and Graphite, plus any accent color.

## Built-in instruments

Musi 3xOsc, 808, Keys, Supersaw, Pluck (guitar, oud, harp), Organ and Sampler, plus:

- **Musi Winds**: flute, clarinet, oboe, sax, ney, shakuhachi, recorder, pan flute
- **Musi Brass**: trumpet, muted trumpet, trombone, French horn, tuba, sections and stabs
- **Musi Strings**: violin, viola, cello, contrabass, ensembles, tremolo, Arabic violin
- **Musi Mallets**: marimba, xylophone, vibraphone, glockenspiel, kalimba, steel drum, bells, handpan
- **Musi Percussion**: darbuka, Tunisian darbouka, bendir, riq, tabla, taiko, timpani, conga, bongo
- **Musi Mezwed**: Tunisian mezwed (with drone and ornaments), zokra and gasba
- **Musi Citra**: layers up to four instruments in one channel

Each family has its own look and a live visual.

## Sample packs

Trap, Boom Bap, House, Arabic Perc, FX, Drill, Rock, Metal, Orchestra, Jazz, Lo-fi and **Tunisia** (darbouka, bendir, tar, tbal, chkachek, mezwed, zokra, gasba, Fazzani and Stambeli loops). Add your own sample folders in the browser.

## Audio

Settings › Audio: output device, sample rate and latency; ASIO output (ASIO4ALL, FL Studio ASIO or your interface's driver) with a buffer size; recording input by driver type with a level test.

## VST3

Settings › Plugins installs open-source plugins in one click (Surge XT, Vaporizer2, Dexed, OB-Xf, Odin 2, Cardinal, sfizz, Ninjas 2, Dragonfly Reverb, ChowMatrix, BYOD, Wolf Shaper, LSP, Airwindows, CHOW Tape) and links to free plugins on their official sites (Vital, Spitfire LABS, Decent Sampler, TAL-NoiseMaker, Tyrell N6, OTT, Supermassive, TDR Nova, Kilohearts Essentials, Youlean, Melda Free Bundle, Ample Guitar). Any other VST3 is found after Rescan.

## AI and MCP

Co-pilot (F11): Generate (ACE-Step 1.5, local), Mix assistant, Master (-14 LUFS or match a reference). The **MCP** button shows the config for Claude Desktop, Claude Code, Cursor and other MCP clients.

## Build

`./build.sh` (needs Python 3 and NSIS) makes `dist/Musi-Co-Setup-<version>.exe`. Pushing a tag such as `v0.3.1` builds and publishes a release with GitHub Actions.

## Support

[Ba9chich](https://ba9chich.com/en/omarcherifx33) · [Instagram](https://www.instagram.com/omar_chereef/) · [TikTok](https://www.tiktok.com/@omar_chereef) · ⭐ this repository.

## License

GPL-3.0-or-later. Third-party plugins and models keep their own licenses. Data: `%LOCALAPPDATA%\Musi-Co`.
