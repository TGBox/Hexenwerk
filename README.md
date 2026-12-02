# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: v0.10.0 – Adaptives Audio, Game Feel & Dark-Fantasy-Pixel-Art**
> Adaptives **Musik- & Ambience-System** (4 synchronisierte Ebenen: *Sanktuarium*, *Kampf*, *Boss* & *Overdrive* inkl. Sidechain-Ducking), spürbares **Game Feel** (Echtzeit-Hit-Stop, Richtungs-Trefferanzeige am Bildschirmrand, Lande-Kameraimpuls, Overdrive-FOV-Kick & Barrierefreiheit „Kamera-Wucht: Reduziert“), überarbeitete **64×64-Texturen, 48×48-Requisiten mit selektiven Leuchtmasken & 96×96-Waffen-Viewmodels** sowie modularisiertes HUD/Visuals. Basierend auf Stufe 2 – Meilenstein R5 (*Connector-Stitching*, *Altar der Ewigkeit*, *Fluchstufen 1–5*, *3 Heldenklassen*, *Endlos-Modus*, *Tages-Seed*, *Alchemie-Schrein* & *21 Relikte*, [Modding-Leitfaden](docs/modding-and-assets.md)).

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (Stufe 2 – R5)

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
│       ├── chamber_alchemist_vault.ron
│       ├── chamber_crypt_bridge.ron
│       ├── chamber_rune_library.ron
│       ├── sanctuary_hub.ron
│       ├── wing_belfry.ron
│       └── wing_catacombs.ron
├── docs/
│   ├── ideas/
│   │   └── hexenwerk-mvp.md
│   └── modding-and-assets.md
├── src/
│   ├── domain/
│   │   ├── audio_synth.rs
│   │   ├── collision.rs
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── error.rs
│   │   ├── level.rs
│   │   ├── mod.rs
│   │   ├── modifiers.rs
│   │   ├── music_synth.rs
│   │   ├── persistence.rs
│   │   ├── progression.rs
│   │   └── roguelite.rs
│   ├── game/
│   │   ├── audio.rs
│   │   ├── combat.rs
│   │   ├── enemy.rs
│   │   ├── enemy_fx.rs
│   │   ├── hud/
│   │   ├── level_loader.rs
│   │   ├── mod.rs
│   │   ├── persistence.rs
│   │   ├── player.rs
│   │   ├── state.rs
│   │   └── visuals/
│   ├── lib.rs
│   └── main.rs
├── tests/
│   ├── ecs_smoke.rs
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
