//! Procedural dark-fantasy creature sprite generation with selective emissive masks.

use bevy::prelude::*;

use crate::domain::enemy::EnemyKind;

use super::canvas::{hash_px, Canvas};

/// Pixel dimensions of each procedural creature sprite (aspect matches `enemy_sprite_size`).
pub(super) const fn enemy_sprite_pixels(kind: EnemyKind) -> (u32, u32) {
    match kind {
        EnemyKind::Acolyte => (26, 52),
        EnemyKind::GargoyleWisp => (44, 44),
        EnemyKind::IronGolem => (36, 54),
        EnemyKind::PlagueAlchemist => (30, 52),
        EnemyKind::ShadowAssassin => (28, 52),
        EnemyKind::RuneSummoner => (30, 56),
        EnemyKind::SanctuaryBoss => (42, 60),
        EnemyKind::ArchAlchemist => (42, 60),
        EnemyKind::AstralArchon => (42, 60),
    }
}

/// Generates the albedo sprite and its emissive mask (only eyes, maws and cores glow).
pub(super) fn generate_enemy_sprite(kind: EnemyKind) -> (Image, Image) {
    let (w, h) = enemy_sprite_pixels(kind);
    let mut c = Canvas::new(w, h);
    match kind {
        EnemyKind::Acolyte => draw_acolyte(&mut c),
        EnemyKind::GargoyleWisp => draw_gargoyle_wisp(&mut c),
        EnemyKind::IronGolem => draw_iron_golem(&mut c),
        EnemyKind::PlagueAlchemist => draw_plague_alchemist(&mut c),
        EnemyKind::ShadowAssassin => draw_shadow_assassin(&mut c),
        EnemyKind::RuneSummoner => draw_rune_summoner(&mut c),
        EnemyKind::SanctuaryBoss => draw_sanctuary_boss(&mut c),
        EnemyKind::ArchAlchemist => draw_arch_alchemist(&mut c),
        EnemyKind::AstralArchon => draw_astral_archon(&mut c),
    }
    c.into_images()
}

/// Gaunt, too-tall hooded cultist: faceless hood, mismatched pinprick eyes, arms past the knees.
fn draw_acolyte(c: &mut Canvas) {
    let robe = [30, 20, 36];
    let robe_hi = [48, 34, 58];
    let skin = [128, 132, 112];
    let void = [4, 2, 6];

    // Robe body, slightly hunched forward.
    c.poly(
        &[(8.0, 14.0), (18.0, 14.0), (22.0, 46.0), (4.0, 46.0)],
        robe,
    );
    c.poly(
        &[(11.0, 16.0), (15.0, 16.0), (16.0, 44.0), (10.0, 44.0)],
        robe_hi,
    );
    // Long sleeved arms hang in front of the robe, almost to the hem.
    let sleeve = [40, 27, 48];
    c.line((7.5, 16.0), (3.0, 39.0), 3.5, 2.5, sleeve);
    c.line((18.5, 16.0), (23.0, 39.0), 3.5, 2.5, sleeve);
    // Tattered hem.
    for x in 4..23 {
        let len = 1 + (hash_px(x as u32, 7, 31) % 6) as i32;
        let taper = if x % 3 == 0 { 0 } else { 1 };
        c.line(
            (x as f32 + 0.5, 46.0),
            (x as f32 + 0.5 - 0.6, (46 + len - taper) as f32),
            1.0,
            1.0,
            robe,
        );
    }
    // Hood with pointed tip.
    c.ellipse(13.0, 10.0, 6.5, 7.5, robe);
    c.poly(&[(9.0, 6.0), (17.0, 6.0), (15.5, 0.0)], robe);
    c.ellipse(13.4, 12.0, 4.0, 5.0, void);
    // Mismatched pinprick eyes: one slightly lower and smaller.
    c.glow(11, 11, [236, 226, 255]);
    c.glow(12, 11, [150, 120, 190]);
    c.glow(15, 12, [236, 226, 255]);
    // Elongated fingers.
    for (hx, dir) in [(3.5_f32, -1.0_f32), (22.5, 1.0)] {
        for f in 0..3 {
            let off = f as f32 - 1.0;
            c.line(
                (hx + off * 0.8, 39.0),
                (hx + off * 1.4 + dir * 0.6, 45.5 + (f % 2) as f32),
                1.0,
                1.0,
                skin,
            );
        }
    }
    // Faint branded rune on the chest.
    c.glow_line((11.0, 23.0), (13.0, 27.0), 1.0, [110, 36, 150]);
    c.glow_line((15.0, 23.0), (13.0, 27.0), 1.0, [110, 36, 150]);
    c.weather(11, 0.35, 0.45);
    c.outline([8, 4, 10]);
}

/// Cracked stone gargoyle skull with gaping burning maw and torn bat wings.
fn draw_gargoyle_wisp(c: &mut Canvas) {
    let stone = [86, 80, 88];
    let stone_dark = [52, 48, 56];
    let membrane = [40, 30, 36];
    let ember = [255, 120, 30];
    let ember_hot = [255, 214, 120];

    // Wings: bones fanning out from the shoulders with ragged membranes between.
    for side in [-1.0_f32, 1.0] {
        let sx = 22.0 + side * 6.0;
        let tips = [
            (22.0 + side * 21.0, 4.0),
            (22.0 + side * 21.5, 15.0),
            (22.0 + side * 18.0, 25.0),
        ];
        let mut prev = (sx, 17.0);
        for (i, tip) in tips.iter().enumerate() {
            c.poly(&[(sx, 17.0), prev, *tip], membrane);
            if i == 0 {
                c.poly(&[(sx, 14.0), (sx, 20.0), *tip], membrane);
            }
            prev = *tip;
        }
        c.poly(&[(sx, 17.0), tips[2], (22.0 + side * 9.0, 26.0)], membrane);
        // Scalloped, torn trailing edge.
        for k in 0..4 {
            let fx = 22.0 + side * (9.0 + k as f32 * 3.4);
            c.clear_ellipse(fx, 27.5 - k as f32 * 2.2, 2.0, 2.6);
        }
        for k in 0..6 {
            let hx = (22.0 + side * (11.0 + (hash_px(k, side as u32, 5) % 9) as f32)) as i32;
            let hy = 9 + (hash_px(k, 3, 9) % 13) as i32;
            c.clear(hx, hy);
        }
        for tip in tips {
            c.line((sx, 16.0), tip, 1.6, 0.8, stone_dark);
        }
        // Horns.
        c.line(
            (22.0 + side * 6.0, 13.0),
            (22.0 + side * 9.0, 1.0),
            2.5,
            0.8,
            stone_dark,
        );
    }
    // Skull.
    c.ellipse(22.0, 19.0, 8.5, 9.0, stone);
    c.ellipse(22.0, 26.5, 6.5, 4.5, stone);
    // Hollow eye sockets with fire deep inside.
    for ex in [18.0, 26.0] {
        c.ellipse(ex, 17.5, 2.6, 2.4, [6, 3, 3]);
        c.glow_ellipse(ex, 18.0, 1.1, 1.0, ember_hot);
    }
    // Gaping maw with burning throat and fangs.
    c.ellipse(22.0, 26.5, 5.0, 4.0, [10, 3, 2]);
    c.glow_ellipse(22.0, 27.5, 3.2, 2.4, ember);
    c.glow_ellipse(22.0, 27.8, 1.6, 1.2, ember_hot);
    for fx in [18, 20, 24, 26] {
        c.set(fx, 23, [214, 204, 180]);
        c.set(fx, 24, [190, 180, 160]);
    }
    for fx in [19, 22, 25] {
        c.set(fx, 30, [214, 204, 180]);
        c.set(fx, 29, [190, 180, 160]);
    }
    // Glowing cracks across the skull.
    c.glow_line((15.0, 13.0), (18.0, 15.0), 1.0, [200, 70, 20]);
    c.glow_line((27.0, 11.0), (25.0, 14.0), 1.0, [200, 70, 20]);
    // Dripping flame tail.
    for (i, x) in [20.0_f32, 22.0, 24.0].iter().enumerate() {
        let len = 7.0 + i as f32 * 2.0 - (i as f32 - 1.0).abs() * 3.0;
        c.glow_line(
            (*x, 31.0),
            (*x + (i as f32 - 1.0) * 1.5, 31.0 + len),
            1.0,
            ember,
        );
    }
    c.weather(23, 0.45, 0.25);
    c.outline([10, 6, 8]);
}

/// Hunched rusted iron hulk with a sunken head, a single glowing slit and a caged heart.
fn draw_iron_golem(c: &mut Canvas) {
    let iron = [64, 62, 70];
    let iron_hi = [96, 94, 104];
    let rust = [98, 52, 30];
    let dark = [20, 18, 22];

    // Stumpy legs.
    c.poly(
        &[(11.0, 40.0), (16.0, 40.0), (16.5, 53.0), (10.0, 53.0)],
        iron,
    );
    c.poly(
        &[(20.0, 40.0), (25.0, 40.0), (26.0, 53.0), (19.5, 53.0)],
        iron,
    );
    // Massive arms reaching the floor.
    c.line((6.0, 20.0), (3.5, 44.0), 7.0, 5.5, iron);
    c.line((30.0, 20.0), (32.5, 44.0), 7.0, 5.5, iron);
    c.ellipse(4.0, 47.5, 4.5, 4.0, iron_hi);
    c.ellipse(32.0, 47.5, 4.5, 4.0, iron_hi);
    // Torso and hulking shoulders.
    c.poly(
        &[(7.0, 15.0), (29.0, 15.0), (25.0, 41.0), (11.0, 41.0)],
        iron,
    );
    c.ellipse(8.0, 18.0, 7.5, 6.5, iron_hi);
    c.ellipse(28.0, 18.0, 7.5, 6.5, iron_hi);
    // Head sunk between the shoulders.
    c.poly(
        &[(14.0, 9.0), (22.0, 9.0), (23.0, 20.0), (13.0, 20.0)],
        iron,
    );
    c.line((18.0, 11.0), (18.0, 18.5), 1.0, 1.0, [40, 6, 4]);
    c.glow_line((18.0, 11.5), (18.0, 17.5), 1.0, [255, 52, 24]);
    // Caged heart.
    c.ellipse(18.0, 29.0, 5.0, 5.0, dark);
    c.glow_ellipse(18.0, 29.5, 2.6, 2.6, [150, 22, 14]);
    c.glow(18, 29, [255, 96, 60]);
    for bx in [15, 18, 21] {
        c.line(
            (bx as f32 + 0.5, 23.5),
            (bx as f32 + 0.5, 34.5),
            1.0,
            1.0,
            iron_hi,
        );
    }
    // Rivets and rust streaks.
    for (rx, ry) in [(6, 16), (10, 15), (26, 15), (30, 16), (12, 37), (24, 37)] {
        c.set(rx, ry, [140, 136, 146]);
    }
    for k in 0..9 {
        let x = 9 + (hash_px(k, 1, 77) % 18) as i32;
        let y0 = 18 + (hash_px(k, 2, 77) % 16) as i32;
        let len = 2 + (hash_px(k, 3, 77) % 6) as i32;
        c.line(
            (x as f32 + 0.5, y0 as f32),
            (x as f32 + 0.5, (y0 + len) as f32),
            1.0,
            1.0,
            rust,
        );
    }
    c.weather(37, 0.4, 0.35);
    c.outline([8, 6, 8]);
}

/// Towering antlered warden: bone mask with five eyes, open ribcage around a burning core.
fn draw_sanctuary_boss(c: &mut Canvas) {
    let robe = [28, 16, 34];
    let robe_hi = [46, 28, 52];
    let bone = [188, 178, 154];
    let bone_dark = [120, 110, 92];
    let trim = [112, 82, 36];

    // Antlers.
    for side in [-1.0_f32, 1.0] {
        let base = (21.0 + side * 4.0, 9.0);
        let tip = (21.0 + side * 16.0, 0.5);
        c.line(base, tip, 2.2, 0.8, bone_dark);
        c.line(
            (21.0 + side * 9.0, 5.5),
            (21.0 + side * 10.0, 0.0),
            1.5,
            0.6,
            bone_dark,
        );
        c.line(
            (21.0 + side * 13.0, 3.0),
            (21.0 + side * 18.5, 4.5),
            1.2,
            0.6,
            bone_dark,
        );
    }
    // Long clawed arms.
    for side in [-1.0_f32, 1.0] {
        let hand = (21.0 + side * 19.0, 49.0);
        c.line((21.0 + side * 10.0, 23.0), hand, 4.0, 2.5, robe);
        for f in 0..4 {
            let spread = (f as f32 - 1.5) * 1.2;
            c.line(
                hand,
                (hand.0 + spread + side * 0.8, hand.1 + 5.5 - (f % 2) as f32),
                1.0,
                1.0,
                bone,
            );
        }
    }
    // Robe with tattered hem and dull gold trim.
    c.poly(
        &[(11.0, 21.0), (31.0, 21.0), (39.0, 56.0), (3.0, 56.0)],
        robe,
    );
    c.poly(
        &[(17.0, 24.0), (25.0, 24.0), (27.0, 54.0), (15.0, 54.0)],
        robe_hi,
    );
    c.line((11.0, 21.5), (3.5, 55.5), 1.0, 1.0, trim);
    c.line((31.0, 21.5), (38.5, 55.5), 1.0, 1.0, trim);
    for x in 3..40 {
        let len = 1 + (hash_px(x as u32, 9, 53) % 5) as i32;
        c.line(
            (x as f32 + 0.5, 56.0),
            (x as f32 + 0.5, (56 + len) as f32),
            1.0,
            1.0,
            robe,
        );
    }
    // Open ribcage around a burning core.
    c.ellipse(21.0, 31.5, 7.0, 6.5, [8, 3, 6]);
    c.glow_ellipse(21.0, 31.5, 3.2, 3.2, [190, 20, 40]);
    c.glow_ellipse(21.0, 31.5, 1.5, 1.5, [255, 150, 120]);
    for k in 0..4 {
        let y = 26.5 + k as f32 * 3.0;
        c.line((15.0, y), (19.0, y + 1.2), 1.0, 1.0, bone);
        c.line((27.0, y), (23.0, y + 1.2), 1.0, 1.0, bone);
    }
    c.line((21.0, 25.0), (21.0, 38.0), 1.0, 1.0, bone_dark);
    // Bone mask with five uneven eyes and a black slit mouth.
    c.ellipse(21.0, 13.0, 7.0, 9.0, bone);
    c.ellipse(21.0, 16.0, 5.0, 5.0, [168, 158, 136]);
    for (ex, ey) in [(18, 10), (24, 10), (21, 7), (17, 14), (25, 15)] {
        c.set(ex - 1, ey, [30, 8, 10]);
        c.set(ex + 1, ey, [30, 8, 10]);
        c.glow(ex, ey, [255, 64, 84]);
    }
    c.line((21.0, 17.5), (21.0, 21.5), 1.0, 1.0, [6, 2, 4]);
    c.weather(53, 0.3, 0.4);
    c.outline([6, 3, 8]);
}

/// Beaked plague alchemist in heavy oiled coat with emerald goggles and belt vials.
fn draw_plague_alchemist(c: &mut Canvas) {
    let coat = [26, 34, 28];
    let coat_hi = [44, 58, 46];
    let leather = [68, 50, 36];
    let mask = [152, 146, 128];

    c.poly(
        &[(8.0, 14.0), (22.0, 14.0), (26.0, 47.0), (4.0, 47.0)],
        coat,
    );
    c.poly(
        &[(12.0, 16.0), (18.0, 16.0), (19.0, 45.0), (11.0, 45.0)],
        coat_hi,
    );
    c.line((8.0, 17.0), (4.0, 38.0), 3.0, 2.4, coat);
    c.line((22.0, 17.0), (26.0, 38.0), 3.0, 2.4, coat);
    c.line((7.0, 29.0), (23.0, 29.0), 2.0, 2.0, leather);
    c.ellipse(15.0, 10.0, 6.5, 6.5, coat);
    c.ellipse(15.0, 11.5, 4.5, 4.5, mask);
    c.poly(&[(13.0, 12.0), (17.0, 12.0), (15.0, 17.5)], mask);
    c.glow(12, 10, [110, 255, 130]);
    c.glow(13, 10, [180, 255, 195]);
    c.glow(17, 10, [180, 255, 195]);
    c.glow(18, 10, [110, 255, 130]);
    c.glow(15, 29, [95, 240, 120]);
    c.glow(15, 30, [95, 240, 120]);
    c.weather(71, 0.32, 0.42);
    c.outline([5, 8, 6]);
}

/// Arch-Alchemist Vaelor: towering sovereign mantle, crucible pylons, and 3 toxic eyes.
fn draw_arch_alchemist(c: &mut Canvas) {
    let coat = [20, 28, 22];
    let coat_hi = [38, 54, 42];
    let bronze = [108, 86, 48];
    let bone = [184, 178, 152];

    c.poly(
        &[(9.0, 20.0), (33.0, 20.0), (40.0, 57.0), (2.0, 57.0)],
        coat,
    );
    c.poly(
        &[(16.0, 23.0), (26.0, 23.0), (28.0, 54.0), (14.0, 54.0)],
        coat_hi,
    );
    c.line((10.0, 22.0), (4.0, 54.0), 2.0, 1.5, bronze);
    c.line((32.0, 22.0), (38.0, 54.0), 2.0, 1.5, bronze);
    // Twin shoulder crucible pylons
    c.poly(
        &[(6.0, 13.0), (11.0, 13.0), (12.0, 23.0), (6.0, 23.0)],
        bronze,
    );
    c.poly(
        &[(31.0, 13.0), (36.0, 13.0), (36.0, 23.0), (30.0, 23.0)],
        bronze,
    );
    // Chest core
    c.ellipse(21.0, 31.5, 6.0, 5.5, [6, 10, 8]);
    c.glow_ellipse(21.0, 31.5, 2.4, 2.4, [65, 235, 115]);
    // Crowned plague skull
    c.ellipse(21.0, 12.5, 6.8, 8.0, bone);
    c.poly(&[(18.0, 15.0), (24.0, 15.0), (21.0, 22.0)], bone);
    for (ex, ey) in [(18, 11), (24, 11), (21, 8)] {
        c.glow(ex, ey, [120, 255, 145]);
    }
    c.weather(89, 0.30, 0.38);
    c.outline([4, 8, 5]);
}

/// Agile hooded shadow assassin with twin crescent daggers and piercing violet eyes.
fn draw_shadow_assassin(c: &mut Canvas) {
    let cloak = [18, 16, 26];
    let cloak_hi = [34, 30, 46];
    let steel = [118, 126, 146];
    let scarf = [68, 22, 42];

    c.poly(
        &[(8.0, 15.0), (20.0, 15.0), (24.0, 47.0), (4.0, 47.0)],
        cloak,
    );
    c.poly(
        &[(11.0, 16.0), (17.0, 16.0), (18.0, 44.0), (10.0, 44.0)],
        cloak_hi,
    );
    // Tucked arms & curved daggers
    c.line((8.0, 18.0), (3.0, 32.0), 2.5, 2.0, cloak);
    c.line((20.0, 18.0), (25.0, 32.0), 2.5, 2.0, cloak);
    c.line((3.0, 32.0), (1.0, 44.0), 2.0, 1.0, steel);
    c.line((25.0, 32.0), (27.0, 44.0), 2.0, 1.0, steel);
    // Hood & scarf
    c.ellipse(14.0, 10.5, 5.8, 6.2, cloak);
    c.rect(9, 13, 19, 17, scarf);
    c.ellipse(14.0, 11.0, 3.6, 3.8, [4, 2, 6]);
    c.glow(12, 11, [208, 118, 255]);
    c.glow(16, 11, [208, 118, 255]);
    c.weather(101, 0.28, 0.38);
    c.outline([6, 4, 10]);
}

/// Arcane rune summoner wearing vaulted indigo mantle, horned crown, and glowing focus sigil.
fn draw_rune_summoner(c: &mut Canvas) {
    let robe = [24, 24, 48];
    let robe_hi = [44, 44, 82];
    let bronze = [126, 98, 46];
    let void = [6, 6, 14];

    c.poly(
        &[(8.0, 16.0), (22.0, 16.0), (26.0, 52.0), (4.0, 52.0)],
        robe,
    );
    c.poly(
        &[(12.0, 18.0), (18.0, 18.0), (19.0, 50.0), (11.0, 50.0)],
        robe_hi,
    );
    c.line((8.5, 19.0), (4.0, 38.0), 3.0, 2.5, robe);
    c.line((21.5, 19.0), (26.0, 38.0), 3.0, 2.5, robe);
    // Shoulder bronze mantle & chest rune
    c.rect(7, 15, 23, 19, bronze);
    c.glow_ellipse(15.0, 29.0, 2.2, 2.2, [95, 195, 255]);
    // Hood + tall rune horns
    c.ellipse(15.0, 10.5, 6.0, 6.5, robe);
    c.line((10.0, 8.0), (6.0, 2.0), 2.2, 1.0, bronze);
    c.line((20.0, 8.0), (24.0, 2.0), 2.2, 1.0, bronze);
    c.ellipse(15.0, 11.5, 3.8, 4.0, void);
    c.glow(13, 11, [120, 225, 255]);
    c.glow(17, 11, [120, 225, 255]);
    c.weather(113, 0.30, 0.40);
    c.outline([5, 6, 14]);
}

/// Astral Archon: levitating celestial sovereign in deep indigo plates with cyan halo and three star eyes.
fn draw_astral_archon(c: &mut Canvas) {
    let armor = [22, 24, 46];
    let armor_hi = [46, 52, 92];
    let bronze = [132, 108, 54];
    let void = [6, 6, 16];

    // Draped celestial robe & flared wing fins
    c.poly(
        &[(12.0, 18.0), (30.0, 18.0), (35.0, 56.0), (7.0, 56.0)],
        armor,
    );
    c.poly(
        &[(17.0, 20.0), (25.0, 20.0), (27.0, 54.0), (15.0, 54.0)],
        armor_hi,
    );
    // Swept astral wing blades
    c.poly(&[(12.0, 20.0), (2.0, 10.0), (6.0, 32.0)], armor_hi);
    c.poly(&[(30.0, 20.0), (40.0, 10.0), (36.0, 32.0)], armor_hi);
    c.line((11.0, 21.0), (3.0, 12.0), 1.5, 1.0, bronze);
    c.line((31.0, 21.0), (39.0, 12.0), 1.5, 1.0, bronze);
    // Star core in torso
    c.ellipse(21.0, 30.0, 5.5, 5.5, void);
    c.glow_ellipse(21.0, 30.0, 2.3, 2.3, [120, 225, 255]);
    // Crowned astral helm
    c.ellipse(21.0, 11.5, 6.5, 7.5, armor_hi);
    c.line((15.0, 7.0), (11.0, 1.0), 2.5, 1.0, bronze);
    c.line((27.0, 7.0), (31.0, 1.0), 2.5, 1.0, bronze);
    c.ellipse(21.0, 12.5, 4.2, 4.5, void);
    for (ex, ey) in [(19, 12), (23, 12), (21, 9)] {
        c.glow(ex, ey, [155, 240, 255]);
    }
    c.weather(131, 0.28, 0.36);
    c.outline([5, 6, 14]);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::game::visuals::enemy_sprite_size;

    #[test]
    fn creature_sprites_are_dark_silhouettes_with_glowing_eyes_only() {
        for kind in EnemyKind::ALL {
            let (albedo, mask) = generate_enemy_sprite(kind);
            let (w, h) = enemy_sprite_pixels(kind);
            let size = enemy_sprite_size(kind);
            assert!(
                ((w as f32 / h as f32) - size.x / size.y).abs() < 0.05,
                "{kind:?} sprite pixels distorted"
            );
            let albedo = albedo.data.unwrap_or_default();
            let mask = mask.data.unwrap_or_default();
            assert_eq!(albedo.len(), (w * h * 4) as usize);
            assert_eq!(mask.len(), albedo.len());

            let mut opaque = 0;
            let mut glowing = 0;
            for (px, gl) in albedo
                .as_chunks::<4>()
                .0
                .iter()
                .zip(mask.as_chunks::<4>().0.iter())
            {
                let lit = gl[0] > 0 || gl[1] > 0 || gl[2] > 0;
                if px[3] > 0 {
                    opaque += 1;
                }
                if lit {
                    glowing += 1;
                    assert!(px[3] > 0, "{kind:?} glows outside its silhouette");
                }
            }
            assert!(
                opaque > (w * h) as usize / 5,
                "{kind:?} silhouette too thin"
            );
            assert!(glowing > 0, "{kind:?} has no glowing eyes");
            assert!(
                glowing * 8 < opaque,
                "{kind:?} glows too much ({glowing}/{opaque})"
            );
        }
    }

    #[test]
    #[ignore = "writes preview images for manual inspection"]
    fn dump_creature_sprites() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sprite_preview");
        std::fs::create_dir_all(&dir).ok();
        for kind in EnemyKind::ALL {
            let (albedo, mask) = generate_enemy_sprite(kind);
            let (w, h) = enemy_sprite_pixels(kind);
            for (name, img) in [("albedo", albedo), ("glow", mask)] {
                let mut bytes = format!("{w} {h}\n").into_bytes();
                bytes.extend(img.data.unwrap_or_default());
                std::fs::write(dir.join(format!("{}_{name}.raw", kind.key())), bytes).ok();
            }
        }
    }
}
