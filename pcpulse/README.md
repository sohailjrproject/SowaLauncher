# PC Pulse + Pocket Pulse

Solves a real problem: PCs and phones get slow and full, and nobody tells you why in plain words.

## PC Pulse (Windows)
One scan gives your PC a health score and plain-English answers:
- Drive space (warns under 10% / 20% free)
- RAM usage
- Temp-file bloat, with one-click safe cleanup
- Downloads / Desktop / Documents sizes (where old installers and videos hide)
- Startup apps count + list (slow boot culprit)
- CPU info

Build: `dotnet build pc/PCPulse.csproj -c Release` → `PCPulse.exe` (single file, no install).

## Pocket Pulse (iOS)
SwiftUI companion for iPhone: storage + battery health checklist, cleanup tasks with progress, and plain tips. Source in `ios/PocketPulse`.
Open in Xcode, set your team, run on your iPhone. App Store/TestFlight needs an Apple Developer account.
