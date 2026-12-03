//! Procedural dark-fantasy wall textures, props, projectiles, and 2D weapon HUD viewmodels.

use bevy::prelude::*;

use crate::domain::combat::WeaponId;
use crate::domain::level::{MaterialTag, PropVisualKind};

use super::canvas::{hash_px, Canvas};
use super::spawners::ProjectileVisualKind;

/// Generates a 64x64 seamlessly tileable gothic texture and an optional selective emissive mask.
pub(super) fn generate_wall_texture(tag: MaterialTag) -> (Image, Option<Image>) {
    let size = 64_u32;
    let mut c = Canvas::new(size, size);

    for y in 0..size {
        for x in 0..size {
            let noise = (hash_px(x, y, tag as u32 + 13) % 15) as i16 - 7;
            match tag {
                MaterialTag::CathedralStone => {
                    let row = y / 16;
                    let offset = if row % 2 == 0 { 0 } else { 16 };
                    let bx = (x + offset) % 32;
                    let by = y % 16;
                    let block_id = ((x + offset) / 32) + row * 2;
                    let block_tint = (hash_px(block_id, row, 71) % 13) as i16 - 6;
                    let mortar = by == 0 || bx == 0;
                    let crack =
                        (bx == 11 && (3..=9).contains(&by)) || (bx == 12 && (8..=13).contains(&by));
                    let rgb = if mortar || crack {
                        [24, 22, 28]
                    } else if by == 1 || bx == 1 {
                        [94 + block_tint, 91 + block_tint, 102 + block_tint]
                    } else if by == 15 || bx == 31 {
                        [50 + block_tint, 48 + block_tint, 56 + block_tint]
                    } else {
                        [74 + block_tint, 71 + block_tint, 82 + block_tint]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise));
                }
                MaterialTag::CryptFloor => {
                    let tx = x % 16;
                    let ty = y % 16;
                    let tile_x = x / 16;
                    let tile_y = y / 16;
                    let checker = (tile_x + tile_y) % 2 == 0;
                    let mortar = tx == 0 || ty == 0;
                    let corner_wear = (tx + ty <= 2) || (tx >= 14 && ty >= 14);
                    let moss_crevice =
                        (tx <= 1 || ty <= 1) && hash_px(x / 2, y / 2, 303).is_multiple_of(5);
                    let rgb = if mortar {
                        [18, 16, 22]
                    } else if moss_crevice {
                        [34, 52, 34]
                    } else if corner_wear {
                        [34, 32, 40]
                    } else if checker {
                        [58, 54, 64]
                    } else {
                        [46, 44, 54]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise));
                }
                MaterialTag::DarkWood => {
                    let plank_idx = x / 8;
                    let px_in = x % 8;
                    let plank_tint = (hash_px(plank_idx, 3, 91) % 11) as i16 - 5;
                    let grain = (hash_px(x, (y + plank_idx * 5) / 5, 99) % 12) as i16 - 6;
                    let iron_band = (16..=18).contains(&y) || (48..=50).contains(&y);
                    let rivet = (y == 17 || y == 49) && (px_in == 2 || px_in == 5);
                    let seam = px_in == 0;
                    let rgb = if rivet {
                        [112, 114, 126]
                    } else if iron_band {
                        [42, 44, 50]
                    } else if seam {
                        [22, 14, 10]
                    } else if px_in == 1 {
                        [74 + plank_tint, 48 + plank_tint / 2, 28]
                    } else {
                        [
                            58 + plank_tint + grain,
                            37 + (plank_tint + grain) / 2,
                            22 + grain / 3,
                        ]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise / 2));
                }
                MaterialTag::MossyBrick => {
                    let row = y / 8;
                    let offset = if row % 2 == 0 { 0 } else { 8 };
                    let bx = (x + offset) % 16;
                    let by = y % 8;
                    let mortar = by == 0 || bx == 0;
                    let near_mortar = by <= 1 || bx <= 1 || by == 7;
                    let moss_cluster = hash_px(x / 2, y / 2, 42).is_multiple_of(4) && near_mortar;
                    let drip = (x == 19 || x == 45) && hash_px(x, y / 3, 88).is_multiple_of(3);
                    let rgb = if mortar {
                        [20, 24, 20]
                    } else if moss_cluster {
                        [46, 86, 44]
                    } else if drip {
                        [34, 40, 34]
                    } else if by == 1 {
                        [78, 82, 74]
                    } else {
                        [60, 64, 58]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise));
                }
                MaterialTag::BronzeTrim => {
                    let border = !(4..=59).contains(&x) || !(4..=59).contains(&y);
                    let inner_bevel = (x == 5 || x == 58) && (5..=58).contains(&y)
                        || (y == 5 || y == 58) && (5..=58).contains(&x);
                    let rivet = (x == 8 || x == 55) && (y == 8 || y == 55);
                    let dx = (x as i32 - 32).abs();
                    let dy = (y as i32 - 32).abs();
                    let filigree =
                        (dx + dy == 16) || (dx == 0 && dy <= 12) || (dy == 0 && dx <= 12);
                    let rgb = if rivet || inner_bevel {
                        [194, 152, 82]
                    } else if border {
                        [82, 56, 26]
                    } else if filigree {
                        [168, 126, 62]
                    } else {
                        [124, 88, 42]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise / 2));
                }
                MaterialTag::RuneStone => {
                    // Dark carved ashlar masonry blocks with subtle recessed runic glyphs
                    let row = y / 32;
                    let offset = if row % 2 == 0 { 0 } else { 32 };
                    let bx = ((x + offset) % 64) as i32;
                    let by = (y % 32) as i32;
                    let mortar = bx == 0 || by == 0;
                    let bevel_hi = by == 1 || bx == 1;
                    let gx = bx - 32;
                    let gy = by - 16;
                    let rune = (gx == 0 && (-7..=7).contains(&gy))
                        || (gy == -3 && (-4..=4).contains(&gx))
                        || (gy == 3 && (-3..=3).contains(&gx))
                        || ((gx.abs() + gy.abs()) == 6 && gx.abs() <= 3 && gy.abs() <= 3);
                    if rune {
                        c.glow(x as i32, y as i32, [64, 165, 224]);
                    } else if mortar {
                        c.set(x as i32, y as i32, [18, 20, 26]);
                    } else if bevel_hi {
                        c.set(x as i32, y as i32, shift_rgb([56, 60, 74], noise / 2));
                    } else {
                        c.set(x as i32, y as i32, shift_rgb([36, 38, 48], noise));
                    }
                }
                MaterialTag::Obsidian => {
                    let tx = x % 32;
                    let ty = y % 32;
                    let bevel = tx == 0 || ty == 0;
                    let vein = ((x * 2 + y) % 29 == 0) || ((x + y * 3) % 37 == 0);
                    let glint = (x + y * 2) % 19 == 0 && hash_px(x, y, 55).is_multiple_of(3);
                    let rgb = if bevel {
                        [14, 12, 20]
                    } else if glint {
                        [76, 58, 108]
                    } else if vein {
                        [46, 36, 66]
                    } else {
                        [24, 20, 32]
                    };
                    c.set(x as i32, y as i32, shift_rgb(rgb, noise / 2));
                }
            }
        }
    }

    if tag == MaterialTag::RuneStone {
        let (albedo, glow) = c.into_images();
        (albedo, Some(glow))
    } else {
        (c.into_albedo_image(), None)
    }
}

fn shift_rgb(base: [i16; 3], delta: i16) -> [u8; 3] {
    [
        (base[0] + delta).clamp(0, 255) as u8,
        (base[1] + delta).clamp(0, 255) as u8,
        (base[2] + delta).clamp(0, 255) as u8,
    ]
}

/// Generates a 48x48 dark-fantasy prop sprite and its selective emissive glow mask.
pub(super) fn generate_prop_sprite(kind: PropVisualKind) -> (Image, Image) {
    let mut c = Canvas::new(48, 48);
    let stone_dark = [52, 50, 58];
    let stone = [84, 80, 92];
    let stone_hi = [114, 110, 124];
    let bronze_dark = [92, 62, 28];
    let bronze = [142, 98, 44];
    let bronze_hi = [194, 146, 72];

    match kind {
        PropVisualKind::Brazier => {
            // Tripod iron legs + riveted bronze bowl
            c.line((17.0, 28.0), (13.0, 45.0), 3.0, 2.0, stone_dark);
            c.line((31.0, 28.0), (35.0, 45.0), 3.0, 2.0, stone_dark);
            c.line((24.0, 29.0), (24.0, 45.0), 3.0, 2.4, stone);
            c.poly(
                &[(10.0, 21.0), (38.0, 21.0), (33.0, 29.0), (15.0, 29.0)],
                bronze_dark,
            );
            c.rect(11, 21, 36, 23, bronze);
            c.rect(13, 21, 34, 22, bronze_hi);
            for rx in [14, 20, 27, 33] {
                c.set(rx, 25, bronze_hi);
            }
            // Coals + layered roaring flames (selective glow)
            c.glow_ellipse(24.0, 20.0, 9.5, 3.0, [215, 62, 18]);
            c.glow_ellipse(24.0, 14.5, 8.0, 7.0, [238, 92, 22]);
            c.glow_ellipse(24.0, 12.0, 5.5, 6.5, [255, 168, 42]);
            c.glow_ellipse(24.0, 13.5, 2.8, 4.2, [255, 242, 164]);
            c.glow_line((20.0, 10.0), (18.0, 4.0), 1.6, [255, 150, 38]);
            c.glow_line((25.0, 9.0), (24.5, 2.0), 1.8, [255, 212, 96]);
            c.glow_line((29.0, 11.0), (31.0, 5.0), 1.4, [255, 140, 32]);
        }
        PropVisualKind::StoneRelic => {
            // Weathered gothic plinth + ornate chalice & glowing ember core
            c.dither_rect(14, 41, 33, 46, stone_dark, [42, 40, 48]);
            c.rect(17, 29, 30, 41, stone);
            c.rect(15, 27, 32, 29, stone_hi);
            c.rect(19, 23, 28, 27, bronze);
            c.poly(
                &[(16.0, 14.0), (32.0, 14.0), (28.0, 23.0), (20.0, 23.0)],
                bronze_hi,
            );
            c.glow_ellipse(24.0, 13.5, 5.0, 5.0, [230, 98, 28]);
            c.glow_ellipse(24.0, 13.5, 2.6, 2.6, [255, 228, 128]);
            c.glow_rect(23, 33, 24, 37, [245, 135, 42]);
        }
        PropVisualKind::AcolyteStatue => {
            // Mossy carved cathedral statue with hooded cowl & faint twin ember eyes
            c.dither_rect(12, 39, 35, 46, stone_dark, [42, 40, 48]);
            c.rect(14, 38, 33, 40, stone_hi);
            c.poly(
                &[(16.0, 17.0), (32.0, 17.0), (34.0, 38.0), (14.0, 38.0)],
                stone,
            );
            c.poly(
                &[(20.0, 19.0), (28.0, 19.0), (29.0, 37.0), (19.0, 37.0)],
                stone_hi,
            );
            c.ellipse(24.0, 11.5, 7.5, 7.5, stone);
            c.poly(&[(19.0, 7.0), (29.0, 7.0), (24.0, 2.0)], stone_hi);
            c.ellipse(24.0, 12.5, 4.5, 5.0, [20, 18, 24]);
            c.glow(22, 12, [245, 158, 52]);
            c.glow(26, 12, [245, 158, 52]);
            // Moss patches on stone shoulder/base
            c.rect(15, 36, 19, 38, [48, 78, 44]);
            c.rect(28, 22, 31, 25, [48, 78, 44]);
        }
        PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => {
            let (outer, mid, core) = if kind == PropVisualKind::ManaCrystalBlue {
                ([24, 92, 195], [64, 178, 250], [198, 242, 255])
            } else {
                ([22, 142, 58], [68, 228, 108], [202, 255, 214])
            };
            // Dark stone crystal base
            c.poly(
                &[(13.0, 44.0), (35.0, 44.0), (31.0, 36.0), (17.0, 36.0)],
                stone_dark,
            );
            // Side shardlets
            c.poly(&[(14.0, 38.0), (18.0, 23.0), (21.0, 38.0)], outer);
            c.poly(&[(27.0, 38.0), (31.0, 21.0), (34.0, 38.0)], outer);
            // Central faceted hexagonal spire (glowing)
            c.poly(
                &[
                    (24.0, 5.0),
                    (31.0, 15.0),
                    (29.0, 38.0),
                    (19.0, 38.0),
                    (17.0, 15.0),
                ],
                outer,
            );
            c.glow_ellipse(24.0, 22.0, 4.5, 11.0, mid);
            c.glow_line((24.0, 9.0), (24.0, 33.0), 2.4, core);
        }
        PropVisualKind::PortalFrame => {
            // Gothic stone pillars + bronze keystone + swirling dimensional vortex
            c.rect(5, 9, 13, 45, stone);
            c.rect(7, 10, 11, 44, stone_hi);
            c.rect(34, 9, 42, 45, stone);
            c.rect(36, 10, 40, 44, stone_hi);
            c.rect(4, 3, 43, 10, bronze_dark);
            c.rect(6, 4, 41, 8, bronze);
            c.rect(20, 2, 27, 10, bronze_hi);
            // Inscribed pillar runes
            for ry in [16, 24, 32, 40] {
                c.glow_rect(8, ry, 10, ry + 1, [165, 96, 255]);
                c.glow_rect(37, ry, 39, ry + 1, [165, 96, 255]);
            }
            // Swirling dimensional vortex
            c.glow_ellipse(24.0, 28.0, 9.5, 16.5, [78, 36, 165]);
            c.glow_ellipse(24.0, 28.0, 6.5, 13.0, [146, 78, 245]);
            c.glow_ellipse(24.0, 27.5, 3.0, 7.5, [225, 178, 255]);
        }
        PropVisualKind::RuneTargetDummy => {
            // Armored gothic training effigy with horned hood and bullseye sigil
            c.rect(14, 40, 33, 46, stone_dark);
            c.rect(21, 31, 26, 41, bronze_dark);
            c.rect(15, 17, 32, 32, bronze);
            c.rect(10, 18, 37, 23, stone_hi);
            // Bullseye rune on chest
            c.glow_ellipse(24.0, 24.5, 5.0, 5.0, [195, 36, 36]);
            c.glow_ellipse(24.0, 24.5, 2.4, 2.4, [255, 198, 72]);
            // Horned hood
            c.ellipse(24.0, 11.0, 6.5, 6.5, [68, 40, 48]);
            c.line((18.0, 8.0), (14.0, 3.0), 2.2, 1.0, stone_hi);
            c.line((30.0, 8.0), (34.0, 3.0), 2.2, 1.0, stone_hi);
            c.ellipse(24.0, 12.0, 4.0, 4.0, [18, 12, 22]);
            c.glow(22, 12, [255, 84, 62]);
            c.glow(26, 12, [255, 84, 62]);
        }
        PropVisualKind::WingSeal => {
            // Levitating gothic gold & violet runic medallion
            c.ellipse(24.0, 24.0, 14.5, 14.5, bronze_dark);
            c.ellipse(24.0, 24.0, 12.5, 12.5, bronze_hi);
            c.poly(&[(24.0, 4.0), (28.0, 12.0), (20.0, 12.0)], bronze_hi);
            c.poly(&[(24.0, 44.0), (28.0, 36.0), (20.0, 36.0)], bronze_hi);
            c.poly(&[(4.0, 24.0), (12.0, 20.0), (12.0, 28.0)], bronze_hi);
            c.poly(&[(44.0, 24.0), (36.0, 20.0), (36.0, 28.0)], bronze_hi);
            c.glow_ellipse(24.0, 24.0, 8.0, 8.0, [138, 68, 225]);
            c.glow_rect(22, 15, 25, 32, [255, 236, 138]);
            c.glow_rect(15, 22, 32, 25, [255, 236, 138]);
        }
        PropVisualKind::DestructibleUrn => {
            // Cracked terracotta & bronze amphora with faint gold rune seal
            c.dither_rect(15, 42, 32, 46, stone_dark, [38, 34, 42]);
            c.ellipse(24.0, 30.0, 10.5, 12.5, [118, 56, 36]);
            c.ellipse(24.0, 30.0, 7.5, 9.5, [148, 74, 48]);
            c.rect(18, 12, 29, 19, bronze_dark);
            c.rect(16, 10, 31, 13, bronze);
            c.glow_rect(23, 26, 25, 34, [242, 178, 62]);
            c.glow_rect(20, 29, 27, 31, [242, 178, 62]);
        }
        PropVisualKind::RuneCrystal => {
            // Jagged arcane cyan crystal cluster on dark stone plinth
            c.dither_rect(14, 40, 33, 46, stone_dark, [36, 38, 48]);
            c.poly(
                &[
                    (24.0, 4.0),
                    (31.0, 20.0),
                    (28.0, 40.0),
                    (20.0, 40.0),
                    (17.0, 20.0),
                ],
                [38, 138, 214],
            );
            c.poly(
                &[(14.0, 16.0), (20.0, 26.0), (18.0, 40.0), (11.0, 36.0)],
                [30, 104, 178],
            );
            c.poly(
                &[(34.0, 16.0), (37.0, 36.0), (30.0, 40.0), (28.0, 26.0)],
                [30, 104, 178],
            );
            c.glow_ellipse(24.0, 22.0, 2.8, 10.5, [168, 242, 255]);
        }
        PropVisualKind::AlchemicalBarrel => {
            // Iron-banded wooden cask weeping volatile green alchemical ooze
            c.dither_rect(13, 12, 34, 45, [76, 48, 30], [58, 36, 22]);
            c.rect(12, 18, 35, 22, [118, 124, 134]);
            c.rect(12, 34, 35, 38, [118, 124, 134]);
            c.rect(14, 10, 33, 13, [98, 64, 40]);
            c.glow_ellipse(24.0, 28.0, 4.8, 4.8, [48, 208, 76]);
            c.glow_rect(23, 24, 25, 33, [168, 255, 178]);
        }
        PropVisualKind::RuneSwitch => {
            // Ancient stone lever plinth topped with a blazing amber rune sigil
            c.dither_rect(14, 30, 33, 46, stone_dark, [48, 44, 54]);
            c.rect(13, 28, 34, 31, stone_hi);
            c.line((24.0, 28.0), (31.0, 12.0), 3.6, 3.0, bronze);
            c.glow_ellipse(31.0, 11.0, 4.5, 4.5, [248, 172, 48]);
            c.glow_ellipse(24.0, 37.0, 3.0, 3.0, [255, 214, 96]);
        }
    }

    c.weather(47, 0.25, 0.22);
    c.outline([10, 8, 14]);
    c.into_images()
}

/// Generates a 32x32 crisp dark-fantasy projectile sprite.
pub(super) fn generate_projectile_sprite(kind: ProjectileVisualKind) -> Image {
    let mut c = Canvas::new(32, 32);
    let (rim, outer, inner, core) = match kind {
        ProjectileVisualKind::SerpentBolt => (
            [12, 48, 92],
            [24, 145, 225],
            [95, 225, 255],
            [232, 255, 255],
        ),
        ProjectileVisualKind::BaneFireball => {
            ([96, 22, 10], [218, 68, 16], [255, 165, 38], [255, 245, 178])
        }
        ProjectileVisualKind::FrostShard => (
            [24, 64, 112],
            [62, 178, 246],
            [162, 238, 255],
            [242, 255, 255],
        ),
        ProjectileVisualKind::CultistBolt => (
            [42, 14, 72],
            [118, 36, 188],
            [196, 92, 255],
            [248, 218, 255],
        ),
        ProjectileVisualKind::WispEmber => {
            ([86, 22, 10], [208, 58, 18], [255, 148, 42], [255, 238, 158])
        }
        ProjectileVisualKind::BossOrb => {
            ([78, 12, 24], [198, 28, 46], [255, 136, 42], [255, 242, 168])
        }
        ProjectileVisualKind::AcidFlask => {
            ([14, 58, 24], [26, 148, 58], [88, 236, 118], [218, 255, 222])
        }
        ProjectileVisualKind::ShadowBolt => (
            [44, 12, 68],
            [116, 26, 168],
            [190, 74, 246],
            [246, 198, 255],
        ),
        ProjectileVisualKind::HexSpore => {
            ([22, 58, 16], [64, 154, 42], [138, 236, 90], [228, 255, 188])
        }
        ProjectileVisualKind::AstralOrb => (
            [24, 34, 88],
            [68, 118, 224],
            [138, 214, 255],
            [236, 252, 255],
        ),
        ProjectileVisualKind::PlagueFlaskOrb => (
            [18, 62, 24],
            [42, 168, 68],
            [118, 245, 138],
            [228, 255, 218],
        ),
    };

    c.ellipse(16.0, 16.0, 11.5, 11.5, rim);
    c.ellipse(16.0, 16.0, 9.5, 9.5, outer);
    c.ellipse(16.0, 16.0, 6.2, 6.2, inner);
    c.ellipse(16.0, 16.0, 3.0, 3.0, core);
    // Cardinal flare tips for readable dark-fantasy energy silhouette
    c.line((16.0, 3.0), (16.0, 29.0), 2.0, 2.0, inner);
    c.line((3.0, 16.0), (29.0, 16.0), 2.0, 2.0, inner);
    c.ellipse(16.0, 16.0, 2.6, 2.6, core);
    c.outline([8, 4, 10]);
    c.into_albedo_image()
}

#[derive(Clone, Copy)]
enum GripStyle {
    IronGauntlet,
    RuneGlove,
    ShadowBracer,
}

fn draw_gauntlet_grip(c: &mut Canvas, style: GripStyle, hand_center: (f32, f32)) {
    let (hx, hy) = hand_center;
    let (sleeve, cuff, knuckle) = match style {
        GripStyle::IronGauntlet => ([64, 68, 78], [148, 110, 48], [122, 128, 144]),
        GripStyle::RuneGlove => ([38, 24, 52], [116, 78, 178], [74, 52, 98]),
        GripStyle::ShadowBracer => ([28, 26, 34], [86, 58, 42], [62, 58, 72]),
    };
    // Forearm entering from bottom-right
    c.line((hx, hy), (hx + 16.0, 95.0), 15.0, 18.0, sleeve);
    c.line((hx - 2.0, hy + 2.0), (hx + 12.0, 95.0), 8.0, 10.0, cuff);
    // Clenched fingers & knuckles wrapping the haft
    c.ellipse(hx, hy, 7.5, 6.0, knuckle);
    for row in 0..3 {
        let fy = hy - 3.5 + row as f32 * 3.0;
        c.line((hx - 5.5, fy), (hx + 4.0, fy), 2.2, 2.2, cuff);
    }
}

/// Generates a 96x96 dark-fantasy 2D weapon HUD viewmodel sprite.
pub(super) fn generate_weapon_hud_sprite(weapon: WeaponId) -> Image {
    let mut c = Canvas::new(96, 96);
    let wood_dark = [62, 36, 18];
    let wood = [96, 58, 30];
    let bronze_dark = [104, 72, 30];
    let bronze = [166, 120, 52];
    let steel_dark = [78, 84, 96];
    let steel = [132, 140, 156];
    let steel_hi = [188, 196, 212];

    match weapon {
        WeaponId::IronMace => {
            // Diagonal flanged steel cathedral mace
            c.line((46.0, 34.0), (62.0, 92.0), 7.5, 8.0, wood_dark);
            c.line((46.0, 34.0), (62.0, 92.0), 3.5, 4.0, wood);
            c.ellipse(45.0, 35.0, 8.0, 4.0, bronze);
            // Flanged mace head
            c.ellipse(41.0, 22.0, 15.0, 14.0, steel_dark);
            c.ellipse(41.0, 22.0, 11.5, 11.0, steel);
            for (sx, sy) in [
                (23.0, 20.0),
                (59.0, 20.0),
                (39.0, 5.0),
                (28.0, 10.0),
                (52.0, 10.0),
            ] {
                c.line((41.0, 22.0), (sx, sy), 5.0, 1.5, steel_hi);
            }
            c.ellipse(41.0, 22.0, 5.0, 5.0, bronze);
            draw_gauntlet_grip(&mut c, GripStyle::IronGauntlet, (56.0, 72.0));
        }
        WeaponId::SerpentStaff => {
            c.line((47.0, 30.0), (62.0, 94.0), 6.0, 6.5, bronze_dark);
            c.line((47.0, 30.0), (62.0, 94.0), 2.5, 3.0, bronze);
            // Twin coiled bronze serpent horns cradling a sapphire orb
            c.line((47.0, 32.0), (31.0, 16.0), 5.0, 3.2, bronze);
            c.line((31.0, 16.0), (36.0, 7.0), 3.2, 1.5, [196, 152, 72]);
            c.line((47.0, 32.0), (61.0, 16.0), 5.0, 3.2, bronze);
            c.line((61.0, 16.0), (56.0, 7.0), 3.2, 1.5, [196, 152, 72]);
            c.ellipse(46.0, 17.0, 9.5, 9.5, [24, 112, 210]);
            c.ellipse(46.0, 17.0, 6.5, 6.5, [86, 204, 255]);
            c.ellipse(44.5, 15.0, 3.0, 3.0, [215, 250, 255]);
            draw_gauntlet_grip(&mut c, GripStyle::IronGauntlet, (56.0, 74.0));
        }
        WeaponId::BaneTorch => {
            c.line((48.0, 34.0), (62.0, 94.0), 7.5, 8.0, wood_dark);
            c.poly(
                &[(33.0, 26.0), (63.0, 26.0), (56.0, 36.0), (40.0, 36.0)],
                bronze_dark,
            );
            c.rect(35, 26, 61, 29, bronze);
            // Roaring multi-tongue flames
            c.ellipse(48.0, 18.0, 12.5, 10.5, [226, 68, 18]);
            c.ellipse(48.0, 16.0, 8.5, 9.5, [255, 162, 34]);
            c.ellipse(48.0, 18.0, 4.5, 6.0, [255, 242, 158]);
            c.line((42.0, 13.0), (39.0, 4.0), 2.5, 1.0, [255, 148, 34]);
            c.line((49.0, 10.0), (48.0, 2.0), 2.8, 1.0, [255, 214, 92]);
            c.line((55.0, 13.0), (58.0, 5.0), 2.2, 1.0, [255, 138, 30]);
            draw_gauntlet_grip(&mut c, GripStyle::IronGauntlet, (56.0, 74.0));
        }
        WeaponId::CrystalDagger => {
            // Faceted frost-azure blade with gilded crossguard
            c.line((48.0, 48.0), (58.0, 92.0), 6.0, 6.5, [54, 28, 42]);
            c.rect(32, 45, 64, 50, bronze);
            c.rect(34, 46, 62, 48, [198, 156, 76]);
            c.poly(
                &[
                    (48.0, 6.0),
                    (57.0, 26.0),
                    (55.0, 45.0),
                    (41.0, 45.0),
                    (39.0, 26.0),
                ],
                [56, 162, 232],
            );
            c.poly(
                &[
                    (48.0, 9.0),
                    (52.0, 27.0),
                    (50.0, 44.0),
                    (46.0, 44.0),
                    (44.0, 27.0),
                ],
                [148, 232, 255],
            );
            c.line((48.0, 10.0), (48.0, 43.0), 1.8, 1.8, [225, 252, 255]);
            draw_gauntlet_grip(&mut c, GripStyle::RuneGlove, (55.0, 74.0));
        }
        WeaponId::FrostShardStaff => {
            c.line((48.0, 32.0), (62.0, 94.0), 6.0, 6.5, steel_dark);
            c.line((48.0, 32.0), (62.0, 94.0), 2.5, 3.0, steel);
            // Tri-pronged glacial crystal crown
            c.poly(&[(30.0, 12.0), (41.0, 26.0), (36.0, 34.0)], [68, 184, 245]);
            c.poly(&[(66.0, 12.0), (55.0, 26.0), (60.0, 34.0)], [68, 184, 245]);
            c.poly(
                &[
                    (48.0, 4.0),
                    (56.0, 20.0),
                    (52.0, 34.0),
                    (44.0, 34.0),
                    (40.0, 20.0),
                ],
                [128, 224, 255],
            );
            c.line((48.0, 7.0), (48.0, 31.0), 2.4, 2.0, [226, 252, 255]);
            draw_gauntlet_grip(&mut c, GripStyle::RuneGlove, (56.0, 74.0));
        }
        WeaponId::StormGrimoire => {
            // Open leather-bound grimoire with crackling emerald/cyan arcs
            c.poly(
                &[(16.0, 44.0), (78.0, 44.0), (84.0, 84.0), (12.0, 84.0)],
                [56, 28, 42],
            );
            c.poly(
                &[(20.0, 47.0), (46.0, 49.0), (46.0, 80.0), (17.0, 79.0)],
                [214, 202, 174],
            );
            c.poly(
                &[(49.0, 49.0), (74.0, 47.0), (77.0, 79.0), (49.0, 80.0)],
                [198, 186, 158],
            );
            c.rect(45, 45, 49, 82, bronze);
            // Rune lines on parchment + hovering crackling arc
            for py in [55, 62, 69] {
                c.line(
                    (23.0, py as f32),
                    (41.0, py as f32),
                    2.0,
                    2.0,
                    [48, 188, 98],
                );
                c.line(
                    (54.0, py as f32),
                    (71.0, py as f32),
                    2.0,
                    2.0,
                    [48, 188, 98],
                );
            }
            c.ellipse(47.0, 26.0, 12.0, 11.0, [36, 175, 86]);
            c.ellipse(47.0, 26.0, 6.5, 6.5, [142, 255, 178]);
            c.line((32.0, 34.0), (42.0, 20.0), 2.4, 1.6, [158, 255, 198]);
            c.line((42.0, 20.0), (54.0, 28.0), 2.4, 1.6, [158, 255, 198]);
            c.line((54.0, 28.0), (63.0, 14.0), 2.2, 1.4, [215, 255, 228]);
            draw_gauntlet_grip(&mut c, GripStyle::RuneGlove, (52.0, 82.0));
        }
        WeaponId::NightSickle => {
            c.line((48.0, 44.0), (62.0, 94.0), 6.5, 7.0, wood_dark);
            c.ellipse(48.0, 42.0, 6.5, 4.5, steel);
            // Sweeping crescent obsidian reaper blade with glowing violet runic edge
            for step in 0..24 {
                let t = step as f32 / 23.0;
                let angle = -0.3 + t * 2.5;
                let bx = 42.0 - angle.sin() * 24.0;
                let by = 32.0 - angle.cos() * 20.0;
                let thick = 7.5 * (1.0 - t * 0.65);
                c.ellipse(bx, by, thick, thick * 0.75, steel_dark);
                c.ellipse(
                    bx - 1.5,
                    by - 1.0,
                    thick * 0.55,
                    thick * 0.5,
                    [178, 86, 238],
                );
            }
            draw_gauntlet_grip(&mut c, GripStyle::ShadowBracer, (56.0, 74.0));
        }
        WeaponId::DuskCrossbow => {
            // Gothic dark-wood repeating arbalest with amethyst quarrel
            c.line((48.0, 34.0), (56.0, 94.0), 9.0, 10.0, wood_dark);
            c.line((48.0, 34.0), (56.0, 94.0), 4.5, 5.0, wood);
            // Bow limbs + string
            c.line((16.0, 42.0), (48.0, 33.0), 5.0, 6.5, bronze);
            c.line((80.0, 42.0), (48.0, 33.0), 5.0, 6.5, bronze);
            c.line((16.0, 42.0), (48.0, 58.0), 1.4, 1.4, steel_hi);
            c.line((80.0, 42.0), (48.0, 58.0), 1.4, 1.4, steel_hi);
            // Glowing amethyst bolt
            c.line((48.0, 15.0), (48.0, 58.0), 3.4, 3.0, [168, 78, 238]);
            c.poly(&[(48.0, 8.0), (54.0, 21.0), (42.0, 21.0)], [236, 184, 255]);
            draw_gauntlet_grip(&mut c, GripStyle::ShadowBracer, (54.0, 78.0));
        }
        WeaponId::HexCenser => {
            // Chained blackened-bronze thurible & swirling toxic emerald mist
            c.line((48.0, 56.0), (58.0, 94.0), 6.0, 6.5, bronze_dark);
            c.line((48.0, 42.0), (48.0, 58.0), 3.0, 3.0, steel);
            // Censer body
            c.ellipse(48.0, 42.0, 13.5, 13.5, bronze_dark);
            c.ellipse(48.0, 42.0, 10.5, 10.5, bronze);
            c.ellipse(48.0, 42.0, 5.5, 5.5, [62, 224, 98]);
            // Swirling toxic spores rising
            c.ellipse(48.0, 22.0, 7.5, 7.5, [56, 198, 86]);
            c.ellipse(48.0, 22.0, 4.2, 4.2, [158, 255, 172]);
            c.ellipse(34.0, 26.0, 5.0, 5.0, [154, 76, 224]);
            c.ellipse(62.0, 24.0, 5.0, 5.0, [154, 76, 224]);
            draw_gauntlet_grip(&mut c, GripStyle::ShadowBracer, (55.0, 78.0));
        }
        WeaponId::SoulScythe => {
            // Obsidian war-scythe haft with sweeping silver-steel crescent and crimson rune gem
            c.line((38.0, 18.0), (62.0, 94.0), 6.2, 6.8, steel_dark);
            c.line((38.0, 18.0), (62.0, 94.0), 2.5, 2.8, bronze);
            c.poly(
                &[
                    (38.0, 14.0),
                    (14.0, 22.0),
                    (10.0, 40.0),
                    (24.0, 28.0),
                    (44.0, 22.0),
                ],
                steel,
            );
            c.line((12.0, 36.0), (36.0, 16.0), 2.6, 2.2, [224, 232, 242]);
            c.ellipse(39.0, 20.0, 5.5, 5.5, [195, 38, 52]);
            c.ellipse(39.0, 20.0, 2.5, 2.5, [255, 168, 148]);
            draw_gauntlet_grip(&mut c, GripStyle::RuneGlove, (55.0, 76.0));
        }
        WeaponId::PlagueFlask => {
            // Corked bronze-bound emerald plague flask cradled in gloved hand
            c.ellipse(48.0, 50.0, 18.5, 18.5, [20, 74, 34]);
            c.ellipse(48.0, 50.0, 15.0, 15.0, [48, 186, 76]);
            c.ellipse(45.0, 46.0, 7.5, 7.5, [142, 248, 158]);
            c.rect(40, 24, 56, 34, steel);
            c.rect(38, 22, 58, 26, bronze);
            c.rect(42, 15, 54, 22, [118, 78, 44]);
            c.ellipse(56.0, 38.0, 4.0, 4.0, [198, 255, 188]);
            draw_gauntlet_grip(&mut c, GripStyle::RuneGlove, (52.0, 74.0));
        }
        WeaponId::BloodLance => {
            // Crimson crystal war-lance with twin bronze cross-guards
            c.line((48.0, 34.0), (58.0, 94.0), 5.6, 6.2, bronze_dark);
            c.rect(34, 42, 62, 47, bronze);
            c.poly(
                &[
                    (48.0, 5.0),
                    (57.0, 26.0),
                    (54.0, 43.0),
                    (42.0, 43.0),
                    (39.0, 26.0),
                ],
                [172, 22, 44],
            );
            c.poly(
                &[
                    (48.0, 9.0),
                    (52.0, 26.0),
                    (49.0, 41.0),
                    (47.0, 41.0),
                    (44.0, 26.0),
                ],
                [255, 128, 138],
            );
            c.line((48.0, 9.0), (48.0, 40.0), 2.0, 2.0, [255, 228, 224]);
            draw_gauntlet_grip(&mut c, GripStyle::ShadowBracer, (55.0, 76.0));
        }
    }

    c.weather(83, 0.18, 0.14);
    c.outline([8, 6, 10]);
    c.into_albedo_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_opaque_and_alpha_bounds(img: &Image) -> (usize, usize, bool) {
        let data = img.data.as_deref().unwrap_or(&[]);
        let mut opaque = 0;
        let mut all_opaque = true;
        let mut total = 0;
        for px in data.as_chunks::<4>().0 {
            total += 1;
            if px[3] > 0 {
                opaque += 1;
            }
            if px[3] != 255 {
                all_opaque = false;
            }
        }
        (opaque, total, all_opaque)
    }

    #[test]
    fn wall_textures_are_64x64_opaque_and_runestone_has_emissive_mask() {
        for tag in [
            MaterialTag::CathedralStone,
            MaterialTag::CryptFloor,
            MaterialTag::DarkWood,
            MaterialTag::MossyBrick,
            MaterialTag::BronzeTrim,
            MaterialTag::RuneStone,
            MaterialTag::Obsidian,
        ] {
            let (albedo, emissive) = generate_wall_texture(tag);
            assert_eq!(albedo.width(), 64);
            assert_eq!(albedo.height(), 64);
            let (opaque, total, all_opaque) = count_opaque_and_alpha_bounds(&albedo);
            assert_eq!(total, 64 * 64);
            assert_eq!(opaque, total);
            assert!(all_opaque, "{tag:?} texture must have alpha == 255");

            if tag == MaterialTag::RuneStone {
                let mask = emissive.expect("RuneStone must generate a selective emissive mask");
                let lit = mask
                    .data
                    .as_deref()
                    .unwrap_or(&[])
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|px| px[0] > 0 || px[1] > 0 || px[2] > 0)
                    .count();
                assert!(lit > 0 && lit < total / 2, "RuneStone glow count {lit}");
            } else {
                assert!(emissive.is_none());
            }
        }
    }

    #[test]
    fn prop_sprites_are_48x48_with_selective_emissive_inside_silhouette() {
        for kind in PropVisualKind::ALL {
            let (albedo, mask) = generate_prop_sprite(kind);
            assert_eq!(albedo.width(), 48);
            assert_eq!(albedo.height(), 48);
            let albedo_data = albedo.data.as_deref().unwrap_or(&[]);
            let mask_data = mask.data.as_deref().unwrap_or(&[]);
            assert_eq!(albedo_data.len(), 48 * 48 * 4);
            assert_eq!(mask_data.len(), albedo_data.len());

            let mut opaque = 0;
            let mut glowing = 0;
            for (px, gl) in albedo_data
                .as_chunks::<4>()
                .0
                .iter()
                .zip(mask_data.as_chunks::<4>().0.iter())
            {
                if px[3] > 0 {
                    opaque += 1;
                }
                if gl[0] > 0 || gl[1] > 0 || gl[2] > 0 {
                    glowing += 1;
                    assert!(px[3] > 0, "{kind:?} glows outside its opaque silhouette");
                }
            }
            assert!(
                opaque > (48 * 48) / 10,
                "{kind:?} silhouette too thin: {opaque}"
            );
            assert!(
                glowing > 0,
                "{kind:?} should have selective emissive detail"
            );
        }
    }

    #[test]
    fn weapon_hud_and_projectile_sprites_meet_resolution_and_silhouette_gates() {
        for weapon in WeaponId::ALL {
            let img = generate_weapon_hud_sprite(weapon);
            assert_eq!(img.width(), 96);
            assert_eq!(img.height(), 96);
            let (opaque, total, _) = count_opaque_and_alpha_bounds(&img);
            assert!(
                opaque > total / 10,
                "{weapon:?} 96x96 HUD sprite silhouette too thin ({opaque}/{total})"
            );
        }

        for proj in [
            ProjectileVisualKind::SerpentBolt,
            ProjectileVisualKind::BaneFireball,
            ProjectileVisualKind::FrostShard,
            ProjectileVisualKind::CultistBolt,
            ProjectileVisualKind::WispEmber,
            ProjectileVisualKind::BossOrb,
            ProjectileVisualKind::AcidFlask,
            ProjectileVisualKind::ShadowBolt,
            ProjectileVisualKind::HexSpore,
            ProjectileVisualKind::AstralOrb,
            ProjectileVisualKind::PlagueFlaskOrb,
        ] {
            let img = generate_projectile_sprite(proj);
            assert_eq!(img.width(), 32);
            assert_eq!(img.height(), 32);
            let (opaque, total, _) = count_opaque_and_alpha_bounds(&img);
            assert!(
                opaque > total / 20,
                "{proj:?} 32x32 projectile sprite too thin ({opaque}/{total})"
            );
        }
    }
}
