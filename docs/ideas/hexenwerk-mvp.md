# Hexenwerk – Produktkonzept (Idea One-Pager)

## Problem Statement
>
> *Wie erschaffen wir mit Rust & Bevy einen unverwechselbaren Dark-Fantasy-Einzelspieler-FPS, der den schnellen Zauber-Kampf von Heretic mit Klassen und Hub-Atmosphäre aus Hexen verbindet, per Knopfdruck zwischen 2.5D-Sprites und Low-Poly-3D umschaltet – und von einem kompakten, hochpolierten MVP nahtlos in einen wiederspielbaren Roguelite-Modus (Stufe 2) wächst?*

---

## Recommended Direction: Vertical Slice „Hexen-Kampf“ (Stufe 1 → Stufe 2)

**Hexenwerk** ist ein eigenständiger, sofort spielbarer Dark-Fantasy-Boomer-Shooter in Rust (**Bevy 0.20**, Desktop-First für Windows/Linux/macOS, Einzelspieler, Open Source / itch.io-tauglich) ohne Abhängigkeit von urheberrechtlich geschützten Original-WAD-Dateien.

Im **MVP (Stufe 1)** liefern wir ein atmosphärisch rundes **Vertical Slice**: ein zentrales **Sanktuarium als Hub** ohne Backtracking-Irrgarten, verbunden mit **zwei kompakten Flügeln** (*Katakomben* & *Glockenturm*) sowie einem freischaltbaren **Boss-Altar**. Spieler wählen zwischen **zwei radikal gegensätzlichen Klassen** – **Eisenpriester** (wuchtiger Nahkampf & Bann-Magie) und **Runenhexe** (schnelle Kristall-Salven & Frost/Blitz-Zauber) –, nutzen das klassische **Doppel-Mana (Blau & Grün)**, zünden einen durch aggressives Kämpfen aufladbaren **Tome-of-Overdrive** (der jede Waffe samt Sound und Raumlicht temporär überlädt) und setzen **3 tragbare Inventar-Artefakte** ein.

Als unverwechselbares Stil-Feature lässt sich jederzeit per Hotkey (`F2`) oder Menü nahtlos zwischen **2.5D-Retro-Sprites** und **Retro-Low-Poly-3D** umschalten – gespeist aus einer einzigen, datengetriebenen Asset-Pipeline („Single Source of Truth“). Weil alle Räume als modulare `RON`-Templates mit Höhenstufen und typisierten Raum-Konnektoren gebaut sind, wächst genau dieses Fundament in **Stufe 2** ohne Engine-Neubau in einen **Roguelite-Modus mit prozeduralen Runs und Alchemie-/Runen-Synergien**.

---

## Key Assumptions to Validate

- [ ] **Spielgefühl trägt (Dealbreaker):** Das Basis-Gunplay (Bewegung, Projektil-Tempo, Nahkampf-Wucht, Treffer-Feedback, Overdrive-Schub) macht bereits mit prozeduralen/stilisierten Assets in den ersten 2 Minuten spürbar Spaß.
  - *Validierung:* Spieltest von Meilenstein M2/M3 mit beiden Klassen in einem einzelnen Kampfraum, bevor weiterer Content gebaut wird.
- [ ] **Dual-Visual-Mode bleibt wartbar (Dealbreaker):** Ein einzelnes Datenmodell (`VisualId` + prozedurale/austauschbare Pipeline) versorgt sowohl den 2.5D-Sprite-Modus als auch den Low-Poly-3D-Modus konsistent, ohne den Entwicklungsaufwand zu verdoppeln.
  - *Validierung:* Live-Toggle (`F2`) ab Meilenstein M1 für Props, Pickups und Waffen-Viewmodel implementieren und prüfen, ob beide Modi visuell lesbar bleiben.
- [ ] **Modulare `RON`-Räume erzeugen Kathedralen-Atmosphäre:** Höhenstufen, Treppen, Säulen, dynamische Fackel-Lichter, Nebel und Pixel-Texturen wirken wie Dark Fantasy statt grauer Prototyp-Boxen.
  - *Validierung:* Visuelle Abnahme des *Sanktuarium-Hubs* am Ende von M1.
- [ ] **Overdrive löst das „Elixir-Syndrom“:** Durch aktives Aufladen im Kampf statt seltenem Item-Drop nutzen Spieler die Waffen-Überladung regelmäßig und taktisch.
  - *Validierung:* Playtest-Beobachtung in M3/M4 (Nutzungsfrequenz pro Flügel-Durchlauf).

---

## MVP Scope (Stufe 1 – Vertical Slice)

### Im MVP enthalten

- **2 spielbare Klassen** mit spürbar unterschiedlichem Spielstil:
  - **Eisenpriester:** *Streitkolben* (Starter), *Schlangenstab* (Blaues Mana), *Bann-Fackel* (Grünes Mana)
  - **Runenhexe:** *Kristalldolch* (Starter), *Eissplitter-Stab* (Blaues Mana), *Blitz-Grimoire* (Grünes Mana)
- **Tome-of-Overdrive:** Aktiver Auflade-Balken durch Kampf-Treffer; jede der 6 Waffen hat eine spürbar veränderte Overdrive-Variante inkl. Licht-/Audio-Effekt.
- **3 gemeinsame Inventar-Artefakte:** *Quarz-Phiole* (Heilung), *Aegis-Siegel* (temporärer Schild), *Frost-Urne* (Flächen-Verlangsamung/Schaden).
- **Kompakte Hub-Struktur (4 `RON`-Karten):** *Sanktuarium (Hub)*, *Flügel I: Katakomben*, *Flügel II: Glockenturm*, *Boss-Altar* (freigeschaltet durch die 2 Flügel-Siegel).
- **Gegner-Roster:** 3 klar lesbare Standard-Gegner (*Akolyth*, *Gargoyle-Irrlicht*, *Eisengolem*) + 1 mehrphasiger *Sanktuarium-Boss*.
- **Dual-Visual-Mode (`F2`):** Live-Umschaltung zwischen *2.5D-Billboard-Sprites + 2D-Waffen-HUD* und *Low-Poly-3D-Meshes + 3D-Waffen-Viewmodel*.
- **Polish-Grundausstattung:** Deutsche UI-Texte, Hauptmenü, Klassenwahl, Pause- & Einstellungsmenü (Maus-Empfindlichkeit, FOV, Lautstärke, Grafik-Modus), prozedurale Retro-SFX mit `.ogg`-Override-Unterstützung, lokales Speichern des Hub-Fortschritts.

### Brücke zu Stufe 2 (Architektonisch vorbereitet)

- `RoomConnector`-Sockets in den `RON`-Raum-Templates für den späteren Roguelite-Dungeon-Generator.
- Datengetriebene Modifikatoren-Hooks an Waffen/Artefakten für spätere Alchemie-/Runen-Synergien.
- Dokumentierte `assets/`-Ordnerstruktur für Community-Asset-Packs und Custom-Räume.

---

## Not Doing (and Why)

- **Kein Original-WAD-Import (`HERETIC.WAD` / `HEXEN.WAD`)** – Vermeidet urheberrechtliche Hürden, Doom-BSP-Altsystem-Komplexität und garantiert sofortige Spielbarkeit ohne Originaldateien.
- **Kein Multiplayer / Koop / Netcode** – Vervielfacht Architektur- und Testaufwand; der Fokus liegt zu 100 % auf einem herausragenden Einzelspieler-Erlebnis.
- **Kein Roguelite-Generator & kein Alchemie-Crafting im MVP** – Kommt gezielt in **Stufe 2**, sobald das Kern-Kampfgefühl und das Raum-Format im MVP bewiesen sind.
- **Kein Web/WASM-Target im MVP** – Desktop-First (Windows/Linux/macOS) vermeidet WebGL2-/Audio-/Dateisystem-Sonderfälle während der Kernentwicklung.
- **Keine schwere 3D-Rigid-Body-Physik-Engine (`avian3d`/`rapier`)** – Boomer-Shooter spielen sich mit maßgeschneiderter kinematischer Zylinder-/AABB-Kollision samt Treppen-Step-Up deutlich knackiger, kompilieren schneller und bleiben voll deterministisch testbar.
- **Kein In-Game-Level-Editor oder Modding-GUI im MVP** – Menschenlesbare `RON`-Dateien mit Validierung reichen für MVP und frühe Community-Beiträge völlig aus.
- **Keine verschlungenen Hexen-Multi-Map-Schalter-Irrgärten** – Klare Siegel-Ziele pro Flügel bewahren die Hub-Atmosphäre ohne Orientierungsfrust.

---

## Beschlossene Start-Entscheidungen

- **Open-Source-Lizenz:** `MIT OR Apache-2.0` (Standard im Rust-/Bevy-Ökosystem).
- **Umsetzungsstrategie:** Schrittweise Meilensteine M1–M6, beginnend mit **Meilenstein M1 (Bevy-Fundament, Sanktuarium-Hub & Dual-Visual-Toggle `F2`)**.
