//! Loading levels: TrenchBroom `.map` files, grouped per mini-game into level sets.
//!
//! A level set (`levels/<mini_game_key>/set.ron`) lists the maps in play order. Each `.map` is
//! loaded through Bevy's asset server by bevy_trenchbroom, which builds a scene from it; we spawn
//! that scene under a [`LevelRoot`] entity, so despawning the root removes the whole level.
use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::{
    asset::{AssetLoader, LoadContext, UntypedAssetId, io::Reader},
    prelude::*,
};
use bevy_trenchbroom::{physics::SceneCollidersReady, prelude::*};
use serde::Deserialize;

use crate::{
    machines::MachineModels, minigames::MiniGameKind, progress::StarGoals, state::AppState,
};

pub mod entities;
#[cfg(test)]
mod validate;

pub use entities::{
    BallStart, Coin, Cover, FallZone, Goal, Hole, Pickup, PickupKind, River, WaterWheel, Windmill,
    Worldspawn,
};

/// How many TrenchBroom map units make one metre (one Bevy unit).
pub const MAP_UNITS_PER_METRE: f32 = 64.0;

/// The levels of one mini-game, in play order, read from `levels/<mini_game_key>/set.ron`.
#[derive(Asset, TypePath, Deserialize, Debug, Clone)]
pub struct LevelSet {
    pub levels: Vec<LevelEntry>,
}

/// One level in a [`LevelSet`]: its map, and the rules of playing it.
///
/// The map (made in TrenchBroom) holds only the geometry and entities; the tuning lives here,
/// so the menus can show a level's goals without loading its map. Every field is required:
/// a missing star goal is a load error, never a goal of 0 (which would give the star away).
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct LevelEntry {
    /// The map file, relative to the set file's folder.
    pub file: String,
    /// The level's name, shown in the menus and when it starts.
    pub title: String,
    /// How this level is played; which variant depends on the mini-game.
    pub rules: LevelRules,
}

/// A level's tuning. Each mini-game needs different numbers, and an enum makes the compiler
/// check that code asking for a time limit really has a level with one. In `set.ron` it's
/// written like the Rust value: `rules: Putt(par: 3)`.
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub enum LevelRules {
    /// "Original": tilt to the goal in time.
    Tilt(TiltRules),
    /// Putt: sink the ball in about `par` strokes.
    Putt { par: u32 },
}

/// The rules of an "original" level.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct TiltRules {
    /// Seconds allowed to reach the goal.
    pub time_limit: f32,
    /// Coins needed before the goal opens.
    pub coins_required: u32,
    /// What earns each of the level's three stars.
    pub stars: StarGoals,
}

impl LevelEntry {
    /// The rules, if this is an "original" level.
    pub fn tilt(&self) -> Option<&TiltRules> {
        match &self.rules {
            LevelRules::Tilt(rules) => Some(rules),
            LevelRules::Putt { .. } => None,
        }
    }

    /// The par, if this is a putt hole.
    pub fn par(&self) -> Option<u32> {
        match self.rules {
            LevelRules::Putt { par } => Some(par),
            LevelRules::Tilt(_) => None,
        }
    }
}

#[cfg(test)]
impl LevelEntry {
    /// An entry for tests: named after its file, 60 seconds, no coins needed, and star goals
    /// of 0 coins, 10 s left and 50 s left.
    pub fn test(file: &str) -> Self {
        Self {
            file: file.to_string(),
            title: display_name(file),
            rules: LevelRules::Tilt(TiltRules {
                time_limit: 60.0,
                coins_required: 0,
                stars: StarGoals {
                    coins: 0,
                    time: 10.0,
                    time_hard: 50.0,
                },
            }),
        }
    }
}

/// The asset path of a mini-game's level set.
pub fn set_path(kind: MiniGameKind) -> String {
    format!("levels/{}/set.ron", kind.key())
}

/// The asset path of a level's scene. `#Scene` picks the scene out of everything bevy_trenchbroom
/// loads from the `.map` file (Bevy calls these labelled sub-assets).
pub fn scene_path(kind: MiniGameKind, file: &str) -> String {
    format!("levels/{}/{file}#Scene", kind.key())
}

/// The lowest of some heights, if there are any.
pub fn lowest_point(heights: impl Iterator<Item = f32>) -> Option<f32> {
    heights.reduce(f32::min)
}

/// The level being played.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentLevel {
    pub mini_game: MiniGameKind,
    /// Index into the mini-game's [`LevelSet`].
    pub index: usize,
}

/// Marks the root entity of the spawned level; everything in the level is its descendant.
#[derive(Component, Debug)]
pub struct LevelRoot;

/// The lowest point of the level's solid geometry, in metres. Known once its colliders are
/// built. Used to notice a ball that fell off even if the level has no `fall_zone`.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct LevelBounds {
    pub min_y: f32,
}

/// Every mini-game's level set, as handles while loading.
#[derive(Resource, Default)]
pub struct LevelSets(pub HashMap<MiniGameKind, Handle<LevelSet>>);

/// Spawns the level `current` points at. Returns the [`LevelRoot`] entity.
pub fn spawn_level(
    commands: &mut Commands,
    asset_server: &AssetServer,
    sets: &LevelSets,
    set_assets: &Assets<LevelSet>,
    current: CurrentLevel,
) -> Option<Entity> {
    let set = set_assets.get(sets.0.get(&current.mini_game)?)?;
    let file = &set.levels.get(current.index)?.file;
    let root = commands
        .spawn((
            Name::new(format!("Level {file}")),
            LevelRoot,
            WorldAssetRoot(asset_server.load(scene_path(current.mini_game, file))),
        ))
        .id();
    Some(root)
}

/// Removes the spawned level (and everything in it).
pub fn despawn_level(commands: &mut Commands, roots: &Query<Entity, With<LevelRoot>>) {
    for root in roots {
        commands.entity(root).despawn();
    }
    commands.remove_resource::<LevelBounds>();
}

/// Reads `set.ron` files into [`LevelSet`]s.
#[derive(Default, TypePath)]
struct LevelSetLoader;

impl AssetLoader for LevelSetLoader {
    type Asset = LevelSet;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<LevelSet, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(ron::de::from_bytes(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        // A two-part extension, so we don't claim every `.ron` file in the game.
        &["set.ron"]
    }
}

/// Mesh and material shared by every coin.
#[derive(Resource)]
struct CoinAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// Loading and spawning levels. Needs the asset server and rendering, so the headless
/// [`crate::GamePlugin`] doesn't include it; [`crate::run`] does.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        let config = TrenchBroomConfig::new("bevy-ball")
            .scale(MAP_UNITS_PER_METRE)
            // Faces textured `trigger` (fall zones) are invisible in the game; TrenchBroom's
            // placeholder for untextured faces is skipped too.
            .auto_remove_textures(["__TB_empty".to_string(), "trigger".to_string()]);

        let plugins = TrenchBroomPlugins(config).build();
        // bevy_trenchbroom would rewrite the editor config on every start; we only do that when
        // asked (`--write-trenchbroom-config`, see `crate::run`). The plugin doesn't exist on
        // the web, so only disable it elsewhere.
        #[cfg(not(target_family = "wasm"))]
        let plugins =
            plugins.disable::<bevy_trenchbroom::config::WriteTrenchBroomConfigOnStartPlugin>();
        app.add_plugins(plugins);

        // `override_class` replaces bevy_trenchbroom's empty `worldspawn` with ours.
        app.override_class::<Worldspawn>()
            .register_type::<BallStart>()
            .register_type::<Goal>()
            .register_type::<Hole>()
            .register_type::<Coin>()
            .register_type::<Pickup>()
            .register_type::<FallZone>()
            .register_type::<Cover>()
            .register_type::<River>()
            .register_type::<WaterWheel>()
            .register_type::<Windmill>();

        app.add_plugins(crate::abilities::pickup::pickup_assets_plugin);
        app.init_asset::<LevelSet>()
            .init_asset_loader::<LevelSetLoader>()
            .init_resource::<LevelSets>()
            .add_systems(Startup, (load_level_sets, create_coin_assets))
            .add_systems(
                Update,
                start_when_level_sets_load.run_if(in_state(AppState::Loading)),
            )
            .add_systems(OnEnter(AppState::Playing), spawn_current_level)
            .add_observer(dress_coin)
            .add_observer(measure_level);
    }
}

/// A level file's name for buttons: `03_ramp_up.map` → "Ramp Up". (Each level's real title
/// is inside its map, and loading every map just to label the menu would be wasteful;
/// the shipped file names match their titles.)
pub fn display_name(file: &str) -> String {
    let stem = file.strip_suffix(".map").unwrap_or(file);
    // Drop a leading "03_" ordering prefix.
    let stem = match stem.split_once('_') {
        Some((number, rest)) if number.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => stem,
    };
    stem.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn load_level_sets(asset_server: Res<AssetServer>, mut sets: ResMut<LevelSets>) {
    for kind in MiniGameKind::ALL {
        sets.0.insert(kind, asset_server.load(set_path(kind)));
    }
}

/// Which level `BEVY_BALL_DEV_LEVEL` means: `"3"` is level 3 of "original", `"putt/1"` the
/// first putt hole.
#[cfg(not(target_family = "wasm"))]
fn dev_level(value: &str) -> Option<CurrentLevel> {
    let (kind, number) = match value.split_once('/') {
        Some((key, number)) => (MiniGameKind::from_key(key)?, number),
        None => (MiniGameKind::Original, value),
    };
    Some(CurrentLevel {
        mini_game: kind,
        index: number.parse::<usize>().ok()?.saturating_sub(1),
    })
}

/// Asset loading is asynchronous: `load` returns a handle at once and the file arrives later.
/// So while [`AppState::Loading`], check each frame whether the level sets have arrived.
/// Once every level set and machine model has loaded, open the menu. If one fails, say so on screen instead of
/// waiting forever on a blank window.
#[allow(clippy::too_many_arguments)]
fn start_when_level_sets_load(
    asset_server: Res<AssetServer>,
    sets: Res<LevelSets>,
    models: Res<MachineModels>,
    mut commands: Commands,
    save: Res<crate::save::Save>,
    mut next_state: ResMut<NextState<AppState>>,
    mut next_screen: ResMut<NextState<crate::state::MenuScreen>>,
    mut reported: Local<bool>,
) {
    // Handles of different asset types can't share a list, but their ids can.
    let files: Vec<(String, UntypedAssetId)> = sets
        .0
        .iter()
        .map(|(kind, handle)| (set_path(*kind), handle.id().untyped()))
        .chain(
            models
                .all()
                .map(|(file, handle)| (file.to_string(), handle.id().untyped())),
        )
        .collect();
    let failed: Vec<&str> = files
        .iter()
        .filter(|(_, id)| asset_server.load_state(*id).is_failed())
        .map(|(file, _)| file.as_str())
        .collect();
    if !failed.is_empty() {
        if !*reported {
            *reported = true;
            commands.spawn((
                Name::new("Loading error"),
                DespawnOnExit(AppState::Loading),
                Node {
                    width: percent(100),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![crate::ui::label(loading_error(&failed), 28.0,)],
            ));
        }
        return;
    }
    if !files
        .iter()
        .all(|(_, id)| asset_server.is_loaded_with_dependencies(*id))
    {
        return;
    }
    // For development, `BEVY_BALL_DEV_LEVEL` skips the menu and plays a level (see
    // `dev_level`).
    #[cfg(not(target_family = "wasm"))]
    if let Some(level) = std::env::var("BEVY_BALL_DEV_LEVEL")
        .ok()
        .and_then(|value| dev_level(&value))
    {
        commands.trigger(crate::menu::PlayLevel(level));
        return;
    }
    crate::menu::open_menu(
        &save.0,
        &mut next_state,
        &mut next_screen,
        crate::state::MenuScreen::Home,
    );
}

/// What the loading screen says when files won't load.
fn loading_error(files: &[&str]) -> String {
    let again = if cfg!(target_family = "wasm") {
        "Reload the page"
    } else {
        "Restart the game"
    };
    format!(
        "Couldn't load {}.\n{again} to try again. The log says why.",
        files.join(", ")
    )
}

fn spawn_current_level(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sets: Res<LevelSets>,
    set_assets: Res<Assets<LevelSet>>,
    current: Res<CurrentLevel>,
) {
    if spawn_level(&mut commands, &asset_server, &sets, &set_assets, *current).is_none() {
        error!("No level {current:?} to spawn");
    }
}

fn create_coin_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(CoinAssets {
        mesh: meshes.add(Cylinder::new(0.2, 0.05)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.8, 0.1),
            metallic: 0.8,
            perceptual_roughness: 0.3,
            ..default()
        }),
    });
}

/// Gives each coin its look and a pickup sensor when it appears in the world.
///
/// This is an *observer*: instead of a system checking every frame for new coins, Bevy runs it
/// right when a [`Coin`] component is added to an entity.
fn dress_coin(add: On<Add<Coin>>, assets: Option<Res<CoinAssets>>, mut commands: Commands) {
    let Some(assets) = assets else { return };
    commands.entity(add.entity).insert((
        Collider::sphere(0.25),
        Sensor,
        children![(
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.material.clone()),
            // Stand the coin up on its edge.
            Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        )],
    ));
}

/// Once the level's colliders exist, record its lowest solid point.
fn measure_level(
    ready: On<SceneCollidersReady>,
    level_roots: Query<(), With<LevelRoot>>,
    colliders: Query<(&Collider, &GlobalTransform), Without<Sensor>>,
    mut commands: Commands,
) {
    // Other scenes (a menu backdrop, say) may have colliders too; only levels set the bounds.
    if !level_roots.contains(ready.scene_root_entity) {
        return;
    }
    let lowest = lowest_point(ready.collider_entities.iter().filter_map(|&entity| {
        let (collider, transform) = colliders.get(entity).ok()?;
        let (_, rotation, translation) = transform.to_scale_rotation_translation();
        Some(collider.aabb(translation, rotation, 0.0).min.y)
    }));
    if let Some(min_y) = lowest {
        commands.insert_resource(LevelBounds { min_y });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machines::{MachineModels, tests::update_until};

    const BRIDGE: &str = r#"(levels: [
        (file: "02_narrow_bridge.map", title: "Narrow Bridge", rules: Tilt((time_limit: 45.0,
         coins_required: 2, stars: (coins: 3, time: 28.0, time_hard: 36.0)))),
    ])"#;

    #[test]
    fn set_entries_need_every_star_goal() {
        let set: LevelSet = ron::from_str(BRIDGE).unwrap();
        assert_eq!(
            set.levels,
            vec![LevelEntry {
                file: "02_narrow_bridge.map".into(),
                title: "Narrow Bridge".into(),
                rules: LevelRules::Tilt(TiltRules {
                    time_limit: 45.0,
                    coins_required: 2,
                    stars: StarGoals {
                        coins: 3,
                        time: 28.0,
                        time_hard: 36.0,
                    },
                }),
            }]
        );
        // A missing goal must not quietly read as 0 (which would hand out the star).
        let missing = BRIDGE.replace(", time_hard: 36.0", "");
        assert!(ron::from_str::<LevelSet>(&missing).is_err());
    }

    #[test]
    fn each_mini_game_has_its_own_rules() {
        let set: LevelSet = ron::from_str(
            r#"(levels: [
                (file: "a.map", title: "A", rules: Tilt((time_limit: 60.0, coins_required: 2,
                    stars: (coins: 3, time: 48.0, time_hard: 53.0)))),
                (file: "b.map", title: "B", rules: Putt(par: 3)),
            ])"#,
        )
        .unwrap();
        assert_eq!(set.levels[0].tilt().unwrap().coins_required, 2);
        assert_eq!((set.levels[0].par(), set.levels[1].par()), (None, Some(3)));
        assert!(set.levels[1].tilt().is_none());
    }

    #[test]
    fn display_name_prettifies_level_files() {
        assert_eq!(display_name("03_ramp_up.map"), "Ramp Up");
        assert_eq!(display_name("01_first_roll.map"), "First Roll");
        assert_eq!(display_name("corner.map"), "Corner");
    }
    use crate::minigames::MiniGameKind;

    /// Measures a scene whose root is (or isn't) a level, with one 1 m box at y = 0.
    fn measure(is_level: bool) -> Option<LevelBounds> {
        let mut world = World::new();
        world.add_observer(measure_level);
        let root = world.spawn_empty().id();
        if is_level {
            world.entity_mut(root).insert(LevelRoot);
        }
        let floor = world
            .spawn((Collider::cuboid(1.0, 1.0, 1.0), GlobalTransform::default()))
            .id();
        world.trigger(SceneCollidersReady {
            scene_root_entity: root,
            collider_entities: vec![floor],
        });
        world.flush();
        world.get_resource::<LevelBounds>().copied()
    }

    #[test]
    fn measure_level_ignores_non_level_scenes() {
        assert_eq!(measure(true), Some(LevelBounds { min_y: -0.5 }));
        assert_eq!(measure(false), None, "a non-level scene set LevelBounds");
    }

    /// The start of the game: loading the shipped level sets, and `model` as the wheel's.
    fn loading(model: Option<&'static str>) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            AssetPlugin::default(),
            bevy::image::ImagePlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::gltf::GltfPlugin::default(),
            crate::GamePlugin,
        ))
        .init_asset::<LevelSet>()
        .init_asset_loader::<LevelSetLoader>()
        .init_resource::<LevelSets>()
        .add_systems(Startup, load_level_sets)
        .add_systems(
            Update,
            start_when_level_sets_load.run_if(in_state(AppState::Loading)),
        );
        app.finish();
        let assets = app.world().resource::<AssetServer>();
        let mut models = MachineModels::load(assets);
        models.water_wheel = model.map_or_else(Handle::default, |file| assets.load(file));
        app.insert_resource(models);
        app
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    #[test]
    fn the_menu_waits_for_machine_models() {
        let mut app = loading(None);
        update_until(&mut app, |app| {
            let assets = app.world().resource::<AssetServer>();
            let sets = &app.world().resource::<LevelSets>().0;
            !sets.is_empty()
                && sets
                    .values()
                    .all(|set| assets.is_loaded_with_dependencies(set))
        });
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(state(&app), AppState::Loading);
        let models = MachineModels::load(app.world().resource::<AssetServer>());
        app.insert_resource(models);
        update_until(&mut app, |app| state(app) == AppState::Menu);
    }

    #[test]
    fn a_missing_model_is_reported() {
        let mut app = loading(Some("models/missing.glb"));
        for _ in 0..500 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
            let mut texts = app.world_mut().query::<&Text>();
            if texts
                .iter(app.world())
                .any(|text| text.0.contains("water_wheel.glb"))
            {
                return;
            }
        }
        panic!("no message about the model");
    }

    #[test]
    fn dev_level_names() {
        let level = |mini_game, index| Some(CurrentLevel { mini_game, index });
        assert_eq!(dev_level("3"), level(MiniGameKind::Original, 2));
        assert_eq!(dev_level("putt/1"), level(MiniGameKind::Putt, 0));
        assert_eq!(dev_level("chess/1"), None);
    }

    #[test]
    fn asset_paths() {
        assert_eq!(set_path(MiniGameKind::Original), "levels/original/set.ron");
        assert_eq!(
            scene_path(MiniGameKind::Original, "01_first_roll.map"),
            "levels/original/01_first_roll.map#Scene"
        );
    }

    #[test]
    fn lowest_point_ignores_nothing_but_empty() {
        assert_eq!(lowest_point(std::iter::empty()), None);
        assert_eq!(lowest_point([-1.0, -3.5, 2.0].into_iter()), Some(-3.5));
    }
}
