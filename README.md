# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: Stufe 1 – Meilenstein M4**
> Vollständiger 4-Raum-Kampagnenbogen (*Sanktuarium* ↔ *Katakomben* / *Glockenturm* → *Boss-Altar*): 2 sammelbare **Flügel-Siegel** nach Räumung des jeweiligen Flügels schalten das Boss-Portal im Sanktuarium frei; mehrphasiger Endboss **Sanktuarium-Wächter** (Phase-II-Übergang bei ≤ 50 % HP mit Beschwörung eines Gargoyle-Irrlichts und 5-Kugel-Salven), Live-Boss-HP-Anzeige, **Dual-Visuals** (`F2`), Tome-of-Overdrive (`R`), 3 Artefakte (`F`/`G`/`C`) sowie Sieg- & Niederlage-Menüs.

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (Meilenstein M4)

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
- **Reine Spiellogik:** Bevy-freies Domain-Modul (`src/domain/`) für Raum-Validierung, Kollision, Klassen, Waffen, Overdrive, Artefakte, Gegner-/Boss-KI und Kampagnen-Fortschritt
- **Level-Daten:** Datengetriebene `.ron`-Dateien unter `assets/rooms/`
- **Optionale Asset-Overrides:** Eigene Texturen/Sprites unter `assets/overrides/textures/` und `assets/overrides/sprites/`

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
│   │   ├── collision.rs
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── error.rs
│   │   ├── level.rs
│   │   ├── mod.rs
│   │   └── progression.rs
│   ├── game/
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── hud.rs
│   │   ├── level_loader.rs
│   │   ├── mod.rs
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
