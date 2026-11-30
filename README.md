# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: Stufe 1 – Meilenstein M1**
> Begehbares Sanktuarium-Hub mit FPS-Steuerung, automatischem Treppen-Step-Up, flackernden Fackeln, Portalen und Live-Umschaltung (`F2`) zwischen 2.5D-Billboard-Sprites und Low-Poly-3D-Meshes.

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (Meilenstein M1)

- `WASD` / Pfeiltasten: Bewegen
- `Maus`: Umsehen
- `Leertaste`: Springen
- `E`: Mit Portal interagieren
- `F2`: Grafikmodus live umschalten (*2.5D-Sprites* ↔ *Low-Poly-3D*)
- `Esc`: Pause-Menü

## Framework & Architektur

- **Engine:** Bevy 0.20 (`src/game/`)
- **Reine Spiellogik:** Bevy-freies Domain-Modul (`src/domain/`) für Raum-Validierung, Kollision und zukünftige Spielsysteme
- **Level-Daten:** Datengetriebene `.ron`-Dateien unter `assets/rooms/`
- **Optionale Asset-Overrides:** Eigene Texturen/Sprites unter `assets/overrides/textures/` und `assets/overrides/sprites/`

```text
Hexenwerk/
├── assets/
│   └── rooms/
│       └── sanctuary_hub.ron
├── docs/
│   └── ideas/
│       └── hexenwerk-mvp.md
├── src/
│   ├── domain/
│   │   ├── collision.rs
│   │   ├── error.rs
│   │   ├── level.rs
│   │   └── mod.rs
│   ├── game/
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
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Lizenz

Dual-lizenziert unter `MIT OR Apache-2.0`.
