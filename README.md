# LoL Coach — Antigravity Live Tactical Assistant

Real-time League of Legends desktop coaching app built with **Tauri v2 (Rust)**, **React + TypeScript + Tailwind CSS**, native **Windows SAPI TTS**, native **Win32 GDI screen capture**, and **Antigravity CLI (`agy`)** in headless mode.

## Features
- **Live Client API Poller (1s tick):** Connects directly to `https://127.0.0.1:2999/liveclientdata/allgamedata`, tracking `Champ (InGameName)` (default player `NamPE15`), HP, gold, KDA, CS, English item names, and objectives.
- **Persistent 1-Conversation-Per-Match Strategy LLM:** Uses `agy --input-format stream-json --output-format stream-json` with `gemini-4-hydrogen-low` (`--effort low`) to keep full match context in one warmed-up headless conversation, firing on critical events or every **15 seconds** periodically.
- **Stateless Fast Vision Extraction:**
  - **Bottom-Right 1/4 Minimap Capture:** Captures only the bottom-right quarter of the primary screen via Win32 GDI (`BitBlt`) and extracts visible/missing enemies, wave state, and gank/dive opportunities via stateless `agy -p ... --output-format json`.
  - **TAB Scoreboard Workflow:** Coach speaks `"TAB for me"`, monitors `VK_TAB` keystrokes asynchronously, captures the full scoreboard upon press, speaks `"OK"`, and extracts objective timers & bounties.
- **Non-Blocking Dual-Channel TTS (No Beeps):** Dedicated Windows COM STA `ISpVoice` thread speaks short 2–6 word English action/opportunity callouts directly, or `"Check coach message"` for deeper macro/item plans shown on the 2nd monitor UI.
- **Transparent Click-Through In-Game Overlay:** Dedicated always-on-top Tauri `overlay` window (`index.html?view=overlay`, click-through locked by default, unlockable to drag/reposition) displaying actionable strat callouts and `PRESS TAB FOR COACH` prompts without duplicating LoL's native kill/spawn/HUD announcements. Works best when LoL is set to **Borderless Windowed**.
- **Shop Recommended Build Direction:** Coach callouts include `buildHint` pointing to the exact LoL Shop `RECOMMENDED` tab category/direction (e.g., `Recommended -> Anti-AP (Magic Resist): Force of Nature`), displayed in both the overlay and the main dashboard.
- **Post-Match Summary:** Generates a structured post-game review inside the same match conversation when the game ends.

## Prerequisites
- **Node.js** >= 20 & **npm**
- **Rust** (`stable` >= 1.85, tested with `rustc 1.100.1`)
- **Antigravity CLI (`agy`)** authenticated (`agy` in `PATH`)
- **Windows 10/11** (uses native Win32 GDI, `GetAsyncKeyState`, and SAPI `ISpVoice`)

## Run & Build
```bash
npm install
npm run tauri dev      # Launch live desktop app in dev mode
npm run tauri build    # Build production Windows installer/binary
```

## Tests
```bash
npm run build
cd src-tauri && cargo test
```
