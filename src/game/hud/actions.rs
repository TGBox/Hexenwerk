//! Menu button actions, hover/selection styling, and settings label synchronization.

use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy::window::{PrimaryWindow, WindowMode};

use crate::domain::audio_synth::SfxId;
use crate::domain::combat::{ArtifactKind, ManaPoolKind, PlayerCombatState};
use crate::domain::modifiers::duo_synergy_spec;
use crate::domain::persistence::UserSettings;
use crate::domain::roguelite::{
    current_daily_seed, ClaimedReward, RunState, SeededRng, ShrineOutcome,
};
use crate::game::audio::PlaySfx;
use crate::game::player::toggle_window_mode;
use crate::game::state::{
    ActiveRoom, AppState, CampaignProgressRes, CombatFeedbackState, PlayerCombat,
    RogueliteStatsRes, RoomTransitionRequest, RunStateRes, SelectedRunSeed, SettingsReturnTarget,
    UserSettingsRes, VisualMode, WeaponBobState,
};

use super::{
    display_mode_label, ButtonStyle, ClassButtonText, ClassCard, DisplayModeButtonText,
    FovValueText, MasterVolumeValueText, MenuAction, ModeBadgeText, ModeButtonText,
    MusicVolumeValueText, ReducedShakeButtonText, SeedButtonText, SensitivityValueText,
    SfxVolumeValueText, BORDER_HIGHLIGHT, BORDER_MUTED, BTN_DANGER, BTN_DANGER_HOVER, BTN_HOVER,
    BTN_NORMAL, BTN_PRESSED, BTN_PRIMARY, BTN_PRIMARY_HOVER, CARD_SELECTED_BG,
};

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct MenuFlowParams<'w> {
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
pub(super) struct MenuEffectParams<'w, 's> {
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

pub(super) fn on_menu_button_activate(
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
                let new_synergies = fx
                    .player_combat
                    .0
                    .modifiers
                    .preview_new_synergies(&relic.modifier);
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
                let synergy_note = if let Some(&syn_id) = new_synergies.first() {
                    format!(" · Duo-Synergie: {}!", duo_synergy_spec(syn_id).name_de)
                } else {
                    String::new()
                };
                fx.feedback.set_notice(
                    format!("Rune erhalten: {label}!{bonus_note}{synergy_note}"),
                    3.2,
                );
                let cue = if new_synergies.is_empty() {
                    SfxId::WingSealPickup
                } else {
                    SfxId::WingSealUnlock
                };
                fx.sfx.write(PlaySfx::new(cue));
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
        MenuAction::AdjustMusicVolume(dir) => {
            flow.settings.0.adjust_music_volume(f32::from(dir) * 0.10);
        }
        MenuAction::ToggleReducedShake => {
            flow.settings.0.reduced_screen_shake = !flow.settings.0.reduced_screen_shake;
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

pub(super) type ButtonVisualQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Hovered,
        Has<Pressed>,
        Option<&'static ButtonStyle>,
        &'static mut BackgroundColor,
    ),
    (With<UiButton>, With<MenuAction>, Without<ClassCard>),
>;

pub(super) fn update_button_visuals(mut query: ButtonVisualQuery<'_, '_>) {
    for (hovered, pressed, style, mut bg) in &mut query {
        let (normal, hover) = match style.copied().unwrap_or_default() {
            ButtonStyle::Primary => (BTN_PRIMARY, BTN_PRIMARY_HOVER),
            ButtonStyle::Danger => (BTN_DANGER, BTN_DANGER_HOVER),
            ButtonStyle::Standard => (BTN_NORMAL, BTN_HOVER),
        };
        *bg = if pressed {
            BackgroundColor(BTN_PRESSED)
        } else if hovered.get() {
            BackgroundColor(hover)
        } else {
            BackgroundColor(normal)
        };
    }
}

pub(super) type ClassCardVisualQuery<'w, 's> = Query<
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

pub(super) fn update_class_card_visuals(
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

pub(super) fn sync_mode_labels(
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
        text.0 = format!("Grafik: {}", visual_mode.display_name_de());
    }
}

pub(super) fn sync_seed_button_label(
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

pub(super) fn sync_class_and_display_labels(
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

pub(super) type SettingsValueTextSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, &'static mut Text, With<SensitivityValueText>>,
        Query<'static, 'static, &'static mut Text, With<FovValueText>>,
        Query<'static, 'static, &'static mut Text, With<MasterVolumeValueText>>,
        Query<'static, 'static, &'static mut Text, With<SfxVolumeValueText>>,
        Query<'static, 'static, &'static mut Text, With<MusicVolumeValueText>>,
        Query<'static, 'static, &'static mut Text, With<ReducedShakeButtonText>>,
    ),
>;

pub(super) fn sync_settings_value_labels(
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
    let music = format!("{:.0} %", s.music_volume * 100.0);
    let shake = if s.reduced_screen_shake {
        "Kamera-Wucht: Reduziert"
    } else {
        "Kamera-Wucht: Voll"
    };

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
    for mut text in &mut texts.p4() {
        text.0 = music.clone();
    }
    for mut text in &mut texts.p5() {
        text.0 = shake.to_string();
    }
}
