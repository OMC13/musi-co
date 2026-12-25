## Musi-Co 0.8.0

### Written again, in Rust
Musi-Co is now one small program with its own audio engine and its own interface. There is no Python, no JavaScript and no browser inside it, and nothing to download the first time it opens.

- **It takes the place of Musi-Co 0.7.** Your songs stay where they are and show in the project library; the new version opens copies of them, so the originals never change.
- **Voice Live** answers faster, separates one sung note from the next better, has a microphone sensitivity for mouth sounds and one for singing, and plays its own sounds when the song has none.
- **A new song opens empty.**
- **Plugins run in processes of their own**: one that crashes does not take your song with it.
- **Simpler updates**: from now on an update is one file, which Musi-Co checks before it puts it in place.

### Not in this version
- Making music with an AI model on your own computer (ACE-Step). Online generators, the mix assistant and mastering are there. If you need it, stay on 0.7.6.
