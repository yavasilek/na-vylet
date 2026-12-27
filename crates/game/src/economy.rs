//! Keep text and touch targets at native DPI while reducing only the 3D workload.
use super::Game;
use bevy::{
    camera::{RenderTarget, Viewport},
    prelude::*,
    render::render_resource::TextureFormat,
};

type Pane = Option<(UVec2, UVec2)>;

pub(super) struct Scaled {
    size: UVec2,
    pane: Pane,
    ui: Entity,
    backdrop: Entity,
}

fn viewport(pane: Pane) -> Option<Viewport> {
    pane.map(|(physical_position, physical_size)| Viewport {
        physical_position,
        physical_size,
        ..default()
    })
}

pub(super) fn target(
    mut cmd: Commands,
    g: Res<Game>,
    window: Single<&Window>,
    camera: Single<(&mut Camera, &mut RenderTarget), With<Camera3d>>,
    mut images: ResMut<Assets<Image>>,
    mut pass: Local<Option<Scaled>>,
) {
    let (mut view, mut target) = camera.into_inner();
    let pane = g.area.split;
    let size = pane.map_or_else(|| window.physical_size(), |(_, size)| size);
    let eco = g.store.slot().eco && size.min_element() > 0;
    if let Some(active) = pass.as_ref() {
        if eco && active.pane == pane && active.size == size {
            return;
        }
        cmd.entity(active.ui).despawn();
        cmd.entity(active.backdrop).despawn();
        *pass = None;
        *target = RenderTarget::default();
        view.order = 0;
    }
    if !eco {
        if view
            .viewport
            .as_ref()
            .map(|v| (v.physical_position, v.physical_size))
            != pane
        {
            view.viewport = viewport(pane);
        }
        return;
    }

    let reduced = (size.as_vec2() * 0.75).round().as_uvec2().max(UVec2::ONE);
    let image = images.add(Image::new_target_texture(
        reduced.x,
        reduced.y,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    ));
    view.order = -1;
    view.viewport = None;
    *target = RenderTarget::Image(image.clone().into());
    let ui = cmd
        .spawn((
            Camera2d,
            Camera {
                viewport: viewport(pane),
                ..default()
            },
            IsDefaultUiCamera,
            Msaa::Off,
        ))
        .id();
    let backdrop = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.),
                height: percent(100.),
                ..default()
            },
            GlobalZIndex(-1),
            ImageNode::new(image),
        ))
        .id();
    *pass = Some(Scaled {
        size,
        pane,
        ui,
        backdrop,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use updater::Updater;

    #[test]
    fn scaled_target_is_reused_and_removed_without_losing_the_fold_viewport() {
        let temp = tempfile::tempdir().unwrap();
        let mut game = Game::new(
            Store::load(temp.path().to_owned(), 2),
            Updater::desktop(),
            None,
            None,
        );
        game.store.edit().eco = true;
        let mut app = App::new();
        app.insert_resource(game)
            .init_resource::<Assets<Image>>()
            .add_systems(Update, target);
        app.world_mut().spawn(Window {
            resolution: (800, 1000).into(),
            ..default()
        });
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), RenderTarget::default()))
            .id();
        let image = |w: &World| {
            let RenderTarget::Image(target) = w.get::<RenderTarget>(camera).unwrap() else {
                panic!("missing economy target")
            };
            let images = w.resource::<Assets<Image>>();
            (
                target.handle.id(),
                images.get(&target.handle).unwrap().size(),
            )
        };
        app.update();
        let first = image(app.world());
        assert_eq!(first.1, UVec2::new(600, 750));
        for _ in 0..20 {
            app.update();
            assert_eq!(image(app.world()), first);
        }
        let pane = (UVec2::new(410, 0), UVec2::new(390, 1000));
        app.world_mut().resource_mut::<Game>().area.split = Some(pane);
        app.update();
        assert_eq!(image(app.world()).1, UVec2::new(293, 750));
        let w = app.world_mut();
        let mut ui = w.query_filtered::<&Camera, With<IsDefaultUiCamera>>();
        assert_eq!(
            ui.single(w)
                .unwrap()
                .viewport
                .as_ref()
                .unwrap()
                .physical_position,
            pane.0
        );
        w.resource_mut::<Game>().store.edit().eco = false;
        app.update();
        assert_eq!(ui.iter(app.world()).count(), 0);
        assert!(matches!(
            app.world().get::<RenderTarget>(camera),
            Some(RenderTarget::Window(_))
        ));
        assert_eq!(
            app.world()
                .get::<Camera>(camera)
                .unwrap()
                .viewport
                .as_ref()
                .unwrap()
                .physical_size,
            pane.1
        );
    }
}
