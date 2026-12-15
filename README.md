# Musi-Co 0.2

Free, open-source music studio for Windows with an FL Studio-style workflow: browser, channel rack, playlist, piano roll and mixer; built-in instruments and effects; VST3 plugins; a built-in MCP server for AI agents; and local AI music generation (ACE-Step 1.5).

Musi-Co is an independent project. FL Studio is a trademark of Image-Line; Musi-Co follows a similar workflow and shortcuts but is not affiliated with it.

## Install

1. Run `Musi-Co-Setup-0.2.2.exe` (no admin rights; installs to `%LOCALAPPDATA%\Programs\Musi-Co`).
2. The first time you open Musi-Co, a small window downloads Python 3.12 (about 40 MB). Then Musi-Co opens and offers to install its audio components (sample packs, VST3, recording, export, AI, MCP) from inside the app.
3. Open **Musi-Co** from the Start menu or the desktop.

Installing over 0.1 is fine. Songs made in 0.1 use the old format and are not shown.
If nothing opens, run `Musi-Co (debug).cmd` in the install folder to see the error.

## How it works

- **Channel rack (F6)**: each channel is an instrument. Click steps to program beats; right-click removes; drag paints.
- **Patterns**: the rack and piano roll edit the current pattern (top bar). F4 makes a new pattern.
- **Piano roll (F7)**: draw notes, drag to move or stretch, right-click to delete, velocity lane at the bottom, Ctrl+drag box-select, Ctrl+C / Ctrl+V, arrows transpose.
- **Playlist (F5)**: paint patterns and audio clips onto tracks to build the song. Switch PAT / SONG with L.
- **Mixer (F9)**: each channel feeds a mixer track; add up to 8+ effects per track, route tracks, solo, mute, arm for mic recording.
- **Typing keyboard (Ctrl+T)**: Z–M and Q–P play two octaves on the selected channel; USB MIDI keyboards work too. With Record armed in PAT mode, what you play is recorded into the pattern.

## Built-in sounds

Instruments: Musi 3xOsc, Musi 808, Musi Keys (FM), Musi Supersaw, Musi Pluck (guitar, oud, harp…), Musi Organ and the Sampler, each with presets, knobs, an oscilloscope/spectrum and a playable keyboard.
Effects: EQ (with curve), Compressor, Reverb, Delay, Chorus, Drive, Filter, Limiter, sidechain Ducker, Stereo.
Packs: Musi Trap, Boom Bap, House, Arabic Perc (darbuka, bendir, riq) and FX. Add your own sample folders in the browser.

## VST3

Settings › Plugins installs free plugins (Surge XT, Dexed, OB-Xf, Odin 2, Airwindows, CHOW Tape) from their official releases; any other VST3 is found after Rescan.
A VST3 window in Musi-Co shows the plugin's parameters as knobs; **Show plugin window** opens its own interface. VST3 instruments and effects are rendered by the engine a moment after each change; playing them live from the keyboard goes through the engine's own audio output.

## AI

Co-pilot (F11): Generate (ACE-Step 1.5, local), Mix assistant (renders every mixer track and suggests fixes), Master (-14 LUFS or match a reference song). Settings › AI models downloads models from Hugging Face.

## MCP

Settings › MCP & agents shows the config for Claude Desktop and other MCP clients. Agents can add channels, write steps and notes, arrange the playlist, add effects, analyze, export and generate while Musi-Co is open.

## Data

Songs, packs, plugins installed by Musi-Co, models and logs: `%LOCALAPPDATA%\Musi-Co`.

## License

GPL-3.0-or-later. Third-party plugins and models keep their own licenses.
