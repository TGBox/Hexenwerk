//! German gothic HUD, class selection main menu, pause/defeated overlays, and 2D weapon viewmodel.

mod actions;
mod menus;
mod playing_hud;
mod roguelite_ui;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::FontSource;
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
    spawn_playing_hud, update_hud_automap_canvas, update_hud_combat_vitals, update_hud_minimap,
    update_hud_progression_and_boss, update_hud_prompts_and_viewmodel, update_hud_weapon_slots,
    update_run_inspect_overlay,
};
use roguelite_ui::{
    rebuild_meta_altar_on_change, rebuild_run_reward_on_shrine, spawn_meta_altar_menu,
    spawn_run_history_menu, spawn_run_reward_menu, spawn_run_route_menu,
};

pub(super) const BG_DARK: Color = Color::srgba(0.05, 0.04, 0.07, 0.88);
pub(super) const PANEL_BG: Color = Color::srgba(0.10, 0.08, 0.13, 0.94);
pub(super) const INSET_BG: Color = Color::srgba(0.06, 0.05, 0.09, 0.90);
pub(super) const BTN_NORMAL: Color = Color::srgb(0.18, 0.14, 0.22);
pub(super) const BTN_HOVER: Color = Color::srgb(0.30, 0.22, 0.34);
pub(super) const BTN_PRESSED: Color = Color::srgb(0.42, 0.30, 0.20);
pub(super) const BTN_PRIMARY: Color = Color::srgb(0.32, 0.23, 0.14);
pub(super) const BTN_PRIMARY_HOVER: Color = Color::srgb(0.44, 0.32, 0.18);
pub(super) const BTN_DANGER: Color = Color::srgb(0.28, 0.12, 0.14);
pub(super) const BTN_DANGER_HOVER: Color = Color::srgb(0.40, 0.16, 0.18);
pub(super) const BTN_DANGER_BORDER: Color = Color::srgb(0.75, 0.30, 0.30);
pub(super) const CARD_SELECTED_BG: Color = Color::srgb(0.26, 0.19, 0.28);
pub(super) const BTN_BORDER: Color = Color::srgb(0.68, 0.52, 0.26);
pub(super) const BORDER_HIGHLIGHT: Color = Color::srgb(0.95, 0.78, 0.36);
pub(super) const BORDER_MUTED: Color = Color::srgb(0.35, 0.30, 0.40);
pub(super) const DIVIDER_COLOR: Color = Color::srgba(0.68, 0.52, 0.26, 0.35);
pub(super) const TEXT_GOLD: Color = Color::srgb(0.92, 0.80, 0.52);
pub(super) const TEXT_PARCHMENT: Color = Color::srgb(0.90, 0.87, 0.80);
pub(super) const TEXT_MUTED: Color = Color::srgb(0.68, 0.65, 0.72);
pub(super) const HP_FILL: Color = Color::srgb(0.76, 0.18, 0.20);
pub(super) const BLUE_MANA_FILL: Color = Color::srgb(0.20, 0.56, 0.92);
pub(super) const GREEN_MANA_FILL: Color = Color::srgb(0.22, 0.76, 0.36);
pub(super) const OVERDRIVE_FILL: Color = Color::srgb(0.78, 0.36, 0.92);
pub(super) const DASH_FILL: Color = Color::srgb(0.84, 0.68, 0.24);

const FIRA_REGULAR_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/FiraSans-Regular.ttf"
));
const FIRA_BOLD_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/FiraSans-Bold.ttf"
));
const DEJAVU_FALLBACK_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/DejaVuSans.ttf"
));

/// Bundled Open-Source UI font stack covering Latin umlauts and geometric/arrow symbols.
#[derive(Resource, Clone, Default)]
pub(super) struct UiFonts {
    regular: FontSource,
    bold: FontSource,
}

impl UiFonts {
    pub(super) fn regular(&self, size: f32) -> TextFont {
        TextFont {
            font: self.regular.clone(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }

    pub(super) fn bold(&self, size: f32) -> TextFont {
        TextFont {
            font: self.bold.clone(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

fn build_ui_fonts(fonts: &mut Assets<Font>) -> UiFonts {
    let regular_h = fonts.add(Font::from_bytes(FIRA_REGULAR_BYTES.to_vec()));
    let bold_h = fonts.add(Font::from_bytes(FIRA_BOLD_BYTES.to_vec()));
    let fallback_h = fonts.add(Font::from_bytes(DEJAVU_FALLBACK_BYTES.to_vec()));
    UiFonts {
        regular: FontSource::list([
            FontSource::Handle(regular_h),
            FontSource::Handle(fallback_h.clone()),
        ]),
        bold: FontSource::list([FontSource::Handle(bold_h), FontSource::Handle(fallback_h)]),
    }
}

/// Visual priority tier for menu buttons.
#[derive(Component, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ButtonStyle {
    #[default]
    Standard,
    Primary,
    Danger,
}

/// Plugin managing menus and in-game HUD overlays in German.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        let ui_fonts = if let Some(mut fonts) = app.world_mut().get_resource_mut::<Assets<Font>>() {
            build_ui_fonts(&mut fonts)
        } else {
            UiFonts::default()
        };

        app.insert_resource(ui_fonts)
            .add_observer(on_menu_button_activate)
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
                    update_hud_automap_canvas.run_if(in_state(AppState::Playing)),
                    update_run_inspect_overlay.run_if(in_state(AppState::Playing)),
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
pub(super) struct AutomapCanvas;

#[derive(Component, Clone, Copy)]
pub(super) struct AutomapRoomRect(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct AutomapPortalDot(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct AutomapEnemyDot(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct AutomapHazardDot(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct AutomapSwitchDot(pub(super) usize);

#[derive(Component)]
pub(super) struct AutomapPlayerDot;

#[derive(Component)]
pub(super) struct AutomapPlayerFacingDot;

#[derive(Component)]
pub(super) struct MinimapCompassText;

#[derive(Component, Clone, Copy)]
pub(super) struct MinimapSegmentBox(pub(super) usize);

#[derive(Component, Clone, Copy)]
pub(super) struct MinimapSegmentText(pub(super) usize);

#[derive(Component)]
pub(super) struct RunInspectOverlayRoot;

#[derive(Component)]
pub(super) struct RunInspectStatsText;

#[derive(Component)]
pub(super) struct RunInspectSynergiesText;

#[derive(Component)]
pub(super) struct RunInspectRelicsText;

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
pub(super) struct BossPhaseBannerText;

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
pub(super) struct DashBarFill;

#[derive(Component)]
pub(super) struct DashValueText;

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
        "chamber_bone_ossuary" => "Knochen-Ossuarium",
        "chamber_astral_observatory" => "Astral-Observatorium",
        "boss_altar" => "Boss-Altar",
        _ => "Halle",
    }
}

pub(super) fn spawn_divider(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            margin: UiRect::vertical(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(DIVIDER_COLOR),
    ));
}

pub(super) fn spawn_settings_stepper_row(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    initial_value: &str,
    tag: SettingsValueTag,
    dec_action: MenuAction,
    inc_action: MenuAction,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        })
        .insert((BackgroundColor(INSET_BG), BorderColor::all(BORDER_MUTED)))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                fonts.regular(16.0),
                TextColor(TEXT_PARCHMENT),
            ));
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|controls| {
                spawn_stepper_button(controls, fonts, "-", dec_action);

                let mut val_entity = controls.spawn((
                    Text::new(initial_value),
                    fonts.bold(16.0),
                    TextColor(TEXT_GOLD),
                    TextLayout::justify(Justify::Center),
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

                spawn_stepper_button(controls, fonts, "+", inc_action);
            });
        });
}

pub(super) fn spawn_stepper_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    glyph: &str,
    action: MenuAction,
) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            ButtonStyle::Standard,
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
                fonts.bold(17.0),
                TextColor(TEXT_PARCHMENT),
                TextLayout::justify(Justify::Center),
            ));
        });
}

pub(super) fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
    style: ButtonStyle,
) {
    spawn_button_node(
        parent,
        fonts,
        label,
        action,
        tag,
        style,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(42.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.5)),
            ..default()
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_flex_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
    style: ButtonStyle,
    flex_grow: f32,
    height_px: f32,
) {
    spawn_button_node(
        parent,
        fonts,
        label,
        action,
        tag,
        style,
        Node {
            flex_grow,
            flex_basis: Val::Px(0.0),
            height: Val::Px(height_px),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.5)),
            ..default()
        },
    );
}

pub(super) fn spawn_sized_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
    width_px: f32,
) {
    spawn_button_node(
        parent,
        fonts,
        label,
        action,
        tag,
        ButtonStyle::Standard,
        Node {
            width: Val::Px(width_px),
            height: Val::Px(40.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.5)),
            ..default()
        },
    );
}

fn spawn_button_node(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: MenuAction,
    tag: ButtonTextTag,
    style: ButtonStyle,
    node: Node,
) {
    let (bg, border, text_font, text_color) = match style {
        ButtonStyle::Primary => (BTN_PRIMARY, BORDER_HIGHLIGHT, fonts.bold(15.5), TEXT_GOLD),
        ButtonStyle::Danger => (
            BTN_DANGER,
            BTN_DANGER_BORDER,
            fonts.regular(14.5),
            TEXT_PARCHMENT,
        ),
        ButtonStyle::Standard => (BTN_NORMAL, BTN_BORDER, fonts.regular(14.5), TEXT_PARCHMENT),
    };

    parent
        .spawn((
            UiButton,
            Hovered::default(),
            style,
            action,
            node,
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|btn| {
            let mut text_entity = btn.spawn((
                Text::new(label),
                text_font,
                TextColor(text_color),
                TextLayout::justify(Justify::Center),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn read_u16_be(bytes: &[u8], offset: usize) -> u16 {
        u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
    }

    fn read_u32_be(bytes: &[u8], offset: usize) -> u32 {
        u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    fn ttf_cmap_codepoints(ttf: &[u8]) -> HashSet<u32> {
        let mut cps = HashSet::new();
        let num_tables = read_u16_be(ttf, 4) as usize;
        let mut cmap_off = None;
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            if &ttf[rec..rec + 4] == b"cmap" {
                cmap_off = Some(read_u32_be(ttf, rec + 8) as usize);
                break;
            }
        }
        let Some(cmap) = cmap_off else {
            return cps;
        };
        let nsub = read_u16_be(ttf, cmap + 2) as usize;
        for i in 0..nsub {
            let sub = cmap + read_u32_be(ttf, cmap + 4 + i * 8 + 4) as usize;
            let fmt = read_u16_be(ttf, sub);
            if fmt == 4 {
                let seg_count_x2 = read_u16_be(ttf, sub + 6) as usize;
                let seg_count = seg_count_x2 / 2;
                let end_base = sub + 14;
                let start_base = end_base + seg_count_x2 + 2;
                for s in 0..seg_count {
                    let end = read_u16_be(ttf, end_base + s * 2);
                    let start = read_u16_be(ttf, start_base + s * 2);
                    if start <= end && end < 0xFFFF {
                        for cp in start..=end {
                            cps.insert(u32::from(cp));
                        }
                    }
                }
            } else if fmt == 12 {
                let ngroups = read_u32_be(ttf, sub + 12) as usize;
                for g in 0..ngroups {
                    let rec = sub + 16 + g * 12;
                    let start = read_u32_be(ttf, rec);
                    let end = read_u32_be(ttf, rec + 4);
                    for cp in start..=end.min(0xFFFF) {
                        cps.insert(cp);
                    }
                }
            }
        }
        cps
    }

    #[test]
    fn bundled_fonts_cover_all_non_ascii_ui_symbols() {
        let regular = ttf_cmap_codepoints(FIRA_REGULAR_BYTES);
        let bold = ttf_cmap_codepoints(FIRA_BOLD_BYTES);
        let fallback = ttf_cmap_codepoints(DEJAVU_FALLBACK_BYTES);

        let required = [
            '°', '·', 'Ä', 'Ö', 'Ü', 'ß', 'ä', 'ö', 'ü', '–', '—', '→', '↻', '▶', '✓',
        ];
        for ch in required {
            let cp = ch as u32;
            assert!(
                regular.contains(&cp) || fallback.contains(&cp),
                "Regular font stack missing glyph U+{cp:04X} ('{ch}')"
            );
            assert!(
                bold.contains(&cp) || fallback.contains(&cp),
                "Bold font stack missing glyph U+{cp:04X} ('{ch}')"
            );
        }
    }

    #[test]
    fn hud_plugin_initializes_bundled_ui_fonts_before_initial_state_transition() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::state::app::StatesPlugin,
        ))
        .init_asset::<Font>()
        .init_state::<AppState>()
        .add_plugins(HudPlugin);

        let ui_fonts = app.world().resource::<UiFonts>();
        assert!(matches!(ui_fonts.regular, FontSource::List(_)));
        assert!(matches!(ui_fonts.bold, FontSource::List(_)));
    }
}
