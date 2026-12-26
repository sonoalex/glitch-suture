<div align="center">

<img src="docs/img/logo.svg" width="104" alt="Glitch Suture logo">

# Glitch Suture

**A glitch sequencer for techno.**
Cut your loop to pieces on a grid of effects. It is stitched back in time, with the kick whole.

![Version](https://img.shields.io/badge/version-0.1.0--beta.1-cfccc3)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-7c838a)](LICENSE)
![Formats](https://img.shields.io/badge/formats-VST3%20%C2%B7%20CLAP-b4452f)
![Platform](https://img.shields.io/badge/platform-macOS%20%C2%B7%20Windows-2b2f38)

<img src="docs/img/glitch-suture.png" width="900" alt="Glitch Suture's window: the waveform over a grid with a lane per effect, and the controls of the chosen lane below">

</div>

- **Nine effects on a grid** of sixteenths, 1, 2 or 4 bars long. Blocks can overlap.
- **Keep lows** leaves everything below a frequency alone, so the kick and the sub go on.
- **Eight patterns** per instance. Switch by hand, by automation, or by holding a MIDI note.
- **FILL**: hold it for a roll, a chop or a tape brake that always lands in time.
- **Random in five styles**, with techno habits: offbeats, the end of the bar, a fill at the end.
- **No latency**, and the same result every time round, so what you hear is what you bounce.

The sibling of [Kick Surgeon](https://github.com/sonoalex/kick-surgeon) and
[Duck Surgeon](https://github.com/sonoalex/duck-surgeon).

## Install

[**Download the beta**](https://github.com/sonoalex/glitch-suture/releases/tag/v0.1.0-beta.1), then:

- **macOS 11 or later** (Apple Silicon and Intel): open the **.dmg** and double-click
  **Install.command**. macOS blocks it the first time. On macOS 15 or later, allow it in *System
  Settings → Privacy & Security → Open Anyway*; before that, right-click it and choose **Open**.
- **Windows 10 or later**, 64-bit: run the **Setup.exe**. If SmartScreen warns, *More info* →
  *Run anyway*.

The beta is not notarised by Apple and not signed on Windows, which is why both ask first. Then
rescan plug-ins in your DAW.

## The effects

The sound runs through the lanes from top to bottom.

| Lane | What it does | Controls |
|---|---|---|
| **Slice** | Plays earlier steps instead of the current one | Back, Chaos, Size |
| **Reverse** | Plays what just sounded, backwards | Turn round every, Speed |
| **Stutter** | Repeats the first slice of the block | Rate, Ramp, Pitch, Decay |
| **Freeze** | Catches the first moment and holds it | Grain, Spray, Pitch |
| **Tape** | Stops the tape, or spins it up | Stop / Spin up, Time |
| **Gate** | Chops into pulses | Rate, Hold, Fade |
| **Filter** | Sweeps a resonant filter over the block | Type, From, To, Resonance |
| **Crush** | Overdrive, fewer bits, lower sample rate | Drive, Bits, Rate |
| **Dub** | Throws the block into an echo that rings on | Time, Feedback, Tone |

## Use it

1. Put it on your drums, or on a group without the kick. It plays pattern A right away.
2. Draw on the grid: **drag** over empty steps for a block, **click** one to remove it, drag it to
   move it, or drag its right end to resize it.
3. **Scroll** over a block, or drag it up and down with Alt, for how much of the effect you hear.
4. Click a lane's name for its controls, and its dot to switch it off.
5. Pick a style and press **Random**. **Mutate** makes a variation. **Undo** goes back.

**MIDI.** Notes 36 to 43 (C1 to G1 in Ableton Live) play patterns A to H while you hold them. A
change of pattern waits for the next step.

**FILL** plays a fill instead of the pattern for as long as you hold it: with the mouse, with note
44 (G#1 in Live), or by automating *Fill*. It starts and ends on a step and follows the bar, so a
fill held over the last beat leads into the next one. Choose what it does at the bottom right:
**Roll** repeats faster and faster, **Chop** throws slices around, **Brake** stops the tape on every
beat.

**Keep lows** is on from the start. Turn it off for a bass, a pad or a voice, or to break the kick
too. It splits the sound in two, which turns the phase around that frequency a little even where
nothing is drawn. Turn it off if you need the untouched sound there.

Reverse and Slice play the past, so in the first moments of a song they have little to play.

Knobs: Shift for fine control, double-click to reset. Drag the bottom right corner to resize.
**Every pattern has its own controls**: a slow stutter in A, a fast one in B. They change along with
the pattern, and echoes that are still ringing keep the ones they had. **Copy** and **Paste** take a
whole pattern, blocks and controls, to another letter. The switches of the lanes, Keep lows, Mix
and Output are shared by all eight. In your DAW the controls are called by letter: *A Stutter
Rate*, *B Stutter Rate*. Everything is saved in your project.

## CPU

Share of one core on an Apple Silicon Mac, stereo at 48 kHz in 128-sample blocks (`cargo bench`,
engine only):

| | |
|---|---|
| Nothing drawn | 0.03% |
| Pattern A with Keep lows | 0.09% |
| All nine effects at once, window open | 0.36% (plus drawing the window) |

The window takes about 40% of a core while the song plays, and next to nothing while it is
stopped or closed.

## Build from source

You need [Rust](https://rustup.rs); on macOS also the Xcode command line tools.

```sh
./scripts/install-mac.sh        # build and install for your user (macOS)
cargo xtask bundle glitch_plugin --release     # just build, into target/bundled
```

To try it without a DAW, this opens a window with a built-in techno loop:

```sh
cargo run --release -p glitch_plugin --features demo
```

Releases: `scripts/release-mac.sh` (universal) and `scripts/release-windows.sh` (needs Inno
Setup 6). CI builds the Windows one on every push, and a `v*` tag publishes both.

## Known issues

- Not tried in a DAW yet, nor on a Windows PC.
- No Audio Unit, so no Logic Pro.
- `scripts/validate.sh` skips four CLAP state tests that fail inside nih-plug, the same as in
  Kick Surgeon.

## License

[GPL-3.0-or-later](LICENSE). Built with [NIH-plug](https://github.com/robbert-vdh/nih-plug) and
[vizia](https://github.com/vizia/vizia) (`vendor/vizia_baseview` is MIT). Barlow Condensed is under the
[SIL Open Font License](crates/glitch-plugin/assets/fonts/OFL.txt). Inspired by dblue Glitch and
Faultline, with no code or assets from either.
