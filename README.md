# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: Stufe 1 – Meilenstein M5**
> Vollständiger 4-Raum-Kampagnenbogen (*Sanktuarium* ↔ *Katakomben* / *Glockenturm* → *Boss-Altar*) mit prozeduralen Retro-SFX inklusive optionaler `.ogg`/`.wav`-Overrides (`assets/overrides/sfx/`), deutschem **Einstellungsmenü** (Maus-Empfindlichkeit, FOV, Gesamt- & Effekt-Lautstärke, Grafik- & Anzeigemodus), absturzsicherem **lokalem Speichern/Laden** (`settings.ron` & `campaign_save.ron` mit `.bak`-Backup), 2 sammelbaren **Flügel-Siegeln** und dem 2-phasigen **Sanktuarium-Wächter**.

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (Meilenstein M5)

- `WASD` / Pfeiltasten: Bewegen
- `Maus`: Umsehen
- `Linke Maustaste`: Angreifen / Zaubern
- `1`–`3` / `Q` / Mausrad: Waffe wechseln
- `R`: Tome-of-Overdrive zünden (bei 100 % Ladung)
- `F`: *Quarz-Phiole* (Heilung)
- `G`: *Aegis-Siegel* (temporärer Schild)
- `C`: *Frost-Urne* (Flächen-Schaden & Verlangsamung)
- `Leertaste`: Springen
- `E`: Mit Portal interagieren (*Sanktuarium* ↔ *Katakomben* / *Glockenturm* → *Boss-Altar*)
- `F2`: Grafikmodus live umschalten (*2.5D-Sprites* ↔ *Low-Poly-3D*)
- `F11`: Zwischen Fenster- und Vollbildmodus umschalten
- `Esc`: Pause-Menü

## Framework & Architektur

- **Engine:** Bevy 0.20 (`src/game/`)
- **Reine Spiellogik:** Bevy-freies Domain-Modul (`src/domain/`) für Raum-Validierung, Kollision, Klassen, Waffen, Overdrive, Artefakte, Gegner-/Boss-KI, Kampagnen-Fortschritt, Persistenz und Retro-SFX-Synthese
- **Level-Daten:** Datengetriebene `.ron`-Dateien unter `assets/rooms/`
- **Optionale Asset-Overrides:** Eigene Texturen, Sprites und Sounds unter `assets/overrides/textures/`, `assets/overrides/sprites/` und `assets/overrides/sfx/`

```text
Hexenwerk/
├── assets/
│   └── rooms/
│       ├── boss_altar.ron
│       ├── sanctuary_hub.ron
│       ├── wing_belfry.ron
│       └── wing_catacombs.ron
├── docs/
│   └── ideas/
│       └── hexenwerk-mvp.md
├── src/
│   ├── domain/
│   │   ├── audio_synth.rs
│   │   ├── collision.rs
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── error.rs
│   │   ├── level.rs
│   │   ├── mod.rs
│   │   ├── persistence.rs
│   │   └── progression.rs
│   ├── game/
│   │   ├── audio.rs
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── hud.rs
│   │   ├── level_loader.rs
│   │   ├── mod.rs
│   │   ├── persistence.rs
│   │   ├── player.rs
│   │   ├── state.rs
│   │   └── visuals.rs
│   ├── lib.rs
│   └── main.rs
├── tests/
│   └── room_validation.rs
├── Cargo.toml
└── README.md
```

## Tests & Qualitätssicherung

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

## Lizenz

Dual-lizenziert unter `MIT OR Apache-2.0`.
