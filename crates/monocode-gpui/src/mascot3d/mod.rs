//! Monocode's mascots in 3D: the same 8×8 sprites as the 2D monos, built
//! from cubes and drawn by [`crate::pixel3d`], with props around them.
//!
//! From the front a mascot looks as it does in 2D; the cubes give it depth,
//! so it can turn, flip, squash and fly apart. A [`Scene`] is one frame: the
//! mascot's [`Pose`] and the props placed around it. An [`acts::Act`] makes a
//! scene for any moment of a loop, and plays on every mascot.
//!
//! Coordinates are stage pixels: x to the right, y down, z toward the
//! viewer. The mascot stands on y = 0, its middle at x = 0, and is 32 high.
pub(crate) mod acts;
mod decal;
pub(crate) mod kit;
pub(crate) mod props;
mod voxel;

use crate::monos::sprite::{self as art, tone};
use crate::pixel3d::raster::{Cell, Raster, Shading};
use crate::pixel3d::voxels::{Affine, around, chain, rot_x, rot_y, rot_z, scale, translate};
use decal::{Dot, cells, stamp};
use gpui::{Hsla, hsla, rgb};
use kit::{Ink, Prop};
use std::sync::LazyLock;
use voxel::{
    CUBE, Cube, Dir, Face, GLINT, HEART, Model, PAINTED, PUPIL, SHADOW, SOCKET, SPOT, STAR, Shape,
};

/// The stage every scene draws into.
pub(crate) const WIDTH: usize = 96;
pub(crate) const HEIGHT: usize = 72;
/// Where the stage's (0, 0) lands: the middle of the ground.
const OX: f64 = 48.;
const OY: f64 = GROUND;
/// The stage's row of the ground.
pub(crate) const GROUND: f64 = 62.;
/// The camera looks down a little, so the tops of the cubes show.
const TILT: f64 = 0.28;
/// The middle of the mascot, for flips and the scatter.
const MIDDLE: [f64; 3] = [0., -4. * CUBE, 0.];

/// How the eyes look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Eyes {
    /// Open; the glint moves with a look (-1 to 1 left to right, up to down).
    Open { look: (f32, f32) },
    /// Shut for a blink.
    Blink,
    /// Shut, asleep or content.
    Closed,
    /// Crossed out: dizzy, broken.
    Crossed,
    /// Smiling `^ ^`.
    Happy,
    /// Half shut: concentrating.
    Focused,
    /// Round `O O`: surprised.
    Wide,
    /// In love with it.
    Hearts,
    /// Dazzled.
    Stars,
}

impl Eyes {
    pub(crate) const OPEN: Eyes = Eyes::Open { look: (0., 0.) };

    pub(crate) fn look(x: f32, y: f32) -> Eyes {
        Eyes::Open { look: (x, y) }
    }
}

/// The mascot in one frame. Angles are in radians, distances in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    /// The turn around the up axis; positive turns the face to the right.
    pub yaw: f64,
    /// A forward roll around the middle; 2π is a full flip.
    pub pitch: f64,
    /// A lean to the side, around the feet; positive leans right.
    pub roll: f64,
    /// The mascot moved (a hop is a negative y; z comes toward the viewer).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Squashed (positive) or stretched (negative), kept on the ground; the
    /// width changes the other way.
    pub squash: f64,
    /// The whole mascot larger or smaller, from the ground (0 hides it).
    pub size: f64,
    /// The sprite's second frame: the open mouth, the other step.
    pub talk: bool,
    pub eyes: Eyes,
    /// 0 is whole; at 1 the cubes fly about a third of the mascot apart.
    pub scatter: f64,
    /// A wave through the cubes, left to right: its height and its phase.
    pub ripple: f64,
    pub ripple_phase: f64,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            yaw: 0.,
            pitch: 0.,
            roll: 0.,
            x: 0.,
            y: 0.,
            z: 0.,
            squash: 0.,
            size: 1.,
            talk: false,
            eyes: Eyes::OPEN,
            scatter: 0.,
            ripple: 0.,
            ripple_phase: 0.,
        }
    }
}

/// A prop placed on the stage.
#[derive(Clone, Copy)]
pub(crate) struct Item {
    pub prop: &'static Prop,
    /// Where the prop's origin goes.
    pub at: [f64; 3],
    /// Its turns: around the up axis, forward, and sideways (applied last
    /// to first: roll, then pitch, then yaw).
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub size: f64,
    /// Moves with the mascot: its steps, hops, leans, turns and size.
    pub held: bool,
    /// A colour for the prop's first ink: a book's cover, confetti.
    pub tint: Option<u32>,
    /// Mirror the prop, left for right: a train that goes left.
    pub flip: bool,
}

/// `prop` at the stage's origin, upright, its own size.
pub(crate) fn place(prop: &'static Prop) -> Item {
    Item {
        prop,
        at: [0., 0., 0.],
        yaw: 0.,
        pitch: 0.,
        roll: 0.,
        size: 1.,
        held: false,
        tint: None,
        flip: false,
    }
}

impl Item {
    pub(crate) fn at(self, x: f64, y: f64, z: f64) -> Self {
        Self {
            at: [x, y, z],
            ..self
        }
    }
    pub(crate) fn yaw(self, yaw: f64) -> Self {
        Self { yaw, ..self }
    }
    pub(crate) fn pitch(self, pitch: f64) -> Self {
        Self { pitch, ..self }
    }
    pub(crate) fn roll(self, roll: f64) -> Self {
        Self { roll, ..self }
    }
    pub(crate) fn size(self, size: f64) -> Self {
        Self { size, ..self }
    }
    pub(crate) fn held(self) -> Self {
        Self { held: true, ..self }
    }
    pub(crate) fn tint(self, color: u32) -> Self {
        Self {
            tint: Some(color),
            ..self
        }
    }
    /// The prop as in a mirror, left for right.
    pub(crate) fn flipped(self) -> Self {
        Self {
            flip: !self.flip,
            ..self
        }
    }
}

/// One frame of an act: the mascot and the props around it.
#[derive(Clone)]
pub(crate) struct Scene {
    pub pose: Pose,
    pub items: Vec<Item>,
    /// Draw the mascot's shadow on the ground.
    pub shadow: bool,
    /// Everything larger or smaller around the middle of the ground: the
    /// stage pops the scene in and out with it.
    pub zoom: f64,
    /// How fast the mascot travels to the right, in stage pixels a second
    /// of the act's clock (0: it stays in its place). The stage moves the
    /// mascot this fast along the composer, so the act shows only its gait:
    /// no ground runs by under it.
    pub pace: f64,
}

impl Scene {
    pub(crate) fn new(pose: Pose) -> Self {
        Self {
            pose,
            items: Vec::new(),
            shadow: true,
            zoom: 1.,
            pace: 0.,
        }
    }
    /// The scene in a mirror, left for right: a mascot that runs to the
    /// right runs to the left. Its glints stay where the light puts them.
    pub(crate) fn mirrored(mut self) -> Self {
        let pose = &mut self.pose;
        pose.x = -pose.x;
        pose.yaw = -pose.yaw;
        pose.roll = -pose.roll;
        if let Eyes::Open { look } = pose.eyes {
            pose.eyes = Eyes::look(-look.0, look.1);
        }
        for item in &mut self.items {
            item.at[0] = -item.at[0];
            item.yaw = -item.yaw;
            item.roll = -item.roll;
            item.flip = !item.flip;
        }
        self
    }
    pub(crate) fn with(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }
    pub(crate) fn with_all(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.items.extend(items);
        self
    }
}

/// A scene between `from` and `to`, `e` of the way (0 to 1), so one act
/// flows into the next: the mascot moves from one pose to the other, the old
/// props shrink away in the first half, and the new props grow in the
/// second. A blink hides the change of eyes.
pub(crate) fn blend(from: &Scene, to: &Scene, e: f64) -> Scene {
    use std::f64::consts::{PI, TAU};
    let e = e.clamp(0., 1.);
    let lerp = |a: f64, b: f64| a + (b - a) * e;
    // The short way round: a whole flip is no turn.
    let turn = |a: f64, b: f64| a + ((b - a + PI).rem_euclid(TAU) - PI) * e;
    let (a, b) = (&from.pose, &to.pose);
    let (out, into) = ((1. - 2. * e).max(0.), (2. * e - 1.).max(0.));
    let first = e < 0.5;
    // The old ripple dies down before the new one starts, so its phase can
    // change unseen.
    let (ripple, ripple_phase) = if first {
        (a.ripple * out, a.ripple_phase)
    } else {
        (b.ripple * into, b.ripple_phase)
    };
    let pose = Pose {
        yaw: turn(a.yaw, b.yaw),
        pitch: turn(a.pitch, b.pitch),
        roll: turn(a.roll, b.roll),
        x: lerp(a.x, b.x),
        y: lerp(a.y, b.y),
        z: lerp(a.z, b.z),
        squash: lerp(a.squash, b.squash),
        size: lerp(a.size, b.size),
        talk: if first { a.talk } else { b.talk },
        eyes: if (0.35..0.65).contains(&e) {
            Eyes::Blink
        } else if first {
            a.eyes
        } else {
            b.eyes
        },
        scatter: lerp(a.scatter, b.scatter),
        ripple,
        ripple_phase,
    };
    let sized = |items: &[Item], k: f64| {
        let k = acts::ease(k);
        items
            .iter()
            .map(move |item| Item {
                size: item.size * k,
                ..*item
            })
            .collect::<Vec<_>>()
    };
    let mut items = sized(&from.items, out);
    items.extend(sized(&to.items, into));
    Scene {
        pose,
        items,
        shadow: if first { from.shadow } else { to.shadow },
        zoom: lerp(from.zoom, to.zoom),
        pace: if first { from.pace } else { to.pace },
    }
}

/// Where a mascot's parts are, for props that sit on it: glasses on the
/// eyes, a hat on the top.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Figure {
    /// The top of the highest cube (negative: above the ground).
    pub top: f64,
    /// The height of the eyes' middle.
    pub eyes: f64,
    /// The x of the eyes' middle.
    pub eyes_x: f64,
    /// The front of the face.
    pub front: f64,
    /// Half the width of the widest row.
    pub half_width: f64,
}

static MODELS: LazyLock<Vec<Model>> =
    LazyLock::new(|| art::sprites().iter().map(Model::build).collect());

fn model(name: &str) -> &'static Model {
    let name = &art::sprite(name).name;
    MODELS
        .iter()
        .find(|model| &model.name == name)
        .expect("every sprite is built")
}

/// Where the parts of mascot `name` are.
pub(crate) fn figure(name: &str) -> Figure {
    let shape = &model(name).rest;
    let top = shape
        .cubes
        .iter()
        .map(|c| c.center[1] - CUBE / 2.)
        .fold(0., f64::min);
    let half_width = shape
        .cubes
        .iter()
        .map(|c| c.center[0].abs() + CUBE / 2.)
        .fold(0., f64::max);
    let count = shape.eyes.len().max(1) as f64;
    let (eyes_x, eyes) = shape.eyes.iter().fold((0., 0.), |(x, y), eye| {
        (x + eye.pupil.at[0] / count, y + eye.pupil.at[1] / count)
    });
    Figure {
        top,
        eyes: if shape.eyes.is_empty() {
            top / 2.
        } else {
            eyes
        },
        eyes_x,
        front: shape
            .eyes
            .iter()
            .map(|eye| eye.pupil.at[2])
            .reduce(f64::max)
            .unwrap_or(CUBE * 1.5),
        half_width,
    }
}

/// The view: the camera's tilt, and the scene's zoom.
fn view(zoom: f64) -> Affine {
    chain(&[rot_x(TILT), scale(zoom, zoom, zoom)])
}

/// The mascot's place, turn and size, without its own flips and squash:
/// what a held prop follows.
fn carry(pose: &Pose, zoom: f64) -> Affine {
    chain(&[
        view(zoom),
        translate(pose.x, pose.y, pose.z),
        rot_z(pose.roll),
        rot_y(pose.yaw),
        scale(pose.size, pose.size, pose.size),
    ])
}

/// The whole mascot's transform.
fn body(pose: &Pose, zoom: f64) -> Affine {
    let stretch = 1. + pose.squash * 0.5;
    chain(&[
        carry(pose, zoom),
        around(MIDDLE[0], MIDDLE[1], MIDDLE[2], rot_x(-pose.pitch)),
        scale(stretch, 1. - pose.squash, stretch),
    ])
}

/// A steady pseudo-random number in [-1, 1] for a cube.
fn jitter(center: [f64; 3], salt: f64) -> f64 {
    let v =
        (center[0] * 12.9898 + center[1] * 78.233 + center[2] * 37.719 + salt).sin() * 43758.5453;
    (v - v.floor()) * 2. - 1.
}

/// One cube's transform: the body's, then the scatter and the ripple.
fn cube(body: &Affine, center: [f64; 3], column: usize, pose: &Pose) -> Affine {
    let lift = (pose.ripple * (pose.ripple_phase - column as f64 * 0.9).sin()).max(0.);
    if pose.scatter == 0. {
        return chain(&[*body, translate(0., -lift, 0.)]);
    }
    // Out from the middle of the ground, so no cube goes down through it.
    let out = [
        center[0] + jitter(center, 1.) * 6.,
        center[1] + jitter(center, 2.) * 4. - 6.,
        center[2] + jitter(center, 3.) * 6.,
    ];
    let length = out.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.);
    let s = pose.scatter * 12. / length;
    let [cx, cy, cz] = center;
    let tumble = chain(&[
        rot_x(jitter(center, 4.) * pose.scatter * 3.),
        rot_y(jitter(center, 5.) * pose.scatter * 3.),
    ]);
    chain(&[
        *body,
        translate(out[0] * s, out[1] * s - lift, out[2] * s),
        around(cx, cy, cz, tumble),
    ])
}

/// Splats the faces of `cube` (`size` pixels a side) that turn toward the
/// viewer; `offset` is added to each face's material.
fn draw_cube(raster: &mut Raster, m: &Affine, cube: &Cube, size: f64, offset: u8) {
    // Two points a pixel cover a face at any angle. They sit a quarter
    // pixel inside the pixels of an upright face, never on a pixel's edge,
    // so the smallest turn does not move them to the next pixel. They also
    // keep off the face's edges, where two faces would tie and flicker.
    // A prop scaled well up needs more points. A small stretch (a breath,
    // a squash) keeps the count, or the points would move each frame.
    let stretch = (0..3)
        .map(|c| (m[c] * m[c] + m[3 + c] * m[3 + c] + m[6 + c] * m[6 + c]).sqrt())
        .fold(1., f64::max);
    let stretch = if stretch < 1.3 { 1. } else { stretch };
    let steps = (size * stretch * 2.).ceil().max(2.) as usize;
    let half = size / 2.;
    for face in &cube.faces {
        // A face seen edge-on (or from behind) shows nothing; its points
        // would only fall on pixel edges and flicker.
        let n = face.dir.normal();
        if m[6] * n[0] + m[7] * n[1] + m[8] * n[2] < 0.02 {
            continue;
        }
        let (u, v) = face.dir.tangents();
        let base = [
            cube.center[0] + n[0] * half,
            cube.center[1] + n[1] * half,
            cube.center[2] + n[2] * half,
        ];
        for i in 0..steps {
            let a = ((i as f64 + 0.5) / steps as f64 - 0.5) * size;
            for j in 0..steps {
                let b = ((j as f64 + 0.5) / steps as f64 - 0.5) * size;
                raster.splat(
                    m,
                    base[0] + u[0] * a + v[0] * b,
                    base[1] + u[1] * a + v[1] * b,
                    base[2] + u[2] * a + v[2] * b,
                    n[0],
                    n[1],
                    n[2],
                    face.material + offset,
                );
            }
        }
    }
}

/// The drawing on a shut eye's lid: as large as the eye (3 × 3), except
/// hearts and stars, which are larger.
fn lid_drawing(eyes: Eyes) -> &'static [&'static str] {
    match eyes {
        Eyes::Crossed => &["#.#", ".#.", "#.#"],
        Eyes::Happy => &[".#.", "#.#", "..."],
        Eyes::Focused => &["...", "o##", "###"],
        Eyes::Wide => &["###", "#.#", "###"],
        Eyes::Hearts => &[".h.h.", "hhhhh", ".hhh.", "..h.."],
        Eyes::Stars => &["..s..", ".sss.", "sssss", ".sss.", "..s.."],
        _ => &["...", "###", "..."],
    }
}

fn draw_mascot(shape: &Shape, pose: &Pose, zoom: f64, raster: &mut Raster) {
    let body = body(pose, zoom);
    for c in &shape.cubes {
        draw_cube(raster, &cube(&body, c.center, c.column, pose), c, CUBE, 0);
    }
    // Eyes and spots show on a whole mascot only.
    if pose.scatter > 0.05 {
        return;
    }
    let side = CUBE as usize;
    for eye in &shape.eyes {
        let m = cube(&body, eye.pupil.at, eye.column, pose);
        if let Eyes::Open { look } = pose.eyes {
            // As in 2D: the glint sits top left at rest and moves inside
            // the eye with a look.
            let glance = |look: f32| {
                let look = look.clamp(-1., 1.);
                let at = 0.225 + if look >= 0. { look * 0.9 } else { look * 0.225 };
                ((at / 1.5 * CUBE as f32) as usize).min(side - 1)
            };
            let glint: Dot = (glance(look.0), glance(look.1), GLINT);
            stamp(raster, &m, &eye.pupil, (side, side), [glint]);
            continue;
        }
        // A lid fills the eye, with the drawing on it.
        let lid = Cube {
            center: [eye.lid.at[0], eye.lid.at[1], eye.lid.at[2] - CUBE / 2.],
            column: eye.column,
            faces: vec![Face {
                dir: Dir::Front,
                material: eye.skin,
            }],
        };
        draw_cube(raster, &m, &lid, CUBE, 0);
        let (size, dots) = cells(lid_drawing(pose.eyes), |ch| match ch {
            '#' => Some(PUPIL),
            'o' => Some(GLINT),
            'h' => Some(HEART),
            's' => Some(STAR),
            _ => None,
        });
        stamp(raster, &m, &eye.lid, size, dots);
    }
    for spot in &shape.spots {
        let m = cube(&body, spot.pin.at, spot.column, pose);
        let (w, h) = spot.size;
        let material = spot.material;
        let dots = (0..h).flat_map(|y| (0..w).map(move |x| (x, y, material)));
        stamp(raster, &m, &spot.pin, spot.size, dots);
    }
}

/// A soft shadow on the ground under the mascot, smaller as it rises.
fn draw_shadow(pose: &Pose, half_width: f64, zoom: f64, raster: &mut Raster) {
    let rise = (-pose.y).max(0.);
    let k = (1. - rise / 48.).clamp(0.4, 1.) * pose.size;
    let (rx, rz) = ((half_width + 2.) * k, 7. * k);
    // Pushed back in depth only, so it never covers the feet or a prop.
    let m = chain(&[
        translate(0., 0., -40.),
        view(zoom),
        translate(pose.x, 0.05, pose.z),
    ]);
    let step = 0.45;
    let mut x = -rx;
    while x <= rx {
        let mut z = -rz;
        while z <= rz {
            if (x / rx).powi(2) + (z / rz).powi(2) <= 1. {
                raster.splat(&m, x, 0., z, 0., -1., 0., SHADOW);
            }
            z += step;
        }
        x += step;
    }
}

/// One drawn frame: a colour (or nothing) per pixel, row by row.
pub(crate) struct Frame {
    pub cells: Vec<Option<Hsla>>,
}

/// Four tones, lit to dark, for the sides and the front of a colour, and
/// for its top, one step lighter.
fn ramps(color: Hsla) -> [[Hsla; 4]; 2] {
    [
        [
            tone(color, 0.16),
            color,
            tone(color, -0.16),
            tone(color, -0.3),
        ],
        [
            tone(color, 0.3),
            tone(color, 0.18),
            color,
            tone(color, -0.16),
        ],
    ]
}

/// Draws mascot `name` alone, in `pose`, in the project's `color`.
#[allow(dead_code)]
pub(crate) fn render(name: &str, pose: &Pose, color: u32) -> Frame {
    render_scene(name, &Scene::new(*pose), color)
}

/// Draws `scene` with mascot `name` in the project's `color`. The body's
/// front is that exact colour, as the 2D runner draws it.
pub(crate) fn render_scene(name: &str, scene: &Scene, color: u32) -> Frame {
    let model = model(name);
    let pose = &scene.pose;
    let base: Hsla = rgb(color).into();
    let flat = |color: u32| [rgb(color).into(); 4];
    let mut palette: Vec<[Hsla; 4]> = vec![
        flat(model.pupil),
        flat(0xc9ccc3),
        flat(0x1d2326),
        flat(0xf6ead0),
        flat(0xff5f8a),
        flat(0xffd84a),
        [hsla(0., 0., 0., 0.22); 4],
    ];
    debug_assert_eq!(palette.len(), PAINTED as usize);
    let mut lit_flat: Vec<u8> = vec![PUPIL, GLINT, SOCKET, SPOT, HEART, STAR, SHADOW];
    palette.extend(ramps(base));
    let mut raster = Raster::new(WIDTH, HEIGHT, OX, OY);
    if scene.zoom <= 0. {
        return Frame {
            cells: vec![None; WIDTH * HEIGHT],
        };
    }
    if scene.shadow && pose.size > 0. {
        draw_shadow(pose, figure(name).half_width, scene.zoom, &mut raster);
    }
    if pose.size > 0. {
        draw_mascot(
            if pose.talk { &model.talk } else { &model.rest },
            pose,
            scene.zoom,
            &mut raster,
        );
    }
    // Items of one prop and tint share their colours.
    let mut offsets: Vec<(*const Prop, Option<u32>, u8)> = Vec::new();
    for item in &scene.items {
        if item.size < 0.01 {
            continue;
        }
        let key = (item.prop as *const Prop, item.tint);
        let known = offsets
            .iter()
            .find(|(prop, tint, _)| (*prop, *tint) == key)
            .map(|(_, _, offset)| *offset);
        let offset = match known {
            Some(offset) => offset as usize,
            None if palette.len() + item.prop.inks.len() * 2 > u8::MAX as usize => continue,
            None => {
                offsets.push((key.0, key.1, palette.len() as u8));
                palette.len()
            }
        };
        for (k, ink) in item
            .prop
            .inks
            .iter()
            .enumerate()
            .filter(|_| known.is_none())
        {
            let ink = match (k, item.tint, *ink) {
                (0, Some(color), Ink::Glow(_)) => Ink::Glow(color),
                (0, Some(color), _) => Ink::Fixed(color),
                (_, _, ink) => ink,
            };
            match ink {
                Ink::Fixed(color) => palette.extend(ramps(rgb(color).into())),
                Ink::Body(t) => palette.extend(ramps(tone(base, t))),
                Ink::Glow(color) => {
                    palette.extend([flat(color), flat(color)]);
                    let at = (offset + 2 * k) as u8;
                    lit_flat.extend([at, at + 1]);
                }
            }
        }
        let place = chain(&[
            if item.held {
                carry(pose, scene.zoom)
            } else {
                view(scene.zoom)
            },
            translate(item.at[0], item.at[1], item.at[2]),
            rot_y(item.yaw),
            rot_x(item.pitch),
            rot_z(item.roll),
            scale(
                if item.flip { -item.size } else { item.size },
                item.size,
                item.size,
            ),
        ]);
        for c in &item.prop.cubes {
            draw_cube(&mut raster, &place, c, item.prop.cube, offset as u8);
        }
    }
    let cells = raster.shade(&Shading {
        flat: &lit_flat,
        no_outline: &[SHADOW],
        // A cube face seen nearly edge-on drops faster than 2.2 a pixel.
        edge_gap: 4.5,
    });
    let outline_dark: Hsla = rgb(0x1e1a24).into();
    let outline_light: Hsla = rgb(0x3a3442).into();
    Frame {
        cells: cells
            .into_iter()
            .map(|cell| match cell {
                Cell::Empty => None,
                Cell::Shaded(m, tone) => Some(palette[m as usize][tone as usize]),
                Cell::Flat(m) => Some(palette[m as usize][0]),
                Cell::OutlineDark => Some(outline_dark),
                Cell::OutlineLight => Some(outline_light),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
