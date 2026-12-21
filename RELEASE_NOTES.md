## Musi-Co 0.7.6

### ASIO that works with audio interfaces
- **ASIO now starts with your interface's own driver** (Behringer UMC, Focusrite, and others). Leave it on *Automatic* and Musi-Co picks your interface's driver over generic ones like ASIO4ALL. The driver is remembered by its name, so it is found again even when other devices are plugged in.
- **Your microphone through ASIO**: the interface's inputs now come in through the same ASIO stream as the sound going out (ASIO drivers serve one stream at a time). Choose Input 1, Input 2 or both in **Settings › Audio**. Recording, Voice Live and the looper use it, with a shorter delay than before.
- **Windows audio is released while ASIO runs**, so the interface isn't held by two drivers at once.
- **Shorter delay**: less audio is kept waiting between Musi-Co and the driver.
- **Clear messages** when ASIO can't start: no driver installed, a sample rate the driver refuses, or another program (FL Studio, a browser tab) holding the driver. If a buffer size is refused, Musi-Co tries the driver's own size. Every attempt is written to the log.

## Musi-Co 0.7.5

### Musi-Co updates itself
- **A bell in the top bar** lights up when a new version is ready. Click it to see what changed, how much it downloads, and **Update now**.
- **Updates happen inside Musi-Co**: from now on it downloads only the files that changed, closes, puts them in place and opens again by itself. No installer to run. Python libraries are updated only when they changed, and if anything fails the old files are put back and Musi-Co opens as before.
- **From 0.7.4**: the first update still downloads the installer, but it now runs on its own with no windows to click through and opens Musi-Co again when it is done.
- If you had unsaved changes, Musi-Co asks to save them before it restarts.

### Musi-Co's own title bar (Windows)
- The minimize, maximize and close buttons now sit at the right end of the toolbar, and the toolbar's top row moves the window, so Musi-Co no longer looks like a page in a browser frame. Double-click it to maximize, and resize from any edge as before.
- Prefer the Windows frame? **Settings › Musi-Co title bar** turns it off (after a restart).

### Project library
- **Your songs as covers** when Musi-Co opens (unless you opened a .musico file): each song with its own picture, icon and color, a search box, and a **New song** card.
- **The logo is the library button**: hovering it swaps its colors, clicking it opens the library, and clicking again goes back to the open song. File › Project library, Ctrl+N and Ctrl+O open it too.

### Shortcuts and focus
- **Ctrl + wheel zooms across and Alt + wheel zooms up and down**, around the mouse, in the playlist, piano roll, channel rack and mixer. The window itself no longer zooms.
- **The middle mouse button drags the view.**
- **Keys follow the window in front**: while the drum pad, looper or Voice Live is in front, its keys stay there and no longer play the piano roll. Typed notes always stop when you let go of the key.
- **Volume wheel and media keys** no longer trigger looper or drum pad functions, and a MIDI mod wheel or volume knob no longer triggers looper functions.
- **Scrollbars**: clicking the playlist or piano roll scrollbars no longer draws clips or notes, and the scrollbars are thicker.

### Voice Live: timing and the AI note check

- **Steady timing**: notes and drum samples now play a fixed few milliseconds after the listener decides them, instead of whenever the page happened to hear of it. In our tests the uneven spacing between fast notes went from about 3.2 ms on average (up to 24 ms) to 0.8 ms; a note now starts about 6 ms later on average. Samples set to Instant play are unchanged (they play in the audio thread).
- **Recordings line up with the beat**: what you sing or beatbox into a pattern is moved back by the round trip (speakers, ears, mic and drivers). Before, every recorded note landed late by all of it, often 30 to 60 ms, more with Bluetooth.
- **Measure my delay** (press the Delay button): 8 clicks, you clap or say "ta" on each, and Musi-Co measures the real round trip with your devices. It tells you if the sound card or its driver adds hidden delay, and recordings line up by the measured amount.
- **ASIO stays tight**: the page's clock and the ASIO card's clock drift apart; the waiting audio used to grow slowly (up to a third of a second) or run out (clicks). It now stays near 25 to 30 ms. In a 10-minute test with a 100 ppm clock difference the delay stayed at 29 ms instead of growing to 85 ms, with no clicks.
- **AI note check**: a small pitch model (SwiftF0, MIT licence, 135 KB, with ONNX Runtime Web, about 15 MB) listens along on this computer, with no internet, and keeps notes in the right octave. In our tests with echo, noise and quiet singing, right notes went from 80% to 88% and octave mistakes from 20 to 8; with octave-prone vowels from 90% to 94%. It can be turned off on the Play page; if it can't start, the usual note finder works alone.

## Musi-Co 0.7.4

### VST plugins: inside Musi-Co, played by the piano roll
- **The plugin's own window opens inside Musi-Co**: open a VST channel (or a VST effect) and its real interface shows in the channel window, like in FL Studio, not in a separate Python window. **Float** lets it float on its own above Musi-Co (with the Musi-Co icon, no extra taskbar button), **Put it back inside** docks it again. **Parameters** still shows every control as a knob.
- **The piano roll, the playlist and the keyboard play the plugin live**: notes are sent to the plugin timed to the sample, and its sound goes through the channel's mixer track, effects and meters like the built-in instruments. Before, the piano roll used an offline render that ignored what you changed in the plugin's window until you closed it.
- **What you change in the plugin's window is kept as you go**, checked every 1.5 seconds, and saved with the song.

### Voice Live: faster and more accurate
- **Fast melodies**: notes as short as about 30 ms now come through, so quick runs of 16th notes at 160 to 180 BPM are followed note by note. Before, a note had to last about 110 ms, so quick notes were skipped or arrived late. In our tests with sung-style melodies (vibrato, slides, breath), notes found went from 67% to 100%.
- **Less delay on notes**: a new note now starts about 34 ms after you sing it instead of about 90 ms. The pitch is read with a shorter window that follows your voice, and notes are decided in the audio thread, not the page, so a busy screen no longer delays them.
- **Repeated notes**: singing the same note twice ("da-da") plays it twice.
- **Octave jumps**: a real jump of an octave is followed once you hold it; a short slip to the octave above (common on an "a" vowel) is ignored.
- **Drums sooner**: a clear kick or snare plays as soon as it is sure, before the response time is up (about 6 ms instead of 12 or 20). Sounds that start alike, such as a closed and an open hi-hat, still wait for the full response time. In Precise mode every test hit was right.
- **Beatbox and hum together**: right after a drum, its low tail is no longer taken for a note.
- **Stickiness** now changes how sure a new note must be and how long it must last. The middle suits most singing; raise it in an echoey room.

### New
- **Models in Settings › Models**: see how much space your AI models use and how much is free, open the ACE-Step models folder or the other models folder, **Check** a model (every file compared with Hugging Face by size and checksum, or the weight files alone when offline), **Repair** (downloads only the broken or missing files again) and **Delete**. The Hugging Face download cache that older versions left behind can be cleared. The Co-pilot has a **Manage models** button that opens it.
- **OpenRouter (music)**: Google's Lyria 3 Pro through OpenRouter's free model. A free OpenRouter account with no card works: 20 songs a minute and 50 a day, or 1,000 a day once you have bought $10 of credit. The paid Lyria 3 Pro and Lyria 3 Clip are there too.
- **FLORA (music and voice)**: paste your FLORA API key to use Lyria 3.5, Stable Audio 3, ElevenLabs Music v1 and v2.5, and Eleven v4, ElevenLabs and Gemini voices. FLORA charges per use from your workspace (list prices shown next to each model, from about $0.01 a voice line to about $0.36 a song); it has no free API tier. Songs go in a FLORA project called Musi-Co, off its canvas.

### Better
- **Downloads that don't get stuck**: model downloads run on their own, show speed and time left, notice when nothing has arrived for two minutes and start again, and try up to six times on a dropped connection or a busy server. **Stop** keeps what arrived, and Download goes on where it stopped.
- **Errors from online services in plain words**, without links: deAPI's free $5 needs a verified card, ElevenLabs music needs a paid plan (voices work on the free one), an ElevenLabs key missing a permission says which to turn on, a refused key, a free limit with when to try again, and a FLORA plan without API access. Each says you can pick another service or this computer.
- **Each plugin is loaded once**, in its own process, instead of up to three times (live, parameters and render). That process plays, shows the window, renders for export and processes frozen effects.
- **An idle plugin uses no CPU**: after 2 seconds of silence with no notes, Musi-Co stops running it until the next note.
- If a plugin crashes, only its process ends; Musi-Co starts it again and plays from a render in the meantime.

### Fixed
- **VST channels made no sound from the keyboard**: the engine had no WebSocket library, so notes never reached the plugin. Musi-Co now installs it (on start it offers to update the audio components once).
- **Every VST opened the same generic window**: each one now shows its own interface.

## Musi-Co 0.7.3

### New
- **Stop a generation**: the box at the bottom right has a **Stop** button. It ends the generation, deletes what it left (the half-made audio and the engine's temporary files) and starts the engine again so the next Generate works. A second Generate waits for the first instead of running beside it.
- **Free memory**: in Co-pilot › Generate. It frees what Musi-Co holds and, if you tick it, closes the AI engine with its models. It shows memory before and after and lists the programs using the most memory, so you can close them yourself. Musi-Co never closes another program.
- **Online music and voice**: choose where to make it: this computer (ACE-Step, free, offline), **deAPI** (ACE-Step 1.5, also the bigger XL model, $5 of free credit when you sign up; free accounts get 1 song a minute and 15 a day), **ElevenLabs** (music and voice; the free plan has about 10,000 characters of speech a month and a few minutes of music) or **Google Gemini** (voice, in Gemini's free tier). Paste your own key in the Co-pilot; it stays on your computer. Music or voice lands on a new playlist track. Free tiers are set by each service and can change.
- **Memory use**: Automatic, Low memory or Normal. On a GPU of 8 GB or less, or when less than 6 GB of memory is free, the engine moves the models to the GPU one at a time and decodes the audio in smaller pieces, so it does not run out of memory.
- **Check of your computer** in Co-pilot › Generate: GPU, its memory, PyTorch, system memory and disk, with plain advice, and **Repair engine** when PyTorch can't use your NVIDIA card.

### Fixed
- **Generate stuck near the end with the GPU idle**: on the first Generate the engine silently downloaded about 10 GB of models while the bar crept to 90%. The models now download in their own step with size, speed and time left, and the engine loads them when it starts. The bar follows the engine's real steps.
- **A stuck generation waited forever**: when nothing moves for 7 minutes, the engine closes or fails, Musi-Co stops waiting and says why, with the last lines of the engine's log. When memory is almost full it says so while generating, and it waits for free memory before it starts.
- **Models downloaded from the Model hub were not used** by the Co-pilot: they now go into the engine's own folder, and an earlier copy is moved there.
- **"Failed to acquire lock" while installing**: the engine now starts with its own Python instead of `uv run` (which could start a second install), waits up to 30 minutes for uv's lock and explains the error if it still happens. Stop engine also ends its leftover processes.

## Musi-Co 0.7.2

### New
- **Voice Live, new look**: one Play page with your trigger pads, a pitch wheel that shows your note and how in tune you are, and your voice (input level, stickiness, and rings for loudness, tuning and the last hit), with octave, key, scale, chords and a keyboard along the bottom. Tabs: Play, Triggers, Key, Chords, Assign. Beatbox and hum at the same time.
- **Voice Live, your own triggers**: up to 8 sounds. Add bass, clap, rim, tom, crash or your own sound, rename it, train it (10 takes) and pick what it plays. Drop a sound from the Browser or a file onto a pad.
- **Playlist tools with icons**: Draw, Paint, Delete and Mute now each have their own icon.

### Faster
- **Drums play the moment you make the sound**: the listener in the audio thread now plays the drum samples itself, with no trip through the page. Response: Fast (6 ms), Balanced (12 ms) or the new Precise (20 ms).
- **Notes start about twice as fast**: pitch is read every 2.5 ms over a shorter window, and a note starts as soon as two clear readings agree. In tests a sung A3 now starts after about 26 ms instead of about 50 ms. Stickiness only slows note changes, not the first note.

### Fixed
- **A hummed bass was taken for a kick**: Voice Live now looks at much more than the frequencies: the shape of the start and the fade, the timbre (MFCC), how pitched the sound is and its low end. A swelling, pitched sound plays the melody when Pitch is on, and a trained Bass pad plays it as a drum. Your takes now keep these measures; takes from before still work, and **Retrain** shows where new takes would help.

## Musi-Co 0.7.1

### New
- **Looper, BOUNCE**: mix any tracks into one track (for example tracks 1 to 4 into track 5) as you hear them, with their level, pan, reverse and speed, and empty the tracks you took from so you can record on them again. UNDO/REDO on the target takes the bounce back, and on each emptied track brings its loop back. Key **N** repeats the last bounce.
- **Looper, CLEAR on every track**: clears at once, and UNDO brings the loop back.
- **Looper, four bank buttons** (1 to 4) on each effect side instead of one button that went round the banks.
- **Looper, KEYS & MIDI window**: every button of the looper with its key and its MIDI pad. Click a cell and press the key or hit the pad, knob or footswitch; remove one with ×, or put all back as they came. The bank buttons, BOUNCE and each track's FX switch can be set too. The hint on each button shows its key and pad.
- **Looper, about 60 effects**, in groups: wah, touch wah, step filter, beat scatter, beat shift, pump, manual pan, pan delay, reverse delay, mod delay, big hall, gate reverb, doubler, vibrato, octave up and down, bass voice, pitch bend, vocoder, synth voice, preamp, fuzz, dynamics, sustainer, slow gear, freeze, granular, tape stop, twist, vinyl, 8-bit and telephone, besides the 30 there were.
- **Looper, effect editor**: EDIT, or right-click an effect button, opens every setting of that effect with its own knobs, the effect list by group, toggle or held, the bank and the slot. Changes are heard at once.

### Fixed
- **VST3 plugins that showed "found but could not be opened"**: Musi-Co now loads the plugin's own file inside the .vst3 folder and its libraries before opening it, and tries the inner file when the folder will not open. When a plugin still fails, the reason is said in plain words under it (for example built for another processor, or a missing file), with what to do. Plugins that failed before are scanned again after the update.

## Musi-Co 0.7.0

### New
- **Looper**: a five-track loop station for voice and beatbox, next to Voice Live (the loop button beside the microphone button, or **Shift+F2**). Its panel is laid out like a hardware loop station: INPUT FX on the left, a screen with four knobs in the middle, TRACK FX, rhythm, tap tempo, undo/redo and ALL START/STOP on the right, and five tracks below, each with a big REC/PLAY pad and its light ring, a STOP button and a fader.
  - **Record, overdub, play**: press REC/PLAY to record, again to overdub, again to play. The first loop sets the tempo; the others start on the bar and stay a whole number of measures, so everything stays in time. Hold STOP to clear a track.
  - **Undo and redo** the last recording or overdub on each track.
  - **Per track**: reverse, one shot, half or double speed, loop sync on or off, overdub or replace, fixed length in measures, fade in and out, stop at the end of the loop, level and pan.
  - **INPUT FX and TRACK FX**: four at a time from four banks of four, each on a toggle or held down. 30 effects, among them filter, sweep, isolator, slicer, beat roll, delay, tape echo, reverb, octave, harmony, hard tune, robot, radio, lo-fi and distortion. Tempo effects follow the looper's tempo.
  - **Rhythm**: 15 patterns (rock, hip-hop, boom bap, trap, house, maqsoum, saidi, malfuf, ayoub and more) in three kits, with a count-in before the first loop.
  - **99 memories**: save the five loops with their settings and effects, and load them back later.
  - **Play it hands-free**: keys 1 to 5, Q W E R T, A S D F, Z X C V and Space by default, and any key or MIDI pad or pedal can be set in MENU > KEYS & MIDI.
  - **Latency is corrected**: what you record lines up with what you hear, and an offset can be set by hand.
  - **Send loops to the playlist** turns each loop into an audio clip in your song.
  - The source can be the microphone, the song, or both.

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
