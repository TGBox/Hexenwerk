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
use crate::domain::persistence::UserSettings;
use crate::domain::progression::CampaignProgress;
use crate::game::audio::PlaySfx;
use crate::game::player::{toggle_window_mode, window_mode_label_de};
use crate::game::state::{
    ActiveRoom, AppState, BossHudState, CampaignProgressRes, CombatFeedbackState, InteractionHint,
    PlayerCombat, RoomTransitionRequest, SettingsReturnTarget, UserSettingsRes, VisualMode,
    WeaponBobState,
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
                    sync_class_and_display_labels,
                    sync_settings_value_labels.run_if(in_state(AppState::Settings)),
                    update_hud_prompts_and_viewmodel.run_if(in_state(AppState::Playing)),
                    update_hud_combat_vitals.run_if(in_state(AppState::Playing)),
                    update_hud_weapon_slots.run_if(in_state(AppState::Playing)),
                    update_hud_progression_and_boss.run_if(in_state(AppState::Playing)),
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

fn spawn_main_menu(
    mut commands: Commands,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());
    let active_class = player_combat.0.class;
    let has_saved_progress = progress.0.seal_count() > 0 || progress.0.boss_defeated;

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
                    Text::new("Stufe 1 – Meilenstein M6: MVP abgeschlossen & Stufe-2-Fundament"),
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

                // Side-by-side class selection cards
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(14.0),
                        margin: UiRect::vertical(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_class_card(row, PlayerClass::IronPriest, active_class);
                        spawn_class_card(row, PlayerClass::RuneWitch, active_class);
                    });

                spawn_menu_button(
                    panel,
                    "Sanktuarium betreten",
                    MenuAction::EnterSanctuary,
                    ButtonTextTag::None,
                );
                spawn_menu_button(
                    panel,
                    "Kampfprobe: Katakomben",
                    MenuAction::EnterCombatTrial,
                    ButtonTextTag::None,
                );
                if has_saved_progress {
                    spawn_menu_button(
                        panel,
                        "Neue Kampagne",
                        MenuAction::NewCampaign,
                        ButtonTextTag::None,
                    );
                }
                spawn_menu_button(
                    panel,
                    "Einstellungen",
                    MenuAction::OpenSettings,
                    ButtonTextTag::None,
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
                width: Val::Px(265.0),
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

fn spawn_defeated_menu(mut commands: Commands) {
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
                    Text::new("Die Dunkelheit hat dich verschlungen."),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
                spawn_menu_button(
                    panel,
                    "Erneut versuchen",
                    MenuAction::RetryCurrentRoom,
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
            });
        });
}

fn spawn_victory_menu(
    mut commands: Commands,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
) {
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
                    Text::new("TRIUMPH IM SANKTUARIUM"),
                    TextFont {
                        font_size: FontSize::Px(42.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new(format!(
                        "{} – {}/{} Flügel-Siegel vereint. Der Sanktuarium-Wächter ist bezwungen.",
                        player_combat.0.class.display_name_de(),
                        progress.0.seal_count(),
                        CampaignProgress::TOTAL_SEALS
                    )),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_PARCHMENT),
                ));
                spawn_menu_button(
                    panel,
                    "Neue Kampagne",
                    MenuAction::NewCampaign,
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

#[allow(clippy::too_many_arguments)]
fn spawn_playing_hud(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    progress: Res<CampaignProgressRes>,
    boss_hud: Res<BossHudState>,
    registry: Res<VisualRegistry>,
) {
    let room_title = active_room
        .as_ref()
        .map_or("Sanktuarium", |r| r.definition.title_de.as_str())
        .to_string();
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
                    Text::new(format!(
                        "Siegel: {}/{}",
                        progress.0.seal_count(),
                        CampaignProgress::TOTAL_SEALS
                    )),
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
}

fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            action,
            Node {
                width: Val::Px(310.0),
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
                    font_size: FontSize::Px(18.0),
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
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn on_menu_button_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    active_room: Option<Res<ActiveRoom>>,
    current_state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut visual_mode: ResMut<VisualMode>,
    mut player_combat: ResMut<PlayerCombat>,
    mut progress: ResMut<CampaignProgressRes>,
    mut settings: ResMut<UserSettingsRes>,
    mut settings_return: ResMut<SettingsReturnTarget>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut bob: ResMut<WeaponBobState>,
    mut room_transition: ResMut<RoomTransitionRequest>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut exit_writer: MessageWriter<AppExit>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match *action {
        MenuAction::EnterSanctuary => {
            let needs_hub = active_room
                .as_ref()
                .is_some_and(|r| r.definition.id != "sanctuary_hub");
            if needs_hub || player_combat.0.health <= 0 {
                player_combat.0.reset_for_respawn();
                *feedback = CombatFeedbackState::default();
                *bob = WeaponBobState::default();
            }
            if needs_hub {
                room_transition.0 = Some("sanctuary_hub".to_string());
            }
            next_state.set(AppState::Playing);
        }
        MenuAction::EnterCombatTrial => {
            player_combat.0.reset_for_respawn();
            *feedback = CombatFeedbackState::default();
            *bob = WeaponBobState::default();
            room_transition.0 = Some("wing_catacombs".to_string());
            next_state.set(AppState::Playing);
        }
        MenuAction::NewCampaign => {
            progress.0.reset();
            player_combat.0 = PlayerCombatState::new(player_combat.0.class);
            *feedback = CombatFeedbackState::default();
            *bob = WeaponBobState::default();
            room_transition.0 = Some("sanctuary_hub".to_string());
            next_state.set(AppState::Playing);
        }
        MenuAction::OpenSettings => {
            settings_return.0 = *current_state.get();
            next_state.set(AppState::Settings);
        }
        MenuAction::CloseSettings => {
            next_state.set(settings_return.0);
        }
        MenuAction::AdjustSensitivity(dir) => {
            settings.0.adjust_sensitivity(f32::from(dir) * 0.25);
        }
        MenuAction::AdjustFov(dir) => {
            settings.0.adjust_fov(f32::from(dir) * 5.0);
        }
        MenuAction::AdjustMasterVolume(dir) => {
            settings.0.adjust_master_volume(f32::from(dir) * 0.10);
        }
        MenuAction::AdjustSfxVolume(dir) => {
            settings.0.adjust_sfx_volume(f32::from(dir) * 0.10);
        }
        MenuAction::ResetSettings => {
            settings.0 = UserSettings::default();
            *visual_mode = VisualMode::from(settings.0.visual_mode);
            if let Ok(mut window) = windows.single_mut() {
                window.mode = WindowMode::Windowed;
            }
        }
        MenuAction::ResumeGame => {
            next_state.set(AppState::Playing);
        }
        MenuAction::RetryCurrentRoom => {
            player_combat.0.reset_for_respawn();
            *feedback = CombatFeedbackState::default();
            *bob = WeaponBobState::default();
            let room_id = active_room
                .as_ref()
                .map_or("sanctuary_hub".to_string(), |r| r.definition.id.clone());
            room_transition.0 = Some(room_id);
            next_state.set(AppState::Playing);
        }
        MenuAction::ReturnToSanctuary => {
            player_combat.0.reset_for_respawn();
            *feedback = CombatFeedbackState::default();
            *bob = WeaponBobState::default();
            room_transition.0 = Some("sanctuary_hub".to_string());
            next_state.set(AppState::Playing);
        }
        MenuAction::SelectClass(class) => {
            player_combat.0.switch_class(class);
        }
        MenuAction::ToggleClass => {
            let mut next = player_combat.0.class;
            next.toggle();
            player_combat.0.switch_class(next);
        }
        MenuAction::ToggleVisualMode => {
            visual_mode.toggle();
        }
        MenuAction::ToggleDisplayMode => {
            if let Ok(mut window) = windows.single_mut() {
                toggle_window_mode(&mut window);
            }
        }
        MenuAction::BackToMainMenu => {
            next_state.set(AppState::MainMenu);
        }
        MenuAction::QuitGame => {
            exit_writer.write(AppExit::Success);
        }
    }
    sfx.write(PlaySfx::new(SfxId::UiClick));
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
        if room.is_changed() {
            for mut text in &mut texts.p2() {
                text.0 = room.definition.title_de.clone();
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

fn update_hud_progression_and_boss(
    progress: Res<CampaignProgressRes>,
    boss_hud: Res<BossHudState>,
    mut texts: BossAndSealTextSet<'_, '_>,
    mut boss_root: Query<&mut Visibility, With<BossBarRoot>>,
    mut boss_fill: Query<(&mut Node, &mut BackgroundColor), With<BossBarFill>>,
) {
    if progress.is_changed() {
        let label = format!(
            "Siegel: {}/{}",
            progress.0.seal_count(),
            CampaignProgress::TOTAL_SEALS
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
