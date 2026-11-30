//! German gothic HUD, main menu, pause overlay, and 2D weapon viewmodel presentation.

use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button as UiButton};

use crate::game::state::{ActiveRoom, AppState, InteractionHint, VisualMode, WeaponBobState};
use crate::game::visuals::{Viewmodel2d, VisualRegistry};

const BG_DARK: Color = Color::srgba(0.05, 0.04, 0.07, 0.88);
const PANEL_BG: Color = Color::srgba(0.10, 0.08, 0.13, 0.94);
const BTN_NORMAL: Color = Color::srgb(0.18, 0.14, 0.22);
const BTN_HOVER: Color = Color::srgb(0.30, 0.22, 0.34);
const BTN_PRESSED: Color = Color::srgb(0.42, 0.30, 0.20);
const BTN_BORDER: Color = Color::srgb(0.68, 0.52, 0.26);
const TEXT_GOLD: Color = Color::srgb(0.92, 0.80, 0.52);
const TEXT_PARCHMENT: Color = Color::srgb(0.90, 0.87, 0.80);
const TEXT_MUTED: Color = Color::srgb(0.68, 0.65, 0.72);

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
                    sync_mode_labels,
                    update_playing_hud.run_if(in_state(AppState::Playing)),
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
struct InteractionHintText;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    EnterSanctuary,
    ResumeGame,
    ToggleVisualMode,
    BackToMainMenu,
    QuitGame,
}

fn despawn_tagged<T: Component>(mut commands: Commands, query: Query<Entity, With<T>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

fn spawn_main_menu(mut commands: Commands, visual_mode: Res<VisualMode>) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());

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
                    padding: UiRect::all(Val::Px(34.0)),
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
                    Text::new("Stufe 1 – Meilenstein M1: Sanktuarium & Dual-Visual-Modus"),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
                spawn_menu_button(
                    panel,
                    "Sanktuarium betreten",
                    MenuAction::EnterSanctuary,
                    false,
                );
                spawn_menu_button(panel, &mode_label, MenuAction::ToggleVisualMode, true);
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, false);
            });
        });
}

fn spawn_pause_menu(mut commands: Commands, visual_mode: Res<VisualMode>) {
    let mode_label = format!("Grafikmodus: {}", visual_mode.display_name_de());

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
                spawn_menu_button(panel, "Weiterspielen", MenuAction::ResumeGame, false);
                spawn_menu_button(panel, &mode_label, MenuAction::ToggleVisualMode, true);
                spawn_menu_button(panel, "Hauptmenü", MenuAction::BackToMainMenu, false);
                spawn_menu_button(panel, "Beenden", MenuAction::QuitGame, false);
            });
        });
}

fn spawn_playing_hud(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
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

            // Center crosshair
            root.spawn((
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

            // 2D pixel weapon viewmodel (visible only in RetroSprites mode)
            root.spawn((
                Viewmodel2d,
                ImageNode::new(registry.weapon_hud_image()),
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

            // Bottom-center interaction prompt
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
                    bottom: Val::Px(16.0),
                    left: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.04, 0.07, 0.65)),
            ))
            .with_children(|strip| {
                strip.spawn((
                    Text::new(
                        "WASD Bewegen · Maus Umsehen · Leertaste Springen · E Interagieren · F2 2.5D/3D · Esc Pause",
                    ),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(TEXT_MUTED),
                ));
            });
        });
}

fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    is_mode_button: bool,
) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            action,
            Node {
                width: Val::Px(290.0),
                height: Val::Px(46.0),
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
                    font_size: FontSize::Px(19.0),
                    ..default()
                },
                TextColor(TEXT_PARCHMENT),
            ));
            if is_mode_button {
                text_entity.insert(ModeButtonText);
            }
        });
}

fn on_menu_button_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut next_state: ResMut<NextState<AppState>>,
    mut visual_mode: ResMut<VisualMode>,
    mut exit_writer: MessageWriter<AppExit>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match action {
        MenuAction::EnterSanctuary | MenuAction::ResumeGame => {
            next_state.set(AppState::Playing);
        }
        MenuAction::ToggleVisualMode => {
            visual_mode.toggle();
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
    (With<UiButton>, With<MenuAction>),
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

fn update_playing_hud(
    hint: Res<InteractionHint>,
    bob_state: Res<WeaponBobState>,
    mut hint_query: Query<&mut Text, With<InteractionHintText>>,
    mut vm2d_query: Query<&mut Node, With<Viewmodel2d>>,
) {
    if hint.is_changed() {
        for mut text in &mut hint_query {
            text.0 = hint.0.clone().unwrap_or_default();
        }
    }

    if let Ok(mut node) = vm2d_query.single_mut() {
        let offset_x = (bob_state.phase * 0.5).cos() * 10.0 * bob_state.intensity;
        let offset_y = bob_state.phase.sin().abs() * 12.0 * bob_state.intensity;
        node.bottom = Val::Px(-8.0 - offset_y);
        node.right = Val::Percent(22.0);
        node.margin.right = Val::Px(offset_x);
    }
}
