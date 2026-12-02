//! German gothic HUD, class selection main menu, pause/defeated overlays, and 2D weapon viewmodel.

mod actions;
mod menus;
mod playing_hud;
mod roguelite_ui;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;

use crate::domain::combat::{PlayerClass, PlayerCombatState};
use crate::domain::persistence::MetaUpgradeId;
use crate::domain::roguelite::ShrineOffer;
use crate::game::player::window_mode_label_de;
use crate::game::state::AppState;

use actions::{
    on_menu_button_activate, sync_class_and_display_labels, sync_mode_labels,
    sync_seed_button_label, sync_settings_value_labels, update_button_visuals,
    update_class_card_visuals,
};
use menus::{
    spawn_defeated_menu, spawn_main_menu, spawn_pause_menu, spawn_settings_menu, spawn_victory_menu,
};
use playing_hud::{
    spawn_playing_hud, update_hud_combat_vitals, update_hud_minimap,
    update_hud_progression_and_boss, update_hud_prompts_and_viewmodel, update_hud_weapon_slots,
};
use roguelite_ui::{
    rebuild_meta_altar_on_change, rebuild_run_reward_on_shrine, spawn_meta_altar_menu,
    spawn_run_history_menu, spawn_run_reward_menu, spawn_run_route_menu,
};

pub(super) const BG_DARK: Color = Color::srgba(0.05, 0.04, 0.07, 0.88);
pub(super) const PANEL_BG: Color = Color::srgba(0.10, 0.08, 0.13, 0.94);
pub(super) const BTN_NORMAL: Color = Color::srgb(0.18, 0.14, 0.22);
pub(super) const BTN_HOVER: Color = Color::srgb(0.30, 0.22, 0.34);
pub(super) const BTN_PRESSED: Color = Color::srgb(0.42, 0.30, 0.20);
pub(super) const CARD_SELECTED_BG: Color = Color::srgb(0.26, 0.19, 0.28);
pub(super) const BTN_BORDER: Color = Color::srgb(0.68, 0.52, 0.26);
pub(super) const BORDER_HIGHLIGHT: Color = Color::srgb(0.95, 0.78, 0.36);
pub(super) const BORDER_MUTED: Color = Color::srgb(0.35, 0.30, 0.40);
pub(super) const TEXT_GOLD: Color = Color::srgb(0.92, 0.80, 0.52);
pub(super) const TEXT_PARCHMENT: Color = Color::srgb(0.90, 0.87, 0.80);
pub(super) const TEXT_MUTED: Color = Color::srgb(0.68, 0.65, 0.72);
pub(super) const HP_FILL: Color = Color::srgb(0.76, 0.18, 0.20);
pub(super) const BLUE_MANA_FILL: Color = Color::srgb(0.20, 0.56, 0.92);
pub(super) const GREEN_MANA_FILL: Color = Color::srgb(0.22, 0.76, 0.36);
pub(super) const OVERDRIVE_FILL: Color = Color::srgb(0.78, 0.36, 0.92);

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
pub(super) struct MainMenuRoot;

#[derive(Component)]
pub(super) struct SettingsMenuRoot;

#[derive(Component)]
pub(super) struct PlayingHudRoot;

#[derive(Component)]
pub(super) struct PauseMenuRoot;

#[derive(Component)]
pub(super) struct RunRewardMenuRoot;

#[derive(Component)]
pub(super) struct RunRouteMenuRoot;

#[derive(Component)]
pub(super) struct RunHistoryMenuRoot;

#[derive(Component)]
pub(super) struct MetaAltarMenuRoot;

#[derive(Component)]
pub(super) struct DefeatedMenuRoot;

#[derive(Component)]
pub(super) struct VictoryMenuRoot;

#[derive(Component)]
pub(super) struct StitchedMinimapRoot;

#[derive(Component)]
pub(super) struct MinimapCompassText;

#[derive(Component, Clone, Copy)]
pub(super) struct MinimapSegmentBox(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct MinimapSegmentText(pub(super) usize);

#[derive(Component)]
pub(super) struct RoomTitleText;

#[derive(Component)]
pub(super) struct SealCounterText;

#[derive(Component)]
pub(super) struct BossBarRoot;

#[derive(Component)]
pub(super) struct BossNameText;

#[derive(Component)]
pub(super) struct BossBarFill;

#[derive(Component)]
pub(super) struct BossHpText;

#[derive(Component)]
pub(super) struct ModeBadgeText;

#[derive(Component)]
pub(super) struct ModeButtonText;

#[derive(Component)]
pub(super) struct ClassButtonText;

#[derive(Component)]
pub(super) struct DisplayModeButtonText;

#[derive(Component)]
pub(super) struct SeedButtonText;

#[derive(Component)]
pub(super) struct SensitivityValueText;

#[derive(Component)]
pub(super) struct FovValueText;

#[derive(Component)]
pub(super) struct MasterVolumeValueText;

#[derive(Component)]
pub(super) struct SfxVolumeValueText;

#[derive(Component)]
pub(super) struct MusicVolumeValueText;

#[derive(Component)]
pub(super) struct ReducedShakeButtonText;

#[derive(Clone, Copy)]
pub(super) enum SettingsValueTag {
    Sensitivity,
    Fov,
    MasterVolume,
    SfxVolume,
    MusicVolume,
}

#[derive(Component, Clone, Copy)]
pub(super) struct ClassCard(pub(super) PlayerClass);

#[derive(Component)]
pub(super) struct InteractionHintText;

#[derive(Component)]
pub(super) struct CrosshairNode;

#[derive(Component)]
pub(super) struct HitFeedbackText;

#[derive(Component)]
pub(super) struct DamageFlashOverlay;

#[derive(Component, Clone, Copy)]
pub(super) struct DamageDirIndicator(pub(super) usize);

#[derive(Component)]
pub(super) struct CombatClassText;

#[derive(Component)]
pub(super) struct HealthBarFill;

#[derive(Component)]
pub(super) struct HealthValueText;

#[derive(Component)]
pub(super) struct BlueManaBarFill;

#[derive(Component)]
pub(super) struct BlueManaValueText;

#[derive(Component)]
pub(super) struct GreenManaBarFill;

#[derive(Component)]
pub(super) struct GreenManaValueText;

#[derive(Component)]
pub(super) struct OverdriveBarFill;

#[derive(Component)]
pub(super) struct OverdriveValueText;

#[derive(Component)]
pub(super) struct ArtifactStripText;

#[derive(Component, Clone, Copy)]
pub(super) struct WeaponSlotBox(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct WeaponSlotText(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) enum MenuAction {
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
    AdjustMusicVolume(i8),
    ToggleReducedShake,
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

#[derive(Clone, Copy)]
pub(super) enum ButtonTextTag {
    None,
    Mode,
    Class,
    DisplayMode,
    Seed,
    ReducedShake,
}

fn despawn_tagged<T: Component>(mut commands: Commands, query: Query<Entity, With<T>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

pub(super) fn display_mode_label(window: Option<&Window>) -> &'static str {
    match window.map(|w| window_mode_label_de(w.mode)) {
        Some("Vollbild") => "Anzeige: Vollbild [F11]",
        _ => "Anzeige: Fenster [F11]",
    }
}

pub(super) fn format_duration_mm_ss(total_secs: u32) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

pub(super) fn format_active_relics(player_combat: &PlayerCombatState) -> String {
    let names: Vec<&str> = player_combat
        .modifiers
        .modifiers
        .iter()
        .map(|m| m.label_de.as_str())
        .collect();
    format!("Aktive Runen: {}", names.join(", "))
}

pub(super) fn room_display_name_de(room_id: &str) -> &'static str {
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

pub(super) fn spawn_settings_stepper_row(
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
                    SettingsValueTag::MusicVolume => {
                        val_entity.insert(MusicVolumeValueText);
                    }
                }

                spawn_stepper_button(controls, "+", inc_action);
            });
        });
}

pub(super) fn spawn_stepper_button(
    parent: &mut ChildSpawnerCommands,
    glyph: &str,
    action: MenuAction,
) {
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

pub(super) fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
) {
    spawn_sized_button(parent, label, action, tag, 310.0);
}

pub(super) fn spawn_sized_button(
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
                ButtonTextTag::ReducedShake => {
                    text_entity.insert(ReducedShakeButtonText);
                }
            }
        });
}
