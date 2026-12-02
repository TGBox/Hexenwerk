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
    display_mode_label, format_active_relics, format_duration_mm_ss, spawn_divider,
    spawn_flex_button, spawn_menu_button, spawn_settings_stepper_row, ButtonStyle, ButtonTextTag,
    ClassCard, DefeatedMenuRoot, MainMenuRoot, MenuAction, PauseMenuRoot, SettingsMenuRoot,
    SettingsValueTag, UiFonts, VictoryMenuRoot, BG_DARK, BORDER_HIGHLIGHT, BORDER_MUTED,
    BTN_BORDER, BTN_NORMAL, CARD_SELECTED_BG, INSET_BG, PANEL_BG, TEXT_GOLD, TEXT_MUTED,
    TEXT_PARCHMENT,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_main_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    roguelite_stats: Res<RogueliteStatsRes>,
    selected_seed: Res<SelectedRunSeed>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafik: {}", visual_mode.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());
    let active_class = player_combat.0.class;
    let has_saved_progress = progress.0.seal_count() > 0 || progress.0.boss_defeated;
    let has_roguelite_stats = roguelite_stats.0.total_runs > 0
        || roguelite_stats.0.meta.essence > 0
        || roguelite_stats.0.meta.total_essence_earned > 0;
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
                    width: Val::Px(760.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(30.0), Val::Px(24.0)),
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|panel| {
                // Header
                panel.spawn((
                    Text::new("HEXENWERK"),
                    fonts.bold(42.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(
                        "Dark-Fantasy-Shooter · Verbundene Etagen, Altar der Ewigkeit & Fluchstufen",
                    ),
                    fonts.regular(14.5),
                    TextColor(TEXT_MUTED),
                    TextLayout::justify(Justify::Center),
                ));

                // Status pill strip
                if has_saved_progress || has_roguelite_stats {
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(3.0),
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(INSET_BG),
                            BorderColor::all(BORDER_MUTED),
                        ))
                        .with_children(|strip| {
                            if has_saved_progress {
                                let status_text = if progress.0.boss_defeated {
                                    "Kampagne: Sanktuarium-Wächter bezwungen".to_string()
                                } else {
                                    format!(
                                        "Kampagne: {}/{} Flügel-Siegel gesammelt",
                                        progress.0.seal_count(),
                                        CampaignProgress::TOTAL_SEALS
                                    )
                                };
                                strip.spawn((
                                    Text::new(status_text),
                                    fonts.bold(13.5),
                                    TextColor(TEXT_GOLD),
                                    TextLayout::justify(Justify::Center),
                                ));
                            }
                            if has_roguelite_stats {
                                let s = &roguelite_stats.0;
                                let best_suffix =
                                    s.fastest_victory_secs.map_or_else(String::new, |secs| {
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
                                    "Roguelite: {}/{} Siege · Serie: {} · Essenz: {}{best_suffix}{loop_suffix}{asc_suffix}",
                                    s.victories, s.total_runs, s.current_streak, s.meta.essence
                                );
                                strip.spawn((
                                    Text::new(stats_line),
                                    fonts.regular(13.5),
                                    TextColor(TEXT_PARCHMENT),
                                    TextLayout::justify(Justify::Center),
                                ));
                            }
                        });
                }

                // Class selection section
                panel.spawn((
                    Text::new("HELDENKLASSE WÄHLEN"),
                    fonts.bold(12.0),
                    TextColor(TEXT_MUTED),
                    TextLayout::justify(Justify::Center),
                ));
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for class in PlayerClass::ALL {
                            spawn_class_card(row, &fonts, class, active_class);
                        }
                    });

                // Primary play CTAs
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Sanktuarium betreten",
                            MenuAction::EnterSanctuary,
                            ButtonTextTag::None,
                            ButtonStyle::Primary,
                            1.0,
                            46.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Roguelite-Run starten",
                            MenuAction::StartRogueliteRun,
                            ButtonTextTag::None,
                            ButtonStyle::Primary,
                            1.0,
                            46.0,
                        );
                    });

                // Roguelite control strip (4 balanced buttons on a single clean row)
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            &seed_label,
                            MenuAction::RollRunSeed,
                            ButtonTextTag::Seed,
                            ButtonStyle::Standard,
                            1.15,
                            38.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Tages-Seed",
                            MenuAction::UseDailySeed,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            0.85,
                            38.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Altar der Ewigkeit",
                            MenuAction::OpenMetaAltar,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.25,
                            38.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Run-Chronik",
                            MenuAction::OpenRunHistory,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            0.95,
                            38.0,
                        );
                    });

                spawn_divider(panel);

                // System & Utility Footer
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Kampfprobe",
                            MenuAction::EnterCombatTrial,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            38.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            &mode_label,
                            MenuAction::ToggleVisualMode,
                            ButtonTextTag::Mode,
                            ButtonStyle::Standard,
                            1.25,
                            38.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            display_label,
                            MenuAction::ToggleDisplayMode,
                            ButtonTextTag::DisplayMode,
                            ButtonStyle::Standard,
                            1.25,
                            38.0,
                        );
                    });

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Einstellungen",
                            MenuAction::OpenSettings,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            38.0,
                        );
                        if has_saved_progress {
                            spawn_flex_button(
                                row,
                                &fonts,
                                "Neue Kampagne",
                                MenuAction::NewCampaign,
                                ButtonTextTag::None,
                                ButtonStyle::Standard,
                                1.0,
                                38.0,
                            );
                        }
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Beenden",
                            MenuAction::QuitGame,
                            ButtonTextTag::None,
                            ButtonStyle::Danger,
                            1.0,
                            38.0,
                        );
                    });
            });
        });
}

pub(super) fn spawn_settings_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    settings: Res<UserSettingsRes>,
    visual_mode: Res<VisualMode>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafik: {}", visual_mode.display_name_de());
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
                    width: Val::Px(580.0),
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
                    Text::new("EINSTELLUNGEN"),
                    fonts.bold(32.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));

                spawn_settings_stepper_row(
                    panel,
                    &fonts,
                    "Maus-Empfindlichkeit",
                    &format!("{:.0} %", s.mouse_sensitivity * 100.0),
                    SettingsValueTag::Sensitivity,
                    MenuAction::AdjustSensitivity(-1),
                    MenuAction::AdjustSensitivity(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    &fonts,
                    "Sichtfeld (FOV)",
                    &format!("{:.0}°", s.fov_deg),
                    SettingsValueTag::Fov,
                    MenuAction::AdjustFov(-1),
                    MenuAction::AdjustFov(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    &fonts,
                    "Gesamtlautstärke",
                    &format!("{:.0} %", s.master_volume * 100.0),
                    SettingsValueTag::MasterVolume,
                    MenuAction::AdjustMasterVolume(-1),
                    MenuAction::AdjustMasterVolume(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    &fonts,
                    "Effekt-Lautstärke",
                    &format!("{:.0} %", s.sfx_volume * 100.0),
                    SettingsValueTag::SfxVolume,
                    MenuAction::AdjustSfxVolume(-1),
                    MenuAction::AdjustSfxVolume(1),
                );
                spawn_settings_stepper_row(
                    panel,
                    &fonts,
                    "Musik-Lautstärke",
                    &format!("{:.0} %", s.music_volume * 100.0),
                    SettingsValueTag::MusicVolume,
                    MenuAction::AdjustMusicVolume(-1),
                    MenuAction::AdjustMusicVolume(1),
                );

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            &mode_label,
                            MenuAction::ToggleVisualMode,
                            ButtonTextTag::Mode,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            display_label,
                            MenuAction::ToggleDisplayMode,
                            ButtonTextTag::DisplayMode,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                    });

                let shake_label = if s.reduced_screen_shake {
                    "Kamera-Wucht: Reduziert"
                } else {
                    "Kamera-Wucht: Voll"
                };
                spawn_menu_button(
                    panel,
                    &fonts,
                    shake_label,
                    MenuAction::ToggleReducedShake,
                    ButtonTextTag::ReducedShake,
                    ButtonStyle::Standard,
                );

                spawn_divider(panel);

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Standardwerte",
                            MenuAction::ResetSettings,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            42.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Zurück",
                            MenuAction::CloseSettings,
                            ButtonTextTag::None,
                            ButtonStyle::Primary,
                            1.0,
                            42.0,
                        );
                    });
            });
        });
}

fn spawn_class_card(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    class: PlayerClass,
    active_class: PlayerClass,
) {
    let selected = class == active_class;
    let weapons = class.weapons();
    let loadout = format!(
        "{} · {} · {}",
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
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                min_height: Val::Px(118.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                padding: UiRect::all(Val::Px(12.0)),
                row_gap: Val::Px(6.0),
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
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(class.display_name_de()),
                    fonts.bold(18.0),
                    TextColor(TEXT_GOLD),
                ));
                hdr.spawn((
                    Text::new(format!("LP {}", class.max_health())),
                    fonts.bold(12.5),
                    TextColor(TEXT_PARCHMENT),
                ));
            });
            card.spawn((
                Text::new(class.description_de()),
                fonts.regular(13.0),
                TextColor(TEXT_PARCHMENT),
            ));
            card.spawn((
                Text::new(loadout),
                fonts.regular(12.0),
                TextColor(TEXT_MUTED),
            ));
        });
}

pub(super) fn spawn_pause_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    run_state: Res<RunStateRes>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafik: {}", visual_mode.display_name_de());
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
                    width: Val::Px(460.0),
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
                    Text::new("PAUSIERT"),
                    fonts.bold(32.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                if run_state.0.active && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        fonts.regular(13.0),
                        TextColor(TEXT_PARCHMENT),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                spawn_menu_button(
                    panel,
                    &fonts,
                    "Weiterspielen",
                    MenuAction::ResumeGame,
                    ButtonTextTag::None,
                    ButtonStyle::Primary,
                );
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            &class_label,
                            MenuAction::ToggleClass,
                            ButtonTextTag::Class,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            &mode_label,
                            MenuAction::ToggleVisualMode,
                            ButtonTextTag::Mode,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                    });
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            display_label,
                            MenuAction::ToggleDisplayMode,
                            ButtonTextTag::DisplayMode,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Einstellungen",
                            MenuAction::OpenSettings,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                    });
                spawn_menu_button(
                    panel,
                    &fonts,
                    "Zurück zum Sanktuarium",
                    MenuAction::ReturnToSanctuary,
                    ButtonTextTag::None,
                    ButtonStyle::Standard,
                );
                spawn_divider(panel);
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Hauptmenü",
                            MenuAction::BackToMainMenu,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Beenden",
                            MenuAction::QuitGame,
                            ButtonTextTag::None,
                            ButtonStyle::Danger,
                            1.0,
                            40.0,
                        );
                    });
            });
        });
}

pub(super) fn spawn_defeated_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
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
                    width: Val::Px(560.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(30.0), Val::Px(26.0)),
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
                    fonts.bold(40.0),
                    TextColor(Color::srgb(0.95, 0.34, 0.30)),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(subtitle),
                    fonts.regular(15.5),
                    TextColor(TEXT_MUTED),
                    TextLayout::justify(Justify::Center),
                ));
                if run_state.0.active && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        fonts.regular(13.5),
                        TextColor(TEXT_PARCHMENT),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                if run_state.0.active {
                    spawn_menu_button(
                        panel,
                        &fonts,
                        "Neuer Roguelite-Run",
                        MenuAction::StartRogueliteRun,
                        ButtonTextTag::None,
                        ButtonStyle::Primary,
                    );
                } else {
                    spawn_menu_button(
                        panel,
                        &fonts,
                        "Erneut versuchen",
                        MenuAction::RetryCurrentRoom,
                        ButtonTextTag::None,
                        ButtonStyle::Primary,
                    );
                }
                spawn_divider(panel);
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Zurück zum Sanktuarium",
                            MenuAction::ReturnToSanctuary,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.15,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Hauptmenü",
                            MenuAction::BackToMainMenu,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            0.85,
                            40.0,
                        );
                    });
            });
        });
}

pub(super) fn spawn_victory_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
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
                    width: Val::Px(560.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(30.0), Val::Px(26.0)),
                    row_gap: Val::Px(11.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(title),
                    fonts.bold(36.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
                ));
                panel.spawn((
                    Text::new(subtitle),
                    fonts.regular(15.5),
                    TextColor(TEXT_PARCHMENT),
                    TextLayout::justify(Justify::Center),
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
                        fonts.bold(14.5),
                        TextColor(TEXT_GOLD),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                if is_roguelite && !player_combat.0.modifiers.is_empty() {
                    panel.spawn((
                        Text::new(format_active_relics(&player_combat.0)),
                        fonts.regular(13.5),
                        TextColor(TEXT_MUTED),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                if is_roguelite {
                    let next_loop = run_state.0.loop_depth.max(1) + 1;
                    spawn_menu_button(
                        panel,
                        &fonts,
                        &format!("Tiefer absteigen (Schleife {next_loop})"),
                        MenuAction::DescendDeeper,
                        ButtonTextTag::None,
                        ButtonStyle::Primary,
                    );
                    spawn_menu_button(
                        panel,
                        &fonts,
                        "Neuer Roguelite-Run",
                        MenuAction::StartRogueliteRun,
                        ButtonTextTag::None,
                        ButtonStyle::Standard,
                    );
                } else {
                    spawn_menu_button(
                        panel,
                        &fonts,
                        "Neue Kampagne",
                        MenuAction::NewCampaign,
                        ButtonTextTag::None,
                        ButtonStyle::Primary,
                    );
                }
                spawn_divider(panel);
                spawn_menu_button(
                    panel,
                    &fonts,
                    "Zurück zum Sanktuarium",
                    MenuAction::ReturnToSanctuary,
                    ButtonTextTag::None,
                    ButtonStyle::Standard,
                );
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Hauptmenü",
                            MenuAction::BackToMainMenu,
                            ButtonTextTag::None,
                            ButtonStyle::Standard,
                            1.0,
                            40.0,
                        );
                        spawn_flex_button(
                            row,
                            &fonts,
                            "Beenden",
                            MenuAction::QuitGame,
                            ButtonTextTag::None,
                            ButtonStyle::Danger,
                            1.0,
                            40.0,
                        );
                    });
            });
        });
}
