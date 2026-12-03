# Hexenwerk – Modding-, Asset-Override- & Stufe-2-Leitfaden

Dieses Dokument beschreibt die stabilen Asset-Override-Pfade, das datengetriebene `RON`-Raumformat sowie die vorbereiteten Architektur-Schnittstellen für den Übergang in **Stufe 2** (prozedurale Roguelite-Runs & Runen-/Alchemie-Synergien).

---

## 1. Optionale Asset-Overrides (`assets/overrides/`)

Hexenwerk erzeugt alle Texturen, 2.5D-Sprites, Low-Poly-Materialien und Retro-Soundeffekte beim Start prozedural. Sobald unter `assets/overrides/` eine passende Datei existiert, lädt das Spiel diese automatisch statt des prozeduralen Standard-Assets.

### Wand- & Bodentexturen (`assets/overrides/textures/<key>.png`)

| `MaterialTag` | Dateiname (`PNG`) | Verwendung |
| --- | --- | --- |
| `CathedralStone` | `cathedral_stone.png` | Kathedralen-Wände & Säulen |
| `CryptFloor` | `crypt_floor.png` | Steinböden & Emporen |
| `DarkWood` | `dark_wood.png` | Balken, Decken & Dachstühle |
| `MossyBrick` | `mossy_brick.png` | Feuchte Gewölbewände |
| `BronzeTrim` | `bronze_trim.png` | Verzierungen, Altäre & Ränder |
| `RuneStone` | `rune_stone.png` | Leuchtende Runenflächen |
| `Obsidian` | `obsidian.png` | Dunkle Boss-Altar-Flächen |

> Optional kann zu jeder Textur eine selektive Leuchtmaske `<key>_emissive.png` abgelegt werden (z. B. `rune_stone_emissive.png`), sodass nur leuchtende Runen oder Kerne im Dunkeln strahlen.

### Requisiten-, Pickup- & Gegner-Sprites (`assets/overrides/sprites/`)

- **Props & Pickups (`assets/overrides/sprites/<key>.png`):**
  - `brazier.png` (`Brazier`)
  - `stone_relic.png` (`StoneRelic`)
  - `acolyte_statue.png` (`AcolyteStatue`)
  - `mana_crystal_blue.png` (`ManaCrystalBlue`)
  - `mana_crystal_green.png` (`ManaCrystalGreen`)
  - `portal_frame.png` (`PortalFrame`)
  - `rune_target_dummy.png` (`RuneTargetDummy`)
  - `wing_seal.png` (`WingSeal`)
  - `destructible_urn.png` (`DestructibleUrn`)
  - `rune_crystal.png` (`RuneCrystal`)
  - `alchemical_barrel.png` (`AlchemicalBarrel`)
  - `rune_switch.png` (`RuneSwitch`)
- **Gegner (`assets/overrides/sprites/enemy_<key>.png`):**
  - `enemy_acolyte.png` (`Acolyte`)
  - `enemy_gargoyle_wisp.png` (`GargoyleWisp`)
  - `enemy_iron_golem.png` (`IronGolem`)
  - `enemy_plague_alchemist.png` (`PlagueAlchemist`)
  - `enemy_shadow_assassin.png` (`ShadowAssassin`)
  - `enemy_rune_summoner.png` (`RuneSummoner`)
  - `enemy_sanctuary_boss.png` (`SanctuaryBoss`)
  - `enemy_arch_alchemist.png` (`ArchAlchemist`)
  - `enemy_astral_archon.png` (`AstralArchon`)

> Sowohl für Requisiten (`<key>_emissive.png`) als auch für Gegner (`enemy_<key>_emissive.png`) werden optionale Leuchtmasken automatisch als `emissive_texture` gebunden.

- **2D-Waffen-Viewmodels (`assets/overrides/sprites/<key>_hud.png`):**
  - `iron_mace_hud.png` (`IronMace`)
  - `serpent_staff_hud.png` (`SerpentStaff`)
  - `bane_torch_hud.png` (`BaneTorch`)
  - `crystal_dagger_hud.png` (`CrystalDagger`)
  - `frost_shard_staff_hud.png` (`FrostShardStaff`)
  - `storm_grimoire_hud.png` (`StormGrimoire`)
  - `night_sickle_hud.png` (`NightSickle`)
  - `dusk_crossbow_hud.png` (`DuskCrossbow`)
  - `hex_censer_hud.png` (`HexCenser`)
  - `soul_scythe_hud.png` (`SoulScythe`)
  - `plague_flask_hud.png` (`PlagueFlask`)
  - `blood_lance_hud.png` (`BloodLance`)

### Sound-Overrides (`assets/overrides/sfx/<key>.{ogg,wav}`)

Für jedes `SfxId`-Ereignis prüft das Spiel zuerst `<key>.ogg` und anschließend `<key>.wav`:

- Kampf & Treffer: `melee_swing`, `spell_cast_blue`, `spell_cast_green`, `hit_confirm`, `enemy_defeated`, `player_hurt`
- Bewegung, Fallen & Welt-Ambience: `footstep_stone`, `footstep_wood`, `footstep_rune`, `dash_whoosh`, `torch_crackle`, `portal_hum`, `archway_whoosh`, `prop_shatter`, `hazard_trigger`, `switch_activate`
- Overdrive & Artefakte: `overdrive_activate`, `artifact_heal`, `artifact_shield`, `artifact_frost_nova`, `artifact_chrono`, `artifact_phase`
- Kampagne, Boss & UI: `mana_pickup`, `wing_seal_unlock`, `wing_seal_pickup`, `portal_enter`, `boss_phase_two`, `boss_volley`, `victory_fanfare`, `ui_click`
- Kreatur-Stimmen (`<kreatur>_<moment>`): `acolyte_{alert,windup,lurk,death}`, `wisp_{alert,windup,lurk,death}`, `golem_{alert,windup,lurk,death}`, `boss_{alert,windup,lurk,death}`, `alchemist_{alert,windup,lurk,death}`, `arch_alchemist_{alert,windup,lurk,death}`, `shadow_assassin_{alert,windup,lurk,death}`, `rune_summoner_{alert,windup,lurk,death}`, `astral_archon_{alert,windup,lurk,death}`

### Adaptive Musik-Overrides (`assets/overrides/music/<key>.{ogg,wav}`)

Das adaptive Musiksystem blendet vier synchronisierte Ebenen weich ineinander. Für jede Ebene prüft das Spiel zuerst `<key>.ogg` und anschließend `<key>.wav`:

- `sanctuary` – Ruhige Kathedralen-Orgel & Ambience im Sanktuarium und in Menüs
- `combat` – Treibende Kampf-Schleife (120 BPM) bei aktiven Gefechten
- `boss` – Intensive Boss-Musik (120 BPM) während der Wächter- und Erz-Alchemist-Kämpfe
- `overdrive` – Harmonische Überladungs-Spur (120 BPM), die bei aktivem *Tome-of-Overdrive* eingeblendet wird

---

## 2. Eigene `RON`-Räume (`assets/rooms/`)

Alle Räume unter `assets/rooms/*.ron` folgen der Struktur `RoomDefinition` (`src/domain/level.rs`) und werden beim Laden streng validiert:

- `id`, `title_de`: Eindeutige Raum-ID und deutscher HUD-Titel.
- `ambient_color`, `ambient_brightness`, `fog_color`, `fog_density`: Licht- und Nebelparameter.
- `player_spawn`, `player_yaw_deg`: Startposition und Blickwinkel.
- `solids`: Liste von `SolidBlock` (`min`, `max`, `material`, `blocks_movement`) mit zwingend `min < max` auf allen 3 Achsen.
- `lights`: Punktlichter (`TorchLightDef`) mit optionalem Fackelflackern.
- `props`: Requisiten, Mana-Kristalle, Portal-Rahmen oder Übungsziele (`PropSpawnDef`, eindeutige `id`).
- `enemies`: Gegner-Platzierungen (`EnemySpawnDef`, eindeutige `id`).
- `seal_reward`: Optional `Some((seal: Catacombs | Belfry, position: (x, y, z)))` für Flügel-Siegel.
- `portals`: Ziel-Portale (`PortalDef`, positive `half_extents`, eindeutige `id`).
- `connectors`: Typisierte Durchgangs-Sockets (`RoomConnector`) für Stufe 2.
- `hazards`: Optional interaktive Bodenfallen (`HazardDef`: `RuneSpikePlate`, `AcidPool`, `FlameJet` mit `radius`, `damage`, `cycle_secs`, `active_secs`).

### Minimales Beispiel (`custom_room.ron`)

```ron
(
    id: "custom_crypt",
    title_de: "Eigene Krypta",
    ambient_color: (0.28, 0.24, 0.34),
    ambient_brightness: 160.0,
    fog_color: (0.05, 0.04, 0.08),
    fog_density: 0.022,
    player_spawn: (0.0, 0.0, 6.0),
    player_yaw_deg: 0.0,
    solids: [
        (min: (-8.0, -0.5, -8.0), max: (8.0, 0.0, 8.0), material: CryptFloor, blocks_movement: true),
        (min: (-8.5, 0.0, -8.5), max: (-8.0, 5.0, 8.5), material: CathedralStone, blocks_movement: true),
    ],
    lights: [
        (position: (0.0, 3.6, 0.0), color: (1.0, 0.72, 0.42), intensity: 280000.0, range: 16.0, flicker_amplitude: 0.12),
    ],
    props: [],
    enemies: [],
    seal_reward: None,
    portals: [
        (
            id: "portal_return",
            label_de: "Sanktuarium",
            target_room: "sanctuary_hub",
            position: (0.0, 1.5, 6.5),
            half_extents: (1.5, 2.0, 1.5),
            required_seals: 0,
        ),
    ],
    connectors: [
        (id: "north_gate", position: (0.0, 0.0, -8.0), facing: North, width: 3.4, height: 3.8),
    ],
)
```

Zur Überprüfung bestehender Räume und Konnektoren dient die Integrations-Suite:

```bash
cargo test --test room_validation
```

---

## 3. Stufe 2 (Roguelite-Routenwahl, Schrein, Roster 2.0 & Synergien)

- **Verzweigter 7-Kammern-Pool & Endlos-Abstieg (`src/domain/roguelite.rs`):** `RunBlueprint::generate_for_loop` mischt deterministisch aus `wing_catacombs`, `wing_belfry`, `chamber_alchemist_vault`, `chamber_rune_library`, `chamber_crypt_bridge`, `chamber_bone_ossuary` und `chamber_astral_observatory`, bietet ab Kammer 2 jeweils 2 Pfade (`AppState::RunRoute`) mit unterschiedlichem Raum & Mutator und wählt per Seed zwischen *Sanktuarium-Wächter*, *Erz-Alchemist Vaelor* und *Astral-Archon* als Endboss. Nach einem Boss-Sieg erlaubt *Tiefer absteigen* den Übergang in Schleife 2+ (`RunState::descend_to_next_loop`) mit erhaltenen Runen sowie skalierenden Gegner-LP/Schaden.
- **Runen-Synergien 2.0 (`src/domain/modifiers.rs` & `Tab`-Übersicht):** 6 automatische Duo-Synergien (*Splittersturm*, *Blutrausch*, *Arkane Salve*, *Alchemie-Aegis*, *Seuchenstrudel*, *Zeitschub*) kombinieren komplementäre Relikte, werden auf Belohnungskarten vorab angezeigt und lassen sich im Lauf jederzeit per `Tab` einsehen.
- **Alchemie-Schrein & klassenspezifische Runen:** Pro geräumter Kammer erlaubt der Schrein genau einmal *Blut-Altar* (`-20 LP -> +1 Artefakt & +35 Mana`) oder *Runen-Schmiede* (`-30 Blau-/Grün-Mana -> Neu würfeln`); 8 der 24 Relikte sind exklusiv für *Eisenpriester*, *Runenhexe*, *Schattenjäger* bzw. *Blut-Alchemist*.
- **Kammer-Mutatoren (`ChamberMutator`):** Ab Kammer 2 können *Elite-Prüfung* (`+25 %` Gegner-LP, garantierte seltene+ Rune & Bonus-Artefakt), *Arkane Leylinie* (doppeltes Mana aus Kristallen, `+15 %` Gegnerschaden) oder *Blut-Finsternis* (`+30 %` Overdrive-Ladung, `+20 %` Gegnerschaden, dichterer roter Nebel) aktiv werden.
- **Konnektor-Stitching (`src/domain/level.rs` & `src/game/level_loader.rs`):** Jeder `RoomConnector` besitzt Richtung (`CardinalDirection`), Position und lichte Öffnung (`width`, `height`). `RoomDefinition::stitch_chain` verknüpft 2–3 kompatible `RON`-Module live entlang `STITCH_WALL_GAP = 1.0`, schneidet Durchgangs-Torbögen in beide Grenzwände (`subtract_doorway_from_solid`), setzt Schwellen-/Sturzblöcke samt Portal-Fackel und liefert `StitchedFloor` inkl. `FloorSegmentInfo` für die HUD-Minimap.
- **Altar der Ewigkeit & Fluchstufen (`src/domain/persistence.rs`):** `RogueliteStats.meta` (`MetaProgression`) speichert *Seelen-Essenz*, 5 dauerhafte Upgrades (`MetaUpgradeId`, jeweils Stufe `0..=3`) sowie freigeschaltete/aktive Fluchstufen (`AscensionSpec`, `0..=5`) abwärtskompatibel in `roguelite_stats.ron`.
- **Modifikatoren-Hooks (`src/domain/modifiers.rs` & `PlayerCombatState.modifiers`):** Datengetriebene `ModifierDef`-Stapel (`WeaponDamageMultiplier`, `FireCooldownMultiplier`, `ManaCostMultiplier`, `ArtifactPotencyMultiplier`, `OverdriveChargeMultiplier`, `ExtraProjectiles`, `LifeStealOnKill`, `ManaOnKill`, `FrostProcSecs`, `ChainLightningPct`, `IncomingDamageMultiplier`) skalieren Waffen, Artefakte, On-Hit/On-Kill-Synergien und erlittenen Schaden ohne Eingriff in die Kern-Simulation; bei leerem Modifikator-Stack bleiben alle MVP-Werte unverändert.

---

## 4. Lokale Einstellungen & Spielstände

Einstellungen (`settings.ron`), Kampagnen-Fortschritt (`campaign_save.ron`) und Roguelite-Statistiken (`roguelite_stats.ron`) werden mit Schema-Versionierung (`schema_version: 1`) atomar über `.tmp`-Dateien und automatische `.bak`-Sicherungen gespeichert:

- **Windows:** `%APPDATA%\Hexenwerk\`
- **macOS:** `~/Library/Application Support/Hexenwerk/`
- **Linux:** `$XDG_DATA_HOME/hexenwerk/` (bzw. `~/.local/share/hexenwerk/`)
- **Fallback (falls System-Variable fehlt):** `./saves/`
