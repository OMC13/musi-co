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
