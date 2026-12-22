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

## What's new in v0.4 - Supabase accounts

Sowa now has real accounts (Supabase backend):

- **Sign up / log in** with username + password in Sowa (required to
  play/host/friends, like Roblox). Session is remembered in
  `Documents\Sowa\session.json`; Log out is on the home screen.
  Sowa Studios shares the same login (bottom-right Account button).
- **Friends by username**: send/accept/decline friend requests, see
  who's online or in a game, green **Join** button drops you into their
  server. Invite-code friends still work as a fallback.
- **Publish online** from Studios: your game appears in everyone's
  Sowa > **Online Games** (with play counts). Local-only publish remains.
- **Server browser**: hosting registers your server; Sowa > **Servers**
  lists live servers to join. Game servers still run on the host's PC
  (LAN/port-forward TCP 7777 for internet joins).
- Avatar customization syncs to your account profile.
- Fixed: black console window on launch (GUI subsystem, helper commands
  run hidden/silent) and missing-glyph boxes in UI text.
- **Installer-first**: a downloaded exe opens only a setup window
  (Install Sowa + progress), installs both apps + shortcuts, then
  launches the installed Sowa. No install button inside the app.
- **Modern UI**: dark theme, rounded cards, sidebar nav, search,
  generated game thumbnails, friends row, profile chip; Studios gets
  the same design system (ribbon, Explorer, Properties, status bar).
- **Roblox-style movement/camera**: right-mouse drag orbits with cursor
  capture, wheel zooms to first-person, smooth accel/decel + turning,
  coyote time + jump buffering, speed-synced walk swing, landing
  squash, Shift to sprint.
  `Sowa.exe --server <place> [port]` allocates a console and logs to
  `Documents\Sowa\server.log`.

## What's new in v0.3 — multiplayer + real Studios editor

**Sowa is multiplayer-only, like Roblox.** There is no single-player mode:
pressing PLAY on any game (demo included) starts a server and puts you in
it. Friends join you from the Friends list (green **Join** button when
you're online) or with your invite code. Studios playtest is just editor
testing.

- **Multiplayer**: host/join servers (TCP 7777, up to 50 players), invite
  codes (`SOWA-XXXXX-XXXXX`), usernames + avatar colors shared, player
  list, chat (Enter), join/leave notices. Same wifi/LAN just works;
  internet play needs port-forwarding TCP 7777 or a free tunnel — there
  are no central Sowa servers yet, so no public server browser, accounts,
  catalog or currency (that needs always-on hosting; it's the roadmap).
  Coins/enemies/checkpoints are per-player for now; positions, avatars,
  names and chat are shared. Dedicated server:
  `Sowa.exe --server <place.sowaplace> [port]`.
- **Friends**: add by username + invite code/address, see who's online
  (in which game, how many players), one-click Join. Stored in
  `Documents\Sowa\friends.json`. Presence pings their server directly —
  true friend requests/accounts need a backend later.
- **Studios editor**: ribbon toolbar (Select/Move/Scale/Rotate/Place/
  Erase, Duplicate, Delete, Undo/Redo, Stamp, Snap), Explorer panel
  (every object, click to select), Properties (rename, sign/NPC text,
  position/size, shape, material, collide, anchored, rotation,
  transparency), shapes (Block/Wedge/Sphere/Cylinder — collision is
  AABB-approx), materials (Plastic/Wood/Metal/Glass/Neon/Grass/Stone),
  lighting (sky presets, time of day, fog), copy/paste, Ctrl+D.
- **New gameplay objects**: Enemy (chases you), Button + Door, Spinner
  hazard, Text Sign, Teleporter, NPC (talks). Templates: Baseplate,
  Obby, Tycoon, City, Castle, Race, Demo, Blank.
- **Auto-update** in both apps (checks GitHub releases, Update button)
  and **Install on this PC** (copies to
  `%LocalAppData%\Programs\Sowa`, Desktop/Start Menu shortcuts,
  uninstall entry; `Sowa.exe --uninstall` removes it). No separate
  installer download needed.
- Camera FOV fixed (the fisheye bug), exe icon + version metadata added.

Lua scripting is the next milestone.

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
- **Catalog/currency** and moderation on top of the account backend
- More block types, mobile controls

## Honest limits (v0.4)

- Accounts/friends/games/server list are online (Supabase), but game
  servers still run on the host's PC: internet joins need port-forward
  TCP 7777 or a tunnel. No central game-server hosting yet.
- No scripting yet — game logic comes from the special block types.
- Windows-first; the code also builds on Linux/macOS.

UI font: Inter (SIL Open Font License), embedded.
QA: `Sowa --screenshot <state> <path.png>` / `SowaStudios --screenshot <state> <path.png>` renders one state and exits (used for screenshot QA).

## v0.7 — Liner-style design correction

The v0.6 look was based on the wrong reference. v0.7 adopts the design
language of the **Liner** music app (original Sowa logo, names and art
only — nothing copied from Liner):

- **Pure black canvas** with content in a **floating rounded panel**
  (#0a0a0a, black gutter), a **slim icon rail** on black (logo top, nav
  icons, small square recent-game thumbs, avatar pinned bottom; active
  nav = filled dark rounded square with a white icon).
- **Floating bottom player-bar** in both apps: profile + Sowas balance
  left, a **big pistachio circular Play/Continue button** in the center
  (Studios: Output/status left, Play circle center, red Stop circle in
  playtest), bell/settings/log-out icon actions right.
- **Pistachio accent** (#dcf4ca / #c4e8a8) everywhere the indigo used to
  be: primary buttons are pistachio pills with near-black text,
  secondary buttons are glassy white, text is white / 70% / 45%,
  surfaces #141414 / #1a1a1a with white-8% borders. The Sowa S mark is
  recolored pistachio-on-black (window + exe icons regenerated).
- **Huge two-tone headings** (first word white, second pistachio):
  "Your Games", "Sowa Shop", "Live Servers"… Home hero has a soft
  radial glow + procedural **halftone-dot art**; generated game art gets
  a halftone-dot overlay; square cover art with radius 12, bold title
  and gray stats under, hover lift/brighten.
- **Game page like an album page:** color-washed gradient header derived
  from the game art fading to black, square art left, huge title, meta
  line (creator · stats · playing now), pistachio Play pill + glass
  buttons, servers as track-like rows (index, name, right-aligned
  player count).
- **Studios** keeps its exact layout/functionality in floating rounded
  panels (ribbon, toolbox, rounded viewport frame, explorer/properties,
  bottom bar) with pistachio primary Play and two-tone headings.
- All v0.6 features kept: Sowas/shop (Indigo items renamed Pistachio,
  same ids so owned items carry over), 3D import (.rbxlx/.obj/.gltf),
  Ctrl+K palette, friends, multiplayer, installer, accounts.

## v0.6 — Sowas, 3D import (design superseded by v0.7)

- **Design:** near-black canvas, hairline borders, indigo accent, Inter type,
  dense calm rows, **Ctrl+K command palette** in both apps (type to filter,
  arrows + Enter). Geometric S logo that stays readable at 16px.
- **Sowas (currency):** coin balance in the top bar, Shop page with hats,
  shirt colors and trails. Earn: +50 daily claim, +5 playing, +25 winning,
  +100 publishing. No real-money purchases, ever.
  - Until the owner runs the migration, balances are local
    (`Documents/Sowa/wallet.json`) and the Shop says so.
  - **Owner one-time step:** Supabase Dashboard -> SQL Editor -> paste
    [`docs/currency.sql`](docs/currency.sql) -> Run. Then balances,
    inventory and daily claims are server-side and validated by RPCs
    (`claim_daily`, `earn_sowas`, `buy_item`, `equip_trail`) with RLS —
    the client cannot mint Sowas. Safe to re-run.
- **3D import (Studios -> Model -> Import 3D, or drag & drop a file):**
  - Roblox `.rbxlx` / `.rbxmx` (XML): Part/WedgePart/Spawn/Seat/etc with
    CFrame, Size, Color, Material, transparency, collide import as Sowa
    objects. **Scripts are never imported or run.** MeshParts/decals are
    skipped and counted in the Output bar. Binary `.rbxl` is not supported —
    in Roblox Studio use *File > Save to File As* and pick `.rbxlx`.
  - Blender `.obj` (+`.mtl` colors) and `.gltf`/`.glb`: imported as a real
    mesh object, rendered in editor + game, box (AABB) collision, stored in
    the place file. Very large meshes are simplified (12k triangle cap).

Inter font is © The Inter Project Authors, SIL Open Font License 1.1.
