//! Builds a mascot from its 8×8 sprite: every filled pixel becomes a stack
//! of cubes, front to back, so from the front the figure is the sprite.
//!
//! An eye is a cube with a dark front, flush with the face, as in 2D. Other
//! holes inside the figure (a mouth, a nose) become sockets one cube deep
//! with a dark floor.
//!
//! The dino's sprite is a side view, so [`dino`] builds it by hand: in 3D
//! it faces the viewer as the others do.
use super::decal::Pin;
use crate::monos::sprite::{self as art, Sprite};
use std::collections::{HashMap, HashSet, VecDeque};

/// Frame pixels per sprite pixel. The props keep their own sizes.
pub(crate) const CUBE: f64 = 3.;
/// Cubes from the middle to the front (and to the back).
const HALF: i32 = 1;

/// Flat materials, the same in every model.
pub(crate) const PUPIL: u8 = 0;
pub(crate) const GLINT: u8 = 1;
pub(crate) const SOCKET: u8 = 2;
pub(crate) const SPOT: u8 = 3;
pub(crate) const HEART: u8 = 4;
pub(crate) const STAR: u8 = 5;
pub(crate) const SHADOW: u8 = 6;
/// The body, in the project's colour as the 2D runner draws it: `PAINTED`
/// on its sides and front, `PAINTED + 1` on top. The props' inks follow.
pub(crate) const PAINTED: u8 = 7;

/// A cube face: which way it faces and its material.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub dir: Dir,
    pub material: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    Right,
    Left,
    Down,
    Up,
    Front,
    Back,
}

impl Dir {
    pub(crate) const ALL: [Dir; 6] = [
        Dir::Right,
        Dir::Left,
        Dir::Down,
        Dir::Up,
        Dir::Front,
        Dir::Back,
    ];

    pub(crate) fn normal(self) -> [f64; 3] {
        match self {
            Dir::Right => [1., 0., 0.],
            Dir::Left => [-1., 0., 0.],
            Dir::Down => [0., 1., 0.],
            Dir::Up => [0., -1., 0.],
            Dir::Front => [0., 0., 1.],
            Dir::Back => [0., 0., -1.],
        }
    }

    /// The two directions along the face.
    pub(crate) fn tangents(self) -> ([f64; 3], [f64; 3]) {
        match self {
            Dir::Right | Dir::Left => ([0., 1., 0.], [0., 0., 1.]),
            Dir::Down | Dir::Up => ([1., 0., 0.], [0., 0., 1.]),
            Dir::Front | Dir::Back => ([1., 0., 0.], [0., 1., 0.]),
        }
    }

    pub(crate) fn step(self) -> (i32, i32, i32) {
        match self {
            Dir::Right => (1, 0, 0),
            Dir::Left => (-1, 0, 0),
            Dir::Down => (0, 1, 0),
            Dir::Up => (0, -1, 0),
            Dir::Front => (0, 0, 1),
            Dir::Back => (0, 0, -1),
        }
    }
}

/// One cube: its centre, the sprite column it belongs to, and the faces
/// that show (a face against another cube never shows).
#[derive(Clone, Debug)]
pub(crate) struct Cube {
    pub center: [f64; 3],
    pub column: usize,
    pub faces: Vec<Face>,
}

/// An eye socket.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eye {
    /// The pupil at the bottom of the socket.
    pub pupil: Pin,
    /// The front of the lid that fills the socket when the eye shuts.
    pub lid: Pin,
    /// The lid's material.
    pub skin: u8,
    pub column: usize,
}

/// A spot painted on the front: the mushroom's cap, the dino's nostrils.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub pin: Pin,
    pub size: (usize, usize),
    pub column: usize,
    pub material: u8,
}

/// One sprite frame, built.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shape {
    pub cubes: Vec<Cube>,
    pub eyes: Vec<Eye>,
    pub spots: Vec<Spot>,
}

/// A mascot, built: its rest and talk frames.
pub(crate) struct Model {
    pub name: String,
    pub rest: Shape,
    pub talk: Shape,
    pub pupil: u32,
}

/// The centre of sprite pixel (x, y) at depth `layer` (0 is the middle).
fn center(x: usize, y: usize, layer: i32) -> [f64; 3] {
    [
        (x as f64 - 3.5) * CUBE,
        (y as f64 - 7.5) * CUBE,
        layer as f64 * CUBE,
    ]
}

impl Model {
    pub(crate) fn build(sprite: &Sprite) -> Self {
        let (rest, talk) = if sprite.name == "dino" {
            (dino(false), dino(true))
        } else {
            (
                shape(sprite, &sprite.rest, &sprite.eyes[0], 0.),
                shape(sprite, &sprite.talk, &sprite.eyes[1], 1.),
            )
        };
        Self {
            name: sprite.name.clone(),
            rest,
            talk,
            pupil: art::pupil(&sprite.name),
        }
    }
}

fn shape(sprite: &Sprite, rows: &[String], eyes: &[[u32; 2]], spot_shift: f32) -> Shape {
    const N: i32 = 8;
    let is_eye = |x: i32, y: i32| {
        eyes.iter()
            .any(|&[ex, ey]| ex as i32 == x && ey as i32 == y)
    };
    let filled = |x: i32, y: i32| {
        (0..N).contains(&x)
            && (0..N).contains(&y)
            && rows[y as usize].as_bytes().get(x as usize) == Some(&b'#')
    };
    // Eyes are holes in the sprite, but cubes here.
    let solid = |x: i32, y: i32| filled(x, y) || is_eye(x, y);
    // Empty pixels that reach the edge (diagonal steps count) are outside;
    // the others are holes in the figure: mouths and noses.
    let mut outside = HashSet::new();
    let mut queue = VecDeque::new();
    for y in -1..=N {
        for x in -1..=N {
            if !(0..N).contains(&x) || !(0..N).contains(&y) {
                outside.insert((x, y));
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let next = (x + dx, y + dy);
                if (0..N).contains(&next.0)
                    && (0..N).contains(&next.1)
                    && !solid(next.0, next.1)
                    && outside.insert(next)
                {
                    queue.push_back(next);
                }
            }
        }
    }
    // Every cube, and the cubes whose front is special: eyes and the floors
    // of sockets.
    let mut cubes: Vec<((i32, i32, i32), u8)> = Vec::new();
    let mut fronts = HashMap::new();
    let mut shape = Shape::default();
    for y in 0..N {
        for x in 0..N {
            let hole = !solid(x, y) && !outside.contains(&(x, y));
            if !solid(x, y) && !hole {
                continue;
            }
            // One colour, as the 2D runner draws every pixel.
            let material = PAINTED;
            // A socket has no front cube.
            let front = if hole { HALF - 1 } else { HALF };
            for layer in -HALF..=front {
                cubes.push(((x, y, layer), material));
            }
            if hole {
                fronts.insert((x, y, front), SOCKET);
            } else if is_eye(x, y) {
                fronts.insert((x, y, front), PUPIL);
                shape.eyes.push(eye(x, y, front));
            }
        }
    }
    shape.cubes = assemble(&cubes, &fronts);
    if sprite.name == "mushroom" {
        for (sx, sy, w, h) in art::MUSHROOM_SPOTS {
            let (cx, cy) = (sx + w / 2., sy + spot_shift + h / 2.);
            let (column, row) = (cx.floor() as i32, cy.floor() as i32);
            if !filled(column, row) {
                continue;
            }
            let z = (HALF as f64 + 0.5) * CUBE;
            shape.spots.push(Spot {
                pin: Pin {
                    at: [(cx as f64 - 4.) * CUBE, (cy as f64 - 8.) * CUBE, z],
                    normal: [0., 0., 1.],
                },
                size: (
                    ((w as f64 * CUBE).round() as usize).max(1),
                    ((h as f64 * CUBE).round() as usize).max(1),
                ),
                column: column as usize,
                material: SPOT,
            });
        }
    }
    shape
}

/// The eye whose cube is sprite pixel (x, y) at depth `layer`: the pupil on
/// the cube's front, and the lid just in front of it.
fn eye(x: i32, y: i32, layer: i32) -> Eye {
    let [cx, cy, cz] = center(x as usize, y as usize, layer);
    let face = cz + CUBE / 2.;
    Eye {
        pupil: Pin {
            at: [cx, cy, face],
            normal: [0., 0., 1.],
        },
        lid: Pin {
            at: [cx, cy, face + 0.3],
            normal: [0., 0., 1.],
        },
        skin: PAINTED,
        column: x as usize,
    }
}

/// The cubes at `cubes` (sprite x, y and depth, with a material), each with
/// the faces that show. A front in `fronts` takes that material instead.
fn assemble(cubes: &[((i32, i32, i32), u8)], fronts: &HashMap<(i32, i32, i32), u8>) -> Vec<Cube> {
    let occupied: HashSet<(i32, i32, i32)> = cubes.iter().map(|(at, _)| *at).collect();
    cubes
        .iter()
        .map(|&((x, y, layer), material)| {
            let faces = Dir::ALL
                .into_iter()
                .filter(|dir| {
                    let (dx, dy, dz) = dir.step();
                    !occupied.contains(&(x + dx, y + dy, layer + dz))
                })
                .map(|dir| Face {
                    dir,
                    material: match dir {
                        Dir::Up => material + 1,
                        Dir::Front => fronts.get(&(x, y, layer)).copied().unwrap_or(material),
                        _ => material,
                    },
                })
                .collect();
            Cube {
                center: center(x as usize, y as usize, layer),
                column: x as usize,
                faces,
            }
        })
        .collect()
}

/// The dino in 3D. Its sprite is a side view: the snout to the right, one
/// eye, the tail to the left. Pushed into depth, that is a flat profile
/// with one eye on its front. So this builds the dino by hand, to face the
/// viewer as the other mascots do: a wide head with an eye at each side, a
/// snout that juts out under them, little arms, two legs, and the tail
/// behind. From the side it shows the sprite's outline: the head and snout
/// forward and up, the tail back and low. The talk frame opens the mouth
/// and takes a step, one leg forward and one back.
///
/// Cells are sprite pixels (x from the left, y from the top) and depth
/// layers (z toward the viewer). The eyes are on layer 1, as on the other
/// mascots, so the props that sit on a face fit it.
fn dino(talk: bool) -> Shape {
    let mut cubes: Vec<((i32, i32, i32), u8)> = Vec::new();
    let mut block = |from: [i32; 3], to: [i32; 3]| {
        for y in from[1]..=to[1] {
            for x in from[0]..=to[0] {
                for z in from[2]..=to[2] {
                    if !cubes.iter().any(|(at, _)| *at == (x, y, z)) {
                        cubes.push(((x, y, z), PAINTED));
                    }
                }
            }
        }
    };
    // The head, with a rounded top, over the front of the body.
    block([2, 0, -1], [5, 0, 1]);
    block([1, 1, -1], [6, 2, 1]);
    // The snout juts out two cubes under the eyes.
    block([2, 2, 2], [5, 3, 3]);
    // The neck, then the body, which sits back from the head.
    block([2, 3, -1], [5, 3, 1]);
    block([1, 3, -3], [6, 5, 0]);
    // Two little arms reach forward.
    block([0, 4, 0], [0, 4, 1]);
    block([7, 4, 0], [7, 4, 1]);
    // The tail, low and thinner toward its tip.
    block([3, 4, -4], [4, 5, -4]);
    block([3, 5, -5], [4, 5, -5]);
    // The legs, side by side, or a step: the left leg forward and the right
    // one back. A foot's toes point forward.
    let step = if talk { 1 } else { 0 };
    for (x, z) in [(1, step), (5, -step)] {
        block([x, 6, z - 2], [x + 1, 6, z - 1]);
        block([x, 7, z - 2], [x + 1, 7, z]);
    }
    let mut fronts = HashMap::new();
    let mut shape = Shape::default();
    for (x, y) in [(2, 1), (5, 1)] {
        fronts.insert((x, y, 1), PUPIL);
        shape.eyes.push(eye(x, y, 1));
    }
    // The open mouth: a dark gap across the snout's lower half.
    if talk {
        for x in 2..=5 {
            fronts.insert((x, 3, 3), SOCKET);
        }
    }
    shape.cubes = assemble(&cubes, &fronts);
    // Two nostrils on the snout's tip.
    let [_, y, z] = center(0, 2, 3);
    for x in [-2.5, 2.5] {
        shape.spots.push(Spot {
            pin: Pin {
                at: [x, y - 0.5, z + CUBE / 2.],
                normal: [0., 0., 1.],
            },
            size: (1, 1),
            column: if x < 0. { 3 } else { 4 },
            material: SOCKET,
        });
    }
    shape
}
