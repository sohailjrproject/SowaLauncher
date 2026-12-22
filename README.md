# Sowa + Sowa Studios

**Sowa** is a blocky game platform: play games people build.
**Sowa Studios** is the separate editor app: build a place, playtest it, publish it — and it appears in Sowa.

> Not to be confused with SOWA Launcher, a different app. This is **Sowa** (the player, `Sowa.exe`)
> and **Sowa Studios** (the editor, `SowaStudios.exe`).

An original Roblox-*like* alternative — own name, own look, own code, written in Rust.
Not affiliated with Roblox Corporation.

## The two apps

| App | File | What it does |
|---|---|---|
| **Sowa Studios** | `SowaStudios.exe` | 3D editor: place blocks, bounce pads, coins, kill bricks, moving platforms, spawn, goal flag. Playtest inside the editor, then **Publish**. |
| **Sowa** | `Sowa.exe` | Player: home menu with the demo game + every game you published. Click PLAY. No editor. |

### Publish flow (local)

1. Open **Sowa Studios**, build something (or edit the demo).
2. Click **Playtest** to try it as the avatar. ESC goes back to editing.
3. Click **Publish**, give it a name/description/author, hit **PUBLISH**.
4. The game is written to `Documents\Sowa\games\<name>.sowaplace` (no admin needed).
5. Open **Sowa**, click **Refresh** — your game is in the list. PLAY it.

Drafts from **Save** go to `Documents\Sowa\places\` and can be re-opened with **Load** in Studios.
Sowa also picks up `.sowaplace` files in a `games` folder next to the exe, so you can
share a game file with a friend and they drop it in.

## Controls

**Sowa (playing)**
- `W A S D` move, `SPACE` jump
- Hold **right mouse** + drag to orbit the camera, wheel to zoom
- `R` restart, `ESC` pause menu (resume / restart / menu)

**Sowa Studios (editing)**
- Left panel: tools (Select / Place / Erase), block types, colors
- Click in the world to place/select/erase; ghost outline shows where a block lands
- Right panel: move/resize selected block; moving platforms get axis/range/speed controls
- Arrow keys nudge the selected block (`PgUp`/`PgDn` for height), `Delete` removes it
- Right-drag orbit, wheel zoom, `W A S D` + `Q`/`E` pan, `Ctrl+Z` undo

## Block types

Block, Bounce Pad (launches you), Coin (collectible), Kill Brick (respawn),
Moving Platform (axis/range/speed), Spawn Point, Goal Flag (win),
Speed Pad (run 1.9x faster for a moment), Checkpoint (respawn here after
dying), Mega Bounce (launches you way higher).

## Build from source

Needs Rust (https://rustup.rs). Then:

```sh
cargo run --release -p sowa-studios   # the editor
cargo run --release -p sowa           # the player
cargo test --workspace                # physics / format tests
```

Stack: Rust + [macroquad](https://macroquad.rs) (small, fast to compile, built-in 3D)
instead of Bevy (much heavier). Places are JSON (`.sowaplace`), shared through the
`sowa-core` crate so both apps always agree on physics and format.

## GitHub releases

`.github/workflows/release.yml` builds **both** Windows exes on every push to `main`
and publishes them to a GitHub Release (`Sowa.exe` + `SowaStudios.exe`).
Download them from the repo's Releases page and run — no installer, no admin.

> **Windows SmartScreen / Edge warning?** The exes carry version metadata
> (Sowa / Sowa Studios by sohailjrproject) and an icon, but they are not
> code-signed, so Edge may say "isn't commonly downloaded" and SmartScreen
> may warn on first run. Click **Keep** in Edge, then **More info → Run
> anyway** in SmartScreen. Only a paid code-signing certificate or lots of
> downloads removes that warning completely.

## What's new in v0.2

- **Sound**: jump, coin, bounce, checkpoint, speed pad, death, win and click
  sounds, generated in code (no audio files). Silent if no audio device.
- **Avatar customization** in Sowa: skin/shirt/pants/hat colors + cap, crown,
  party hat or no hat. Saved to `Documents\Sowa\avatar.json`, shown on the
  home menu and in game (and in Studios playtest).
- **New blocks**: Speed Pad, Checkpoint, Mega Bounce — in the demo, the
  Studios palette, playtest and the player. Old v0.1 places still load.
- **Pause menu**: `ESC` while playing (resume / restart / menu).

## Roadmap

- **Lua scripting** in Studios (script blocks, like Luau but ours)
- **Multiplayer**: host a server from Sowa, friends join with a code — free hosting
  (your own PC, LAN, or a free-tier cloud box); 10–50 players per server is the target
- **Online publishing**: publish to a server so anyone can find and play your game
- More block types, mobile controls

## Honest limits (v0.2)

- Publishing is local to your PC for now (shared folder), not online yet.
- No multiplayer yet — single player + playtest.
- No scripting yet — game logic comes from the special block types.
- Windows-first; the code also builds on Linux/macOS.
