//! German gothic HUD, class selection main menu, pause overlay, and 2D weapon viewmodel.

use std::f32::consts::PI;

use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::domain::combat::{weapon_spec, ManaPoolKind, PlayerClass};
use crate::game::state::{
    ActiveRoom, AppState, CombatFeedbackState, InteractionHint, PlayerCombat, VisualMode,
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

/// Plugin managing menus and in-game HUD overlays in German.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_menu_button_activate)
            .add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(OnExit(AppState::MainMenu), despawn_tagged::<MainMenuRoot>)
            .add_systems(OnEnter(AppState::Playing), spawn_playing_hud)
            .add_systems(OnExit(AppState::Playing), despawn_tagged::<PlayingHudRoot>)
            .add_systems(OnEnter(AppState::Paused), spawn_pause_menu)
            .add_systems(OnExit(AppState::Paused), despawn_tagged::<PauseMenuRoot>)
            .add_systems(
                Update,
                (
                    update_button_visuals,
                    update_class_card_visuals,
                    sync_mode_labels,
                    sync_class_and_display_labels,
                    update_hud_prompts_and_viewmodel.run_if(in_state(AppState::Playing)),
                    update_hud_combat_vitals.run_if(in_state(AppState::Playing)),
                    update_hud_weapon_slots.run_if(in_state(AppState::Playing)),
                ),
            );
    }
}

#[derive(Component)]
struct MainMenuRoot;

#[derive(Component)]
struct PlayingHudRoot;

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct ModeBadgeText;

#[derive(Component)]
struct ModeButtonText;

#[derive(Component)]
struct ClassButtonText;

#[derive(Component)]
struct DisplayModeButtonText;

#[derive(Component, Clone, Copy)]
struct ClassCard(PlayerClass);

#[derive(Component)]
struct InteractionHintText;

#[derive(Component)]
struct CrosshairNode;

#[derive(Component)]
struct HitFeedbackText;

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

#[derive(Component, Clone, Copy)]
struct WeaponSlotBox(usize);

#[derive(Component, Clone, Copy)]
struct WeaponSlotText(usize);

#[derive(Component, Clone, Copy)]
enum MenuAction {
    EnterSanctuary,
    ResumeGame,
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
    match window.map(|w| w.mode) {
        Some(WindowMode::Windowed) | None => "Anzeige: Fenster [F11]",
        _ => "Anzeige: Vollbild [F11]",
    }
}

fn spawn_main_menu(
    mut commands: Commands,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());
    let display_label = display_mode_label(window_query.single().ok());
    let active_class = player_combat.0.class;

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
                    row_gap: Val::Px(14.0),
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
                    Text::new("Stufe 1 – Meilenstein M2: Klassen & Kampf-Fundament"),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));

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
        weapon_spec(weapons[0]).name_de,
        weapon_spec(weapons[1]).name_de,
        weapon_spec(weapons[2]).name_de,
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
                    "Hauptmenü",
                    MenuAction::BackToMainMenu,
                    ButtonTextTag::None,
                );
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, ButtonTextTag::None);
            });
        });
}

fn spawn_playing_hud(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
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
            // Top-left room title
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(16.0),
                    left: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.72)),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|box_node| {
                box_node.spawn((
                    Text::new(room_title),
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(TEXT_GOLD),
                ));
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
                ImageNode::new(registry.weapon_hud_image(player_combat.0.active_weapon())),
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

            // Bottom-left Combat Status Panel (Class + Health + Blue/Green Mana)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(50.0),
                    left: Val::Px(20.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    width: Val::Px(245.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.05, 0.09, 0.82)),
                BorderColor::all(BTN_BORDER),
            ))
            .with_children(|vitals| {
                vitals.spawn((
                    CombatClassText,
                    Text::new(player_combat.0.class.display_name_de()),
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
                    format!(
                        "LP {}/{}",
                        player_combat.0.health, player_combat.0.max_health
                    ),
                );
                spawn_vital_bar(
                    vitals,
                    BLUE_MANA_FILL,
                    BlueManaBarFill,
                    BlueManaValueText,
                    format!(
                        "Blau {}/{}",
                        player_combat.0.blue_mana, player_combat.0.max_blue_mana
                    ),
                );
                spawn_vital_bar(
                    vitals,
                    GREEN_MANA_FILL,
                    GreenManaBarFill,
                    GreenManaValueText,
                    format!(
                        "Grün {}/{}",
                        player_combat.0.green_mana, player_combat.0.max_green_mana
                    ),
                );
            });

            // Bottom-right Weapon Slot Bar
            root.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(50.0),
                right: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|slots_col| {
                for slot_idx in 0..3 {
                    let is_active = player_combat.0.active_slot == slot_idx;
                    let spec = weapon_spec(player_combat.0.class.weapons()[slot_idx]);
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
                    bottom: Val::Px(14.0),
                    left: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.04, 0.07, 0.65)),
            ))
            .with_children(|strip| {
                strip.spawn((
                    Text::new(
                        "WASD Bewegen · LMB Angriff · 1-3/Q/Rad Waffe · E Portal · F2 2.5D/3D · F11 Vollbild · Esc Pause",
                    ),
                    TextFont {
                        font_size: FontSize::Px(13.0),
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
                height: Val::Px(20.0),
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
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
        });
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
                height: Val::Px(44.0),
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

fn on_menu_button_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut next_state: ResMut<NextState<AppState>>,
    mut visual_mode: ResMut<VisualMode>,
    mut player_combat: ResMut<PlayerCombat>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit_writer: MessageWriter<AppExit>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match *action {
        MenuAction::EnterSanctuary | MenuAction::ResumeGame => {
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
                window.mode = match window.mode {
                    WindowMode::Windowed => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    }
                    _ => WindowMode::Windowed,
                };
            }
        }
        MenuAction::BackToMainMenu => {
            next_state.set(AppState::MainMenu);
        }
        MenuAction::QuitGame => {
            exit_writer.write(AppExit::Success);
        }
    }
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

type HitTextQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Text, &'static mut TextColor),
    (With<HitFeedbackText>, Without<InteractionHintText>),
>;

#[allow(clippy::too_many_arguments)]
fn update_hud_prompts_and_viewmodel(
    hint: Res<InteractionHint>,
    feedback: Res<CombatFeedbackState>,
    bob_state: Res<WeaponBobState>,
    player_combat: Res<PlayerCombat>,
    mut hint_query: Query<&mut Text, (With<InteractionHintText>, Without<HitFeedbackText>)>,
    mut hit_text_query: HitTextQuery<'_, '_>,
    mut crosshair_query: Query<(&mut Node, &mut BackgroundColor), With<CrosshairNode>>,
    mut vm2d_query: Query<&mut Node, (With<Viewmodel2d>, Without<CrosshairNode>)>,
) {
    let active_prompt = feedback
        .combat_notice
        .as_deref()
        .or(hint.0.as_deref())
        .unwrap_or("");
    for mut text in &mut hint_query {
        if text.0 != active_prompt {
            text.0 = active_prompt.to_string();
        }
    }

    let hit_active = feedback.hitmarker_timer > 0.0;
    for (mut text, mut color) in &mut hit_text_query {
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

    for (mut node, mut bg) in &mut crosshair_query {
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

    if let Ok(mut node) = vm2d_query.single_mut() {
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
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_hud_combat_vitals(
    player_combat: Res<PlayerCombat>,
    mut class_text: Query<
        &mut Text,
        (
            With<CombatClassText>,
            Without<HealthValueText>,
            Without<BlueManaValueText>,
            Without<GreenManaValueText>,
        ),
    >,
    mut hp_text: Query<
        &mut Text,
        (
            With<HealthValueText>,
            Without<CombatClassText>,
            Without<BlueManaValueText>,
            Without<GreenManaValueText>,
        ),
    >,
    mut blue_text: Query<
        &mut Text,
        (
            With<BlueManaValueText>,
            Without<CombatClassText>,
            Without<HealthValueText>,
            Without<GreenManaValueText>,
        ),
    >,
    mut green_text: Query<
        &mut Text,
        (
            With<GreenManaValueText>,
            Without<CombatClassText>,
            Without<HealthValueText>,
            Without<BlueManaValueText>,
        ),
    >,
    mut hp_fill: Query<
        &mut Node,
        (
            With<HealthBarFill>,
            Without<BlueManaBarFill>,
            Without<GreenManaBarFill>,
        ),
    >,
    mut blue_fill: Query<
        &mut Node,
        (
            With<BlueManaBarFill>,
            Without<HealthBarFill>,
            Without<GreenManaBarFill>,
        ),
    >,
    mut green_fill: Query<
        &mut Node,
        (
            With<GreenManaBarFill>,
            Without<HealthBarFill>,
            Without<BlueManaBarFill>,
        ),
    >,
) {
    if !player_combat.is_changed() {
        return;
    }
    let state = &player_combat.0;
    for mut text in &mut class_text {
        text.0 = state.class.display_name_de().to_string();
    }
    for mut text in &mut hp_text {
        text.0 = format!("LP {}/{}", state.health, state.max_health);
    }
    for mut text in &mut blue_text {
        text.0 = format!("Blau {}/{}", state.blue_mana, state.max_blue_mana);
    }
    for mut text in &mut green_text {
        text.0 = format!("Grün {}/{}", state.green_mana, state.max_green_mana);
    }

    let hp_pct = ((state.health as f32 / state.max_health.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let blue_pct =
        ((state.blue_mana as f32 / state.max_blue_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let green_pct =
        ((state.green_mana as f32 / state.max_green_mana.max(1) as f32) * 100.0).clamp(0.0, 100.0);

    for mut node in &mut hp_fill {
        node.width = Val::Percent(hp_pct);
    }
    for mut node in &mut blue_fill {
        node.width = Val::Percent(blue_pct);
    }
    for mut node in &mut green_fill {
        node.width = Val::Percent(green_pct);
    }
}

fn update_hud_weapon_slots(
    player_combat: Res<PlayerCombat>,
    mut box_query: Query<(&WeaponSlotBox, &mut BackgroundColor, &mut BorderColor)>,
    mut text_query: Query<(&WeaponSlotText, &mut Text, &mut TextColor)>,
) {
    if !player_combat.is_changed() {
        return;
    }
    let state = &player_combat.0;
    let weapons = state.class.weapons();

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

    for (slot_text, mut text, mut color) in &mut text_query {
        if let Some(&weapon_id) = weapons.get(slot_text.0) {
            let spec = weapon_spec(weapon_id);
            text.0 = format_weapon_slot_label(slot_text.0, &spec);
            let active = state.active_slot == slot_text.0;
            color.0 = if active {
                TEXT_GOLD
            } else if state.has_mana_for(&spec) {
                TEXT_PARCHMENT
            } else {
                Color::srgb(0.72, 0.36, 0.36)
            };
        }
    }
}
