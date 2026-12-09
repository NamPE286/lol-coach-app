# Macro Coach — Antigravity Tactical Assistant

League of Legends desktop macro coaching app built with **Tauri v2 (Rust)**, **React + TypeScript + Tailwind CSS**, **Windows SAPI / Edge TTS**, and **Antigravity CLI (`agy`)**.

## Features & Compliance Scope
- **Official Data Sources Only:**
  - Polls the local **Live Client Data API** (`https://127.0.0.1:2999/liveclientdata/allgamedata`) during active matches (`Champ (InGameName)`, HP, gold, KDA, CS, items, and official map objectives).
  - Reads the **League Client (LCU) API** strictly read-only during **Ban / Pick** (keeping Champ Select players anonymous) and **Loading Screen** prep.
  - Excludes Riot-restricted modes (`BRAWL`, `LEAGUECLASSIC`).
- **No Screen Scraping, No Process Handle Inspection, No Skill-Key Tracking:**
  - Zero screen/minimap/TAB capture or OCR.
  - Zero `OpenProcess` calls on the game executable (`game.cfg` window mode is read safely from Riot Metadata / install config).
  - Zero gameplay skill/summoner key polling (`Q/W/E/R/D/F/B/P`). Only `TAB` (for showing the overlay while holding TAB) and the user-configured Push-to-Talk voice hotkey are monitored.
- **Calm Macro Hints & Strategic Options (Never Micro Shotcalling):**
  - Persistent 1-conversation-per-match LLM (`agy --input-format stream-json --output-format stream-json`) running on major official map events or a calm **45-second** macro interval.
  - Delivers high-level macro hints and decision options (wave/tempo, reset timing windows, side-lane pressure vs grouping, objective setup, situational itemization trade-offs) — **no** gank alerts, **no** enemy jungler/minimap tracking, **no** enemy ultimate/summoner cooldown timers, and **no** level/item power-spike alerts.
- **Recommended Build Direction & Roadmap:** Includes `buildHint` and a 5–6 item situational roadmap (`buildPath`) displayed on the main dashboard and optional click-through TAB overlay.
- **Push-to-Talk Voice Q&A & Post-Match Deep Insight:** Ask macro or itemization questions via PTT, and review a full post-match timeline and AI analysis when the game ends.

## Prerequisites
- **Node.js** >= 20 & **npm**
- **Rust** (`stable` >= 1.85)
- **Antigravity CLI (`agy`)** authenticated (`agy` in `PATH`)
- **Windows 10/11**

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

## Legal Notice
Macro Coach isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
