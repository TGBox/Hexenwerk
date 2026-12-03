//! In-game HUD overlay, vitals, weapon slots, boss bar, stitched minimap, and 2D viewmodel.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::domain::combat::{ArtifactKind, ManaPoolKind, PlayerCombatState};
use crate::domain::modifiers::{duo_synergy_spec, DuoSynergyId};
use crate::domain::persistence::ascension_spec;
use crate::domain::progression::CampaignProgress;
use crate::domain::roguelite::{ChamberMutator, RunState};
use crate::game::combat::{CombatTarget, RoomHazard, RuneSwitchProp};
use crate::game::enemy::EnemyAgent;
use crate::game::player::PlayerMotor;
use crate::game::state::{
    ActiveRoom, AutomapVisible, BossHudState, CampaignProgressRes, CombatFeedbackState,
    InteractionHint, PlayerCombat, RunStateRes, VisualMode, WeaponBobState,
};
use crate::game::visuals::{Viewmodel2d, VisualRegistry};

use super::{
    room_display_name_de, ArtifactStripText, AutomapCanvas, AutomapEnemyDot, AutomapHazardDot,
    AutomapPlayerDot, AutomapPlayerFacingDot, AutomapPortalDot, AutomapRoomRect, AutomapSwitchDot,
    BlueManaBarFill, BlueManaValueText, BossBarFill, BossBarRoot, BossHpText, BossNameText,
    BossPhaseBannerText, CombatClassText, CrosshairNode, DamageDirIndicator, DamageFlashOverlay,
    DashBarFill, DashValueText, GreenManaBarFill, GreenManaValueText, HealthBarFill,
    HealthValueText, HitFeedbackText, InteractionHintText, MinimapCompassText, MinimapSegmentBox,
    MinimapSegmentText, ModeBadgeText, OverdriveBarFill, OverdriveValueText, PlayingHudRoot,
    RoomTitleText, RunInspectOverlayRoot, RunInspectRelicsText, RunInspectStatsText,
    RunInspectSynergiesText, SealCounterText, StitchedMinimapRoot, UiFonts, WeaponSlotBox,
    WeaponSlotText, BLUE_MANA_FILL, BORDER_HIGHLIGHT, BORDER_MUTED, BTN_BORDER, CARD_SELECTED_BG,
    DASH_FILL, GREEN_MANA_FILL, HP_FILL, OVERDRIVE_FILL, TEXT_GOLD, TEXT_MUTED, TEXT_PARCHMENT,
};

fn format_room_header(active_room: Option<&ActiveRoom>, run_state: &RunState) -> String {
    if run_state.active {
        if let Some(spec) = run_state.current_spec() {
            return spec.title_de.clone();
        }
    }
    active_room
        .map_or("Sanktuarium", |r| r.definition.title_de.as_str())
        .to_string()
}

fn format_progress_line(
    progress: &CampaignProgress,
    run_state: &RunState,
    relic_count: usize,
    alive_enemies: usize,
) -> String {
    if run_state.active {
        let mutator = run_state.current_mutator();
        let mutator_suffix = if mutator == ChamberMutator::Standard {
            String::new()
        } else {
            format!(" · {}", mutator.display_name_de())
        };
        let loop_prefix = if run_state.loop_depth > 1 {
            format!("Schleife {} · ", run_state.loop_depth)
        } else {
            String::new()
        };
        let asc_prefix = if run_state.ascension_level > 0 {
            format!("Fluch {} · ", run_state.ascension_level)
        } else {
            String::new()
        };
        format!(
            "{loop_prefix}{asc_prefix}Run #{} · Kammer {}/{} · Gegner: {} · Runen: {}{mutator_suffix}",
            run_state.seed().unwrap_or(0),
            run_state.current_stage + 1,
            run_state.total_stages(),
            alive_enemies,
            relic_count
        )
    } else {
        format!(
            "Siegel: {}/{}",
            progress.seal_count(),
            CampaignProgress::TOTAL_SEALS
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_playing_hud(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    boss_hud: Res<BossHudState>,
    automap_visible: Res<AutomapVisible>,
    registry: Res<VisualRegistry>,
    enemies_query: Query<&CombatTarget, With<EnemyAgent>>,
) {
    let room_title = format_room_header(active_room.as_deref(), &run_state.0);
    let alive_enemies = enemies_query.iter().filter(|t| t.is_active()).count();
    let progress_line = format_progress_line(
        &progress.0,
        &run_state.0,
        player_combat.0.modifiers.len(),
        alive_enemies,
    );
    let mode_badge = format!("Modus: {} [F2]", visual_mode.display_name_de());
    let vm2d_vis = if *visual_mode == VisualMode::RetroSprites {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let combat = &player_combat.0;

    commands
        .spawn((
            PlayingHudRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .with_children(|root| {
            // Fullscreen crimson damage flash overlay
            root.spawn((
                DamageFlashOverlay,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.85, 0.10, 0.10, 0.0)),
            ));

            // Directional damage edge strips: 0=Top (Front), 1=Right, 2=Bottom (Back), 3=Left
            let dir_nodes = [
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::Percent(22.0),
                    width: Val::Percent(56.0),
                    height: Val::Px(18.0),
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.0),
                    top: Val::Percent(22.0),
                    width: Val::Px(18.0),
                    height: Val::Percent(56.0),
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(0.0),
                    left: Val::Percent(22.0),
                    width: Val::Percent(56.0),
                    height: Val::Px(18.0),
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Percent(22.0),
                    width: Val::Px(18.0),
                    height: Val::Percent(56.0),
                    ..default()
                },
            ];
            for (idx, node) in dir_nodes.into_iter().enumerate() {
                root.spawn((
                    DamageDirIndicator(idx),
                    Pickable::IGNORE,
                    node,
                    BackgroundColor(Color::srgba(0.92, 0.12, 0.14, 0.0)),
                ));
            }

            // Top-left room title & wing seal counter
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(16.0),
                    left: Val::Px(20.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.72)),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|box_node| {
                box_node.spawn((
                    RoomTitleText,
                    Text::new(room_title),
                    fonts.bold(18.0),
                    TextColor(TEXT_GOLD),
                ));
                box_node.spawn((
                    SealCounterText,
                    Text::new(progress_line),
                    fonts.regular(14.0),
                    TextColor(TEXT_PARCHMENT),
                ));
            });

            // Top-center boss health bar (visible while fighting the Sanctuary Boss)
            let initial_boss_pct = if boss_hud.max_hp > 0 {
                ((boss_hud.current_hp as f32 / boss_hud.max_hp as f32) * 100.0).clamp(0.0, 100.0)
            } else {
                100.0
            };
            let initial_boss_name = if boss_hud.name_de.is_empty() {
                "Sanktuarium-Wächter"
            } else {
                boss_hud.name_de
            };
            root.spawn((
                BossBarRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(16.0),
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                if boss_hud.active {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
            ))
            .with_children(|wrap| {
                wrap.spawn((
                    Node {
                        width: Val::Px(460.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.08, 0.04, 0.07, 0.86)),
                    BorderColor::all(BORDER_HIGHLIGHT),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|header| {
                            header.spawn((
                                BossNameText,
                                Text::new(initial_boss_name),
                                fonts.bold(16.0),
                                TextColor(TEXT_GOLD),
                            ));
                            header.spawn((
                                BossHpText,
                                Text::new(format!("{}/{}", boss_hud.current_hp, boss_hud.max_hp)),
                                fonts.regular(15.0),
                                TextColor(TEXT_PARCHMENT),
                            ));
                        });
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(14.0),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.16, 0.06, 0.08)),
                            BorderColor::all(BTN_BORDER),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                BossBarFill,
                                Node {
                                    width: Val::Percent(initial_boss_pct),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(HP_FILL),
                            ));
                        });
                    panel.spawn((
                        BossPhaseBannerText,
                        Text::new("--- PHASE II ENTFESSELT ---"),
                        fonts.bold(13.5),
                        TextColor(Color::srgb(1.0, 0.42, 0.72)),
                        Visibility::Hidden,
                    ));
                });
            });

            // Top-right visual mode badge
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(16.0),
                    right: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.72)),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|box_node| {
                box_node.spawn((
                    ModeBadgeText,
                    Text::new(mode_badge),
                    fonts.regular(16.5),
                    TextColor(TEXT_PARCHMENT),
                ));
            });

            // Top-right 2D spatial automap & stitched floor readout ([M])
            let show_automap = automap_visible.0;
            root.spawn((
                StitchedMinimapRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(58.0),
                    right: Val::Px(20.0),
                    width: Val::Px(240.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.80)),
                BorderColor::all(BTN_BORDER),
                if show_automap {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
            ))
            .with_children(|map_panel| {
                map_panel.spawn((
                    MinimapCompassText,
                    Text::new("Karte [M] · Blick: N"),
                    fonts.bold(12.0),
                    TextColor(TEXT_GOLD),
                ));
                map_panel
                    .spawn((
                        AutomapCanvas,
                        Node {
                            width: Val::Px(220.0),
                            height: Val::Px(136.0),
                            border: UiRect::all(Val::Px(1.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.92)),
                        BorderColor::all(BORDER_MUTED),
                    ))
                    .with_children(|canvas| {
                        for idx in 0..3_usize {
                            canvas.spawn((
                                AutomapRoomRect(idx),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(20.0),
                                    height: Val::Px(20.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.14, 0.12, 0.20, 0.72)),
                                BorderColor::all(BORDER_MUTED),
                                Visibility::Hidden,
                            ));
                        }
                        for idx in 0..6_usize {
                            canvas.spawn((
                                AutomapPortalDot(idx),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(6.0),
                                    height: Val::Px(6.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.45, 0.76, 1.0)),
                                Visibility::Hidden,
                            ));
                        }
                        for idx in 0..4_usize {
                            canvas.spawn((
                                AutomapHazardDot(idx),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(7.0),
                                    height: Val::Px(7.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.95, 0.56, 0.14)),
                                Visibility::Hidden,
                            ));
                        }
                        for idx in 0..4_usize {
                            canvas.spawn((
                                AutomapSwitchDot(idx),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(6.0),
                                    height: Val::Px(6.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.96, 0.82, 0.24)),
                                Visibility::Hidden,
                            ));
                        }
                        for idx in 0..16_usize {
                            canvas.spawn((
                                AutomapEnemyDot(idx),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(5.0),
                                    height: Val::Px(5.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.92, 0.22, 0.24)),
                                Visibility::Hidden,
                            ));
                        }
                        canvas.spawn((
                            AutomapPlayerFacingDot,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(108.0),
                                top: Val::Px(60.0),
                                width: Val::Px(4.0),
                                height: Val::Px(4.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(1.0, 0.96, 0.78)),
                        ));
                        canvas.spawn((
                            AutomapPlayerDot,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(106.0),
                                top: Val::Px(64.0),
                                width: Val::Px(7.0),
                                height: Val::Px(7.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.32, 0.96, 0.56)),
                        ));
                    });
                for seg_idx in (0..3_usize).rev() {
                    map_panel
                        .spawn((
                            MinimapSegmentBox(seg_idx),
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.12, 0.10, 0.16, 0.85)),
                            BorderColor::all(BORDER_MUTED),
                            Visibility::Hidden,
                        ))
                        .with_children(|seg_box| {
                            seg_box.spawn((
                                MinimapSegmentText(seg_idx),
                                Text::new(""),
                                fonts.regular(11.5),
                                TextColor(TEXT_PARCHMENT),
                            ));
                        });
                }
            });

            // Center crosshair + floating damage hitmarker text
            root.spawn((
                CrosshairNode,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(6.0),
                    height: Val::Px(6.0),
                    margin: UiRect {
                        left: Val::Px(-3.0),
                        top: Val::Px(-3.0),
                        ..default()
                    },
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.95, 0.85, 0.55, 0.85)),
                BorderColor::all(Color::srgba(0.05, 0.04, 0.06, 0.9)),
            ));

            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(45.5),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|wrap| {
                wrap.spawn((
                    HitFeedbackText,
                    Text::new(""),
                    fonts.bold(18.0),
                    TextColor(TEXT_GOLD),
                ));
            });

            // 2D pixel weapon viewmodel (visible only in RetroSprites mode)
            root.spawn((
                Viewmodel2d,
                ImageNode::new(registry.weapon_hud_image(combat.active_weapon())),
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(-8.0),
                    right: Val::Percent(22.0),
                    width: Val::Px(260.0),
                    height: Val::Px(260.0),
                    ..default()
                },
                vm2d_vis,
            ));

            // Bottom-left Combat Status Panel (Class + Health/Shield + Blue/Green Mana + Overdrive)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(50.0),
                    left: Val::Px(20.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    width: Val::Px(255.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.82)),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|vitals| {
                vitals.spawn((
                    CombatClassText,
                    Text::new(combat.class.display_name_de()),
                    fonts.bold(16.0),
                    TextColor(TEXT_GOLD),
                ));

                let (hp_pct, blue_pct, green_pct, od_pct, dash_pct) =
                    vital_bar_percentages(combat);
                spawn_vital_bar(
                    vitals,
                    &fonts,
                    HP_FILL,
                    hp_pct,
                    HealthBarFill,
                    HealthValueText,
                    format_health_label(combat),
                );
                spawn_vital_bar(
                    vitals,
                    &fonts,
                    BLUE_MANA_FILL,
                    blue_pct,
                    BlueManaBarFill,
                    BlueManaValueText,
                    format!("Blau {}/{}", combat.blue_mana, combat.max_blue_mana),
                );
                spawn_vital_bar(
                    vitals,
                    &fonts,
                    GREEN_MANA_FILL,
                    green_pct,
                    GreenManaBarFill,
                    GreenManaValueText,
                    format!("Grün {}/{}", combat.green_mana, combat.max_green_mana),
                );
                spawn_vital_bar(
                    vitals,
                    &fonts,
                    OVERDRIVE_FILL,
                    od_pct,
                    OverdriveBarFill,
                    OverdriveValueText,
                    format_overdrive_label(&combat.overdrive),
                );
                spawn_vital_bar(
                    vitals,
                    &fonts,
                    DASH_FILL,
                    dash_pct,
                    DashBarFill,
                    DashValueText,
                    format_dash_label(combat),
                );
            });

            // Bottom-right Weapon Slot Bar & Artifact Strip
            root.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(46.0),
                right: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|slots_col| {
                for slot_idx in 0..3 {
                    let is_active = combat.active_slot == slot_idx;
                    let Some(spec) = combat.spec_for_slot(slot_idx) else {
                        continue;
                    };
                    let label = format_weapon_slot_label(slot_idx, &spec);

                    slots_col
                        .spawn((
                            WeaponSlotBox(slot_idx),
                            Node {
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(if is_active {
                                CARD_SELECTED_BG
                            } else {
                                Color::srgba(0.06, 0.05, 0.09, 0.80)
                            }),
                            BorderColor::all(if is_active {
                                BORDER_HIGHLIGHT
                            } else {
                                BORDER_MUTED
                            }),
                        ))
                        .with_children(|slot| {
                            slot.spawn((
                                WeaponSlotText(slot_idx),
                                Text::new(label),
                                fonts.regular(14.0),
                                TextColor(if is_active { TEXT_GOLD } else { TEXT_PARCHMENT }),
                            ));
                        });
                }

                slots_col
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.80)),
                        BorderColor::all(BTN_BORDER),
                    ))
                    .with_children(|art_box| {
                        art_box.spawn((
                            ArtifactStripText,
                            Text::new(format_artifact_strip(combat)),
                            fonts.regular(13.0),
                            TextColor(TEXT_PARCHMENT),
                        ));
                    });
            });

            // Bottom-center interaction / combat notice prompt
            root.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(74.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|wrap| {
                wrap.spawn((
                    InteractionHintText,
                    Text::new(""),
                    fonts.bold(19.0),
                    TextColor(TEXT_GOLD),
                ));
            });

            // Bottom-left German control hint strip
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(12.0),
                    left: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.04, 0.07, 0.65)),
            ))
            .with_children(|strip| {
                strip.spawn((
                    Text::new(
                        "WASD · Shift Dash · LMB · 1-3/Q · R Overdrive · F/G/C/V/X Artefakte · Tab Runen · M Karte · E · F2 · Esc",
                    ),
                    fonts.regular(12.0),
                    TextColor(TEXT_MUTED),
                ));
            });

            // Centered [Tab] Run Inspect overlay (active relics, Duo-Synergies & multipliers)
            root.spawn((
                RunInspectOverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|center| {
                center
                    .spawn((
                        Node {
                            width: Val::Px(580.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            padding: UiRect::all(Val::Px(20.0)),
                            row_gap: Val::Px(10.0),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.07, 0.05, 0.10, 0.94)),
                        BorderColor::all(BORDER_HIGHLIGHT),
                    ))
                    .with_children(|panel| {
                        panel.spawn((
                            Text::new("RUNEN-, SYNERGIE- & STATUS-ÜBERSICHT [Tab]"),
                            fonts.bold(19.0),
                            TextColor(TEXT_GOLD),
                        ));
                        panel.spawn((
                            RunInspectStatsText,
                            Text::new(""),
                            fonts.regular(13.5),
                            TextColor(TEXT_PARCHMENT),
                        ));
                        panel.spawn((
                            RunInspectSynergiesText,
                            Text::new(""),
                            fonts.regular(13.5),
                            TextColor(TEXT_GOLD),
                        ));
                        panel.spawn((
                            RunInspectRelicsText,
                            Text::new(""),
                            fonts.regular(13.0),
                            TextColor(TEXT_MUTED),
                        ));
                    });
            });
        });
}

fn vital_bar_percentages(state: &PlayerCombatState) -> (f32, f32, f32, f32, f32) {
    let hp_pct = ((state.health as f32 / state.max_health.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let blue_pct =
        ((state.blue_mana as f32 / state.max_blue_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let green_pct =
        ((state.green_mana as f32 / state.max_green_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let od_pct = (state.overdrive.fill_ratio() * 100.0).clamp(0.0, 100.0);
    let dash_pct = (state.dash_ready_ratio() * 100.0).clamp(0.0, 100.0);
    (hp_pct, blue_pct, green_pct, od_pct, dash_pct)
}

fn spawn_vital_bar<F: Component, T: Component>(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    fill_color: Color,
    initial_pct: f32,
    fill_marker: F,
    text_marker: T,
    initial_label: String,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(19.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.9)),
            BorderColor::all(BORDER_MUTED),
        ))
        .with_children(|track| {
            track.spawn((
                fill_marker,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Percent(initial_pct.clamp(0.0, 100.0)),
                    ..default()
                },
                BackgroundColor(fill_color),
            ));
            track.spawn((
                text_marker,
                Text::new(initial_label),
                fonts.regular(12.5),
                TextColor(TEXT_PARCHMENT),
            ));
        });
}

fn format_health_label(state: &crate::domain::combat::PlayerCombatState) -> String {
    if state.shield > 0 {
        format!(
            "LP {}/{} (+{} Schild)",
            state.health, state.max_health, state.shield
        )
    } else {
        format!("LP {}/{}", state.health, state.max_health)
    }
}

fn format_overdrive_label(od: &crate::domain::combat::OverdriveMeter) -> String {
    if od.is_active() {
        format!("OVERDRIVE AKTIV ({:.1}s)", od.active_secs)
    } else if od.is_ready() {
        "OVERDRIVE BEREIT [R]".to_string()
    } else {
        format!("Overdrive {:.0}%", od.charge)
    }
}

fn format_dash_label(state: &crate::domain::combat::PlayerCombatState) -> String {
    if state.is_dashing() {
        "DASH AKTIV".to_string()
    } else if state.dash_cooldown <= 0.0 {
        "Dash [Shift] Bereit".to_string()
    } else {
        format!("Dash {:.1}s", state.dash_cooldown)
    }
}

fn format_artifact_strip(state: &crate::domain::combat::PlayerCombatState) -> String {
    format!(
        "[F] Phiole {} · [G] Aegis {} · [C] Frost {} · [V] Zeit {} · [X] Phase {}",
        state.artifacts.count(ArtifactKind::QuartzFlask),
        state.artifacts.count(ArtifactKind::AegisSeal),
        state.artifacts.count(ArtifactKind::FrostUrn),
        state.artifacts.count(ArtifactKind::ChronoHourglass),
        state.artifacts.count(ArtifactKind::PhaseRelic),
    )
}

fn format_weapon_slot_label(slot_idx: usize, spec: &crate::domain::combat::WeaponSpec) -> String {
    let cost_suffix = match spec.mana_cost {
        None => "Frei".to_string(),
        Some((ManaPoolKind::Blue, cost)) => format!("{cost} Blau"),
        Some((ManaPoolKind::Green, cost)) => format!("{cost} Grün"),
    };
    format!("[{}] {} ({cost_suffix})", slot_idx + 1, spec.name_de)
}

pub(super) type PromptAndRoomTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<InteractionHintText>>,
        Query<'static, 'static, (&'static mut Text, &'static mut TextColor), With<HitFeedbackText>>,
        Query<'static, 'static, &'static mut Text, With<RoomTitleText>>,
    ),
>;

pub(super) type HudOverlayNodeSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<
            'static,
            'static,
            (&'static mut Node, &'static mut BackgroundColor),
            With<CrosshairNode>,
        >,
        Query<'static, 'static, &'static mut Node, With<Viewmodel2d>>,
        Query<'static, 'static, &'static mut BackgroundColor, With<DamageFlashOverlay>>,
        Query<'static, 'static, (&'static DamageDirIndicator, &'static mut BackgroundColor)>,
    ),
>;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_hud_prompts_and_viewmodel(
    active_room: Option<Res<ActiveRoom>>,
    hint: Res<InteractionHint>,
    feedback: Res<CombatFeedbackState>,
    bob_state: Res<WeaponBobState>,
    player_combat: Res<PlayerCombat>,
    run_state: Res<RunStateRes>,
    mut texts: PromptAndRoomTextSet<'_, '_>,
    mut nodes: HudOverlayNodeSet<'_, '_>,
) {
    let active_prompt = feedback
        .combat_notice
        .as_deref()
        .or(hint.0.as_deref())
        .unwrap_or("");
    for mut text in &mut texts.p0() {
        if text.0 != active_prompt {
            text.0 = active_prompt.to_string();
        }
    }

    let hit_active = feedback.hitmarker_timer > 0.0;
    for (mut text, mut color) in &mut texts.p1() {
        if hit_active {
            if let Some(dmg) = feedback.last_hit_damage {
                text.0 = if feedback.hitmarker_kill {
                    format!("-{dmg} (Bezwungen)")
                } else {
                    format!("-{dmg}")
                };
            }
            color.0 = if feedback.hitmarker_kill {
                Color::srgb(1.0, 0.34, 0.28)
            } else {
                TEXT_GOLD
            };
        } else if !text.0.is_empty() {
            text.0.clear();
        }
    }

    if let Some(room) = active_room {
        if room.is_changed() || run_state.is_changed() {
            let header = format_room_header(Some(room.as_ref()), &run_state.0);
            for mut text in &mut texts.p2() {
                text.0 = header.clone();
            }
        }
    }

    for (mut node, mut bg) in &mut nodes.p0() {
        if hit_active {
            let size = if feedback.hitmarker_kill { 11.0 } else { 9.0 };
            node.width = Val::Px(size);
            node.height = Val::Px(size);
            node.margin.left = Val::Px(-size * 0.5);
            node.margin.top = Val::Px(-size * 0.5);
            bg.0 = if feedback.hitmarker_kill {
                Color::srgba(1.0, 0.30, 0.25, 0.95)
            } else {
                Color::srgba(1.0, 0.92, 0.45, 0.95)
            };
        } else {
            node.width = Val::Px(6.0);
            node.height = Val::Px(6.0);
            node.margin.left = Val::Px(-3.0);
            node.margin.top = Val::Px(-3.0);
            bg.0 = Color::srgba(0.95, 0.85, 0.55, 0.85);
        }
    }

    if let Ok(mut node) = nodes.p1().single_mut() {
        let offset_x = (bob_state.phase * 0.5).cos() * 10.0 * bob_state.intensity;
        let offset_y = bob_state.phase.sin().abs() * 12.0 * bob_state.intensity;
        let swing = (player_combat.0.attack_progress() * PI).sin();
        let (attack_x, attack_y) = if player_combat.0.active_weapon().is_melee() {
            (46.0 * swing, -22.0 * swing)
        } else {
            (0.0, -28.0 * swing)
        };
        node.bottom = Val::Px(-8.0 - offset_y + attack_y);
        node.right = Val::Percent(22.0);
        node.margin.right = Val::Px(offset_x + attack_x);
    }

    let flash_alpha = (feedback.damage_flash_timer / 0.28).clamp(0.0, 1.0) * 0.42;
    for mut bg in &mut nodes.p2() {
        bg.0 = Color::srgba(0.85, 0.10, 0.10, flash_alpha);
    }

    for (indicator, mut bg) in &mut nodes.p3() {
        let timer = feedback
            .damage_dir_timers
            .get(indicator.0)
            .copied()
            .unwrap_or(0.0);
        let alpha = (timer / 0.42).clamp(0.0, 1.0) * 0.72;
        bg.0 = Color::srgba(0.92, 0.12, 0.14, alpha);
    }
}

pub(super) type VitalTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<CombatClassText>>,
        Query<'static, 'static, &'static mut Text, With<HealthValueText>>,
        Query<'static, 'static, &'static mut Text, With<BlueManaValueText>>,
        Query<'static, 'static, &'static mut Text, With<GreenManaValueText>>,
        Query<'static, 'static, &'static mut Text, With<OverdriveValueText>>,
        Query<'static, 'static, &'static mut Text, With<DashValueText>>,
    ),
>;

pub(super) type VitalFillSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Node, With<HealthBarFill>>,
        Query<'static, 'static, &'static mut Node, With<BlueManaBarFill>>,
        Query<'static, 'static, &'static mut Node, With<GreenManaBarFill>>,
        Query<'static, 'static, &'static mut Node, With<OverdriveBarFill>>,
        Query<'static, 'static, &'static mut Node, With<DashBarFill>>,
    ),
>;

pub(super) fn update_hud_combat_vitals(
    player_combat: Res<PlayerCombat>,
    added_hud: Query<(), Added<PlayingHudRoot>>,
    mut texts: VitalTextSet<'_, '_>,
    mut fills: VitalFillSet<'_, '_>,
) {
    if !player_combat.is_changed() && added_hud.is_empty() {
        return;
    }
    let state = &player_combat.0;
    for mut text in &mut texts.p0() {
        text.0 = state.class.display_name_de().to_string();
    }
    for mut text in &mut texts.p1() {
        text.0 = format_health_label(state);
    }
    for mut text in &mut texts.p2() {
        text.0 = format!("Blau {}/{}", state.blue_mana, state.max_blue_mana);
    }
    for mut text in &mut texts.p3() {
        text.0 = format!("Grün {}/{}", state.green_mana, state.max_green_mana);
    }
    for mut text in &mut texts.p4() {
        text.0 = format_overdrive_label(&state.overdrive);
    }
    for mut text in &mut texts.p5() {
        text.0 = format_dash_label(state);
    }

    let (hp_pct, blue_pct, green_pct, od_pct, dash_pct) = vital_bar_percentages(state);

    for mut node in &mut fills.p0() {
        node.width = Val::Percent(hp_pct);
    }
    for mut node in &mut fills.p1() {
        node.width = Val::Percent(blue_pct);
    }
    for mut node in &mut fills.p2() {
        node.width = Val::Percent(green_pct);
    }
    for mut node in &mut fills.p3() {
        node.width = Val::Percent(od_pct);
    }
    for mut node in &mut fills.p4() {
        node.width = Val::Percent(dash_pct);
    }
}

pub(super) fn update_hud_weapon_slots(
    player_combat: Res<PlayerCombat>,
    added_hud: Query<(), Added<PlayingHudRoot>>,
    mut box_query: Query<(&WeaponSlotBox, &mut BackgroundColor, &mut BorderColor)>,
    mut slot_text_query: Query<
        (&WeaponSlotText, &mut Text, &mut TextColor),
        Without<ArtifactStripText>,
    >,
    mut artifact_text_query: Query<&mut Text, (With<ArtifactStripText>, Without<WeaponSlotText>)>,
) {
    if !player_combat.is_changed() && added_hud.is_empty() {
        return;
    }
    let state = &player_combat.0;
    let overdriven = state.overdrive.is_active();

    for (slot_box, mut bg, mut border) in &mut box_query {
        let active = state.active_slot == slot_box.0;
        *bg = BackgroundColor(if active {
            CARD_SELECTED_BG
        } else {
            Color::srgba(0.06, 0.05, 0.09, 0.80)
        });
        *border = BorderColor::all(if active {
            BORDER_HIGHLIGHT
        } else {
            BORDER_MUTED
        });
    }

    for (slot_text, mut text, mut color) in &mut slot_text_query {
        if let Some(spec) = state.spec_for_slot(slot_text.0) {
            text.0 = format_weapon_slot_label(slot_text.0, &spec);
            let active = state.active_slot == slot_text.0;
            color.0 = if active {
                if overdriven {
                    Color::srgb(1.0, 0.62, 0.96)
                } else {
                    TEXT_GOLD
                }
            } else if state.has_mana_for(&spec) {
                TEXT_PARCHMENT
            } else {
                Color::srgb(0.72, 0.36, 0.36)
            };
        }
    }

    let strip = format_artifact_strip(state);
    for mut text in &mut artifact_text_query {
        text.0 = strip.clone();
    }
}

pub(super) type BossAndSealTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<SealCounterText>>,
        Query<'static, 'static, &'static mut Text, With<BossNameText>>,
        Query<'static, 'static, &'static mut Text, With<BossHpText>>,
    ),
>;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_hud_progression_and_boss(
    time: Res<Time>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
    mut boss_hud: ResMut<BossHudState>,
    enemies_query: Query<&CombatTarget, With<EnemyAgent>>,
    mut last_alive: Local<Option<usize>>,
    mut texts: BossAndSealTextSet<'_, '_>,
    mut boss_root: Query<&mut Visibility, (With<BossBarRoot>, Without<BossPhaseBannerText>)>,
    mut banner_vis: Query<&mut Visibility, (With<BossPhaseBannerText>, Without<BossBarRoot>)>,
    mut boss_fill: Query<(&mut Node, &mut BackgroundColor), With<BossBarFill>>,
) {
    if boss_hud.boss_phase_banner_timer > 0.0 {
        boss_hud.boss_phase_banner_timer =
            (boss_hud.boss_phase_banner_timer - time.delta_secs()).max(0.0);
    }
    for mut vis in &mut banner_vis {
        *vis = if boss_hud.active && boss_hud.boss_phase_banner_timer > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let alive_enemies = enemies_query.iter().filter(|t| t.is_active()).count();
    let count_changed = *last_alive != Some(alive_enemies);
    if count_changed {
        *last_alive = Some(alive_enemies);
    }

    if progress.is_changed()
        || run_state.is_changed()
        || player_combat.is_changed()
        || count_changed
    {
        let label = format_progress_line(
            &progress.0,
            &run_state.0,
            player_combat.0.modifiers.len(),
            alive_enemies,
        );
        for mut text in &mut texts.p0() {
            text.0 = label.clone();
        }
    }

    if boss_hud.is_changed() {
        for mut vis in &mut boss_root {
            *vis = if boss_hud.active {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }

        if boss_hud.active {
            let pct = ((boss_hud.current_hp as f32 / boss_hud.max_hp.max(1) as f32) * 100.0)
                .clamp(0.0, 100.0);
            let title = if boss_hud.phase_two {
                format!("{} – PHASE II", boss_hud.name_de)
            } else {
                boss_hud.name_de.to_string()
            };
            let hp_label = format!("{}/{}", boss_hud.current_hp, boss_hud.max_hp);

            for mut text in &mut texts.p1() {
                text.0 = title.clone();
            }
            for mut text in &mut texts.p2() {
                text.0 = hp_label.clone();
            }
            for (mut node, mut color) in &mut boss_fill {
                node.width = Val::Percent(pct);
                color.0 = if boss_hud.phase_two {
                    Color::srgb(0.90, 0.20, 0.56)
                } else {
                    HP_FILL
                };
            }
        }
    }
}

fn compass_dir_8(dx: f32, dz: f32) -> &'static str {
    if dx * dx + dz * dz < 1e-4 {
        return "N";
    }
    let dirs = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];
    // North = (0, -1), East = (1, 0), South = (0, 1), West = (-1, 0)
    let angle = dx.atan2(-dz).rem_euclid(2.0 * PI);
    let sector = ((angle / (2.0 * PI)) * 8.0).round() as usize % 8;
    dirs[sector]
}

pub(super) type MinimapEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Transform, &'static CombatTarget),
    (With<EnemyAgent>, Without<PlayerMotor>),
>;

pub(super) type MinimapSegmentBoxQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static MinimapSegmentBox,
        &'static mut Visibility,
        &'static mut BorderColor,
        &'static mut BackgroundColor,
    ),
    Without<StitchedMinimapRoot>,
>;

pub(super) type AutomapNodeSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<
            'static,
            'static,
            (
                &'static AutomapRoomRect,
                &'static mut Node,
                &'static mut Visibility,
                &'static mut BackgroundColor,
                &'static mut BorderColor,
            ),
        >,
        Query<
            'static,
            'static,
            (
                &'static AutomapPortalDot,
                &'static mut Node,
                &'static mut Visibility,
                &'static mut BackgroundColor,
            ),
        >,
        Query<
            'static,
            'static,
            (
                &'static AutomapEnemyDot,
                &'static mut Node,
                &'static mut Visibility,
            ),
        >,
        Query<
            'static,
            'static,
            (
                &'static AutomapHazardDot,
                &'static mut Node,
                &'static mut Visibility,
            ),
        >,
        Query<
            'static,
            'static,
            (
                &'static AutomapSwitchDot,
                &'static mut Node,
                &'static mut Visibility,
            ),
        >,
        Query<'static, 'static, &'static mut Node, With<AutomapPlayerDot>>,
        Query<'static, 'static, &'static mut Node, With<AutomapPlayerFacingDot>>,
    ),
>;

pub(super) type AutomapSwitchSourceQuery<'w, 's> =
    Query<'w, 's, &'static RuneSwitchProp, (Without<EnemyAgent>, Without<RoomHazard>)>;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_hud_minimap(
    active_room: Option<Res<ActiveRoom>>,
    automap_visible: Res<AutomapVisible>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<EnemyAgent>)>,
    enemies_query: MinimapEnemyQuery<'_, '_>,
    mut minimap_root: Query<
        &mut Visibility,
        (With<StitchedMinimapRoot>, Without<MinimapSegmentBox>),
    >,
    mut compass_query: Query<&mut Text, (With<MinimapCompassText>, Without<MinimapSegmentText>)>,
    mut seg_boxes: MinimapSegmentBoxQuery<'_, '_>,
    mut seg_texts: Query<
        (&MinimapSegmentText, &mut Text, &mut TextColor),
        Without<MinimapCompassText>,
    >,
) {
    let Some(room) = active_room else {
        return;
    };
    let show_map = automap_visible.0;
    for mut vis in &mut minimap_root {
        *vis = if show_map {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if !show_map {
        return;
    }

    let Ok(player_tf) = player_query.single() else {
        return;
    };
    let p_pos = player_tf.translation;
    let forward = player_tf.forward();
    let heading = compass_dir_8(forward.x, forward.z);

    let current_seg_idx = room
        .floor_segments
        .iter()
        .find(|s| s.contains_xz(p_pos.x, p_pos.z))
        .map_or(0, |s| s.index);

    let mut seg_alive_counts = vec![0_usize; room.floor_segments.len().max(1)];
    let mut nearest_enemy: Option<(f32, &str)> = None;
    for (e_tf, target) in &enemies_query {
        if !target.is_active() {
            continue;
        }
        let e_pos = e_tf.translation;
        let dx = e_pos.x - p_pos.x;
        let dz = e_pos.z - p_pos.z;
        let dist = (dx * dx + dz * dz).sqrt();
        if nearest_enemy.is_none_or(|(best_d, _)| dist < best_d) {
            nearest_enemy = Some((dist, compass_dir_8(dx, dz)));
        }
        if let Some(seg) = room
            .floor_segments
            .iter()
            .find(|s| s.contains_xz(e_pos.x, e_pos.z))
        {
            seg_alive_counts[seg.index] += 1;
        } else {
            let fallback_idx = current_seg_idx.min(seg_alive_counts.len() - 1);
            seg_alive_counts[fallback_idx] += 1;
        }
    }

    let compass_line = if let Some((dist, dir)) = nearest_enemy {
        format!("Karte [M] · {heading} · Feind: {dir} ({dist:.0}m)")
    } else if let Some(door_xz) = room
        .floor_segments
        .get(current_seg_idx)
        .and_then(|s| s.door_north_xz)
    {
        let dx = door_xz[0] - p_pos.x;
        let dz = door_xz[1] - p_pos.z;
        let dist = (dx * dx + dz * dz).sqrt();
        format!(
            "Karte [M] · {heading} · Tor: {} ({dist:.0}m)",
            compass_dir_8(dx, dz)
        )
    } else {
        format!("Karte [M] · {heading} · Raum klar")
    };
    for mut text in &mut compass_query {
        if text.0 != compass_line {
            text.0 = compass_line.clone();
        }
    }

    let show_seg_list = room.floor_segments.len() > 1;
    for (seg_box, mut vis, mut border, mut bg) in &mut seg_boxes {
        if !show_seg_list {
            *vis = Visibility::Hidden;
            continue;
        }
        let Some(seg) = room.floor_segments.get(seg_box.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        let is_current = seg.index == current_seg_idx;
        let alive = seg_alive_counts.get(seg.index).copied().unwrap_or(0);
        *border = BorderColor::all(if is_current {
            BORDER_HIGHLIGHT
        } else if alive == 0 {
            GREEN_MANA_FILL
        } else {
            BORDER_MUTED
        });
        *bg = BackgroundColor(if is_current {
            Color::srgba(0.24, 0.18, 0.28, 0.92)
        } else {
            Color::srgba(0.11, 0.09, 0.15, 0.85)
        });
    }

    if show_seg_list {
        for (seg_text, mut text, mut color) in &mut seg_texts {
            let Some(seg) = room.floor_segments.get(seg_text.0) else {
                continue;
            };
            let is_current = seg.index == current_seg_idx;
            let alive = seg_alive_counts.get(seg.index).copied().unwrap_or(0);
            let marker = if is_current { "▶ " } else { "" };
            let status = if alive == 0 {
                "✓".to_string()
            } else {
                format!("{alive}F")
            };
            let label = format!(
                "{marker}{}. {} [{status}]",
                seg.index + 1,
                room_display_name_de(&seg.room_id)
            );
            if text.0 != label {
                text.0 = label;
            }
            color.0 = if is_current {
                TEXT_GOLD
            } else if alive == 0 {
                GREEN_MANA_FILL
            } else {
                TEXT_PARCHMENT
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_hud_automap_canvas(
    active_room: Option<Res<ActiveRoom>>,
    automap_visible: Res<AutomapVisible>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<EnemyAgent>)>,
    enemies_query: MinimapEnemyQuery<'_, '_>,
    hazards_query: Query<&RoomHazard, (Without<EnemyAgent>, Without<PlayerMotor>)>,
    switches_query: AutomapSwitchSourceQuery<'_, '_>,
    mut automap_nodes: AutomapNodeSet<'_, '_>,
) {
    if !automap_visible.0 {
        return;
    }
    let Some(room) = active_room else {
        return;
    };
    let Ok(player_tf) = player_query.single() else {
        return;
    };
    let p_pos = player_tf.translation;
    let forward = player_tf.forward();

    let current_seg_idx = room
        .floor_segments
        .iter()
        .find(|s| s.contains_xz(p_pos.x, p_pos.z))
        .map_or(0, |s| s.index);

    let mut seg_alive_counts = vec![0_usize; room.floor_segments.len().max(1)];
    let mut enemy_positions = Vec::new();
    for (e_tf, target) in &enemies_query {
        if !target.is_active() {
            continue;
        }
        let e_pos = e_tf.translation;
        enemy_positions.push(e_pos);
        if let Some(seg) = room
            .floor_segments
            .iter()
            .find(|s| s.contains_xz(e_pos.x, e_pos.z))
        {
            seg_alive_counts[seg.index] += 1;
        } else {
            let fallback_idx = current_seg_idx.min(seg_alive_counts.len() - 1);
            seg_alive_counts[fallback_idx] += 1;
        }
    }

    // Project world XZ onto 220 x 136 px AutomapCanvas
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for seg in &room.floor_segments {
        min_x = min_x.min(seg.min_xz[0]);
        max_x = max_x.max(seg.max_xz[0]);
        min_z = min_z.min(seg.min_xz[1]);
        max_z = max_z.max(seg.max_xz[1]);
    }
    if !min_x.is_finite() {
        for s in &room.definition.solids {
            min_x = min_x.min(s.min[0]);
            max_x = max_x.max(s.max[0]);
            min_z = min_z.min(s.min[2]);
            max_z = max_z.max(s.max[2]);
        }
    }
    if !min_x.is_finite() {
        min_x = -12.0;
        max_x = 12.0;
        min_z = -12.0;
        max_z = 12.0;
    }
    let span_x = (max_x - min_x).max(8.0);
    let span_z = (max_z - min_z).max(8.0);
    let scale = (198.0 / span_x).min(116.0 / span_z);
    let off_x = (220.0 - span_x * scale) * 0.5;
    let off_z = (136.0 - span_z * scale) * 0.5;
    let project = |wx: f32, wz: f32| -> (f32, f32) {
        (
            (off_x + (wx - min_x) * scale).clamp(4.0, 214.0),
            (off_z + (wz - min_z) * scale).clamp(4.0, 130.0),
        )
    };

    for (rect, mut node, mut vis, mut bg, mut border) in &mut automap_nodes.p0() {
        let seg_opt = room.floor_segments.get(rect.0);
        if let Some(seg) = seg_opt {
            *vis = Visibility::Inherited;
            let (x0, z0) = project(seg.min_xz[0], seg.min_xz[1]);
            let (x1, z1) = project(seg.max_xz[0], seg.max_xz[1]);
            node.left = Val::Px(x0);
            node.top = Val::Px(z0);
            node.width = Val::Px((x1 - x0).max(8.0));
            node.height = Val::Px((z1 - z0).max(8.0));
            let is_cur = seg.index == current_seg_idx;
            let cleared = seg_alive_counts.get(seg.index).copied().unwrap_or(0) == 0;
            *bg = BackgroundColor(if is_cur {
                Color::srgba(0.24, 0.20, 0.32, 0.85)
            } else {
                Color::srgba(0.11, 0.09, 0.16, 0.72)
            });
            *border = BorderColor::all(if is_cur {
                BORDER_HIGHLIGHT
            } else if cleared {
                GREEN_MANA_FILL
            } else {
                BORDER_MUTED
            });
        } else {
            *vis = Visibility::Hidden;
        }
    }

    for (dot, mut node, mut vis, mut bg) in &mut automap_nodes.p1() {
        if let Some(portal) = room.definition.portals.get(dot.0) {
            *vis = Visibility::Inherited;
            let (px, pz) = project(portal.position[0], portal.position[2]);
            node.left = Val::Px(px - 3.0);
            node.top = Val::Px(pz - 3.0);
            *bg = BackgroundColor(Color::srgb(0.45, 0.78, 1.0));
        } else {
            *vis = Visibility::Hidden;
        }
    }

    for (dot, mut node, mut vis) in &mut automap_nodes.p2() {
        if let Some(ep) = enemy_positions.get(dot.0) {
            *vis = Visibility::Inherited;
            let (px, pz) = project(ep.x, ep.z);
            node.left = Val::Px(px - 2.5);
            node.top = Val::Px(pz - 2.5);
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let hazard_positions: Vec<Vec3> = hazards_query
        .iter()
        .map(|h| Vec3::from_array(h.def.position))
        .collect();
    for (dot, mut node, mut vis) in &mut automap_nodes.p3() {
        if let Some(hp) = hazard_positions.get(dot.0) {
            *vis = Visibility::Inherited;
            let (px, pz) = project(hp.x, hp.z);
            node.left = Val::Px(px - 3.5);
            node.top = Val::Px(pz - 3.5);
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let switch_positions: Vec<Vec3> = switches_query
        .iter()
        .filter(|sw| !sw.activated)
        .map(|sw| sw.position)
        .collect();
    for (dot, mut node, mut vis) in &mut automap_nodes.p4() {
        if let Some(sp) = switch_positions.get(dot.0) {
            *vis = Visibility::Inherited;
            let (px, pz) = project(sp.x, sp.z);
            node.left = Val::Px(px - 3.0);
            node.top = Val::Px(pz - 3.0);
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let (px, pz) = project(p_pos.x, p_pos.z);
    for mut node in &mut automap_nodes.p5() {
        node.left = Val::Px(px - 3.5);
        node.top = Val::Px(pz - 3.5);
    }
    let look = Vec2::new(forward.x, forward.z).normalize_or_zero() * 7.0;
    for mut node in &mut automap_nodes.p6() {
        node.left = Val::Px((px + look.x - 2.0).clamp(4.0, 214.0));
        node.top = Val::Px((pz + look.y - 2.0).clamp(4.0, 130.0));
    }
}

type RunInspectTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<RunInspectStatsText>>,
        Query<'static, 'static, &'static mut Text, With<RunInspectSynergiesText>>,
        Query<'static, 'static, &'static mut Text, With<RunInspectRelicsText>>,
    ),
>;

pub(super) fn update_run_inspect_overlay(
    keyboard: Res<ButtonInput<KeyCode>>,
    player_combat: Res<PlayerCombat>,
    run_state: Res<RunStateRes>,
    mut root_query: Query<&mut Visibility, With<RunInspectOverlayRoot>>,
    mut texts: RunInspectTextSet<'_, '_>,
) {
    let show = keyboard.pressed(KeyCode::Tab);
    for mut vis in &mut root_query {
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if !show {
        return;
    }

    let c = &player_combat.0;
    let m = &c.modifiers;
    let total_dmg_pct = m.damage_multiplier() * c.meta_damage_mult * 100.0;
    let asc_line = if run_state.0.active && run_state.0.ascension_level > 0 {
        let asc = ascension_spec(run_state.0.ascension_level);
        format!(" · Fluch {}: {}", asc.level, asc.title_de)
    } else {
        String::new()
    };
    let stats_line = format!(
        "Klasse: {}{asc_line}\nSchaden: {total_dmg_pct:.0}% · Tempo: {:.0}% · Manakosten: {:.0}% · Overdrive-Gain: {:.0}% · Erlittener Schaden: {:.0}%",
        c.class.display_name_de(),
        (1.0 / m.cooldown_multiplier()) * 100.0,
        m.mana_cost_multiplier() * 100.0,
        m.overdrive_charge_multiplier() * c.meta_overdrive_mult * 100.0,
        m.incoming_damage_multiplier() * 100.0,
    );

    let active_syn = m.active_duo_synergies();
    let syn_line = if active_syn.is_empty() {
        let hints: Vec<String> = DuoSynergyId::ALL
            .iter()
            .map(|&id| {
                let s = duo_synergy_spec(id);
                format!("- {}: {} ({})", s.name_de, s.requirement_de, s.bonus_de)
            })
            .collect();
        format!(
            "Aktive Duo-Synergien: Keine\nMögliche Paare:\n{}",
            hints.join("\n")
        )
    } else {
        let items: Vec<String> = active_syn
            .iter()
            .map(|&id| {
                let s = duo_synergy_spec(id);
                format!("+ {}: {}", s.name_de, s.bonus_de)
            })
            .collect();
        format!(
            "Aktive Duo-Synergien ({}):\n{}",
            active_syn.len(),
            items.join("\n")
        )
    };

    let relics_line = if m.modifiers.is_empty() {
        "Gesammelte Runen: Noch keine (Kämpfe in Roguelite-Kammern für Synergien)".to_string()
    } else {
        let names: Vec<&str> = m.modifiers.iter().map(|d| d.label_de.as_str()).collect();
        format!("Gesammelte Runen ({}): {}", names.len(), names.join(", "))
    };

    for mut text in &mut texts.p0() {
        if text.0 != stats_line {
            text.0 = stats_line.clone();
        }
    }
    for mut text in &mut texts.p1() {
        if text.0 != syn_line {
            text.0 = syn_line.clone();
        }
    }
    for mut text in &mut texts.p2() {
        if text.0 != relics_line {
            text.0 = relics_line.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::PlayerClass;

    #[test]
    fn initial_vital_bar_percentages_reflect_starting_mana_and_overdrive() {
        let iron_priest = PlayerCombatState::new(PlayerClass::IronPriest);
        let (hp, blue, green, od, dash) = vital_bar_percentages(&iron_priest);
        assert!((hp - 100.0).abs() < 0.01);
        assert!((blue - 80.0).abs() < 0.01);
        assert!((green - 60.0).abs() < 0.01);
        assert!((od - 0.0).abs() < 0.01);
        assert!((dash - 100.0).abs() < 0.01);
    }

    #[test]
    fn playing_hud_spawns_vital_bars_with_actual_initial_widths() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::input::InputPlugin,
            bevy::state::app::StatesPlugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_state::<crate::game::state::AppState>()
        .init_resource::<UiFonts>()
        .init_resource::<PlayerCombat>()
        .init_resource::<CampaignProgressRes>()
        .init_resource::<RunStateRes>()
        .init_resource::<BossHudState>()
        .init_resource::<VisualMode>()
        .init_resource::<AutomapVisible>()
        .add_plugins(crate::game::visuals::VisualsPlugin)
        .add_systems(
            OnEnter(crate::game::state::AppState::Playing),
            spawn_playing_hud,
        );

        app.update();
        app.world_mut()
            .resource_mut::<NextState<crate::game::state::AppState>>()
            .set(crate::game::state::AppState::Playing);
        app.update();
        app.update();

        let world = app.world_mut();
        let hp_w = world
            .query_filtered::<&Node, With<HealthBarFill>>()
            .single(world)
            .expect("HealthBarFill")
            .width;
        let blue_w = world
            .query_filtered::<&Node, With<BlueManaBarFill>>()
            .single(world)
            .expect("BlueManaBarFill")
            .width;
        let green_w = world
            .query_filtered::<&Node, With<GreenManaBarFill>>()
            .single(world)
            .expect("GreenManaBarFill")
            .width;
        let od_w = world
            .query_filtered::<&Node, With<OverdriveBarFill>>()
            .single(world)
            .expect("OverdriveBarFill")
            .width;
        let assert_pct = |val: Val, expected: f32, label: &str| match val {
            Val::Percent(actual) => assert!(
                (actual - expected).abs() < 0.01,
                "{label}: expected {expected}%, got {actual}%"
            ),
            other => panic!("{label}: expected Val::Percent, got {other:?}"),
        };
        assert_pct(hp_w, 100.0, "HP");
        assert_pct(blue_w, 80.0, "Blue Mana");
        assert_pct(green_w, 60.0, "Green Mana");
        assert_pct(od_w, 0.0, "Overdrive");
    }
}
