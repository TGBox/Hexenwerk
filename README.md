# Hexenwerk

Eine eigenständige Rust-Adaption im Geiste von *Heretic* und *Hexen* – umgesetzt mit **Bevy 0.20**, modularen `RON`-Räumen und einem jederzeit umschaltbaren **Dual-Visual-Modus** (*2.5D-Sprites* ↔ *Low-Poly-3D*).

> **Aktueller Stand: v0.12.0 – Ausweich-Dash, Interaktive Fallen & Blut-Alchemist**
> **4 Heldenklassen** (neu: *Blut-Alchemist* mit *Seelen-Sense*, *Seuchen-Flakon* & *Blut-Lanze*), **Ausweich-Dash (`Shift`)** mit Unverwundbarkeits-Fenster, **2D-Raumkarte (`M`)** für Einzelräume & verbundene Etagen, **Boss-Boden-Telegraphie & Phase-2-Banner**, **Zerstörbare Props, geheime Runen-Schalter & Raum-Fallen**, **5 Artefakte** (neu: *Zeit-Sanduhr* `[V]` & *Phasen-Relikt* `[X]`), **6 Duo-Synergien** & **24 Relikte**, dazu **Roster 3.0** auf **7 Roguelite-Arenen**, **adaptives Musiksystem** und **Dark-Fantasy-Pixel-Art mit Leuchtmasken** ([Modding-Leitfaden](docs/modding-and-assets.md)).

## Voraussetzungen

- Rust 1.97+ (`rustup` empfohlen)
- Cargo

## Setup & Ausführen

```bash
cargo run
```

## Steuerung (v0.12.0)

- `WASD` / Pfeiltasten: Bewegen
- `Shift`: Ausweich-Dash (kurzer Tempo-Schub & I-Frames)
- `Maus`: Umsehen
- `Linke Maustaste`: Angreifen / Zaubern
- `1`–`3` / `Q` / Mausrad: Waffe wechseln
- `R`: Tome-of-Overdrive zünden (bei 100 % Ladung)
- `F`: *Quarz-Phiole* (Heilung)
- `G`: *Aegis-Siegel* (temporärer Schild)
- `C`: *Frost-Urne* (Flächen-Schaden & Verlangsamung)
- `V`: *Zeit-Sanduhr* (Verlangsamungsfeld für Gegner & Geschosse)
- `X`: *Phasen-Relikt* (Vorwärts-Teleport mit Schockwelle)
- `Tab`: Runen-, Synergie- & Status-Übersicht öffnen
- `M`: 2D-Raumkarte / Automap ein- und ausblenden
- `Leertaste`: Springen
- `E`: Mit Portal oder geheimem Runen-Schalter interagieren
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
