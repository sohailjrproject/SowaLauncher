# Sowa for iPhone (xtool)

SwiftUI iOS app: same light Home layout as desktop, same Supabase account
(login, friends, online games, live servers), touch play mode (joystick +
jump, SceneKit scene built from the game's place data).

**Honest status:** written and packaged, but NOT yet compiled/signed here —
building needs Apple's iOS SDK (inside Xcode.xip, which needs your Apple ID
to download) and installing needs your Apple ID + iPhone. Multiplayer join
from iPhone is not in yet (single-player preview of published games).

## Get it on your iPhone (Windows PC + WSL)

1. Install WSL: PowerShell (admin) `wsl --install`, restart, open Ubuntu.
2. In Ubuntu install Swift 6.4 from https://swift.org/install/linux and
   `sudo apt-get install usbmuxd`.
3. Download **Xcode.xip** (free, needs your Apple ID):
   https://developer.apple.com/download/all/?q=Xcode
4. Install xtool in Ubuntu:
   ```bash
   curl -fL "https://github.com/xtool-org/xtool/releases/latest/download/xtool-$(uname -m).AppImage" -o xtool
   chmod +x xtool && sudo mv xtool /usr/local/bin/
   ```
5. Clone this repo in Ubuntu, then:
   ```bash
   cd SowaLauncher/ios
   xtool setup        # log in with your Apple ID (free account works), give it the Xcode.xip path
   ```
   Free Apple ID = app expires after **7 days**, then re-run step 7 to refresh.
   xtool suggests a throwaway Apple ID for password auth (private APIs).
6. Plug iPhone into the PC with USB, tap **Trust**. For WSL USB passthrough
   install usbipd-win and bind the phone:
   https://learn.microsoft.com/en-us/windows/wsl/connect-usb
   (If you hit `AFCClient.Error.muxError`, see xtool issue #19 comment —
   it relays through iTunes on Windows instead.)
7. Build + install + launch:
   ```bash
   xtool dev
   ```
8. On iPhone: Settings → General → VPN & Device Management → trust your
   developer certificate, then open Sowa and log in with your Sowa account.

## Why not embed the Rust core?

Possible later (Rust static lib + C FFI + bridging header), but it needs the
iOS Rust target + SDK anyway, and macroquad/miniquad iOS support would need
work. SwiftUI + SceneKit gets a real app on the phone first; the place
format and backend are shared, so games you publish in Studios play here.
