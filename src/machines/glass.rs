//! See-through solid blocks: a tunnel's lid keeps the ball in without hiding it.
use bevy::prelude::*;

use super::see_through;
use crate::level::Glass;

/// How see-through glass is: 0 is invisible, 1 is solid.
const GLASS_ALPHA: f32 = 0.15;

/// A mesh that already has its glass material.
#[derive(Component)]
struct Glazed;

pub fn build(app: &mut App) {
    app.add_systems(Update, dress_glass);
}

/// Swaps each glass block's material for a see-through copy.
#[allow(clippy::type_complexity)]
fn dress_glass(
    mut commands: Commands,
    glass: Query<&Children, With<Glass>>,
    meshes: Query<&MeshMaterial3d<StandardMaterial>, Without<Glazed>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for child in glass.iter().flatten() {
        let Some(original) = meshes.get(*child).ok().and_then(|m| materials.get(&m.0)) else {
            continue;
        };
        let glass = see_through(original, GLASS_ALPHA);
        let glass = MeshMaterial3d(materials.add(glass));
        commands.entity(*child).insert((glass, Glazed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_glass_is_see_through() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>();
        build(&mut app);
        let shared = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let world = app.world_mut();
        let block = world.spawn_empty().id();
        let pane = world
            .spawn((MeshMaterial3d(shared.clone()), ChildOf(block)))
            .id();
        world.entity_mut(block).insert(Glass);
        let wall = world.spawn(MeshMaterial3d(shared)).id();
        app.update();
        app.update();
        let look = |entity| {
            let material = app.world().get::<MeshMaterial3d<StandardMaterial>>(entity);
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let material = materials.get(&material.unwrap().0).unwrap();
            (material.alpha_mode, material.base_color.alpha())
        };
        assert_eq!(look(pane), (AlphaMode::Blend, GLASS_ALPHA));
        assert_eq!(look(wall), (AlphaMode::Opaque, 1.0));
    }
}
