use super::{Game, Screen, color, progress::Look, stadium};
use bevy::{prelude::*, render::view::Tonemapping};
use motion::Motion;
use rules::{ArenaId, Part, PartKind, RoundOutcome};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
};

mod balloons;
mod batch;
mod beacon;
mod cafe;
pub(crate) use cafe::flavour_image;
mod circuit;
mod crystal;
mod fire;
mod fruit;
mod golf;
pub(crate) use golf::golf_flag;
mod keeper;
mod lander;
mod maze;
mod motion;
mod pairs;
mod penguin;
mod rescue;
mod rivals;
mod slalom;
mod stars;
mod tiles;
mod toss;
mod tower;
mod track;
mod traffic;
mod trail;
mod treasure;

pub(super) use rivals::rival_color;
pub(crate) const FLAVORS: [u32; 4] = [0xff629a, 0xffd831, 0x25deab, 0x8b61f9];

const INK: u32 = 0x231640;
const SHADOW: u32 = 0x100c38;
const YELLOW: u32 = 0xffde04;
const MINT: u32 = 0x21edff;
const WHITE: u32 = 0xffffff;
const BLUE: u32 = 0x285de9;
const HOT: u32 = 0xee2483;
const ID: Quat = Quat::IDENTITY;

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Shape {
    Box,
    Orb,
    Drum,
    Track,
    Gate(u8, u8),
    Arena,
    Rim,
    Number(u8),
    Marker,
    Star,
    Slope,
    Alps,
    Balloon,
    Space,
    Elbow,
    Sea,
    FireHouse,
    Flame,
    Card,
    Bay,
    Canopy,
    Kiosk,
    Waffle,
    Scoop(u8),
    Car(u8),
    Pennant,
    Bloom,
    Orchard,
    Apple,
    Pear,
    PineCone,
    Lagoon,
    Lighthouse,
    Sailboat,
    Cavern,
    Gem(u8),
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
    maze_walls: Vec<Part>,
    motion: Vec<Motion>,
    exit_clock: rivals::ExitClock,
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
fn wall_behind_runner(wall: Part, focus: Vec3) -> bool {
    let p = Vec3::from(wall.center);
    p.z > focus.z + wall.size[2] * 0.5 + rules::AXIS_RADIUS
        && p.z < focus.z + 5.
        && (p.x - focus.x).abs() < wall.size[0] * 0.5 + 0.36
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
            sweep,
            sport,
            throwing,
            win,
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
        let skiing = sport == Some(ArenaId::IceSlalom);
        let catching = sport == Some(ArenaId::GoalKeeper);
        let pace = if skiing || catching {
            0.
        } else {
            motion.pace * (1. - 0.72 * jump) * (1. - 0.48 * landing)
        };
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
            let (elbow, wrist) = if catching {
                let lift = (jump * 1.7).min(1.) * 0.16;
                (
                    shoulder + v(side * 0.219, 0.02, -0.151),
                    shoulder + v(side * 0.215, 0.211 + lift, -0.325),
                )
            } else if skiing {
                (
                    shoulder + v(side * 0.19, -0.155, 0.093),
                    shoulder + v(side * 0.265, -0.237, -0.125),
                )
            } else if side > 0.
                && let Some(t) = throwing
            {
                let reach = (t * 4.).min(1.);
                let lower = ((t - 0.25) * 1.8).clamp(0., 1.);
                let upper = v(0.43, 0.98, -0.04).lerp(v(0.36, 1.05, -0.18), reach);
                let hand = v(0.42, 1.08, -0.20).lerp(v(0.39, 1.17, -0.40), reach);
                (upper.lerp(elbow, lower), hand.lerp(wrist, lower))
            } else {
                (elbow, wrist)
            };
            self.limb(shoulder, elbow, 0.16, accent);
            self.ball(shoulder, Vec3::splat(0.176), accent);
            self.limb(elbow, wrist, 0.147, kit);
            self.ball(elbow.lerp(wrist, 0.67), Vec3::splat(0.151), accent);
            if catching {
                self.ball(wrist, v(0.252, 0.29, 0.164), WHITE);
                self.ball(wrist + v(0., -0.078, 0.023), v(0.257, 0.092, 0.176), accent);
                self.ball(
                    wrist + v(-side * 0.116, -0.01, -0.03),
                    v(0.108, 0.143, 0.133),
                    WHITE,
                );
            } else {
                self.ball(wrist, v(0.158, 0.184, 0.17), INK);
            }
            let thigh = hip + v(0.12 * side, 0., 0.);
            let knee = thigh
                + v(
                    side * 0.039,
                    -0.31 + 0.113 * pace + 0.133 * jump - 0.086 * swing + 0.062 * landing,
                    -0.092 - 0.202 * swing - 0.135 * jump - 0.151 * landing,
                );
            // In the circle the physics origin is the sole. The knees flex
            // during flight, but the shoes never get a second visual jump.
            let mut foot = if sweep {
                v(side * 0.15, 0.09, 0.046)
            } else {
                v(
                    side * 0.15,
                    0.107 + lift * 0.265 + jump * (0.14 + side * 0.074),
                    0.04 - 0.376 * swing + lift * 0.21,
                )
            };
            // Offset each shoe independently on ramps. Raised feet follow
            // the same arc relative to the surface as they do on flat ground.
            foot.y += motion.grade.dot(Vec2::new(foot.x, foot.z));
            if skiing {
                foot.y = 0.14;
                let ski = v(foot.x, 0.045, foot.z - 0.11);
                self.cube(ski, v(0.177, 0.065, 1.52), INK);
                self.cube(ski + Vec3::Y * 0.037, v(0.166, 0.022, 1.5), accent);
                self.shape(
                    Shape::Box,
                    ski + v(0., 0.043, -0.83),
                    Quat::from_rotation_x(0.47),
                    v(0.173, 0.069, 0.216),
                    WHITE,
                );
                self.cube(ski + v(0., 0.055, 0.59), v(0.169, 0.019, 0.101), WHITE);
                let end = v(side * 0.53, 0.065, 0.83);
                self.limb(wrist, end, 0.036, WHITE);
                self.ball(end + Vec3::Y * 0.035, v(0.117, 0.046, 0.117), INK);
            }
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
                if sweep {
                    ID
                } else {
                    Quat::from_rotation_x(0.09 - lift * 0.73 - motion.grade.y.atan())
                },
                if sweep {
                    v(0.26, 0.18, 0.32)
                } else {
                    v(0.20, 0.18, 0.359)
                },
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
        if hero {
            self.cube(top + v(0., -0.086, 0.186), v(0.315, 0.247, 0.022), INK);
        }
        self.shape(
            Number(number),
            top + v(0., -0.086, 0.203),
            ID,
            Vec3::ONE,
            if hero { 0 } else { WHITE },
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
        if let Some(camera) = mark {
            let facing = self.q.inverse() * camera;
            self.shape(Marker, h + facing * v(0., 0.59, 0.12), facing, Vec3::ONE, 0);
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
    fn part(&mut self, a: Part, focus: Vec3, bridge: bool) {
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
                if wall_behind_runner(a, focus) {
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
                // Adjacent coloured spans share flush ends, never the outer skin.
                let mut start = -s.x * 0.5;
                for j in 0..11 {
                    let length = s.x * if j % 2 == 0 { 0.125 } else { 0.05 };
                    self.shape(
                        Drum,
                        v(start + length * 0.5, 0., 0.),
                        q,
                        v(s.y, length, s.z),
                        if j % 2 == 0 { 0xfc1c51 } else { WHITE },
                    );
                    start += length;
                }
            }
            Safe | Crack | Glass => {
                let direction = bridge && a.kind == Safe && p.z < focus.z - 0.55;
                let tint = match a.kind {
                    Safe if direction => MINT,
                    Safe => 0x10e7db,
                    Crack => 0xff3654,
                    _ => 0x6785e4,
                };
                self.cube(zero, s, tint);
                self.cube(
                    v(0., s.y * 0.5, 0.),
                    v(s.x - 0.152, 0.012, s.z - 0.152),
                    if direction {
                        0x006f88
                    } else if a.kind == Safe {
                        0x18afda
                    } else {
                        0x465cbb
                    },
                );
                if direction {
                    // Only a revealed tile carries an arrow. The two arms
                    // point outward so repeated choices on one side read clearly.
                    let side = p.x.signum();
                    for k in [-1., 1.] {
                        self.shape(
                            Box,
                            v(0.245 * side, s.y * 0.5 + 0.025, 0.23 * k),
                            Quat::from_rotation_y(side * k * 0.78),
                            v(0.81, 0.03, 0.22),
                            WHITE,
                        );
                    }
                    self.cube(
                        v(-0.086 * side, s.y * 0.5 + 0.022, 0.),
                        v(1.1, 0.028, 0.225),
                        WHITE,
                    );
                } else if a.kind == Safe && !bridge {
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
                let col = super::floor::COLORS[n as usize % 4];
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
            MazeWall => {} // Drawn as non-overlapping spans and corner posts in maze::draw.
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
    sweep: bool,
    sport: Option<ArenaId>,
    throwing: Option<f32>,
    win: f32,
    mark: Option<Quat>,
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
    mesh.insert(Star, meshes.add(stars::mesh()));
    mesh.insert(Slope, meshes.add(slalom::slope()));
    mesh.insert(Alps, meshes.add(slalom::alps()));
    mesh.insert(Balloon, meshes.add(balloons::mesh()));
    mesh.insert(Card, meshes.add(pairs::card()));
    mesh.insert(Flame, meshes.add(fire::flame_mesh()));
    mesh.insert(FireHouse, meshes.add(fire::mesh()));
    mesh.insert(Bay, meshes.add(rescue::bay()));
    mesh.insert(Canopy, meshes.add(rescue::canopy()));
    mesh.insert(Kiosk, meshes.add(cafe::kiosk()));
    mesh.insert(Pennant, meshes.add(golf::pennant()));
    mesh.insert(Bloom, meshes.add(trail::bloom()));
    mesh.insert(Orchard, meshes.add(fruit::orchard()));
    mesh.insert(Apple, meshes.add(fruit::apple()));
    mesh.insert(Pear, meshes.add(fruit::pear()));
    mesh.insert(PineCone, meshes.add(fruit::cone()));
    mesh.insert(Lagoon, meshes.add(beacon::lagoon()));
    mesh.insert(Lighthouse, meshes.add(beacon::lighthouse()));
    mesh.insert(Sailboat, meshes.add(beacon::sailboat()));
    mesh.insert(Cavern, meshes.add(crystal::cavern()));
    for i in 0..crystal::COLORS {
        mesh.insert(Gem(i), meshes.add(crystal::gem(i)));
    }
    for paint in 0..traffic::PAINTS.len() {
        mesh.insert(Car(paint as u8), meshes.add(traffic::car(paint)));
    }
    mesh.insert(Waffle, meshes.add(cafe::waffle()));
    for flavor in 0..4 {
        mesh.insert(Scoop(flavor), meshes.add(cafe::scoop(flavor)));
    }
    mesh.insert(Sea, meshes.add(treasure::mesh()));
    mesh.insert(Space, meshes.add(lander::mesh()));
    mesh.insert(Elbow, meshes.add(circuit::elbow()));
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
        maze_walls: vec![],
        motion: vec![],
        exit_clock: default(),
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
    #[cfg(all(debug_assertions, not(target_os = "android")))]
    if std::env::var_os("NAVYLET_CARDS").is_some() && std::env::var_os("NAVYLET_CAPTURE").is_some()
    {
        match s.arena {
            ArenaId::MoonLanding => {
                let p = v(0., s.lander_state().unwrap().altitude + 0.91, 0.);
                return Transform::from_translation(p + v(0.82, 0.48, 4.95)).looking_at(p, Vec3::Y);
            }
            ArenaId::FireCrew => {
                return Transform::from_xyz(0., 4., 8.7);
            }
            ArenaId::IcePenguin => {
                return Transform::from_xyz(0., 10.35, 4.55).looking_at(v(0., 0., 0.72), Vec3::Y);
            }
            ArenaId::RescueBoat => return Transform::from_xyz(0., 4.04, 8.25),
            ArenaId::IceCream => return Transform::from_xyz(0., 5.32, 7.24),
            ArenaId::MiniGolf => {
                return Transform::from_xyz(0., 8.48, 4.94).looking_at(v(0., 0., 0.65), Vec3::Y);
            }
            ArenaId::TrafficJam => {
                let span = s.traffic_state().unwrap().size as f32 * rules::FLOOR_CELL;
                return Transform::from_xyz(0., 0.98 * span, 0.43 * span)
                    .looking_at(v(0., 0., 0.07 * span), Vec3::Y);
            }
            ArenaId::FlowerTrail => {
                let span = s.trail_state().unwrap().size as f32 * rules::FLOOR_CELL;
                return Transform::from_xyz(0., 1.034 * span, 0.529 * span)
                    .looking_at(v(0., 0., 0.096 * span), Vec3::Y);
            }
            ArenaId::FruitRush => return Transform::from_xyz(0., 4.4, 6.7),
            ArenaId::LightBeam => {
                let span = s.beacon_state().unwrap().size as f32 * rules::FLOOR_CELL;
                return Transform::from_xyz(0., span * 0.95, span * 0.52)
                    .looking_at(v(0., 0., span * 0.095), Vec3::Y);
            }
            ArenaId::CrystalBounce => {
                return Transform::from_xyz(0., 8.14, 4.14).looking_at(v(0., 0., 0.56), Vec3::Y);
            }
            ArenaId::SeaTreasure => {
                let p = v(s.treasure_state().unwrap().magnet[0], 5.56, 0.);
                return Transform::from_translation(p + v(0.3, 0.15, 6.1)).looking_at(p, Vec3::Y);
            }
            ArenaId::FindPairs => {
                return Transform::from_xyz(0., 6.68, 2.78).looking_at(v(0., 0., 0.18), Vec3::Y);
            }
            ArenaId::PowerGrid => {
                return Transform::from_xyz(0., 7.44, 2.6).looking_at(v(0., 0., 0.32), Vec3::Y);
            }
            ArenaId::TowerStack => {
                return Transform::from_xyz(-3.2, 4.65, 4.6).looking_at(v(0., 2.12, -2.6), Vec3::Y);
            }
            ArenaId::BalloonPop => {
                return Transform::from_xyz(0., 4., 6.3).looking_at(v(0., 4., 0.), Vec3::Y);
            }
            ArenaId::IceSlalom => {
                return Transform::from_xyz(pos.x + 1.25, 2.34, pos.z + 3.35)
                    .looking_at(v(pos.x * 0.35, 0.65, pos.z - 4.7), Vec3::Y);
            }
            ArenaId::GoalKeeper => {
                return Transform::from_xyz(-1.3, 3.35, 4.26)
                    .looking_at(v(0., 0.73, -2.38), Vec3::Y);
            }
            ArenaId::StarHunt => {
                return Transform::from_xyz(0., 7.5, 6.1).looking_at(v(0., 0., 0.8), Vec3::Y);
            }
            ArenaId::BallToss => {
                return Transform::from_xyz(-1.9, 2.45, 3.55)
                    .looking_at(v(0., 1.25, -2.6), Vec3::Y);
            }
            _ => {}
        }
    }
    if g.showcase() {
        let closet = g.screen == Screen::Closet;
        let dist = if closet { 4.34 } else { 5.05 };
        let target = if aspect > 1.1 {
            0.89
        } else if closet {
            0.68
        } else {
            0.48
        };
        return Transform::from_xyz(0., 1.36, dist).looking_at(v(0., target, 0.), Vec3::Y);
    }
    let (eye, target) = match s.arena {
        ArenaId::SweepFinal => (v(0., 10.2, 6.8) * span * 1.19, v(0., 0., 0.)),
        ArenaId::SymbolFloor => {
            return super::floor::View::new(g.area, s.floor_state().unwrap().size).camera;
        }
        ArenaId::ChaseMaze => (pos + v(0., 10.8, 4.8) * span, pos + v(0., 0., -1.2)),
        ArenaId::StarHunt => return super::floor::View::hunt(g.area).camera,
        ArenaId::FindPairs => {
            return super::floor::View::circuit(g.area, s.pairs_state().unwrap().size).camera;
        }
        ArenaId::IcePenguin => {
            return super::floor::View::circuit(g.area, s.penguin_state().unwrap().size).camera;
        }
        ArenaId::MiniGolf => return super::floor::View::golf(g.area).camera,
        ArenaId::TrafficJam => {
            return super::floor::View::circuit(g.area, s.traffic_state().unwrap().size).camera;
        }
        ArenaId::FlowerTrail => {
            return super::floor::View::circuit(g.area, s.trail_state().unwrap().size).camera;
        }
        ArenaId::FruitRush => return super::floor::View::fruit(g.area).camera,
        ArenaId::LightBeam => {
            return super::floor::View::circuit(g.area, s.beacon_state().unwrap().size).camera;
        }
        ArenaId::CrystalBounce => return super::floor::View::golf(g.area).camera,
        ArenaId::FireCrew | ArenaId::SeaTreasure | ArenaId::RescueBoat | ArenaId::IceCream => {
            return super::floor::View::treasure(g.area).camera;
        }
        ArenaId::BalloonPop => return super::floor::View::balloons(g.area).camera,
        ArenaId::PowerGrid => {
            return super::floor::View::circuit(g.area, s.circuit_state().unwrap().size).camera;
        }
        ArenaId::MoonLanding => {
            let wide = aspect > 1.15;
            let area = g.area;
            let center = area.viewport.center();
            let focus = area.size * 0.5 + Vec2::Y * if wide { 36. } else { 10. };
            let focal = area.viewport.height() * 0.5 / (super::floor::fov(aspect) * 0.5).tan();
            let scale =
                ((area.size.y - if wide { 86. } else { 333. }) / 12.6).min(area.size.x / 7.8);
            let axis = v(0., 1.55, 13.8).normalize();
            let target = v(0., 5.0, 0.);
            let mut camera = Transform::from_translation(target + axis * (focal / scale))
                .looking_at(target, Vec3::Y);
            camera.translation +=
                camera.rotation * v(center.x - focus.x, focus.y - center.y, 0.) / scale;
            return camera;
        }
        ArenaId::TowerStack => {
            let look = v(0., 3.55, -2.6);
            (look + v(0., 4.8, 12.6) * (0.77 / aspect).max(1.), look)
        }
        ArenaId::IceSlalom => {
            let zoom = (0.60 / aspect).max(1.);
            (
                v(pos.x * 0.72, 4.65 * zoom, pos.z + 6.9 * zoom),
                v(pos.x * 0.16, 0.6, pos.z - 5.1),
            )
        }
        ArenaId::GoalKeeper => return super::floor::View::keeper(g.area).camera,
        ArenaId::BallToss => {
            let look = v(0., 1., -3.5);
            let zoom = (0.64 / aspect).max(1.);
            (look + v(0., 3.7, 9.) * zoom, look)
        }
        ArenaId::MemoryBridge => {
            // Keep both upcoming rows between the top and bottom controls.
            let zoom = (0.48 / aspect).max(1.);
            (
                v(0., 8.4 * zoom, pos.z + 2.3 * zoom),
                v(0., 0., pos.z - 2.25),
            )
        }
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

// Parts describe the latest completed tick. Rewind the rotating geometry by
// the same fraction as Game::position, including through zero and reversals.
fn sweep_part(mut part: Part, rewind: f32) -> Part {
    if matches!(
        part.kind,
        PartKind::Beam | PartKind::Guide | PartKind::Warning
    ) {
        part.center = (Quat::from_rotation_y(rewind) * Vec3::from(part.center)).to_array();
        if part.kind == PartKind::Beam {
            part.yaw += rewind;
        }
    }
    part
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
    let custom_scene = matches!(
        s.arena,
        ArenaId::MoonLanding
            | ArenaId::PowerGrid
            | ArenaId::SeaTreasure
            | ArenaId::FindPairs
            | ArenaId::FireCrew
            | ArenaId::IcePenguin
            | ArenaId::RescueBoat
            | ArenaId::IceCream
            | ArenaId::MiniGolf
            | ArenaId::TrafficJam
            | ArenaId::FlowerTrail
            | ArenaId::FruitRush
            | ArenaId::LightBeam
            | ArenaId::CrystalBounce
    );
    let aspect = g.area.size.x / g.area.size.y.max(1.);
    let sun = if slot.calm { 0. } else { g.clock };
    let wave_time = if menu { sun } else { s.tick as f32 / 60. };
    let pos = g.position(0);
    // Endless practice must never run through the stadium's far wall.
    let scenery_z = if !menu && s.arena == ArenaId::IceSlalom {
        pos.z
    } else {
        0.
    };
    if let Some(mut fluid) = fluids.get_mut(&f.lava) {
        let t = if slot.calm { 0. } else { wave_time };
        if fluid.clock.x != t || (fluid.clock.y != 0.) != slot.eco {
            fluid.clock = Vec4::new(t, f32::from(slot.eco), 0., 0.);
        }
    }
    if let Ok(mut plane) = objects.get_mut(f.plane) {
        plane.translation.z = -38. + scenery_z;
        plane.translation.y = if menu {
            -1.1
        } else if s.arena == ArenaId::LavaRise {
            s.lava_y()
        } else if custom_scene {
            -100.
        } else {
            -2.4
        };
    }
    if f.eco != slot.eco {
        f.eco = slot.eco;
        *meshes.get_mut(&f.mesh[&Arena]).unwrap() = stadium::stadium(f.eco);
    }
    if !menu {
        s.write_parts(&mut f.parts);
        if s.arena == ArenaId::ChaseMaze && (f.scene != g.scene || f.maze_walls.is_empty()) {
            f.maze_walls = maze::layout(&f.parts);
        }
    }
    let want = camera(&g, pos, aspect, &f.parts);
    let new_start = f.scene != g.scene && g.prior.is_empty();
    let snap = f.scene != g.scene
        || f.view.translation.distance(want.translation) > 4.
        || matches!(
            s.arena,
            ArenaId::SymbolFloor
                | ArenaId::StarHunt
                | ArenaId::BallToss
                | ArenaId::GoalKeeper
                | ArenaId::TowerStack
                | ArenaId::BalloonPop
                | ArenaId::MoonLanding
                | ArenaId::PowerGrid
                | ArenaId::SeaTreasure
                | ArenaId::FindPairs
                | ArenaId::FireCrew
                | ArenaId::IcePenguin
                | ArenaId::RescueBoat
                | ArenaId::IceCream
                | ArenaId::MiniGolf
                | ArenaId::TrafficJam
                | ArenaId::FlowerTrail
                | ArenaId::FruitRush
                | ArenaId::LightBeam
                | ArenaId::CrystalBounce
        );
    f.scene = g.scene;
    let (mut tr, mut projection, mut msaa) = cam.into_inner();
    let target_msaa = if f.eco { Msaa::Off } else { Msaa::Sample4 };
    if *msaa != target_msaa {
        *msaa = target_msaa;
    }
    let fov = super::floor::fov(aspect);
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
    if menu || !custom_scene {
        b.shape(Arena, Vec3::Z * scenery_z, ID, Vec3::ONE, 0);
    }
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
                accent: slot.look.player_color(),
                motion,
                sweep: false,
                sport: None,
                throwing: None,
                win: 0.,
                mark: None,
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
        let bridge = s.arena == ArenaId::MemoryBridge;
        let sweep = s.arena == ArenaId::SweepFinal;
        let maze = s.arena == ArenaId::ChaseMaze;
        let floor = s.floor_state();
        if maze {
            maze::draw(&mut b, &f.maze_walls, &f.parts, pos, f.view.translation);
        }
        let waiting = g.screen == Screen::Ready
            || (matches!(g.screen, Screen::Pause | Screen::Abandon) && g.resume == Screen::Ready);
        let hide_preview = bridge
            && waiting
            && s.bridge_state()
                .is_some_and(|state| state.phase == rules::BridgePhase::Preview);
        let rewind = if sweep && g.screen == Screen::Run && !g.prior.is_empty() {
            s.sweep_step_radians() * (1. - (g.accumulator * 60.).clamp(0., 1.) as f32)
        } else {
            0.
        };
        let parts = if matches!(s.arena, ArenaId::RopeRun | ArenaId::StopGo) {
            track::draw(&mut b, &f.parts, &g, pos);
            &[][..]
        } else if s.arena == ArenaId::StarHunt {
            stars::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::BallToss {
            toss::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::IceSlalom {
            slalom::draw(&mut b, &g, pos);
            &[][..]
        } else if s.arena == ArenaId::GoalKeeper {
            keeper::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::TowerStack {
            tower::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::BalloonPop {
            balloons::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::MoonLanding {
            lander::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::SeaTreasure {
            treasure::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::FireCrew {
            fire::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::IcePenguin {
            penguin::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::RescueBoat {
            rescue::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::IceCream {
            cafe::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::MiniGolf {
            golf::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::TrafficJam {
            traffic::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::FlowerTrail {
            trail::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::FruitRush {
            fruit::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::LightBeam {
            beacon::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::CrystalBounce {
            crystal::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::FindPairs {
            pairs::draw(&mut b, &g);
            &[][..]
        } else if s.arena == ArenaId::PowerGrid {
            circuit::draw(&mut b, &g);
            &[][..]
        } else {
            f.parts.as_slice()
        };
        let mut gate_index = 0;
        for mut part in parts.iter().copied() {
            if s.arena == ArenaId::LavaRise && part.kind == PartKind::Wall {
                let shape = Gate(s.variant, gate_index);
                gate_index += 1;
                let p = Vec3::from(part.center);
                if wall_behind_runner(part, pos) {
                    continue;
                }
                f.mesh
                    .entry(shape)
                    .or_insert_with(|| meshes.add(stadium::barrier(s, part)));
                b.at(p, ID);
                b.shape(shape, Vec3::ZERO, ID, Vec3::ONE, 0);
                continue;
            }
            if let Some(board) = &floor
                && tiles::draw(&mut b, board, &mut part)
            {
                continue;
            }
            if maze && matches!(part.kind, PartKind::MazeWall | PartKind::Guide) {
                continue;
            }
            if rewind != 0. {
                part = sweep_part(part, rewind);
            }
            if hide_preview && part.kind == PartKind::Safe {
                part.kind = PartKind::Glass;
            }
            b.part(part, pos, bridge);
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
                b.cube(v(n as f32 * 0.5, 0.21, 0.), v(0.29, 0.075, 0.17), 0x80faff);
            }
        }
        let individual = matches!(
            s.arena,
            ArenaId::GoalKeeper
                | ArenaId::TowerStack
                | ArenaId::BalloonPop
                | ArenaId::MoonLanding
                | ArenaId::PowerGrid
                | ArenaId::SeaTreasure
                | ArenaId::FindPairs
                | ArenaId::FireCrew
                | ArenaId::IcePenguin
                | ArenaId::RescueBoat
                | ArenaId::IceCream
                | ArenaId::MiniGolf
                | ArenaId::TrafficJam
                | ArenaId::FlowerTrail
                | ArenaId::FruitRush
                | ArenaId::LightBeam
                | ArenaId::CrystalBounce
        );
        if let Some(ghost) = &g.ghost
            && !individual
            && let Some(at) = ghost.pose(s.tick as f32 + g.accumulator as f32 * 60.)
        {
            let p = Vec3::from(at);
            if p.distance_squared(pos) > 0.45 && (!bridge || p.z > pos.z + 0.8) {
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
        if new_start || g.screen == Screen::Ready || f.motion.len() != s.runners.len() {
            f.motion.clear();
            f.motion
                .extend((0..s.runners.len()).map(|i| Motion::new(time, i as f32)));
        }
        let player_color = slot.look.player_color();
        let animate_exits = s.kind == rules::PlayKind::Tournament
            && !slot.calm
            && !waiting
            && matches!(g.screen, Screen::Run | Screen::Pause | Screen::Abandon);
        let fraction = f.exit_clock.fraction(s.tick, g.accumulator);
        let departure = |r: &rules::Runner| rivals::departure(r, s.tick, fraction, animate_exits);
        for (i, r) in s.runners.iter().enumerate() {
            if custom_scene || (i != 0 && individual) {
                // Each competitor has a separate field. The HUD shows the leading score.
                continue;
            }
            let mut p = g.position(i);
            let (accent, exit) = if i == 0 {
                (player_color, 0.)
            } else {
                let Some(exit) = departure(r) else {
                    continue;
                };
                let accent = rival_color(r.id, player_color);
                if bridge || floor.is_some() {
                    rivals::marker(&mut b, i, p, bridge.then_some(p.z - pos.z), accent, exit);
                    continue;
                }
                (accent, exit)
            };
            let clearance = (p.y - r.ground).max(0.);
            if g.screen == Screen::Run && r.alive {
                f.motion[i].advance(time, g.velocity(i), clearance);
            }
            let mut motion = f.motion[i];
            if s.arena == ArenaId::IceSlalom {
                motion.yaw *= 0.39;
                motion.bank = (-motion.yaw * 2.5).clamp(-1., 1.);
                motion.landing = 0.68;
                motion.drive = 0.52;
            } else if s.arena == ArenaId::GoalKeeper {
                motion.yaw = 0.;
                motion.bank = (g.velocity(i).x * 0.08).clamp(-1., 1.);
            }
            if r.finished || (i == 0 && !r.alive) {
                motion = motion.standing();
            }
            if slot.calm {
                motion.drive = 0.;
                motion.bank = 0.;
                motion.landing *= 0.45;
            }
            let ready = (1. - r.s / 4.).clamp(0., 1.);
            if i != 0
                && ready > 0.
                && matches!(
                    s.arena,
                    ArenaId::LavaRise | ArenaId::StopGo | ArenaId::Pentasprint
                )
            {
                let (row, offset) = if s.arena == ArenaId::Pentasprint {
                    // Enter each seeded lane from the same side of the grid.
                    // Sorting by race number here would send rivals through
                    // the player as the start formation dissolves.
                    let rank = s.runners[1..]
                        .iter()
                        .filter(|other| other.x * p.x > 0. && other.x.abs() < p.x.abs())
                        .count();
                    (rank % 3, p.x.signum() * if rank < 3 { 0.81 } else { 1.82 })
                } else {
                    ((i - 1) / 4, [-1.82, -0.81, 0.81, 1.82][(i - 1) % 4])
                };
                p.x = p.x * (1. - ready) + offset * ready;
                p.z -= (0.96 + row as f32 * 1.06) * ready;
            }
            let mut scale = 1. - exit;
            if s.arena == ArenaId::StarHunt && i != 0 {
                let gap = (0..i)
                    .filter_map(|j| departure(&s.runners[j]).map(|_| g.position(j).distance(p)))
                    .fold(f32::INFINITY, f32::min);
                scale *= 0.48 * ((gap - 0.35) / 0.56).clamp(0., 1.);
            } else if s.arena == ArenaId::IceSlalom && i != 0 {
                let gap = (0..i)
                    .filter_map(|j| departure(&s.runners[j]).map(|_| g.position(j).distance(p)))
                    .fold(f32::INFINITY, f32::min);
                scale *= 0.61
                    * ((gap - 0.56) / 0.75).clamp(0., 1.)
                    * ((pos.z - p.z + 1.) / 1.3).clamp(0., 1.);
            } else if s.arena == ArenaId::BallToss && i != 0 {
                scale *= 0.52;
            } else if floor.is_some() {
                scale *= 0.78;
            } else if s.arena == ArenaId::StarHunt {
                scale *= 1.08;
            } else if maze && i != 0 {
                // Let the next rival grow into the gap as its neighbour leaves.
                let gap = (0..i)
                    .filter_map(|j| {
                        departure(&s.runners[j]).map(|t| g.position(j).distance(p) + t * 1.1)
                    })
                    .fold(f32::INFINITY, f32::min);
                scale *= maze::rival_scale(gap);
            } else if !sweep && i != 0 {
                scale *= rivals::track_scale(p, pos, f.view.translation);
            }
            if scale < 0.002 {
                continue;
            }
            let runner_start = b.items.len();
            let angle = if s.arena == ArenaId::SweepFinal {
                p.x.atan2(p.z)
            } else {
                motion.yaw
            };
            if r.alive || i != 0 {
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
                        ArenaId::SymbolFloor | ArenaId::StarHunt | ArenaId::MemoryBridge => 0.05,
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
            }
            let (lift, roll) = if r.alive {
                (0., 0.)
            } else if i == 0 {
                let age = g.elapsed.min(0.6);
                motion.jump = 1.;
                (-age * age * 4., -age * 2.6)
            } else {
                // Keep the last running pose. A short hop shrinks into the
                // point of elimination without crossing into another lane.
                let tilt = if r.id.is_multiple_of(2) { 0.42 } else { -0.42 };
                (0.74 * exit * (1. - exit), tilt * exit)
            };
            b.at(
                p + Vec3::Y * lift,
                Quat::from_rotation_y(angle) * Quat::from_rotation_z(roll),
            );
            b.suit(
                Pose {
                    number: r.id,
                    accent,
                    motion,
                    sweep,
                    sport: Some(s.arena),
                    throwing: s
                        .toss_state()
                        .filter(|t| i == 0 && (t.can_throw || t.ball.is_some()))
                        .map(|t| t.flight),
                    win: if r.finished || (s.outcome == RoundOutcome::Champion && i == 0) {
                        1.
                    } else {
                        0.
                    },
                    mark: (i == 0 && !matches!(s.arena, ArenaId::BalloonPop | ArenaId::TowerStack))
                        .then_some(f.view.rotation),
                },
                &slot.look,
            );
            if r.rescue_ticks > 0 {
                b.ball(v(0., 2.45, 0.), v(0.7, 0.26, 0.51), YELLOW);
                for dx in [-0.45, 0.45] {
                    b.ball(v(dx, 2.59, 0.), v(0.52, 0.06, 0.52), MINT);
                }
            }
            if scale < 1. {
                for item in &mut b.items[runner_start..] {
                    item.tr.translation = p + (item.tr.translation - p) * scale;
                    item.tr.scale *= scale;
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
                unlit: matches!(item.tint, MINT | 0xffeb00 | 0xffd735)
                    || track::luminous(item.tint),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lava_panels_follow_the_lane_at_both_faces_and_stay_visible_during_contact() {
        for variant in 0..3 {
            let mut game =
                rules::Session::training(ArenaId::LavaRise, rules::Difficulty::Pro, 41, variant);
            let walls = |s: &rules::Session| {
                s.parts()
                    .into_iter()
                    .filter(|p| p.kind == PartKind::Wall)
                    .collect::<Vec<_>>()
            };
            let first = walls(&game);
            assert!(!first.is_empty());
            for wall in &first {
                let mesh = stadium::barrier(&game, *wall);
                let vertices = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                let p = Vec3::from(wall.center);
                let (cx, _) = game.track(-p.z);
                for &vertex in &vertices[..24] {
                    let point = p + Vec3::from(vertex);
                    let (x, y) = game.track(-point.z);
                    let d = point.x - x - (p.x - cx);
                    assert!((d.abs() - wall.size[0] * 0.5).abs() < 1e-4);
                    assert!(
                        (point.y - y).abs() < 1e-4 || (point.y - y - wall.size[1]).abs() < 1e-4
                    );
                }
                let clearance = wall.size[2] * 0.5 + rules::AXIS_RADIUS;
                assert!(!wall_behind_runner(*wall, p - Vec3::Z * (clearance - 0.01)));
                assert!(wall_behind_runner(*wall, p - Vec3::Z * (clearance + 0.01)));
            }
            for _ in 0..240 {
                game.step(Default::default());
                for (wall, reference) in walls(&game).iter().zip(&first) {
                    assert_eq!(wall.size, reference.size);
                    assert_eq!(wall.center[2], reference.center[2]);
                }
            }
        }
    }

    #[test]
    fn interpolated_beam_stays_attached_to_pivot_in_both_directions() {
        for step in [0.04, -0.04] {
            let current = Part {
                kind: PartKind::Beam,
                center: [2.5, 0.21, 0.],
                size: [5., 0.3, 0.3],
                yaw: 0.,
            };
            let sample = sweep_part(current, step * 0.5);
            let pivot =
                Vec3::from(sample.center) - Quat::from_rotation_y(sample.yaw) * Vec3::X * 2.5;
            assert!(pivot.distance(Vec3::Y * 0.21) < 1e-5);
            assert!(sample.center[2] * step < 0.);
        }
    }

    #[test]
    fn decorated_beam_fills_the_collision_cylinder() {
        let mut items = Vec::new();
        let beam = Part {
            kind: PartKind::Beam,
            center: [2.5, 0.21, 0.],
            size: [5., 0.3, 0.3],
            yaw: 0.,
        };
        Brush {
            items: &mut items,
            base: Vec3::ZERO,
            q: ID,
        }
        .part(beam, Vec3::ZERO, false);
        let mut end = 0.;
        for item in items {
            assert!(item.mesh == Drum && item.tint != 0);
            assert_eq!(item.tr.scale.x, 0.3);
            assert_eq!(item.tr.scale.z, 0.3);
            assert!((item.tr.translation.x - item.tr.scale.y * 0.5 - end).abs() < 1e-5);
            end += item.tr.scale.y;
        }
        assert!((end - 5.).abs() < 1e-5);
    }

    #[test]
    fn circle_jump_keeps_both_soles_at_physics_height() {
        let mut items = Vec::new();
        let mut motion = Motion::default();
        motion.advance(0.1, Vec3::ZERO, 0.81);
        Brush {
            items: &mut items,
            base: Vec3::Y * 0.81,
            q: ID,
        }
        .suit(
            Pose {
                number: 17,
                accent: YELLOW,
                motion,
                sweep: true,
                sport: None,
                throwing: None,
                win: 0.,
                mark: Some(ID),
            },
            &Look::default(),
        );
        let shoes = items
            .iter()
            .filter(|item| item.tr.scale == Vec3::new(0.26, 0.18, 0.32));
        assert_eq!(shoes.clone().count(), 2);
        for item in shoes {
            let t = item.tr;
            assert!((t.translation.y - t.scale.y * 0.5 - 0.81).abs() < 1e-5);
            assert!((t.translation.x.abs() + t.scale.x * 0.5 - 0.28).abs() < 1e-5);
        }
    }
}
