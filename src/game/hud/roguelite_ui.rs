//! Roguelite reward/shrine, branching route, Meta-Altar, and run chronicle screens.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;

use crate::domain::combat::PlayerCombatState;
use crate::domain::modifiers::duo_synergy_spec;
use crate::domain::persistence::{ascension_spec, MetaProgression, MetaUpgradeId};
use crate::domain::roguelite::{ChamberMutator, RelicRarity, RunState, ShrineOffer};
use crate::game::state::{PlayerCombat, RogueliteStatsRes, RunStateRes};

use super::{
    format_duration_mm_ss, room_display_name_de, spawn_divider, spawn_flex_button,
    spawn_menu_button, spawn_sized_button, ButtonStyle, ButtonTextTag, MenuAction,
    MetaAltarMenuRoot, RunHistoryMenuRoot, RunRewardMenuRoot, RunRouteMenuRoot, UiFonts, BG_DARK,
    BLUE_MANA_FILL, BORDER_HIGHLIGHT, BTN_BORDER, BTN_NORMAL, INSET_BG, OVERDRIVE_FILL, PANEL_BG,
    TEXT_GOLD, TEXT_MUTED, TEXT_PARCHMENT,
};

#[derive(Component)]
pub(super) struct RunRewardSnapshot {
    reroll_count: u32,
    shrine_used: bool,
}

#[derive(Component)]
pub(super) struct MetaAltarSnapshot(MetaProgression);

pub(super) fn spawn_run_reward_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
) {
    build_run_reward_ui(&mut commands, &fonts, &run_state.0, &player_combat.0);
}

pub(super) fn rebuild_run_reward_on_shrine(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
    roots: Query<(Entity, &RunRewardSnapshot), With<RunRewardMenuRoot>>,
) {
    if !run_state.is_changed() {
        return;
    }
    let needs_rebuild = roots.iter().any(|(_, snap)| {
        snap.reroll_count != run_state.0.reroll_count
            || snap.shrine_used != run_state.0.shrine_used_this_stage
    });
    if !needs_rebuild {
        return;
    }
    for (entity, _) in &roots {
        commands.entity(entity).despawn();
    }
    build_run_reward_ui(&mut commands, &fonts, &run_state.0, &player_combat.0);
}

fn build_run_reward_ui(
    commands: &mut Commands,
    fonts: &UiFonts,
    run_state: &RunState,
    combat: &PlayerCombatState,
) {
    let stage_num = run_state.current_stage + 1;
    let total = run_state.total_stages();
    let seed = run_state.seed().unwrap_or(0);
    let boss_preview = if stage_num + 1 == total {
        format!(
            " · Nächster Boss: {}",
            run_state.boss_kind().display_name_de()
        )
    } else {
        String::new()
    };

    commands
        .spawn((
            RunRewardMenuRoot,
            RunRewardSnapshot {
                reroll_count: run_state.reroll_count,
                shrine_used: run_state.shrine_used_this_stage,
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.03, 0.09, 0.84)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(840.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(24.0)),
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("RUNEN- & ALCHEMIE-BELOHNUNG"),
                    fonts.bold(30.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                let heal_amt = run_state.post_chamber_heal_amount();
                let reward_prompt = if run_state.current_mutator() == ChamberMutator::EliteGauntlet
                {
                    format!(
                        "Elite-Kammer {stage_num}/{total} geräumt (Seed #{seed}){boss_preview} – Seltene Rune garantiert + Bonus-Artefakt (+{heal_amt} LP & +25 Mana)!"
                    )
                } else {
                    format!(
                        "Kammer {stage_num}/{total} geräumt (Seed #{seed}){boss_preview} – Wähle 1 Synergie (+{heal_amt} LP & +25 Mana):"
                    )
                };
                panel.spawn((
                    Text::new(reward_prompt),
                    fonts.regular(15.0),
                    TextColor(TEXT_PARCHMENT),
                    TextLayout::justify(Justify::Center),
                ));

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(14.0),
                        margin: UiRect::vertical(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        for (idx, relic) in run_state.pending_rewards.iter().enumerate() {
                            let rarity_color = match relic.rarity {
                                RelicRarity::Common => TEXT_MUTED,
                                RelicRarity::Rare => BLUE_MANA_FILL,
                                RelicRarity::Eldritch => OVERDRIVE_FILL,
                            };
                            let header_text = match relic.class_filter {
                                Some(cls) => format!(
                                    "{} · [{}]",
                                    relic.rarity.display_name_de(),
                                    cls.display_name_de()
                                ),
                                None => relic.rarity.display_name_de().to_string(),
                            };
                            row.spawn((
                                UiButton,
                                Hovered::default(),
                                MenuAction::PickRunReward(idx),
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: Val::Px(0.0),
                                    min_height: Val::Px(148.0),
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::FlexStart,
                                    align_items: AlignItems::FlexStart,
                                    padding: UiRect::all(Val::Px(14.0)),
                                    row_gap: Val::Px(8.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_NORMAL),
                                BorderColor::all(BTN_BORDER),
                            ))
                            .with_children(|card| {
                                card.spawn((
                                    Text::new(header_text),
                                    fonts.bold(12.5),
                                    TextColor(rarity_color),
                                ));
                                card.spawn((
                                    Text::new(relic.modifier.label_de.clone()),
                                    fonts.bold(18.0),
                                    TextColor(TEXT_GOLD),
                                ));
                                card.spawn((
                                    Text::new(relic.description_de),
                                    fonts.regular(14.0),
                                    TextColor(TEXT_PARCHMENT),
                                ));
                                let unlocked =
                                    combat.modifiers.preview_new_synergies(&relic.modifier);
                                if let Some(&syn_id) = unlocked.first() {
                                    let spec = duo_synergy_spec(syn_id);
                                    card.spawn((
                                        Text::new(format!(
                                            "+ Duo-Synergie: {} ({})",
                                            spec.name_de, spec.bonus_de
                                        )),
                                        fonts.bold(12.5),
                                        TextColor(TEXT_GOLD),
                                    ));
                                }
                            });
                        }
                    });

                spawn_divider(panel);

                // Alchemy Shrine optional bargain strip
                panel.spawn((
                    Text::new(format!(
                        "Alchemie-Schrein (LP {}/{} · Blau {} · Grün {})",
                        combat.health, combat.max_health, combat.blue_mana, combat.green_mana
                    )),
                    fonts.bold(13.5),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));

                if run_state.shrine_used_this_stage {
                    panel.spawn((
                        Text::new("Alchemie-Schrein in dieser Kammer bereits genutzt."),
                        fonts.regular(13.5),
                        TextColor(TEXT_MUTED),
                        TextLayout::justify(Justify::Center),
                    ));
                } else {
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|row| {
                            let blood_label = if combat.health > 25 {
                                "Blut-Altar (-20 LP → +1 Artefakt & +35 Mana)"
                            } else {
                                "Blut-Altar (Zu wenig LP)"
                            };
                            let reroll_label = if combat.blue_mana >= 30 && combat.green_mana >= 30
                            {
                                "Runen-Schmiede (-30 Mana → Neu würfeln)"
                            } else {
                                "Runen-Schmiede (30 Blau & Grün benötigt)"
                            };
                            spawn_flex_button(
                                row,
                                fonts,
                                blood_label,
                                MenuAction::UseShrine(ShrineOffer::BloodOffering),
                                ButtonTextTag::None,
                                ButtonStyle::Standard,
                                1.0,
                                42.0,
                            );
                            spawn_flex_button(
                                row,
                                fonts,
                                reroll_label,
                                MenuAction::UseShrine(ShrineOffer::RuneReroll),
                                ButtonTextTag::None,
                                ButtonStyle::Standard,
                                1.0,
                                42.0,
                            );
                        });
                }
            });
        });
}

pub(super) fn spawn_run_route_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    run_state: Res<RunStateRes>,
) {
    let stage_num = run_state.0.current_stage + 1;
    let total = run_state.0.total_stages();
    let seed = run_state.0.seed().unwrap_or(0);
    let boss_name = run_state.0.boss_kind().display_name_de();

    commands
        .spawn((
            RunRouteMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.04, 0.08, 0.86)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(720.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(24.0)),
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PFAD WÄHLEN"),
                    fonts.bold(32.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(format!(
                        "Kammer {stage_num}/{total} wählen (Seed #{seed}) · Endboss: {boss_name}"
                    )),
                    fonts.regular(15.0),
                    TextColor(TEXT_PARCHMENT),
                    TextLayout::justify(Justify::Center),
                ));

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(16.0),
                        margin: UiRect::vertical(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        for (idx, spec) in run_state.0.pending_route_choices.iter().enumerate() {
                            let mutator_color = match spec.mutator {
                                ChamberMutator::Standard => TEXT_MUTED,
                                ChamberMutator::EliteGauntlet => TEXT_GOLD,
                                ChamberMutator::ArcaneLeyline => BLUE_MANA_FILL,
                                ChamberMutator::BloodEclipse => OVERDRIVE_FILL,
                            };
                            row.spawn((
                                UiButton,
                                Hovered::default(),
                                MenuAction::PickRoute(idx),
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: Val::Px(0.0),
                                    min_height: Val::Px(156.0),
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::FlexStart,
                                    align_items: AlignItems::FlexStart,
                                    padding: UiRect::all(Val::Px(16.0)),
                                    row_gap: Val::Px(8.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_NORMAL),
                                BorderColor::all(BTN_BORDER),
                            ))
                            .with_children(|card| {
                                card.spawn((
                                    Text::new(spec.mutator.display_name_de()),
                                    fonts.bold(13.0),
                                    TextColor(mutator_color),
                                ));
                                card.spawn((
                                    Text::new(spec.title_de.clone()),
                                    fonts.bold(18.0),
                                    TextColor(TEXT_GOLD),
                                ));
                                if spec.stitched_room_ids.len() > 1 {
                                    let hall_chain: Vec<&str> = spec
                                        .stitched_room_ids
                                        .iter()
                                        .map(|id| room_display_name_de(id))
                                        .collect();
                                    card.spawn((
                                        Text::new(format!("Pfad: {}", hall_chain.join(" → "))),
                                        fonts.regular(12.5),
                                        TextColor(TEXT_MUTED),
                                    ));
                                }
                                card.spawn((
                                    Text::new(spec.mutator.description_de()),
                                    fonts.regular(14.0),
                                    TextColor(TEXT_PARCHMENT),
                                ));
                                card.spawn((
                                    Text::new(format!(
                                        "Gegner-LP: {:.0}% · Schaden: {:.0}%",
                                        spec.enemy_hp_scale * 100.0,
                                        spec.enemy_damage_scale * 100.0
                                    )),
                                    fonts.regular(12.5),
                                    TextColor(TEXT_MUTED),
                                ));
                            });
                        }
                    });
            });
        });
}

pub(super) fn spawn_meta_altar_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    roguelite_stats: Res<RogueliteStatsRes>,
) {
    build_meta_altar_ui(&mut commands, &fonts, &roguelite_stats.0.meta);
}

pub(super) fn rebuild_meta_altar_on_change(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    roguelite_stats: Res<RogueliteStatsRes>,
    roots: Query<(Entity, &MetaAltarSnapshot), With<MetaAltarMenuRoot>>,
) {
    if !roguelite_stats.is_changed() {
        return;
    }
    let meta = &roguelite_stats.0.meta;
    let needs_rebuild = roots.iter().any(|(_, snap)| snap.0 != *meta);
    if !needs_rebuild {
        return;
    }
    for (entity, _) in &roots {
        commands.entity(entity).despawn();
    }
    build_meta_altar_ui(&mut commands, &fonts, meta);
}

fn build_meta_altar_ui(commands: &mut Commands, fonts: &UiFonts, meta: &MetaProgression) {
    let asc = ascension_spec(meta.selected_ascension);
    let asc_label = format!(
        "Fluchstufe {}/{}: {}",
        meta.selected_ascension, meta.max_unlocked_ascension, asc.title_de
    );

    commands
        .spawn((
            MetaAltarMenuRoot,
            MetaAltarSnapshot(meta.clone()),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_DARK),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(680.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(24.0)),
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("ALTAR DER EWIGKEIT"),
                    fonts.bold(32.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(format!(
                        "Seelen-Essenz: {} · Gesamt verdient: {} · Höchster bezwungener Fluch: {}",
                        meta.essence, meta.total_essence_earned, meta.highest_ascension_cleared
                    )),
                    fonts.regular(14.0),
                    TextColor(TEXT_PARCHMENT),
                    TextLayout::justify(Justify::Center),
                ));

                // Ascension selector row
                panel
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(9.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(INSET_BG),
                        BorderColor::all(BTN_BORDER),
                    ))
                    .with_children(|row| {
                        spawn_sized_button(
                            row,
                            fonts,
                            "-",
                            MenuAction::AdjustAscension(-1),
                            ButtonTextTag::None,
                            42.0,
                        );
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|mid| {
                            mid.spawn((
                                Text::new(asc_label),
                                fonts.bold(15.5),
                                TextColor(TEXT_GOLD),
                                TextLayout::justify(Justify::Center),
                            ));
                            mid.spawn((
                                Text::new(asc.description_de),
                                fonts.regular(12.5),
                                TextColor(TEXT_MUTED),
                                TextLayout::justify(Justify::Center),
                            ));
                        });
                        spawn_sized_button(
                            row,
                            fonts,
                            "+",
                            MenuAction::AdjustAscension(1),
                            ButtonTextTag::None,
                            42.0,
                        );
                    });

                // 5 permanent Soul Essence upgrades
                for upgrade in MetaUpgradeId::ALL {
                    let rank = meta.rank(upgrade);
                    let cost_opt = upgrade.cost_for_next_rank(rank);
                    let btn_label = match cost_opt {
                        Some(cost) => format!("{cost} Essenz"),
                        None => "Maximal".to_string(),
                    };
                    let row_bg = if meta.can_afford(upgrade) {
                        Color::srgb(0.16, 0.13, 0.20)
                    } else {
                        Color::srgb(0.11, 0.09, 0.14)
                    };
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(row_bg),
                            BorderColor::all(BTN_BORDER),
                        ))
                        .with_children(|row| {
                            row.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(2.0),
                                ..default()
                            })
                            .with_children(|info| {
                                info.spawn((
                                    Text::new(format!(
                                        "{} (Stufe {rank}/3)",
                                        upgrade.display_name_de()
                                    )),
                                    fonts.bold(15.0),
                                    TextColor(TEXT_GOLD),
                                ));
                                info.spawn((
                                    Text::new(upgrade.description_de()),
                                    fonts.regular(12.5),
                                    TextColor(TEXT_PARCHMENT),
                                ));
                            });
                            spawn_sized_button(
                                row,
                                fonts,
                                &btn_label,
                                MenuAction::BuyMetaUpgrade(upgrade),
                                ButtonTextTag::None,
                                128.0,
                            );
                        });
                }

                spawn_divider(panel);

                spawn_menu_button(
                    panel,
                    fonts,
                    "Zurück zum Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                    ButtonStyle::Primary,
                );
            });
        });
}

pub(super) fn spawn_run_history_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    roguelite_stats: Res<RogueliteStatsRes>,
) {
    let s = &roguelite_stats.0;
    let best_suffix = s.fastest_victory_secs.map_or_else(String::new, |secs| {
        format!(" · Bestzeit: {}", format_duration_mm_ss(secs))
    });
    let loop_suffix = if s.deepest_loop > 1 {
        format!(" · Max-Schleife: {}", s.deepest_loop)
    } else {
        String::new()
    };
    let asc_suffix = if s.meta.highest_ascension_cleared > 0 {
        format!(" · Max-Fluch: {}", s.meta.highest_ascension_cleared)
    } else {
        String::new()
    };
    let summary = format!(
        "Siege: {}/{} · Serie: {} (Best: {}) · Essenz: {}{best_suffix}{loop_suffix}{asc_suffix}",
        s.victories, s.total_runs, s.current_streak, s.best_streak, s.meta.essence
    );

    commands
        .spawn((
            RunHistoryMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_DARK),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(640.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(24.0)),
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("RUN-CHRONIK"),
                    fonts.bold(32.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(summary),
                    fonts.regular(14.5),
                    TextColor(TEXT_PARCHMENT),
                    TextLayout::justify(Justify::Center),
                ));

                spawn_divider(panel);

                if s.recent_runs.is_empty() {
                    panel.spawn((
                        Text::new("Noch keine abgeschlossenen Roguelite-Runs."),
                        fonts.regular(14.5),
                        TextColor(TEXT_MUTED),
                        TextLayout::justify(Justify::Center),
                    ));
                } else {
                    for entry in &s.recent_runs {
                        let status = if entry.victory { "Sieg" } else { "Gefallen" };
                        let line_color = if entry.victory {
                            TEXT_GOLD
                        } else {
                            Color::srgb(0.90, 0.42, 0.38)
                        };
                        let loop_prefix = if entry.loop_depth > 1 {
                            format!("S{} · ", entry.loop_depth)
                        } else {
                            String::new()
                        };
                        let asc_prefix = if entry.ascension_level > 0 {
                            format!("F{} · ", entry.ascension_level)
                        } else {
                            String::new()
                        };
                        let line = format!(
                            "#{seed} · {loop_prefix}{asc_prefix}{} · {} ({}/{}) · {} · {} Runen",
                            entry.class.display_name_de(),
                            status,
                            entry.chambers_cleared,
                            entry.total_chambers,
                            format_duration_mm_ss(entry.duration_secs),
                            entry.relic_count,
                            seed = entry.seed,
                        );
                        panel.spawn((
                            Text::new(line),
                            fonts.regular(13.5),
                            TextColor(line_color),
                            TextLayout::justify(Justify::Center),
                        ));
                    }
                }

                spawn_divider(panel);

                spawn_menu_button(
                    panel,
                    &fonts,
                    "Zurück",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                    ButtonStyle::Primary,
                );
            });
        });
}
