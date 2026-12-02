//! German gothic HUD, class selection main menu, pause/defeated overlays, and 2D weapon viewmodel.

use std::f32::consts::PI;

use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy::window::{PrimaryWindow, WindowMode};

use crate::domain::audio_synth::SfxId;
use crate::domain::combat::{
    weapon_spec_for_mode, ArtifactKind, ManaPoolKind, PlayerClass, PlayerCombatState,
};
use crate::domain::persistence::{
    ascension_spec, compute_run_essence, MetaProgression, MetaUpgradeId, UserSettings,
};
use crate::domain::progression::CampaignProgress;
use crate::domain::roguelite::{
    current_daily_seed, ChamberMutator, ClaimedReward, RelicRarity, RunState, SeededRng,
    ShrineOffer, ShrineOutcome,
};
use crate::game::audio::PlaySfx;
use crate::game::combat::CombatTarget;
use crate::game::enemy::EnemyAgent;
use crate::game::player::{toggle_window_mode, window_mode_label_de, PlayerMotor};
use crate::game::state::{
    ActiveRoom, AppState, BossHudState, CampaignProgressRes, CombatFeedbackState, InteractionHint,
    PlayerCombat, RogueliteStatsRes, RoomTransitionRequest, RunStateRes, SelectedRunSeed,
    SettingsReturnTarget, UserSettingsRes, VisualMode, WeaponBobState,
};
use crate::game::visuals::{Viewmodel2d, VisualRegistry};

const BG_DARK: Color = Color::srgba(0.05, 0.04, 0.07, 0.88);
const PANEL_BG: Color = Color::srgba(0.10, 0.08, 0.13, 0.94);
const BTN_NORMAL: Color = Color::srgb(0.18, 0.14, 0.22);
const BTN_HOVER: Color = Color::srgb(0.30, 0.22, 0.34);
const BTN_PRESSED: Color = Color::srgb(0.42, 0.30, 0.20);
const CARD_SELECTED_BG: Color = Color::srgb(0.26, 0.19, 0.28);
const BTN_BORDER: Color = Color::srgb(0.68, 0.52, 0.26);
const BORDER_HIGHLIGHT: Color = Color::srgb(0.95, 0.78, 0.36);
const BORDER_MUTED: Color = Color::srgb(0.35, 0.30, 0.40);
const TEXT_GOLD: Color = Color::srgb(0.92, 0.80, 0.52);
const TEXT_PARCHMENT: Color = Color::srgb(0.90, 0.87, 0.80);
const TEXT_MUTED: Color = Color::srgb(0.68, 0.65, 0.72);
const HP_FILL: Color = Color::srgb(0.76, 0.18, 0.20);
const BLUE_MANA_FILL: Color = Color::srgb(0.20, 0.56, 0.92);
const GREEN_MANA_FILL: Color = Color::srgb(0.22, 0.76, 0.36);
const OVERDRIVE_FILL: Color = Color::srgb(0.78, 0.36, 0.92);

/// Plugin managing menus and in-game HUD overlays in German.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_menu_button_activate)
            .add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(OnExit(AppState::MainMenu), despawn_tagged::<MainMenuRoot>)
            .add_systems(OnEnter(AppState::Settings), spawn_settings_menu)
            .add_systems(
                OnExit(AppState::Settings),
                despawn_tagged::<SettingsMenuRoot>,
            )
            .add_systems(OnEnter(AppState::Playing), spawn_playing_hud)
            .add_systems(OnExit(AppState::Playing), despawn_tagged::<PlayingHudRoot>)
            .add_systems(OnEnter(AppState::Paused), spawn_pause_menu)
            .add_systems(OnExit(AppState::Paused), despawn_tagged::<PauseMenuRoot>)
            .add_systems(OnEnter(AppState::RunReward), spawn_run_reward_menu)
            .add_systems(
                OnExit(AppState::RunReward),
                despawn_tagged::<RunRewardMenuRoot>,
            )
            .add_systems(OnEnter(AppState::RunRoute), spawn_run_route_menu)
            .add_systems(
                OnExit(AppState::RunRoute),
                despawn_tagged::<RunRouteMenuRoot>,
            )
            .add_systems(OnEnter(AppState::RunHistory), spawn_run_history_menu)
            .add_systems(
                OnExit(AppState::RunHistory),
                despawn_tagged::<RunHistoryMenuRoot>,
            )
            .add_systems(OnEnter(AppState::MetaAltar), spawn_meta_altar_menu)
            .add_systems(
                OnExit(AppState::MetaAltar),
                despawn_tagged::<MetaAltarMenuRoot>,
            )
            .add_systems(OnEnter(AppState::Defeated), spawn_defeated_menu)
            .add_systems(
                OnExit(AppState::Defeated),
                despawn_tagged::<DefeatedMenuRoot>,
            )
            .add_systems(OnEnter(AppState::Victory), spawn_victory_menu)
            .add_systems(OnExit(AppState::Victory), despawn_tagged::<VictoryMenuRoot>)
            .add_systems(
                Update,
                (
                    update_button_visuals,
                    update_class_card_visuals,
                    sync_mode_labels,
                    sync_seed_button_label.run_if(in_state(AppState::MainMenu)),
                    rebuild_run_reward_on_shrine.run_if(in_state(AppState::RunReward)),
                    rebuild_meta_altar_on_change.run_if(in_state(AppState::MetaAltar)),
                    sync_class_and_display_labels,
                    sync_settings_value_labels.run_if(in_state(AppState::Settings)),
                    update_hud_prompts_and_viewmodel.run_if(in_state(AppState::Playing)),
                    update_hud_combat_vitals.run_if(in_state(AppState::Playing)),
                    update_hud_weapon_slots.run_if(in_state(AppState::Playing)),
                    update_hud_progression_and_boss.run_if(in_state(AppState::Playing)),
                    update_hud_minimap.run_if(in_state(AppState::Playing)),
                ),
            );
    }
}

#[derive(Component)]
struct MainMenuRoot;

#[derive(Component)]
struct SettingsMenuRoot;

#[derive(Component)]
struct PlayingHudRoot;

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct RunRewardMenuRoot;

#[derive(Component)]
struct RunRewardSnapshot {
    reroll_count: u32,
    shrine_used: bool,
}

#[derive(Component)]
struct RunRouteMenuRoot;

#[derive(Component)]
struct RunHistoryMenuRoot;

#[derive(Component)]
struct MetaAltarMenuRoot;

#[derive(Component)]
struct MetaAltarSnapshot(MetaProgression);

#[derive(Component)]
struct StitchedMinimapRoot;

#[derive(Component)]
struct MinimapCompassText;

#[derive(Component, Clone, Copy)]
struct MinimapSegmentBox(usize);

#[derive(Component, Clone, Copy)]
struct MinimapSegmentText(usize);

#[derive(Component)]
struct DefeatedMenuRoot;

#[derive(Component)]
struct VictoryMenuRoot;

#[derive(Component)]
struct RoomTitleText;

#[derive(Component)]
struct SealCounterText;

#[derive(Component)]
struct BossBarRoot;

#[derive(Component)]
struct BossNameText;

#[derive(Component)]
struct BossBarFill;

#[derive(Component)]
struct BossHpText;

#[derive(Component)]
struct ModeBadgeText;

#[derive(Component)]
struct ModeButtonText;

#[derive(Component)]
struct ClassButtonText;

#[derive(Component)]
struct DisplayModeButtonText;

#[derive(Component)]
struct SeedButtonText;

#[derive(Component)]
struct SensitivityValueText;

#[derive(Component)]
struct FovValueText;

#[derive(Component)]
struct MasterVolumeValueText;

#[derive(Component)]
struct SfxVolumeValueText;

#[derive(Clone, Copy)]
enum SettingsValueTag {
    Sensitivity,
    Fov,
    MasterVolume,
    SfxVolume,
}

#[derive(Component, Clone, Copy)]
struct ClassCard(PlayerClass);

#[derive(Component)]
struct InteractionHintText;

#[derive(Component)]
struct CrosshairNode;

#[derive(Component)]
struct HitFeedbackText;

#[derive(Component)]
struct DamageFlashOverlay;

#[derive(Component)]
struct CombatClassText;

#[derive(Component)]
struct HealthBarFill;

#[derive(Component)]
struct HealthValueText;

#[derive(Component)]
struct BlueManaBarFill;

#[derive(Component)]
struct BlueManaValueText;

#[derive(Component)]
struct GreenManaBarFill;

#[derive(Component)]
struct GreenManaValueText;

#[derive(Component)]
struct OverdriveBarFill;

#[derive(Component)]
struct OverdriveValueText;

#[derive(Component)]
struct ArtifactStripText;

#[derive(Component, Clone, Copy)]
struct WeaponSlotBox(usize);

#[derive(Component, Clone, Copy)]
struct WeaponSlotText(usize);

#[derive(Component, Clone, Copy)]
enum MenuAction {
    EnterSanctuary,
    EnterCombatTrial,
    StartRogueliteRun,
    RollRunSeed,
    UseDailySeed,
    OpenRunHistory,
    OpenMetaAltar,
    BuyMetaUpgrade(MetaUpgradeId),
    AdjustAscension(i8),
    DescendDeeper,
    PickRunReward(usize),
    UseShrine(ShrineOffer),
    PickRoute(usize),
    NewCampaign,
    OpenSettings,
    CloseSettings,
    AdjustSensitivity(i8),
    AdjustFov(i8),
    AdjustMasterVolume(i8),
    AdjustSfxVolume(i8),
    ResetSettings,
    ResumeGame,
    RetryCurrentRoom,
    ReturnToSanctuary,
    SelectClass(PlayerClass),
    ToggleClass,
    ToggleVisualMode,
    ToggleDisplayMode,
    BackToMainMenu,
    QuitGame,
}

fn despawn_tagged<T: Component>(mut commands: Commands, query: Query<Entity, With<T>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

fn display_mode_label(window: Option<&Window>) -> &'static str {
    match window.map(|w| window_mode_label_de(w.mode)) {
        Some("Vollbild") => "Anzeige: Vollbild [F11]",
        _ => "Anzeige: Fenster [F11]",
    }
}

fn format_duration_mm_ss(total_secs: u32) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

fn format_active_relics(player_combat: &PlayerCombatState) -> String {
    let names: Vec<&str> = player_combat
        .modifiers
        .modifiers
        .iter()
        .map(|m| m.label_de.as_str())
        .collect();
    format!("Aktive Runen: {}", names.join(", "))
}

fn spawn_main_menu(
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
                        format!(" · Fluch {}/{}", s.meta.selected_ascension, s.meta.max_unlocked_ascension)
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

fn spawn_settings_menu(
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

fn spawn_settings_stepper_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    initial_value: &str,
    tag: SettingsValueTag,
    dec_action: MenuAction,
    inc_action: MenuAction,
) {
    parent
        .spawn(Node {
            width: Val::Px(460.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        })
        .insert((
            BackgroundColor(Color::srgba(0.08, 0.06, 0.11, 0.85)),
            BorderColor::all(BORDER_MUTED),
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(17.0),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|controls| {
                spawn_stepper_button(controls, "-", dec_action);

                let mut val_entity = controls.spawn((
                    Text::new(initial_value),
                    TextFont {
                        font_size: FontSize::Px(17.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                    Node {
                        min_width: Val::Px(68.0),
                        ..default()
                    },
                ));
                match tag {
                    SettingsValueTag::Sensitivity => {
                        val_entity.insert(SensitivityValueText);
                    }
                    SettingsValueTag::Fov => {
                        val_entity.insert(FovValueText);
                    }
                    SettingsValueTag::MasterVolume => {
                        val_entity.insert(MasterVolumeValueText);
                    }
                    SettingsValueTag::SfxVolume => {
                        val_entity.insert(SfxVolumeValueText);
                    }
                }

                spawn_stepper_button(controls, "+", inc_action);
            });
        });
}

fn spawn_stepper_button(parent: &mut ChildSpawnerCommands, glyph: &str, action: MenuAction) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            action,
            Node {
                width: Val::Px(34.0),
                height: Val::Px(30.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(BTN_NORMAL),
            BorderColor::all(BTN_BORDER),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(glyph),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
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

fn spawn_pause_menu(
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

fn spawn_defeated_menu(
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

fn spawn_run_reward_menu(
    mut commands: Commands,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
) {
    build_run_reward_ui(&mut commands, &run_state.0, &player_combat.0);
}

fn rebuild_run_reward_on_shrine(
    mut commands: Commands,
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
    build_run_reward_ui(&mut commands, &run_state.0, &player_combat.0);
}

fn build_run_reward_ui(commands: &mut Commands, run_state: &RunState, combat: &PlayerCombatState) {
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
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(28.0)),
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
                    TextFont {
                        font_size: FontSize::Px(32.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                let reward_prompt = if run_state.current_mutator() == ChamberMutator::EliteGauntlet
                {
                    format!(
                        "Elite-Kammer {stage_num}/{total} geräumt (Seed #{seed}){boss_preview} – Seltene Rune garantiert + Bonus-Artefakt!"
                    )
                } else {
                    format!(
                        "Kammer {stage_num}/{total} geräumt (Seed #{seed}){boss_preview} – Wähle 1 Synergie (+25 LP & +25 Mana):"
                    )
                };
                panel.spawn((
                    Text::new(reward_prompt),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));

                panel
                    .spawn(Node {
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
                                    width: Val::Px(250.0),
                                    min_height: Val::Px(140.0),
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
                                    TextFont {
                                        font_size: FontSize::Px(12.5),
                                        ..default()
                                    },
                                    TextColor(rarity_color),
                                ));
                                card.spawn((
                                    Text::new(relic.modifier.label_de.clone()),
                                    TextFont {
                                        font_size: FontSize::Px(18.0),
                                        ..default()
                                    },
                                    TextColor(TEXT_GOLD),
                                ));
                                card.spawn((
                                    Text::new(relic.description_de),
                                    TextFont {
                                        font_size: FontSize::Px(14.0),
                                        ..default()
                                    },
                                    TextColor(TEXT_PARCHMENT),
                                ));
                            });
                        }
                    });

                // Alchemy Shrine optional bargain strip
                panel.spawn((
                    Text::new(format!(
                        "Alchemie-Schrein (LP {}/{} · Blau {} · Grün {})",
                        combat.health, combat.max_health, combat.blue_mana, combat.green_mana
                    )),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));

                if run_state.shrine_used_this_stage {
                    panel.spawn((
                        Text::new("Alchemie-Schrein in dieser Kammer bereits genutzt."),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(TEXT_MUTED),
                    ));
                } else {
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|row| {
                            let blood_label = if combat.health > 25 {
                                "Blut-Altar (-20 LP -> +1 Artefakt & +35 Mana)"
                            } else {
                                "Blut-Altar (Zu wenig LP)"
                            };
                            let reroll_label = if combat.blue_mana >= 30 && combat.green_mana >= 30
                            {
                                "Runen-Schmiede (-30 Mana -> Neu würfeln)"
                            } else {
                                "Runen-Schmiede (30 Blau & Grün benötigt)"
                            };
                            spawn_sized_button(
                                row,
                                blood_label,
                                MenuAction::UseShrine(ShrineOffer::BloodOffering),
                                ButtonTextTag::None,
                                375.0,
                            );
                            spawn_sized_button(
                                row,
                                reroll_label,
                                MenuAction::UseShrine(ShrineOffer::RuneReroll),
                                ButtonTextTag::None,
                                375.0,
                            );
                        });
                }
            });
        });
}

fn spawn_run_route_menu(mut commands: Commands, run_state: Res<RunStateRes>) {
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
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(30.0)),
                    row_gap: Val::Px(16.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BORDER_HIGHLIGHT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PFAD WÄHLEN"),
                    TextFont {
                        font_size: FontSize::Px(34.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new(format!(
                        "Kammer {stage_num}/{total} wählen (Seed #{seed}) · Endboss: {boss_name}"
                    )),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));

                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(16.0),
                        margin: UiRect::vertical(Val::Px(6.0)),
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
                                    width: Val::Px(320.0),
                                    min_height: Val::Px(150.0),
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
                                    TextFont {
                                        font_size: FontSize::Px(13.0),
                                        ..default()
                                    },
                                    TextColor(mutator_color),
                                ));
                                card.spawn((
                                    Text::new(spec.title_de.clone()),
                                    TextFont {
                                        font_size: FontSize::Px(18.0),
                                        ..default()
                                    },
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
                                        TextFont {
                                            font_size: FontSize::Px(12.5),
                                            ..default()
                                        },
                                        TextColor(TEXT_MUTED),
                                    ));
                                }
                                card.spawn((
                                    Text::new(spec.mutator.description_de()),
                                    TextFont {
                                        font_size: FontSize::Px(14.0),
                                        ..default()
                                    },
                                    TextColor(TEXT_PARCHMENT),
                                ));
                                card.spawn((
                                    Text::new(format!(
                                        "Gegner-LP: {:.0}% · Schaden: {:.0}%",
                                        spec.enemy_hp_scale * 100.0,
                                        spec.enemy_damage_scale * 100.0
                                    )),
                                    TextFont {
                                        font_size: FontSize::Px(12.5),
                                        ..default()
                                    },
                                    TextColor(TEXT_MUTED),
                                ));
                            });
                        }
                    });
            });
        });
}

fn room_display_name_de(room_id: &str) -> &'static str {
    match room_id {
        "wing_catacombs" => "Katakomben",
        "wing_belfry" => "Glockenturm",
        "chamber_alchemist_vault" => "Alchemie-Gewölbe",
        "chamber_rune_library" => "Runen-Bibliothek",
        "chamber_crypt_bridge" => "Krypta-Brücke",
        "boss_altar" => "Boss-Altar",
        _ => "Halle",
    }
}

fn spawn_meta_altar_menu(mut commands: Commands, roguelite_stats: Res<RogueliteStatsRes>) {
    build_meta_altar_ui(&mut commands, &roguelite_stats.0.meta);
}

fn rebuild_meta_altar_on_change(
    mut commands: Commands,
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
    build_meta_altar_ui(&mut commands, meta);
}

fn build_meta_altar_ui(commands: &mut Commands, meta: &MetaProgression) {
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
                    width: Val::Px(640.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(26.0)),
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
                    TextFont {
                        font_size: FontSize::Px(32.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new(format!(
                        "Seelen-Essenz: {} · Gesamt verdient: {} · Höchster bezwungener Fluch: {}",
                        meta.essence, meta.total_essence_earned, meta.highest_ascension_cleared
                    )),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));

                // Ascension selector row
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_sized_button(
                            row,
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
                                TextFont {
                                    font_size: FontSize::Px(15.5),
                                    ..default()
                                },
                                TextColor(TEXT_GOLD),
                            ));
                            mid.spawn((
                                Text::new(asc.description_de),
                                TextFont {
                                    font_size: FontSize::Px(12.5),
                                    ..default()
                                },
                                TextColor(TEXT_MUTED),
                            ));
                        });
                        spawn_sized_button(
                            row,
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
                                    TextFont {
                                        font_size: FontSize::Px(15.0),
                                        ..default()
                                    },
                                    TextColor(TEXT_GOLD),
                                ));
                                info.spawn((
                                    Text::new(upgrade.description_de()),
                                    TextFont {
                                        font_size: FontSize::Px(12.5),
                                        ..default()
                                    },
                                    TextColor(TEXT_PARCHMENT),
                                ));
                            });
                            spawn_sized_button(
                                row,
                                &btn_label,
                                MenuAction::BuyMetaUpgrade(upgrade),
                                ButtonTextTag::None,
                                126.0,
                            );
                        });
                }

                spawn_menu_button(
                    panel,
                    "Zurück zum Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
            });
        });
}

fn spawn_run_history_menu(mut commands: Commands, roguelite_stats: Res<RogueliteStatsRes>) {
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
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(28.0)),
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
                    TextFont {
                        font_size: FontSize::Px(32.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new(summary),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));

                if s.recent_runs.is_empty() {
                    panel.spawn((
                        Text::new("Noch keine abgeschlossenen Roguelite-Runs."),
                        TextFont {
                            font_size: FontSize::Px(14.5),
                            ..default()
                        },
                        TextColor(TEXT_MUTED),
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
                            TextFont {
                                font_size: FontSize::Px(13.5),
                                ..default()
                            },
                            TextColor(line_color),
                        ));
                    }
                }

                spawn_menu_button(
                    panel,
                    "Zurück",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
            });
        });
}

fn spawn_victory_menu(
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
fn spawn_playing_hud(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    boss_hud: Res<BossHudState>,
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
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                box_node.spawn((
                    SealCounterText,
                    Text::new(progress_line),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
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
                                TextFont {
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(TEXT_GOLD),
                            ));
                            header.spawn((
                                BossHpText,
                                Text::new(format!("{}/{}", boss_hud.current_hp, boss_hud.max_hp)),
                                TextFont {
                                    font_size: FontSize::Px(15.0),
                                    ..default()
                                },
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
                    TextFont {
                        font_size: FontSize::Px(17.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));
            });

            // Top-right stitched floor minimap & compass (visible on multi-hall stitched floors)
            let has_stitched_map = active_room
                .as_ref()
                .is_some_and(|r| r.floor_segments.len() > 1);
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
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.78)),
                BorderColor::all(BTN_BORDER),
                if has_stitched_map {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
            ))
            .with_children(|map_panel| {
                map_panel.spawn((
                    MinimapCompassText,
                    Text::new("Blick: N · Feind: —"),
                    TextFont {
                        font_size: FontSize::Px(12.5),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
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
                                TextFont {
                                    font_size: FontSize::Px(12.0),
                                    ..default()
                                },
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
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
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
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));

                spawn_vital_bar(
                    vitals,
                    HP_FILL,
                    HealthBarFill,
                    HealthValueText,
                    format_health_label(combat),
                );
                spawn_vital_bar(
                    vitals,
                    BLUE_MANA_FILL,
                    BlueManaBarFill,
                    BlueManaValueText,
                    format!("Blau {}/{}", combat.blue_mana, combat.max_blue_mana),
                );
                spawn_vital_bar(
                    vitals,
                    GREEN_MANA_FILL,
                    GreenManaBarFill,
                    GreenManaValueText,
                    format!("Grün {}/{}", combat.green_mana, combat.max_green_mana),
                );
                spawn_vital_bar(
                    vitals,
                    OVERDRIVE_FILL,
                    OverdriveBarFill,
                    OverdriveValueText,
                    format_overdrive_label(&combat.overdrive),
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
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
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
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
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
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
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
                        "WASD Bewegen · LMB Angriff · 1-3/Q/Rad Waffe · R Overdrive · F/G/C Artefakte · E Portal · F2 2.5D/3D · F11 Vollbild · Esc Pause",
                    ),
                    TextFont {
                        font_size: FontSize::Px(12.5),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
            });
        });
}

fn spawn_vital_bar<F: Component, T: Component>(
    parent: &mut ChildSpawnerCommands,
    fill_color: Color,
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
                    width: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(fill_color),
            ));
            track.spawn((
                text_marker,
                Text::new(initial_label),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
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

fn format_artifact_strip(state: &crate::domain::combat::PlayerCombatState) -> String {
    format!(
        "[F] Phiole: {} · [G] Aegis: {} · [C] Frost: {}",
        state.artifacts.count(ArtifactKind::QuartzFlask),
        state.artifacts.count(ArtifactKind::AegisSeal),
        state.artifacts.count(ArtifactKind::FrostUrn),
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

#[derive(Clone, Copy)]
enum ButtonTextTag {
    None,
    Mode,
    Class,
    DisplayMode,
    Seed,
}

fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
) {
    spawn_sized_button(parent, label, action, tag, 310.0);
}

fn spawn_sized_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
    width_px: f32,
) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            action,
            Node {
                width: Val::Px(width_px),
                height: Val::Px(42.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(BTN_NORMAL),
            BorderColor::all(BTN_BORDER),
        ))
        .with_children(|btn| {
            let mut text_entity = btn.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(16.5),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
            match tag {
                ButtonTextTag::None => {}
                ButtonTextTag::Mode => {
                    text_entity.insert(ModeButtonText);
                }
                ButtonTextTag::Class => {
                    text_entity.insert(ClassButtonText);
                }
                ButtonTextTag::DisplayMode => {
                    text_entity.insert(DisplayModeButtonText);
                }
                ButtonTextTag::Seed => {
                    text_entity.insert(SeedButtonText);
                }
            }
        });
}

#[derive(bevy::ecs::system::SystemParam)]
struct MenuFlowParams<'w> {
    active_room: Option<Res<'w, ActiveRoom>>,
    current_state: Res<'w, State<AppState>>,
    next_state: ResMut<'w, NextState<AppState>>,
    progress: ResMut<'w, CampaignProgressRes>,
    run_state: ResMut<'w, RunStateRes>,
    roguelite_stats: ResMut<'w, RogueliteStatsRes>,
    selected_seed: ResMut<'w, SelectedRunSeed>,
    settings: ResMut<'w, UserSettingsRes>,
    settings_return: ResMut<'w, SettingsReturnTarget>,
    room_transition: ResMut<'w, RoomTransitionRequest>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct MenuEffectParams<'w, 's> {
    visual_mode: ResMut<'w, VisualMode>,
    player_combat: ResMut<'w, PlayerCombat>,
    feedback: ResMut<'w, CombatFeedbackState>,
    bob: ResMut<'w, WeaponBobState>,
    windows: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    sfx: MessageWriter<'w, PlaySfx>,
    exit_writer: MessageWriter<'w, AppExit>,
}

fn clear_transient_fx(fx: &mut MenuEffectParams<'_, '_>) {
    *fx.feedback = CombatFeedbackState::default();
    *fx.bob = WeaponBobState::default();
}

fn on_menu_button_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut flow: MenuFlowParams<'_>,
    mut fx: MenuEffectParams<'_, '_>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match *action {
        MenuAction::EnterSanctuary => {
            let needs_hub = flow.run_state.0.active
                || flow
                    .active_room
                    .as_ref()
                    .is_some_and(|r| r.definition.id != "sanctuary_hub");
            flow.run_state.0.abort();
            if needs_hub || fx.player_combat.0.health <= 0 {
                fx.player_combat.0.reset_for_respawn();
                clear_transient_fx(&mut fx);
            }
            if needs_hub {
                flow.room_transition.0 = Some("sanctuary_hub".to_string());
            }
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::EnterCombatTrial => {
            flow.run_state.0.abort();
            fx.player_combat.0.reset_for_respawn();
            clear_transient_fx(&mut fx);
            flow.room_transition.0 = Some("wing_catacombs".to_string());
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::StartRogueliteRun => {
            let asc_level = flow.roguelite_stats.0.meta.selected_ascension;
            flow.run_state.0 = RunState::start_new_run_with_ascension(
                flow.selected_seed.0,
                fx.player_combat.0.class,
                asc_level,
            );
            fx.player_combat.0 = PlayerCombatState::new(fx.player_combat.0.class);
            fx.player_combat
                .0
                .apply_meta_progression(&flow.roguelite_stats.0.meta);
            clear_transient_fx(&mut fx);
            let first_room = flow
                .run_state
                .0
                .current_spec()
                .map_or_else(|| "wing_catacombs".to_string(), |s| s.room_id.clone());
            flow.room_transition.0 = Some(first_room);
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::DescendDeeper => {
            if let Some(first_room) = flow.run_state.0.descend_to_next_loop() {
                fx.player_combat.0.heal(40);
                fx.player_combat.0.add_mana(ManaPoolKind::Blue, 40);
                fx.player_combat.0.add_mana(ManaPoolKind::Green, 40);
                fx.player_combat
                    .0
                    .artifacts
                    .add(ArtifactKind::QuartzFlask, 1);
                clear_transient_fx(&mut fx);
                let depth = flow.run_state.0.loop_depth;
                fx.feedback.set_notice(
                    format!("Schleife {depth} begonnen: Gegner werden zäher & tödlicher!"),
                    3.2,
                );
                fx.sfx.write(PlaySfx::new(SfxId::PortalEnter));
                flow.room_transition.0 = Some(first_room);
                flow.next_state.set(AppState::Playing);
                return;
            }
        }
        MenuAction::RollRunSeed => {
            let mut rng = SeededRng::new(flow.selected_seed.0.wrapping_add(0x517C_C1B7));
            flow.selected_seed.0 = 100_000 + (rng.next_u64() % 900_000);
        }
        MenuAction::UseDailySeed => {
            flow.selected_seed.0 = current_daily_seed();
        }
        MenuAction::OpenRunHistory => {
            flow.next_state.set(AppState::RunHistory);
        }
        MenuAction::OpenMetaAltar => {
            flow.next_state.set(AppState::MetaAltar);
        }
        MenuAction::BuyMetaUpgrade(upgrade) => {
            if flow.roguelite_stats.0.meta.purchase(upgrade).is_ok() {
                fx.sfx.write(PlaySfx::new(SfxId::WingSealPickup));
                return;
            }
        }
        MenuAction::AdjustAscension(delta) => {
            flow.roguelite_stats.0.meta.adjust_ascension(delta);
        }
        MenuAction::PickRunReward(idx) => {
            if let Some(ClaimedReward {
                relic,
                next_room,
                bonus_artifact,
            }) = flow.run_state.0.claim_reward(idx)
            {
                let label = relic.modifier.label_de.clone();
                let heal_amt = flow.run_state.0.post_chamber_heal_amount();
                fx.player_combat.0.modifiers.add(relic.modifier);
                fx.player_combat.0.heal(heal_amt);
                fx.player_combat.0.add_mana(ManaPoolKind::Blue, 25);
                fx.player_combat.0.add_mana(ManaPoolKind::Green, 25);
                let bonus_note = if let Some(art) = bonus_artifact {
                    fx.player_combat.0.artifacts.add(art, 1);
                    format!(" (+1 {})", art.display_name_de())
                } else {
                    String::new()
                };
                fx.feedback
                    .set_notice(format!("Rune erhalten: {label}!{bonus_note}"), 2.8);
                fx.sfx.write(PlaySfx::new(SfxId::WingSealPickup));
                if let Some(room_id) = next_room {
                    flow.room_transition.0 = Some(room_id);
                    flow.next_state.set(AppState::Playing);
                } else if !flow.run_state.0.pending_route_choices.is_empty() {
                    flow.next_state.set(AppState::RunRoute);
                } else {
                    flow.next_state.set(AppState::Playing);
                }
                return;
            }
        }
        MenuAction::UseShrine(offer) => {
            match flow.run_state.0.use_shrine(offer, &mut fx.player_combat.0) {
                Ok(ShrineOutcome::SuppliesGranted { artifact, .. }) => {
                    fx.feedback.set_notice(
                        format!(
                            "Blut-Altar: +1 {} & +35 Mana erhalten!",
                            artifact.display_name_de()
                        ),
                        2.8,
                    );
                    fx.sfx.write(PlaySfx::new(SfxId::ArtifactHeal));
                    return;
                }
                Ok(ShrineOutcome::RewardsRerolled { .. }) => {
                    fx.sfx.write(PlaySfx::new(SfxId::OverdriveActivate));
                    return;
                }
                Err(_) => {}
            }
        }
        MenuAction::PickRoute(idx) => {
            if let Some(room_id) = flow.run_state.0.select_next_route(idx) {
                flow.room_transition.0 = Some(room_id);
                fx.sfx.write(PlaySfx::new(SfxId::PortalEnter));
                flow.next_state.set(AppState::Playing);
                return;
            }
        }
        MenuAction::NewCampaign => {
            flow.run_state.0.abort();
            flow.progress.0.reset();
            fx.player_combat.0 = PlayerCombatState::new(fx.player_combat.0.class);
            clear_transient_fx(&mut fx);
            flow.room_transition.0 = Some("sanctuary_hub".to_string());
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::OpenSettings => {
            flow.settings_return.0 = *flow.current_state.get();
            flow.next_state.set(AppState::Settings);
        }
        MenuAction::CloseSettings => {
            flow.next_state.set(flow.settings_return.0);
        }
        MenuAction::AdjustSensitivity(dir) => {
            flow.settings.0.adjust_sensitivity(f32::from(dir) * 0.25);
        }
        MenuAction::AdjustFov(dir) => {
            flow.settings.0.adjust_fov(f32::from(dir) * 5.0);
        }
        MenuAction::AdjustMasterVolume(dir) => {
            flow.settings.0.adjust_master_volume(f32::from(dir) * 0.10);
        }
        MenuAction::AdjustSfxVolume(dir) => {
            flow.settings.0.adjust_sfx_volume(f32::from(dir) * 0.10);
        }
        MenuAction::ResetSettings => {
            flow.settings.0 = UserSettings::default();
            *fx.visual_mode = VisualMode::from(flow.settings.0.visual_mode);
            if let Ok(mut window) = fx.windows.single_mut() {
                window.mode = WindowMode::Windowed;
            }
        }
        MenuAction::ResumeGame => {
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::RetryCurrentRoom => {
            fx.player_combat.0.reset_for_respawn();
            clear_transient_fx(&mut fx);
            let room_id = flow
                .active_room
                .as_ref()
                .map_or("sanctuary_hub".to_string(), |r| r.definition.id.clone());
            flow.room_transition.0 = Some(room_id);
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::ReturnToSanctuary => {
            flow.run_state.0.abort();
            fx.player_combat.0.reset_for_respawn();
            clear_transient_fx(&mut fx);
            flow.room_transition.0 = Some("sanctuary_hub".to_string());
            flow.next_state.set(AppState::Playing);
        }
        MenuAction::SelectClass(class) => {
            fx.player_combat.0.switch_class(class);
        }
        MenuAction::ToggleClass => {
            let mut next = fx.player_combat.0.class;
            next.toggle();
            fx.player_combat.0.switch_class(next);
        }
        MenuAction::ToggleVisualMode => {
            fx.visual_mode.toggle();
        }
        MenuAction::ToggleDisplayMode => {
            if let Ok(mut window) = fx.windows.single_mut() {
                toggle_window_mode(&mut window);
            }
        }
        MenuAction::BackToMainMenu => {
            flow.next_state.set(AppState::MainMenu);
        }
        MenuAction::QuitGame => {
            fx.exit_writer.write(AppExit::Success);
        }
    }
    fx.sfx.write(PlaySfx::new(SfxId::UiClick));
}

type ButtonVisualQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Hovered, Has<Pressed>, &'static mut BackgroundColor),
    (With<UiButton>, With<MenuAction>, Without<ClassCard>),
>;

fn update_button_visuals(mut query: ButtonVisualQuery<'_, '_>) {
    for (hovered, pressed, mut bg) in &mut query {
        *bg = if pressed {
            BackgroundColor(BTN_PRESSED)
        } else if hovered.get() {
            BackgroundColor(BTN_HOVER)
        } else {
            BackgroundColor(BTN_NORMAL)
        };
    }
}

type ClassCardVisualQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ClassCard,
        &'static Hovered,
        Has<Pressed>,
        &'static mut BackgroundColor,
        &'static mut BorderColor,
    ),
    (With<UiButton>, With<MenuAction>),
>;

fn update_class_card_visuals(
    player_combat: Res<PlayerCombat>,
    mut query: ClassCardVisualQuery<'_, '_>,
) {
    let active = player_combat.0.class;
    for (card, hovered, pressed, mut bg, mut border) in &mut query {
        let selected = card.0 == active;
        *bg = if pressed {
            BackgroundColor(BTN_PRESSED)
        } else if selected {
            BackgroundColor(CARD_SELECTED_BG)
        } else if hovered.get() {
            BackgroundColor(BTN_HOVER)
        } else {
            BackgroundColor(BTN_NORMAL)
        };
        *border = BorderColor::all(if selected {
            BORDER_HIGHLIGHT
        } else {
            BORDER_MUTED
        });
    }
}

fn sync_mode_labels(
    visual_mode: Res<VisualMode>,
    mut badge_query: Query<&mut Text, (With<ModeBadgeText>, Without<ModeButtonText>)>,
    mut button_query: Query<&mut Text, (With<ModeButtonText>, Without<ModeBadgeText>)>,
) {
    if !visual_mode.is_changed() {
        return;
    }
    for mut text in &mut badge_query {
        text.0 = format!("Modus: {} [F2]", visual_mode.display_name_de());
    }
    for mut text in &mut button_query {
        text.0 = format!("Grafikmodus: {}", visual_mode.display_name_de());
    }
}

fn sync_seed_button_label(
    selected_seed: Res<SelectedRunSeed>,
    mut seed_btn_query: Query<&mut Text, With<SeedButtonText>>,
) {
    if !selected_seed.is_changed() {
        return;
    }
    let label = format!("Seed: #{} ↻", selected_seed.0);
    for mut text in &mut seed_btn_query {
        text.0 = label.clone();
    }
}

fn sync_class_and_display_labels(
    player_combat: Res<PlayerCombat>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    mut class_btn_query: Query<&mut Text, (With<ClassButtonText>, Without<DisplayModeButtonText>)>,
    mut display_btn_query: Query<
        &mut Text,
        (With<DisplayModeButtonText>, Without<ClassButtonText>),
    >,
) {
    if player_combat.is_changed() {
        let label = format!("Klasse: {}", player_combat.0.class.display_name_de());
        for mut text in &mut class_btn_query {
            text.0 = label.clone();
        }
    }

    let display_label = display_mode_label(window_query.single().ok());
    for mut text in &mut display_btn_query {
        if text.0 != display_label {
            text.0 = display_label.to_string();
        }
    }
}

type PromptAndRoomTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<InteractionHintText>>,
        Query<'static, 'static, (&'static mut Text, &'static mut TextColor), With<HitFeedbackText>>,
        Query<'static, 'static, &'static mut Text, With<RoomTitleText>>,
    ),
>;

type HudOverlayNodeSet<'w, 's> = ParamSet<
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
    ),
>;

#[allow(clippy::too_many_arguments)]
fn update_hud_prompts_and_viewmodel(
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
}

type VitalTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<CombatClassText>>,
        Query<'static, 'static, &'static mut Text, With<HealthValueText>>,
        Query<'static, 'static, &'static mut Text, With<BlueManaValueText>>,
        Query<'static, 'static, &'static mut Text, With<GreenManaValueText>>,
        Query<'static, 'static, &'static mut Text, With<OverdriveValueText>>,
    ),
>;

type VitalFillSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Node, With<HealthBarFill>>,
        Query<'static, 'static, &'static mut Node, With<BlueManaBarFill>>,
        Query<'static, 'static, &'static mut Node, With<GreenManaBarFill>>,
        Query<'static, 'static, &'static mut Node, With<OverdriveBarFill>>,
    ),
>;

fn update_hud_combat_vitals(
    player_combat: Res<PlayerCombat>,
    mut texts: VitalTextSet<'_, '_>,
    mut fills: VitalFillSet<'_, '_>,
) {
    if !player_combat.is_changed() {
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

    let hp_pct = ((state.health as f32 / state.max_health.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let blue_pct =
        ((state.blue_mana as f32 / state.max_blue_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let green_pct =
        ((state.green_mana as f32 / state.max_green_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let od_pct = (state.overdrive.fill_ratio() * 100.0).clamp(0.0, 100.0);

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
}

fn update_hud_weapon_slots(
    player_combat: Res<PlayerCombat>,
    mut box_query: Query<(&WeaponSlotBox, &mut BackgroundColor, &mut BorderColor)>,
    mut slot_text_query: Query<
        (&WeaponSlotText, &mut Text, &mut TextColor),
        Without<ArtifactStripText>,
    >,
    mut artifact_text_query: Query<&mut Text, (With<ArtifactStripText>, Without<WeaponSlotText>)>,
) {
    if !player_combat.is_changed() {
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

type BossAndSealTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<SealCounterText>>,
        Query<'static, 'static, &'static mut Text, With<BossNameText>>,
        Query<'static, 'static, &'static mut Text, With<BossHpText>>,
    ),
>;

#[allow(clippy::too_many_arguments)]
fn update_hud_progression_and_boss(
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    player_combat: Res<PlayerCombat>,
    boss_hud: Res<BossHudState>,
    enemies_query: Query<&CombatTarget, With<EnemyAgent>>,
    mut last_alive: Local<Option<usize>>,
    mut texts: BossAndSealTextSet<'_, '_>,
    mut boss_root: Query<&mut Visibility, With<BossBarRoot>>,
    mut boss_fill: Query<(&mut Node, &mut BackgroundColor), With<BossBarFill>>,
) {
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

type SettingsValueTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<SensitivityValueText>>,
        Query<'static, 'static, &'static mut Text, With<FovValueText>>,
        Query<'static, 'static, &'static mut Text, With<MasterVolumeValueText>>,
        Query<'static, 'static, &'static mut Text, With<SfxVolumeValueText>>,
    ),
>;

fn sync_settings_value_labels(
    settings: Res<UserSettingsRes>,
    mut texts: SettingsValueTextSet<'_, '_>,
) {
    if !settings.is_changed() {
        return;
    }
    let s = &settings.0;
    let sens = format!("{:.0} %", s.mouse_sensitivity * 100.0);
    let fov = format!("{:.0}°", s.fov_deg);
    let master = format!("{:.0} %", s.master_volume * 100.0);
    let sfx = format!("{:.0} %", s.sfx_volume * 100.0);

    for mut text in &mut texts.p0() {
        text.0 = sens.clone();
    }
    for mut text in &mut texts.p1() {
        text.0 = fov.clone();
    }
    for mut text in &mut texts.p2() {
        text.0 = master.clone();
    }
    for mut text in &mut texts.p3() {
        text.0 = sfx.clone();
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

type MinimapEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Transform, &'static CombatTarget),
    (With<EnemyAgent>, Without<PlayerMotor>),
>;

type MinimapSegmentBoxQuery<'w, 's> = Query<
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

#[allow(clippy::too_many_arguments)]
fn update_hud_minimap(
    active_room: Option<Res<ActiveRoom>>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<EnemyAgent>)>,
    enemies_query: MinimapEnemyQuery<'_, '_>,
    mut minimap_root: Query<&mut Visibility, With<StitchedMinimapRoot>>,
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
    let show_map = room.floor_segments.len() > 1;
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

    let mut seg_alive_counts = vec![0_usize; room.floor_segments.len()];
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
            seg_alive_counts[current_seg_idx] += 1;
        }
    }

    let compass_line = if let Some((dist, dir)) = nearest_enemy {
        format!("Blick: {heading} · Nächster Feind: {dir} ({dist:.0}m)")
    } else if let Some(door_xz) = room
        .floor_segments
        .get(current_seg_idx)
        .and_then(|s| s.door_north_xz)
    {
        let dx = door_xz[0] - p_pos.x;
        let dz = door_xz[1] - p_pos.z;
        let dist = (dx * dx + dz * dz).sqrt();
        format!(
            "Blick: {heading} · Tor: {} ({dist:.0}m)",
            compass_dir_8(dx, dz)
        )
    } else {
        format!("Blick: {heading} · Etage geräumt")
    };
    for mut text in &mut compass_query {
        if text.0 != compass_line {
            text.0 = compass_line.clone();
        }
    }

    for (seg_box, mut vis, mut border, mut bg) in &mut seg_boxes {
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
