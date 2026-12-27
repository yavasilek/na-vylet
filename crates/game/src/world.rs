use super::{Game, Screen, color, progress::Look, stadium};
use bevy::{prelude::*, render::view::Tonemapping};
use motion::Motion;
use rules::{ArenaId, Part, PartKind, RoundOutcome};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
};

mod motion;

const INK: u32 = 0x231640;
const SHADOW: u32 = 0x100c38;
const YELLOW: u32 = 0xffde04;
const MINT: u32 = 0x21edff;
const WHITE: u32 = 0xffffff;
const BLUE: u32 = 0x285de9;
const HOT: u32 = 0xee2483;
const HEROES: [u32; 11] = [
    0x0be0ff, 0xff426d, 0x9841f5, 0x2befaf, 0xff722d, 0x329aff, 0xe023ca, 0x36c868, 0xa1ef49,
    0x9582ff, 0xf53851,
];
const ID: Quat = Quat::IDENTITY;

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Shape {
    Box,
    Orb,
    Drum,
    Track,
    Arena,
    Rim,
    Number(u8),
    Marker,
}
use Shape::*;
struct Item {
    mesh: Shape,
    tint: u32,
    tr: Transform,
}
#[derive(Resource)]
pub struct Field {
    mesh: HashMap<Shape, Handle<Mesh>>,
    mat: HashMap<u32, Handle<StandardMaterial>>,
    pool: Vec<(Entity, Shape, u32)>,
    visible: usize,
    items: Vec<Item>,
    parts: Vec<Part>,
    motion: Vec<Motion>,
    track: Option<(u8, bool)>,
    eco: bool,
    lava: Handle<stadium::Lava>,
    plane: Entity,
    view: Transform,
    scene: u64,
}
struct Brush<'a> {
    items: &'a mut Vec<Item>,
    base: Vec3,
    q: Quat,
}
impl Brush<'_> {
    fn at(&mut self, base: Vec3, q: Quat) {
        self.base = base;
        self.q = q;
    }
    fn shape(&mut self, mesh: Shape, pos: Vec3, q: Quat, scale: Vec3, tint: u32) {
        let tr = Transform {
            translation: self.base + self.q * pos,
            rotation: self.q * q,
            scale,
        };
        self.items.push(Item { mesh, tint, tr });
    }
    fn cube(&mut self, p: Vec3, size: Vec3, c: u32) {
        self.shape(Box, p, ID, size, c);
    }
    fn ball(&mut self, p: Vec3, size: Vec3, c: u32) {
        self.shape(Orb, p, ID, size, c);
    }
    fn limb(&mut self, a: Vec3, b: Vec3, width: f32, c: u32) {
        let length = (a - b).length();
        if length > 0.0001 {
            let q = Quat::from_rotation_arc(Vec3::Y, (b - a) / length);
            self.shape(
                Orb,
                (a + b) * 0.5,
                q,
                Vec3::new(width, length + width * 0.62, width),
                c,
            );
        }
    }
    fn suit(&mut self, pose: Pose, look: &Look) {
        let v = Vec3::new;
        let Pose {
            number,
            accent,
            motion,
            win,
            menu,
            mark,
        } = pose;
        let Motion {
            phase,
            jump,
            landing,
            bank,
            drive,
            ..
        } = motion;
        let pace = motion.pace * (1. - 0.72 * jump) * (1. - 0.48 * landing);
        let hero = number == 17;
        let kit = if hero && look.suit {
            0x203dd6
        } else if hero {
            0x35175d
        } else {
            0x27204d
        };
        let head = if hero && look.visor {
            0xff970f
        } else {
            0x100e2c
        };
        let pulse = phase.sin();
        let bounce = pace * 0.045 * pulse.abs();
        let hip = v(
            0.031 * bank,
            0.65 + bounce - jump * 0.085 - landing * 0.112,
            0.037 * landing,
        );
        let top = hip
            + v(
                0.087 * bank,
                0.44 - 0.025 * landing,
                -0.08 * pace - 0.063 * drive - 0.058 * landing,
            );
        self.ball(hip, v(0.42, 0.3, 0.32), kit);
        self.limb(hip + Vec3::Y * 0.02, top, 0.38, kit);
        self.ball(top - v(0., 0.035, 0.), v(0.545, 0.34, 0.375), kit);
        self.ball(hip + v(0., 0.085, -0.01), v(0.441, 0.115, 0.355), accent);
        self.ball(top + Vec3::Y * 0.054, v(0.426, 0.134, 0.356), accent);
        for side in [-1., 1.] {
            let swing = pulse * side * pace;
            let lift = (phase.cos() * side).max(0.) * pace;
            let shoulder = top + v(side * 0.231, -0.004 - side * 0.036 * bank, 0.);
            let elbow = shoulder
                + v(
                    side * (0.105 + 0.076 * jump + 0.044 * landing),
                    -0.235 + 0.12 * pace + 0.36 * win + 0.076 * jump,
                    0.265 * swing + 0.116 * landing,
                );
            let wrist = elbow
                + v(
                    side * (0.08 * win - 0.065),
                    -0.224 + 0.28 * pace + 0.47 * win - 0.092 * swing,
                    -0.05 - 0.21 * pace + 0.065 * swing,
                );
            self.limb(shoulder, elbow, 0.16, accent);
            self.ball(shoulder, Vec3::splat(0.176), accent);
            self.limb(elbow, wrist, 0.147, kit);
            self.ball(elbow.lerp(wrist, 0.67), Vec3::splat(0.151), accent);
            self.ball(wrist, v(0.158, 0.184, 0.17), INK);
            let thigh = hip + v(0.12 * side, 0., 0.);
            let knee = thigh
                + v(
                    side * 0.039,
                    -0.31 + 0.113 * pace + 0.133 * jump - 0.086 * swing + 0.062 * landing,
                    -0.092 - 0.202 * swing - 0.135 * jump - 0.151 * landing,
                );
            let mut foot = v(
                side * 0.15,
                0.107 + lift * 0.265 + jump * (0.14 + side * 0.074),
                0.04 - 0.376 * swing + lift * 0.21,
            );
            // Offset each shoe independently on ramps. Raised feet follow
            // the same arc relative to the surface as they do on flat ground.
            foot.y += motion.grade.dot(Vec2::new(foot.x, foot.z));
            self.limb(thigh, knee, 0.208, kit);
            self.limb(
                thigh + v(0.079 * side, 0., 0.),
                knee + v(0.078 * side, 0., 0.),
                0.066,
                accent,
            );
            self.limb(knee, foot, 0.161, kit);
            self.ball(knee, v(0.182, 0.175, 0.194), accent);
            self.shape(
                Orb,
                foot + v(0., 0., -0.046),
                Quat::from_rotation_x(0.09 - lift * 0.73 - motion.grade.y.atan()),
                v(0.20, 0.18, 0.359),
                WHITE,
            );
            self.ball(foot + v(0., 0.061, 0.), v(0.189, 0.147, 0.185), WHITE);
            self.limb(
                top + v(0., -0.159, -0.17),
                top + v(side * 0.178, -0.063, -0.142),
                0.055,
                accent,
            );
        }
        let h = top + v(0.026 * bank, 0.37, -0.033 * pace - 0.027 * drive);
        self.ball(h, v(0.682, 0.689, 0.675), accent);
        self.ball(h + v(0., -0.042, -0.082), v(0.66, 0.48, 0.58), INK);
        self.ball(h + v(0., -0.041, -0.115), v(0.638, 0.429, 0.556), head);
        self.ball(
            h + v(-0.117, 0.06, -0.331),
            v(0.168, 0.028, 0.027),
            0xc9e7ff,
        );
        self.ball(
            h + v(0.103, 0.069, -0.337),
            v(0.056, 0.021, 0.018),
            0x81caff,
        );
        self.ball(h + v(0., -0.207, 0.002), v(0.549, 0.193, 0.517), accent);
        if hero || number % 2 == 0 {
            let stripe = if hero && look.stripe { 0xff398c } else { WHITE };
            for k in [-1., 1.] {
                if hero && k > 0. {
                    continue;
                }
                let y = if k < 0. { 0.118 } else { 0.065 };
                for (a, b) in [
                    (
                        v(-0.111, y + 0.155, k * 0.197),
                        v(0.05, y + 0.043, k * 0.33),
                    ),
                    (
                        v(0.05, y + 0.043, k * 0.335),
                        v(-0.05, y + 0.038, k * 0.335),
                    ),
                    (v(-0.05, y + 0.038, k * 0.335), v(0.095, y - 0.071, k * 0.3)),
                ] {
                    self.limb(h + a, h + b, 0.044, stripe);
                }
            }
        }
        self.shape(
            Number(number),
            top + v(0., -0.086, 0.203),
            ID,
            Vec3::ONE,
            WHITE,
        );
        if hero {
            for (a, b) in [
                (v(0.092, 0.272, 0.189), v(-0.089, 0.095, 0.32)),
                (v(-0.089, 0.095, 0.32), v(0.058, 0.084, 0.333)),
                (v(0.058, 0.084, 0.333), v(-0.106, -0.106, 0.31)),
            ] {
                self.limb(
                    h + a,
                    h + b,
                    0.05,
                    if look.stripe { 0xdc1a69 } else { WHITE },
                );
            }
        }
        if mark {
            self.shape(
                Marker,
                h + v(0., 0.60, 0.),
                Quat::from_rotation_x(-0.42),
                Vec3::splat(if menu { 0.8 } else { 1. }),
                WHITE,
            );
        }
        if hero && look.trail && pace > 0.05 {
            for k in [-1., 1.] {
                self.limb(
                    v(0.12 * k, 0.08, 0.),
                    v(0.21 * k, 0.08, 0.75 * pace),
                    0.06,
                    MINT,
                );
            }
        }
    }
    fn part(&mut self, a: Part, focus: Vec3) {
        use PartKind::*;
        let v = Vec3::new;
        let p = Vec3::from(a.center);
        let s = Vec3::from(a.size);
        let q = Quat::from_rotation_y(a.yaw);
        self.at(p, q);
        let zero = Vec3::ZERO;
        match a.kind {
            Disc => {
                if s.x > 2. {
                    self.shape(Drum, zero, ID, s, 0x7239ca);
                    self.shape(Rim, Vec3::Y * (s.y * 0.5), ID, Vec3::ONE, WHITE);
                } else {
                    self.shape(Drum, zero, ID, s, INK);
                    self.shape(Drum, v(0., 0.185, 0.), ID, v(1., 0.15, 1.), YELLOW);
                }
            }
            Floor => {
                self.cube(zero, s, BLUE);
                for k in [-1., 1.] {
                    self.cube(
                        v(k * (s.x * 0.5 - 0.07), s.y * 0.5, 0.),
                        v(0.12, 0.036, s.z),
                        MINT,
                    );
                }
            }
            Finish => {
                for j in 0..12 {
                    self.cube(
                        v(s.x * ((j as f32 + 0.5) / 12. - 0.5), 0., 0.),
                        v(s.x / 12., s.y, s.z),
                        if j % 2 == 0 { WHITE } else { INK },
                    );
                }
            }
            Wall => {
                if p.z > focus.z + 0.42
                    && p.z < focus.z + 5.
                    && (p.x - focus.x).abs() < s.x / 2. + 0.36
                {
                    return;
                }
                self.cube(zero, s, HOT);
                self.cube(
                    Vec3::Y * (s.y * 0.45),
                    v(s.x + 0.015, 0.085, s.z + 0.012),
                    0xff9eda,
                );
                for i in -1..=1 {
                    self.shape(
                        Box,
                        v(i as f32 * 0.42, 0., s.z * 0.51),
                        Quat::from_rotation_z(-0.4),
                        v(0.173, s.y * 0.53, 0.03),
                        0x9d1768,
                    );
                }
            }
            Beam | Rope => {
                let q = Quat::from_rotation_z(FRAC_PI_2);
                self.shape(Drum, zero, q, v(s.y, s.x, s.z), 0xfc1c51);
                for j in 0..5 {
                    self.shape(
                        Drum,
                        v((j as f32 - 2.) * s.x * 0.18, 0., 0.),
                        q,
                        v(s.y + 0.012, s.x * 0.043, s.z + 0.012),
                        WHITE,
                    );
                }
                self.ball(Vec3::X * (s.x * 0.5), Vec3::splat(s.z), HOT);
            }
            Safe | Crack | Glass => {
                let tint = match a.kind {
                    Safe => 0x10e7db,
                    Crack => 0xff3654,
                    _ => 0x6785e4,
                };
                self.cube(zero, s, tint);
                self.cube(
                    v(0., s.y * 0.5, 0.),
                    v(s.x - 0.152, 0.012, s.z - 0.152),
                    if a.kind == Safe { 0x18afda } else { 0x465cbb },
                );
                if a.kind == Safe {
                    for k in [-1., 1.] {
                        self.shape(
                            Box,
                            v(0.21 * k, s.y * 0.5 + 0.025, 0.),
                            Quat::from_rotation_y(-k * 0.72),
                            v(0.75, 0.044, 0.175),
                            WHITE,
                        );
                    }
                }
            }
            Symbol(n) => {
                let y = s.y * 0.5 + 0.023;
                let col = [0xf8329a, 0xf9b017, 0x1163ec, 0x00ccaa][n as usize % 4];
                self.cube(zero, s, col);
                let r = s.x * 0.51;
                let at = v(0., y, 0.);
                match n {
                    0 => self.shape(Drum, at, ID, v(r, 0.035, r), WHITE),
                    1 => self.shape(
                        Box,
                        at,
                        Quat::from_rotation_y(PI * 0.25),
                        v(0.8 * r, 0.03, 0.8 * r),
                        WHITE,
                    ),
                    _ => {
                        for i in 0..if n == 2 { 2 } else { 4 } {
                            self.shape(
                                Box,
                                at,
                                Quat::from_rotation_y(
                                    i as f32 * if n == 2 { FRAC_PI_2 } else { PI * 0.25 },
                                ),
                                v(r, 0.05, 0.23 * r),
                                WHITE,
                            );
                        }
                    }
                }
            }
            MazeWall => {
                if p.z > focus.z && p.z < focus.z + 1.3 && (p.x - focus.x).abs() < s.x * 0.5 + 0.32
                {
                    self.cube(v(0., -s.y * 0.42, 0.), v(s.x, s.y * 0.16, s.z), 0xaf84f2);
                } else {
                    self.cube(zero, s, 0x54248c);
                    self.cube(Vec3::Y * s.y * 0.5, v(s.x, 0.07, s.z), 0xce8ffc);
                }
            }
            Edge | Guide | Red | Green | Warning | Wave => {
                let col = match a.kind {
                    Red | Wave => 0xff2355,
                    Green => 0x16eb99,
                    Warning | Guide => 0xffeb00,
                    _ => MINT,
                };
                self.cube(zero, s, col);
            }
        }
    }
}
struct Pose {
    number: u8,
    accent: u32,
    motion: Motion,
    win: f32,
    menu: bool,
    mark: bool,
}

pub fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut lava: ResMut<Assets<stadium::Lava>>,
) {
    let mut mesh = HashMap::new();
    mesh.insert(Box, meshes.add(Cuboid::default()));
    mesh.insert(Orb, meshes.add(Sphere::new(0.5).mesh().uv(16, 10)));
    mesh.insert(
        Drum,
        meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(48)),
    );
    mesh.insert(Marker, meshes.add(stadium::marker()));
    mesh.insert(Rim, meshes.add(stadium::disc_rim()));
    mesh.insert(Arena, meshes.add(stadium::stadium(false)));
    let mut mat = HashMap::new();
    mat.insert(
        0,
        mats.add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            ..default()
        }),
    );
    mat.insert(
        SHADOW,
        mats.add(StandardMaterial {
            base_color: color(SHADOW).with_alpha(0.49),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    );
    let lava = lava.add(stadium::Lava { clock: Vec4::ZERO });
    let plane = cmd
        .spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(180., 180.))),
            MeshMaterial3d(lava.clone()),
            Transform::from_xyz(0., -1., -38.),
        ))
        .id();
    cmd.insert_resource(Field {
        mesh,
        mat,
        pool: vec![],
        visible: 0,
        items: vec![],
        parts: vec![],
        motion: vec![],
        track: None,
        eco: false,
        lava,
        plane,
        view: default(),
        scene: u64::MAX,
    });
    cmd.spawn((
        Camera3d::default(),
        Tonemapping::Linear,
        Msaa::Sample4,
        Transform::from_xyz(0., 3., 5.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    cmd.insert_resource(GlobalAmbientLight {
        color: color(0xe9ddff),
        brightness: 520.,
        ..default()
    });
    cmd.spawn((
        DirectionalLight {
            illuminance: 7600.,
            ..default()
        },
        Transform::from_xyz(-3., 6., 3.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn camera(g: &Game, pos: Vec3, aspect: f32, parts: &[Part]) -> Transform {
    let v = Vec3::new;
    let s = &g.session;
    let span = (0.65 / aspect).max(1.);
    if g.showcase() {
        let dist = if g.screen == Screen::Closet {
            3.75
        } else {
            5.05
        };
        return Transform::from_xyz(0., 1.36, dist)
            .looking_at(v(0., if aspect > 1.1 { 0.89 } else { 0.48 }, 0.), Vec3::Y);
    }
    let (eye, target) = match s.arena {
        ArenaId::SweepFinal => (v(0., 10.2, 6.8) * span * 1.19, v(0., 0., 0.)),
        ArenaId::SymbolFloor => (v(0., 9.6, 4.1) * span * 1.08, v(0., 0., 0.)),
        ArenaId::ChaseMaze => (pos + v(0., 10.8, 4.8) * span, pos + v(0., 0., -1.2)),
        ArenaId::MemoryBridge => (v(0., 6.5, pos.z + 4.5), v(0., 0., pos.z - 2.1)),
        _ => {
            let r = &s.runners[0];
            let along = if s.arena == ArenaId::LavaRise {
                s.track(r.s + 4.5).0
            } else {
                0.
            };
            let mut origin = v(pos.x * 0.82, r.ground + 3.05, pos.z + 4.64);
            let look = v(along * 0.6 + pos.x * 0.4, r.ground + 0.22, pos.z - 4.9);
            if matches!(s.arena, ArenaId::LavaRise | ArenaId::Pentasprint) {
                for wall in parts.iter().filter(|p| p.kind == PartKind::Wall) {
                    let w = Vec3::from(wall.center);
                    let dz = w.z - pos.z;
                    if (0.2..5.2).contains(&dz) && (w.x - pos.x).abs() < wall.size[0] * 0.5 + 0.75 {
                        origin.y += (5.2 - dz) * 0.5;
                    }
                }
            }
            (origin, look)
        }
    };
    Transform::from_translation(eye).looking_at(target, Vec3::Y)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct RenderAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    mats: ResMut<'w, Assets<StandardMaterial>>,
    fluids: ResMut<'w, Assets<stadium::Lava>>,
}
pub fn draw(
    mut cmd: Commands,
    g: Res<Game>,
    mut field: ResMut<Field>,
    assets: RenderAssets,
    cam: Single<(&mut Transform, &mut Projection, &mut Msaa), With<Camera3d>>,
    mut objects: Query<&mut Transform, Without<Camera3d>>,
) {
    let s = &g.session;
    let f = &mut *field;
    let RenderAssets {
        mut meshes,
        mut mats,
        mut fluids,
    } = assets;
    let slot = g.store.slot();
    let menu = g.showcase();
    let aspect = g.area.size.x / g.area.size.y.max(1.);
    let sun = if slot.calm { 0. } else { g.clock };
    let wave_time = if menu { sun } else { s.tick as f32 / 60. };
    if let Some(mut fluid) = fluids.get_mut(&f.lava) {
        let t = if slot.calm { 0. } else { wave_time };
        if fluid.clock.x != t || (fluid.clock.y != 0.) != slot.eco {
            fluid.clock = Vec4::new(t, f32::from(slot.eco), 0., 0.);
        }
    }
    if let Ok(mut plane) = objects.get_mut(f.plane) {
        plane.translation.y = if menu {
            -1.1
        } else if s.arena == ArenaId::LavaRise {
            s.lava_y()
        } else {
            -2.4
        };
    }
    if f.eco != slot.eco {
        f.eco = slot.eco;
        *meshes.get_mut(&f.mesh[&Arena]).unwrap() = stadium::stadium(f.eco);
    }
    let pos = g.position(0);
    if !menu {
        s.write_parts(&mut f.parts);
    }
    let want = camera(&g, pos, aspect, &f.parts);
    let snap = f.scene != g.scene || f.view.translation.distance(want.translation) > 4.;
    f.scene = g.scene;
    let (mut tr, mut projection, mut msaa) = cam.into_inner();
    let target_msaa = if f.eco { Msaa::Off } else { Msaa::Sample4 };
    if *msaa != target_msaa {
        *msaa = target_msaa;
    }
    let fov = if aspect > 1.1 { 1.02 } else { 1.035 };
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = fov;
    }
    let weight = if snap { 1. } else { 1. - (-g.dt * 14.).exp() };
    f.view.translation = f.view.translation.lerp(want.translation, weight);
    f.view.rotation = f.view.rotation.slerp(want.rotation, weight);
    *tr = f.view;
    f.items.clear();
    let mut b = Brush {
        items: &mut f.items,
        base: Vec3::ZERO,
        q: ID,
    };
    b.shape(Arena, Vec3::ZERO, ID, Vec3::ONE, 0);
    let v = Vec3::new;
    if menu {
        b.shape(Drum, v(0., -0.23, 0.), ID, v(3.6, 0.46, 3.6), 0x372385);
        b.shape(Drum, v(0., -0.09, 0.), ID, v(3.62, 0.067, 3.62), MINT);
        b.shape(Drum, v(0., 0., 0.), ID, v(3.26, 0.025, 3.26), BLUE);
        for i in [-1., 1.] {
            for j in 0..4 {
                b.cube(
                    v(
                        i * (2.55 + j as f32 * 0.35),
                        j as f32 * 0.35 - 0.38,
                        -2. - j as f32 * 1.7,
                    ),
                    v(3., 0.44, 1.76),
                    BLUE,
                );
                b.cube(
                    v(
                        i * (1.07 + j as f32 * 0.35),
                        j as f32 * 0.35 - 0.15,
                        -2. - j as f32 * 1.7,
                    ),
                    v(0.14, 0.09, 1.76),
                    MINT,
                );
            }
        }
        b.ball(v(0., 0.016, 0.), v(0.96, 0.038, 0.59), 0x1c2966);
        let closet = g.screen == Screen::Closet;
        let dir = if closet {
            sun * 0.77 + PI
        } else {
            PI - 0.29 + 0.12 * (sun * 0.6).sin()
        };
        b.at(v(0., 0.027, 0.), Quat::from_rotation_y(dir));
        let mut motion = Motion::new(0., 1.4 + sun * if closet { 2. } else { 3.3 });
        motion.pace = if closet { 0.16 } else { 0.9 };
        b.suit(
            Pose {
                number: 17,
                accent: YELLOW,
                motion,
                win: 0.,
                menu: true,
                mark: false,
            },
            &slot.look,
        );
    } else {
        if s.arena == ArenaId::LavaRise {
            if f.track != Some((s.variant, s.assistance)) {
                let mesh = stadium::runway(s);
                if let Some(h) = f.mesh.get(&Track) {
                    *meshes.get_mut(h).unwrap() = mesh;
                } else {
                    f.mesh.insert(Track, meshes.add(mesh));
                }
                f.track = Some((s.variant, s.assistance));
            }
            b.shape(Track, Vec3::ZERO, ID, Vec3::ONE, 0);
        }
        for part in &f.parts {
            b.part(*part, pos);
        }
        if s.arena == ArenaId::LavaRise && s.runners[0].ground - s.lava_y() < 0.6 {
            for side in [-1., 1.] {
                for i in 0..16 {
                    let t = s.runners[0].s + i as f32 * 0.25;
                    let (x, h) = s.track(t);
                    b.at(Vec3::ZERO, ID);
                    b.cube(
                        v(x + side * (s.track_width() / 2. - 0.1), h + 0.05, -t),
                        v(0.18, 0.095, 0.28),
                        0xffeb00,
                    );
                }
            }
        }
        if s.arena == ArenaId::SweepFinal && g.screen == Screen::Ready && !slot.calm {
            let q = Quat::from_rotation_y(-sun * 1.3);
            b.at(Vec3::ZERO, q);
            for n in 1..10 {
                b.cube(
                    v(n as f32 * 0.5, 0.082, 0.),
                    v(0.32, 0.025, 0.085),
                    0xeca6ff,
                );
            }
        }
        if let Some(ghost) = &g.ghost
            && let Some(at) = ghost.pose(s.tick as f32 + g.accumulator as f32 * 60.)
        {
            let p = Vec3::from(at);
            if p.distance_squared(pos) > 0.45 {
                b.at(p, ID);
                b.shape(Orb, v(0., 1.39, 0.), ID, Vec3::splat(0.46), 0x80faff);
                b.limb(v(0., 0.6, 0.), v(0., 1.06, 0.), 0.32, 0x80faff);
                for k in [-1., 1.] {
                    b.limb(
                        v(k * 0.12, 0.56, 0.),
                        v(k * 0.15, 0.07, k * (wave_time * 11.).sin() * 0.22),
                        0.116,
                        0x80faff,
                    );
                }
            }
        }
        let time = s.tick as f32 / rules::HZ as f32 + g.accumulator as f32;
        if g.screen == Screen::Ready || f.motion.len() != s.runners.len() {
            f.motion.clear();
            f.motion
                .extend((0..s.runners.len()).map(|i| Motion::new(time, i as f32)));
        }
        for (i, r) in s.runners.iter().enumerate() {
            let mut p = g.position(i);
            if i != 0 && (!r.alive || r.finished) {
                continue;
            }
            let clearance = (p.y - r.ground).max(0.);
            if g.screen == Screen::Run {
                f.motion[i].advance(time, g.velocity(i), clearance);
            }
            let mut motion = f.motion[i];
            if r.finished || !r.alive {
                motion = motion.standing();
            }
            if slot.calm {
                motion.drive = 0.;
                motion.bank = 0.;
                motion.landing *= 0.45;
            }
            let ready = (1. - r.s / 4.).clamp(0., 1.);
            if i != 0
                && matches!(
                    s.arena,
                    ArenaId::LavaRise | ArenaId::StopGo | ArenaId::Pentasprint
                )
            {
                let row = (i - 1) / 4;
                let col = (i - 1) % 4;
                let offset = [-1.82, -0.81, 0.81, 1.82][col];
                p.x = p.x * (1. - ready) + offset * ready;
                p.z -= (0.96 + row as f32 * 1.06) * ready;
            }
            if i != 0 && (p.x - pos.x).abs() < 0.55 && p.z >= pos.z - 0.35 && p.z - pos.z < 5. {
                continue;
            }
            if i != 0 && p.z > f.view.translation.z + 1.5 {
                continue;
            }
            if i != 0
                && p.z > pos.z
                && (p.x - pos.x).abs() < 0.8
                && p.z < pos.z + 4.6
                && !matches!(s.arena, ArenaId::SweepFinal | ArenaId::SymbolFloor)
            {
                continue;
            }
            let angle = if s.arena == ArenaId::SweepFinal {
                p.x.atan2(p.z)
            } else {
                motion.yaw
            };
            let age = if r.alive { 0. } else { g.elapsed.min(0.6) };
            let accent = if i == 0 { YELLOW } else { HEROES[(i - 1) % 11] };
            if r.alive {
                // Match the ramp tangent at the rendered (interpolated) feet.
                let (floor, tilt) = if s.arena == ArenaId::LavaRise {
                    let t = -p.z;
                    let slope = (s.track(t + 0.25).1 - s.track(t - 0.25).1) * 2.;
                    motion.ramp(slope);
                    (s.track(t).1, Quat::from_rotation_x(slope.atan()))
                } else {
                    (r.ground, ID)
                };
                let supported = s.arena != ArenaId::MemoryBridge
                    || f.parts.iter().any(|part| {
                        matches!(
                            part.kind,
                            PartKind::Floor | PartKind::Safe | PartKind::Glass | PartKind::Crack
                        ) && (p.x - part.center[0]).abs() < part.size[0] * 0.5
                            && (p.z - part.center[2]).abs() < part.size[2] * 0.5
                    });
                if supported {
                    let lift = match s.arena {
                        ArenaId::SymbolFloor | ArenaId::MemoryBridge => 0.05,
                        _ => 0.025,
                    };
                    b.at(
                        v(p.x, floor + lift, p.z),
                        tilt * Quat::from_rotation_y(angle),
                    );
                    let width = 1. - motion.jump * 0.32 + motion.landing * 0.11;
                    b.ball(
                        Vec3::ZERO,
                        v(0.66, 0.026, 0.52 + 0.19 * motion.pace) * width,
                        SHADOW,
                    );
                }
            } else {
                p.y -= age * age * 4.;
                motion.jump = 1.;
            }
            b.at(
                p,
                Quat::from_rotation_y(angle) * Quat::from_rotation_z(-age * 2.6),
            );
            b.suit(
                Pose {
                    number: r.id,
                    accent,
                    motion,
                    win: if r.finished || (s.outcome == RoundOutcome::Champion && i == 0) {
                        1.
                    } else {
                        0.
                    },
                    menu: false,
                    mark: i == 0,
                },
                &slot.look,
            );
            if r.rescue_ticks > 0 {
                b.ball(v(0., 2.45, 0.), v(0.7, 0.26, 0.51), YELLOW);
                for dx in [-0.45, 0.45] {
                    b.ball(v(dx, 2.59, 0.), v(0.52, 0.06, 0.52), MINT);
                }
            }
        }
    }
    if !slot.eco && !slot.calm && s.arena == ArenaId::LavaRise {
        let floor = if menu { -1.1 } else { s.lava_y() };
        b.at(Vec3::ZERO, ID);
        for i in 0..30 {
            let k = i as f32;
            let t = (wave_time * (0.6 + 0.2 * k.cos()) + k * 0.36).fract();
            let off = 3.1 + k.sin().abs() * 1.58;
            b.ball(
                v(
                    off * (if i % 2 == 0 { 1. } else { -1. }) + t * 0.6,
                    floor + t * 2.6,
                    pos.z - 6. + (k * 71.).sin() * 8.,
                ),
                Vec3::splat(0.055 * (1. - t)),
                0xffd735,
            );
        }
    }
    for (i, item) in f.items.iter().enumerate() {
        let handle = f.mesh.entry(item.mesh).or_insert_with(|| match item.mesh {
            Number(id) => meshes.add(stadium::number(id)),
            _ => unreachable!(),
        });
        let material = f.mat.entry(item.tint).or_insert_with(|| {
            mats.add(StandardMaterial {
                base_color: color(item.tint).with_alpha(if item.tint == 0x80faff {
                    0.44
                } else {
                    1.
                }),
                perceptual_roughness: 0.54,
                unlit: matches!(item.tint, MINT | 0xffeb00 | 0xffd735),
                alpha_mode: if item.tint == 0x80faff {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            })
        });
        if let Some((e, shape, tint)) = f.pool.get_mut(i) {
            if let Ok(mut t) = objects.get_mut(*e)
                && *t != item.tr
            {
                *t = item.tr;
            }
            if *shape != item.mesh {
                cmd.entity(*e).insert(Mesh3d(handle.clone()));
                *shape = item.mesh;
            }
            if *tint != item.tint {
                cmd.entity(*e).insert(MeshMaterial3d(material.clone()));
                *tint = item.tint;
            }
            if i >= f.visible {
                cmd.entity(*e).insert(Visibility::Visible);
            }
        } else {
            let e = cmd
                .spawn((
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(material.clone()),
                    item.tr,
                ))
                .id();
            f.pool.push((e, item.mesh, item.tint));
        }
    }
    for item in f.pool.iter().take(f.visible).skip(f.items.len()) {
        cmd.entity(item.0).insert(Visibility::Hidden);
    }
    f.visible = f.items.len();
}
