## Musi-Co 0.6.2

### New
- **.musico song files**: File > *Save as .musico file…* (**Ctrl+Shift+S**) saves the whole song in one file, with its recordings, your own samples and plugin settings, so it opens the same on another computer. After that, **Ctrl+S** updates the file too. Open one with File > *Open song file (.musico)…* (**Ctrl+Shift+O**), from the Songs window, or by double-clicking it in Windows. Song files have their own icon.
- **Voice Live, two sounds at once**: make a kick and a hat (or a kick and a snare) together and both pads play. Turn it off with *Two sounds at once*. It needs both sounds trained.
- **Voice Live delay meter**: the top bar shows the estimated delay from your mic to your ears. Click it for what lowers it.

### Changed
- **Beatbox is much less sensitive**: it learns the noise of your room, ignores breaths, coughs and sounds that match none of your trained sounds, and once trained it ignores sounds much softer than your takes. The default sensitivity is lower.
- **Training takes 12 takes** per sound, and you can add 12 more at a time (up to 40). Each pad shows how many takes it has, and Voice Live tells you how well it can tell your sounds apart and which two it mixes up most. Training from 0.6.1 is not kept: train your sounds again.
- **Better sound recognition**: kick, snare, hat and open hat are told apart by a finer picture of each sound.
- **Response**: *Accurate* listens 12 ms into each sound, *Fast* listens 6 ms for less delay.
- **Melody holds one note**: the pitch no longer jumps between notes while you hold one. The new *Note steadiness* slider sets how firmly it holds a note (higher holds better, lower follows fast runs). Octave jumps from the pitch reader are ignored, and quiet room noise no longer plays notes.

### About the delay
Most of the delay between your voice and what you hear comes from the sound card and its driver, not from Musi-Co. Wired headphones, an audio interface with its own driver, 48 kHz, Windows sound enhancements turned off and the lowest latency in Settings > Audio help most. VST instruments add some delay of their own; Musi-Co's built-in instruments are the fastest.

## Musi-Co 0.6.1

### New
- **Musi Autotune**: pitch correction to a key and scale (major, minor, harmonic minor, Hijaz, pentatonic, blues, Dorian or all notes). Set the retune speed from natural to hard robot tune, and Humanize to keep held notes alive. Works live while you record.
- **Eight more effects**: Musi Pitch (shift up or down), De-esser, Gate, Multiband (three-band compressor for mastering), Phaser, Flanger, Tremolo (tempo-synced) and Lo-fi (bit crusher).
- **Mix and master chains**: one click adds a ready-made chain to a mixer track: Vocal clean, Vocal autotune, Drums punch, Bass tight, Master loud and clear, Master gentle. The effect menu is now grouped (Vocal, Dynamics, Tone, Space, Movement, Color).
- **Voice Live takes any sound**: each pad and the melody Sound list can load a sound from your computer or a new instrument, and you can drop a sound from the Browser or a file onto a pad or the Sound field.
- **Real sampling**: a sound loaded into a sampler now plays across the keyboard from its root note, like a real sampler. **Find root note** sets the root by listening to the sound. New: decay and sustain, filter, velocity, and a loop that holds the sound while you keep the key down. Turn off **Play across keys** for drums.
- **Musi 3xOsc**: new pulse, organ, bell and noise shapes, a sub oscillator, FM from oscillator 2 to oscillator 1, a waveform view, and new presets (Pulse Lead, FM Bell, FM Bass, Organ, Reese Bass, Noise Riser).

### Fixed
- Submenus open beside their menu again (for example the channel instrument menu: Real instruments, Brass, Strings…). Before, they were cut off inside the menu.
- Window header buttons (like the Drum pad's Configure, Kits and Loop rec) no longer wrap or overlap when the window is narrow; the row scrolls instead.
- VST3 plugins: Musi-Co now looks for new plugins every time it opens (in its plugins folder and the usual VST3 folders), so a plugin such as Surge XT shows up without pressing Rescan. A plugin that can't be opened is listed in Settings > Plugins with the reason and a Try again button, and opening a VST that fails shows why instead of failing silently.

## Musi-Co 0.6.0

### New
- **Voice Live**: beatbox and hum into the microphone and Musi-Co plays instruments as you make the sound, with no recording step. Open it with the new microphone button next to the Drum pad, or **Shift + F3**.
  - **Beatbox**: kick, snare, hat and open hat sounds from your mouth fire drum sounds instantly, louder hits play louder. Choose which channel each pad plays. Press **Train** and make a sound 6 times so it learns your own kick, snare, hat and open hat.
  - **Melody**: hum, sing or whistle and the selected instrument follows your pitch, holding notes through vibrato. Lock it to a key and scale (Auto finds the key; major, minor, Hijaz, Dorian, pentatonic, blues), pick your own notes, or keep only the notes you sang. Move it up or down an octave.
  - **Chords**: each note you sing plays a chord that fits the key (triad, seventh, power chord or octaves).
  - **Record into pattern** writes what you perform: beats on the step grid, notes in the piano roll, snapped to 1/16 or 1/8 or kept as played.
  - Runs in the audio engine on your computer, with nothing to download. Use headphones so the instruments don't get back into the microphone.
- Pressing **Record** and choosing *Voice Live* opens it too.
