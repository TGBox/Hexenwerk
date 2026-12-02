//! Main, settings, pause, defeated, and victory menu screens.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;
use bevy::window::PrimaryWindow;

use crate::domain::combat::{weapon_spec_for_mode, PlayerClass};
use crate::domain::persistence::compute_run_essence;
use crate::domain::progression::CampaignProgress;
use crate::game::state::{
    CampaignProgressRes, PlayerCombat, RogueliteStatsRes, RunStateRes, SelectedRunSeed,
    UserSettingsRes, VisualMode,
};

use super::{
    display_mode_label, format_active_relics, format_duration_mm_ss, spawn_menu_button,
    spawn_settings_stepper_row, spawn_sized_button, ButtonTextTag, ClassCard, DefeatedMenuRoot,
    MainMenuRoot, MenuAction, PauseMenuRoot, SettingsMenuRoot, SettingsValueTag, VictoryMenuRoot,
    BG_DARK, BORDER_HIGHLIGHT, BORDER_MUTED, BTN_BORDER, BTN_NORMAL, CARD_SELECTED_BG, PANEL_BG,
    TEXT_GOLD, TEXT_MUTED, TEXT_PARCHMENT,
};

pub(super) fn spawn_main_menu(
    mut commands: Commands,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    roguelite_stats: Res<RogueliteStatsRes>,
    selected_seed: Res<SelectedRunSeed>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());
    let active_class = player_combat.0.class;
    let has_saved_progress = progress.0.seal_count() > 0 || progress.0.boss_defeated;
    let seed_label = format!("Seed: #{} ↻", selected_seed.0);

    commands
        .spawn((
            MainMenuRoot,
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
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(32.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("HEXENWERK"),
                    TextFont {
                        font_size: FontSize::Px(46.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new("Stufe 2 – Verbundene Etagen, Altar der Ewigkeit & Fluchstufen"),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
                if has_saved_progress {
                    let status_text = if progress.0.boss_defeated {
                        "Gespeicherter Fortschritt: Sanktuarium-Wächter bezwungen".to_string()
                    } else {
                        format!(
                            "Gespeicherter Fortschritt: {}/{} Flügel-Siegel",
                            progress.0.seal_count(),
                            CampaignProgress::TOTAL_SEALS
                        )
                    };
                    panel.spawn((
                        Text::new(status_text),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(TEXT_GOLD),
                    ));
                }
                if roguelite_stats.0.total_runs > 0
                    || roguelite_stats.0.meta.essence > 0
                    || roguelite_stats.0.meta.total_essence_earned > 0
                {
                    let s = &roguelite_stats.0;
                    let best_suffix = s.fastest_victory_secs.map_or_else(String::new, |secs| {
                        format!(" · Bestzeit: {}", format_duration_mm_ss(secs))
                    });
                    let loop_suffix = if s.deepest_loop > 1 {
                        format!(" · Max-Schleife: {}", s.deepest_loop)
                    } else {
                        String::new()
                    };
                    let asc_suffix = if s.meta.selected_ascension > 0 {
                        format!(
                            " · Fluch {}/{}",
                            s.meta.selected_ascension, s.meta.max_unlocked_ascension
                        )
                    } else {
                        String::new()
                    };
                    let stats_line = format!(
                        "Bilanz: {}/{} Siege · Serie: {} · Essenz: {}{best_suffix}{loop_suffix}{asc_suffix}",
                        s.victories, s.total_runs, s.current_streak, s.meta.essence
                    );
                    panel.spawn((
                        Text::new(stats_line),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(TEXT_PARCHMENT),
                    ));
                }

                // Side-by-side class selection cards
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(12.0),
                        margin: UiRect::vertical(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        for class in PlayerClass::ALL {
                            spawn_class_card(row, class, active_class);
                        }
                    });

                spawn_menu_button(
                    panel,
                    "Sanktuarium betreten",
                    MenuAction::EnterSanctuary,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Roguelite-Run starten",
                    MenuAction::StartRogueliteRun,
                    ButtonTextTag::None,
                );
                panel
                    .spawn(Node {
                        width: Val::Px(310.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_sized_button(
                            row,
                            &seed_label,
                            MenuAction::RollRunSeed,
                            ButtonTextTag::Seed,
                            185.0,
                        );
                        spawn_sized_button(
                            row,
                            "Tages-Seed",
                            MenuAction::UseDailySeed,
                            ButtonTextTag::None,
                            115.0,
                        );
                    });
                panel
                    .spawn(Node {
                        width: Val::Px(310.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_sized_button(
                            row,
                            "Altar der Ewigkeit",
                            MenuAction::OpenMetaAltar,
                            ButtonTextTag::None,
                            175.0,
                        );
                        spawn_sized_button(
                            row,
                            "Run-Chronik",
                            MenuAction::OpenRunHistory,
                            ButtonTextTag::None,
                            125.0,
                        );
                    });
                if has_saved_progress {
                    spawn_menu_button(
                        panel,
                        "Neue Kampagne",
                        MenuAction::NewCampaign,
                        ButtonTextTag::None,
                    );
                }
                panel
                    .spawn(Node {
                        width: Val::Px(310.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_sized_button(
                            row,
                            "Einstellungen",
                            MenuAction::OpenSettings,
                            ButtonTextTag::None,
                            150.0,
                        );
                        spawn_sized_button(
                            row,
                            "Kampfprobe",
                            MenuAction::EnterCombatTrial,
                            ButtonTextTag::None,
                            150.0,
                        );
                    });
                spawn_menu_button(
                    panel,
                    &mode_label,
                    MenuAction::ToggleVisualMode,
                    ButtonTextTag::Mode,
                );
                spawn_menu_button(
                    panel,
                    display_label,
                    MenuAction::ToggleDisplayMode,
                    ButtonTextTag::DisplayMode,
                );
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, ButtonTextTag::None);
            });
        });
}

pub(super) fn spawn_settings_menu(
    mut commands: Commands,
    settings: Res<UserSettingsRes>,
    visual_mode: Res<VisualMode>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());
    let s = &settings.0;

    commands
        .spawn((
            SettingsMenuRoot,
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
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(32.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("EINSTELLUNGEN"),
                    TextFont {
                        font_size: FontSize::Px(34.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));

                spawn_settings_stepper_row(
                    panel,
                    "Maus-Empfindlichkeit",
                    &format!("{:.0} %", s.mouse_sensitivity * 100.0),
                    SettingsValueTag::Sensitivity,
                    MenuAction::AdjustSensitivity(-1),
                    MenuAction::AdjustSensitivity(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    "Sichtfeld (FOV)",
                    &format!("{:.0}°", s.fov_deg),
                    SettingsValueTag::Fov,
                    MenuAction::AdjustFov(-1),
                    MenuAction::AdjustFov(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    "Gesamtlautstärke",
                    &format!("{:.0} %", s.master_volume * 100.0),
                    SettingsValueTag::MasterVolume,
                    MenuAction::AdjustMasterVolume(-1),
                    MenuAction::AdjustMasterVolume(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    "Effekt-Lautstärke",
                    &format!("{:.0} %", s.sfx_volume * 100.0),
                    SettingsValueTag::SfxVolume,
                    MenuAction::AdjustSfxVolume(-1),
                    MenuAction::AdjustSfxVolume(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    "Musik-Lautstärke",
                    &format!("{:.0} %", s.music_volume * 100.0),
                    SettingsValueTag::MusicVolume,
                    MenuAction::AdjustMusicVolume(-1),
                    MenuAction::AdjustMusicVolume(1),
                );

                let shake_label = if s.reduced_screen_shake {
                    "Kamera-Wucht: Reduziert"
                } else {
                    "Kamera-Wucht: Voll"
                };
                spawn_menu_button(
                    panel,
                    shake_label,
                    MenuAction::ToggleReducedShake,
                    ButtonTextTag::ReducedShake,
                );

                spawn_menu_button(
                    panel,
                    &mode_label,
                    MenuAction::ToggleVisualMode,
                    ButtonTextTag::Mode,
                );
                spawn_menu_button(
                    panel,
                    display_label,
                    MenuAction::ToggleDisplayMode,
                    ButtonTextTag::DisplayMode,
                );
                spawn_menu_button(
                    panel,
                    "Standardwerte",
                    MenuAction::ResetSettings,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Zurück",
                    MenuAction::CloseSettings,
                    ButtonTextTag::None,
                );
            });
        });
}

fn spawn_class_card(
    parent: &mut ChildSpawnerCommands,
    class: PlayerClass,
    active_class: PlayerClass,
) {
    let selected = class == active_class;
    let weapons = class.weapons();
    let loadout = format!(
        "LP {} · {} · {} · {}",
        class.max_health(),
        weapon_spec_for_mode(weapons[0], false).name_de,
        weapon_spec_for_mode(weapons[1], false).name_de,
        weapon_spec_for_mode(weapons[2], false).name_de,
    );

    parent
        .spawn((
            UiButton,
            Hovered::default(),
            ClassCard(class),
            MenuAction::SelectClass(class),
            Node {
                width: Val::Px(220.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                padding: UiRect::all(Val::Px(12.0)),
                row_gap: Val::Px(5.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(if selected {
                CARD_SELECTED_BG
            } else {
                BTN_NORMAL
            }),
            BorderColor::all(if selected {
                BORDER_HIGHLIGHT
            } else {
                BORDER_MUTED
            }),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(class.display_name_de()),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(TEXT_GOLD),
            ));
            card.spawn((
                Text::new(class.description_de()),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
            card.spawn((
                Text::new(loadout),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(TEXT_MUTED),
            ));
        });
}

pub(super) fn spawn_pause_menu(
    mut commands: Commands,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    run_state: Res<RunStateRes>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());
    let class_label = format!("Klasse: {}", player_combat.0.class.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());

    commands
        .spawn((
            PauseMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.05, 0.72)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(30.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("Pausiert"),
                    TextFont {
                        font_size: FontSize::Px(34.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                if run_state.0.active && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(TEXT_PARCHMENT),
                    ));
                }
                spawn_menu_button(
                    panel,
                    "Weiterspielen",
                    MenuAction::ResumeGame,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    &class_label,
                    MenuAction::ToggleClass,
                    ButtonTextTag::Class,
                );
                spawn_menu_button(
                    panel,
                    &mode_label,
                    MenuAction::ToggleVisualMode,
                    ButtonTextTag::Mode,
                );
                spawn_menu_button(
                    panel,
                    display_label,
                    MenuAction::ToggleDisplayMode,
                    ButtonTextTag::DisplayMode,
                );
                spawn_menu_button(
                    panel,
                    "Einstellungen",
                    MenuAction::OpenSettings,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Zurück zum Sanktuarium",
                    MenuAction::ReturnToSanctuary,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, ButtonTextTag::None);
            });
        });
}

pub(super) fn spawn_defeated_menu(
    mut commands: Commands,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
) {
    let subtitle = if run_state.0.active {
        let elapsed = format_duration_mm_ss(run_state.0.elapsed_secs.round().max(0.0) as u32);
        let loop_prefix = if run_state.0.loop_depth > 1 {
            format!("Schleife {}, ", run_state.0.loop_depth)
        } else {
            String::new()
        };
        let asc_tag = if run_state.0.ascension_level > 0 {
            format!(" · Fluch {}", run_state.0.ascension_level)
        } else {
            String::new()
        };
        let cleared = run_state
            .0
            .total_chambers_cleared(false)
            .min(u8::MAX as usize) as u8;
        let gained_essence = compute_run_essence(
            cleared,
            false,
            run_state.0.loop_depth.max(1),
            run_state.0.ascension_level,
        );
        format!(
            "Dein Roguelite-Run (Seed #{}{asc_tag}) endete in {loop_prefix}Kammer {}/{} ({elapsed}) · +{gained_essence} Essenz.",
            run_state.0.seed().unwrap_or(0),
            run_state.0.current_stage + 1,
            run_state.0.total_stages()
        )
    } else {
        "Die Dunkelheit hat dich verschlungen.".to_string()
    };

    commands
        .spawn((
            DefeatedMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.16, 0.02, 0.03, 0.80)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(32.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(Color::srgb(0.85, 0.25, 0.25)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("GEFALLEN"),
                    TextFont {
                        font_size: FontSize::Px(42.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.34, 0.30)),
                ));
                panel.spawn((
                    Text::new(subtitle),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
                if run_state.0.active && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(TEXT_PARCHMENT),
                    ));
                }
                if run_state.0.active {
                    spawn_menu_button(
                        panel,
                        "Neuer Roguelite-Run",
                        MenuAction::StartRogueliteRun,
                        ButtonTextTag::None,
                    );
                } else {
                    spawn_menu_button(
                        panel,
                        "Erneut versuchen",
                        MenuAction::RetryCurrentRoom,
                        ButtonTextTag::None,
                    );
                }
                spawn_menu_button(
                    panel,
                    "Zurück zum Sanktuarium",
                    MenuAction::ReturnToSanctuary,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
            });
        });
}

pub(super) fn spawn_victory_menu(
    mut commands: Commands,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    roguelite_stats: Res<RogueliteStatsRes>,
) {
    let is_roguelite = run_state.0.active;
    let title = if is_roguelite {
        if run_state.0.loop_depth > 1 {
            format!("SCHLEIFE {} BEZWUNGEN", run_state.0.loop_depth)
        } else {
            "ROGUELITE-RUN BEZWUNGEN".to_string()
        }
    } else {
        "TRIUMPH IM SANKTUARIUM".to_string()
    };
    let cleared_count = run_state
        .0
        .total_chambers_cleared(true)
        .min(u8::MAX as usize) as u8;
    let earned_essence = if is_roguelite {
        compute_run_essence(
            cleared_count,
            true,
            run_state.0.loop_depth.max(1),
            run_state.0.ascension_level,
        )
    } else {
        0
    };
    let subtitle = if is_roguelite {
        let elapsed = format_duration_mm_ss(run_state.0.elapsed_secs.round().max(0.0) as u32);
        let loop_tag = if run_state.0.loop_depth > 1 {
            format!("Schleife {} · ", run_state.0.loop_depth)
        } else {
            String::new()
        };
        let asc_tag = if run_state.0.ascension_level > 0 {
            format!("Fluch {} · ", run_state.0.ascension_level)
        } else {
            String::new()
        };
        format!(
            "{} – {loop_tag}{asc_tag}Seed #{} · {}/{} Kammern · {} · {} aktive Runen.",
            player_combat.0.class.display_name_de(),
            run_state.0.seed().unwrap_or(0),
            run_state.0.total_stages(),
            run_state.0.total_stages(),
            elapsed,
            player_combat.0.modifiers.len(),
        )
    } else {
        format!(
            "{} – {}/{} Flügel-Siegel vereint. Der Sanktuarium-Wächter ist bezwungen.",
            player_combat.0.class.display_name_de(),
            progress.0.seal_count(),
            CampaignProgress::TOTAL_SEALS
        )
    };

    commands
        .spawn((
            VictoryMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.06, 0.03, 0.84)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(32.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: FontSize::Px(42.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new(subtitle),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));
                if is_roguelite {
                    let unlock_suffix = if let Some(new_tier) = run_state.0.unlocked_ascension {
                        format!(" · Fluchstufe {new_tier} freigeschaltet!")
                    } else if run_state.0.ascension_level
                        >= roguelite_stats.0.meta.highest_ascension_cleared
                        && roguelite_stats.0.meta.max_unlocked_ascension
                            > run_state.0.ascension_level
                    {
                        format!(
                            " · Fluchstufe {} freigeschaltet!",
                            roguelite_stats.0.meta.max_unlocked_ascension
                        )
                    } else {
                        String::new()
                    };
                    panel.spawn((
                        Text::new(format!(
                            "+{earned_essence} Seelen-Essenz erhalten (Vorrat: {}){unlock_suffix}",
                            roguelite_stats.0.meta.essence
                        )),
                        TextFont {
                            font_size: FontSize::Px(14.5),
                            ..default()
                        },
                        TextColor(TEXT_GOLD),
                    ));
                }
                if is_roguelite && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(TEXT_MUTED),
                    ));
                }
                if is_roguelite {
                    let next_loop = run_state.0.loop_depth.max(1) + 1;
                    spawn_menu_button(
                        panel,
                        &format!("Tiefer absteigen (Schleife {next_loop})"),
                        MenuAction::DescendDeeper,
                        ButtonTextTag::None,
                    );
                    spawn_menu_button(
                        panel,
                        "Neuer Roguelite-Run",
                        MenuAction::StartRogueliteRun,
                        ButtonTextTag::None,
                    );
                } else {
                    spawn_menu_button(
                        panel,
                        "Neue Kampagne",
                        MenuAction::NewCampaign,
                        ButtonTextTag::None,
                    );
                }
                spawn_menu_button(
                    panel,
                    "Zurück zum Sanktuarium",
                    MenuAction::ReturnToSanctuary,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, ButtonTextTag::None);
            });
        });
}
