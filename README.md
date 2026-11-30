# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: Stufe 1 – Meilenstein M2**
> Klassenwahl (*Eisenpriester* & *Runenhexe*), 6 klassenspezifische Waffen (Nahkampf, Projektile, Fächer-Salven, Flächen-Explosion, Hitscan-Blitz), Doppel-Mana (*Blau* & *Grün*) mit Manakristallen, zerstörbare Übungs-Akolythen mit Treffer-Feedback (Kamera-Shake, Hitmarker, Funken, Waffen-Animation), 2D/3D-Waffen-Viewmodels (`F2`) sowie Vollbild-/Fenster-Umschaltung (`F11`).

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (Meilenstein M2)

- `WASD` / Pfeiltasten: Bewegen
- `Maus`: Umsehen
- `Linke Maustaste`: Angreifen / Zaubern
- `1`–`3` / `Q` / Mausrad: Waffe wechseln
- `Leertaste`: Springen
- `E`: Mit Portal interagieren
- `F2`: Grafikmodus live umschalten (*2.5D-Sprites* ↔ *Low-Poly-3D*)
- `F11`: Zwischen Fenster- und Vollbildmodus umschalten
- `Esc`: Pause-Menü

## Framework & Architektur

- **Engine:** Bevy 0.20 (`src/game/`)
- **Reine Spiellogik:** Bevy-freies Domain-Modul (`src/domain/`) für Raum-Validierung, Kollision, Klassen, Waffen und Treffergeometrie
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
│   │   ├── combat.rs
│   │   ├── error.rs
│   │   ├── level.rs
│   │   └── mod.rs
│   ├── game/
│   │   ├── combat.rs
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
