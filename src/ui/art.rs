//! Static engraving for the lock screen. Cached independently of all user data.
use super::paint::*;
use super::theme::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const DESIGN_WIDTH: f32 = 436.;
const DESIGN_HEIGHT: f32 = 680.;
const MAX_SCALE: f32 = 1.28;
const SKY: Color = Color::rgb(0x15254c);
const DEEP: Color = Color::rgb(0x0c162d);
const NIGHT_BLUE: Color = Color::rgb(0x1c3370);
const LAVENDER: Color = Color::rgb(0xa8bfff);
const LILAC: Color = Color::rgb(0x647df4);
const STEEL: Color = Color::rgb(0x415784);
const GLINT: Color = Color::rgb(0xe2eeff);
const AZURE: Color = Color::rgb(0x557eff);
const OBSIDIAN: Color = Color::rgb(0x0a1228);
const SHADOW: Color = Color::rgb(0x050d20);
const SLATE: Color = Color::rgb(0x263c71);
const INDIGO: Color = Color::rgb(0x2b47c5);
const GUIDE: Color = Color::rgb(0x506dbc);
const TICK: Color = Color::rgb(0xb8cbff);
const NUMERAL: Color = Color::rgb(0xf3f7ff);

pub fn plate(c: &Canvas) {
    const GLOW_STEPS: usize = 42;
    const HALO_RADIUS: f32 = 246.;
    const GHOST_RINGS: [f32; 3] = [184., 205., 239.];
    const FAINT: u8 = 38;
    const FINE: f32 = 0.75;
    const OFFSET: f32 = 0.49;
    const GLOW: u8 = 3;
    let bounds = c.bounds();
    let s = (bounds.w / DESIGN_WIDTH).min(bounds.h / DESIGN_HEIGHT).min(MAX_SCALE);
    let cx = bounds.cx();
    let cy = bounds.h * OFFSET;
    c.fade(bounds, SKY, DEEP);
    for step in (1..=GLOW_STEPS).rev() {
        let t = step as f32 / GLOW_STEPS as f32;
        let r = t * HALO_RADIUS * s;
        c.disc(circle(cx, cy, r), AZURE.alpha(GLOW));
    }
    for radius in GHOST_RINGS {
        c.ring(circle(cx, cy, radius * s), LAVENDER.alpha(FAINT), FINE * s);
    }
    waves(c, cx, cy, s);
    dial(c, cx, cy, s);
}

fn waves(c: &Canvas, cx: f32, cy: f32, s: f32) {
    const CURVES: usize = 36;
    const STEPS: usize = 132;
    const FREQ: f32 = 2.3;
    const PHASE: f32 = 1.4;
    const AMPLITUDE: f32 = 66.;
    const SPREAD: f32 = 126.;
    const LINE: f32 = 0.72;
    const FAINT: u8 = 79;
    const SOFT: u8 = 24;
    const OVERDRAW: f32 = 3.;
    let half = cx + OVERDRAW;
    let mut points = Vec::with_capacity(STEPS + 1);
    for n in 0..CURVES {
        points.clear();
        let t = n as f32 / CURVES as f32;
        for i in 0..=STEPS {
            let u = i as f32 / STEPS as f32 * BOTH - 1.;
            let y = (FREQ * u + t * PHASE).sin() * AMPLITUDE + (t - HALF) * SPREAD;
            points.push((cx + half * u, cy + y * s));
        }
        c.path(&points, LILAC.alpha(FAINT).mix(MINT.alpha(SOFT), t), LINE * s);
    }
}

fn polar(x: f32, y: f32, r: f32, angle: f32) -> Point {
    (x + r * angle.cos(), y + r * angle.sin())
}

fn dial(c: &Canvas, x: f32, y: f32, s: f32) {
    const SHADOW_LAYERS: usize = 12;
    const SHADOW_DISTANCE: f32 = 18.;
    const SHADOW_EXPAND: f32 = 1.7;
    const SHADOW_ALPHA: u8 = 16;
    const EDGE: f32 = 149.;
    const DIALS: &[(f32, Color, Color)] = &[
        (150., STEEL, OBSIDIAN),
        (148., NIGHT_BLUE, SHADOW),
        (144., LAVENDER, SLATE),
        (142., STEEL, OBSIDIAN),
        (135., OBSIDIAN, STEEL),
        (133., SKY, DEEP),
    ];
    const REFLECTION: &[(f32, Color, f32)] = &[
        (148., LAVENDER.alpha(82), 1.),
        (143., GLINT.alpha(122), 1.3),
        (139., GUIDE.alpha(128), 0.65),
        (134., OBSIDIAN, 1.3),
        (130., STEEL.alpha(140), 0.8),
        (98., STEEL.alpha(100), 0.8),
    ];
    const POINTER: [Point; 3] = [(-5., -160.), (5., -160.), (0., -152.)];
    let disk = |r| circle(x, y, r * s);
    for i in (1..=SHADOW_LAYERS).rev() {
        c.disc(
            circle(x, y + SHADOW_DISTANCE * s, (EDGE + i as f32 * SHADOW_EXPAND) * s),
            SHADOW.alpha(SHADOW_ALPHA),
        );
    }
    for &(r, a, b) in DIALS {
        c.metal(disk(r), a, b);
    }
    for &(r, color, width) in REFLECTION {
        c.ring(disk(r), color, width * s);
    }
    c.polygon(&POINTER.map(|(px, py)| (x + s * px, y + s * py)), MINT);
    scale(c, x, y, s);
    hub(c, x, y, s);
}

fn scale(c: &Canvas, x: f32, y: f32, s: f32) {
    const TICKS: usize = 100;
    const NUMBER_STEP: usize = 10;
    const MID: usize = 5;
    const RADIUS: f32 = 127.;
    const LENGTH: f32 = 4.6;
    const MEDIUM_LENGTH: f32 = 8.;
    const LONG: f32 = 12.;
    const NUMBER_R: f32 = 106.;
    const CELL_W: f32 = 24.;
    const CELL_H: f32 = 18.;
    const NUMERAL_SIZE: f32 = 13.;
    const STRONG: f32 = 1.8;
    const LIGHT: f32 = 1.1;
    const DIM: u8 = 151;
    for i in 0..TICKS {
        let angle = i as f32 / TICKS as f32 * TAU - FRAC_PI_2;
        let major = i % NUMBER_STEP == 0;
        let length = if major {
            LONG
        } else if i % MID == 0 {
            MEDIUM_LENGTH
        } else {
            LENGTH
        };
        let color = if i == 0 {
            MINT
        } else if major {
            NUMERAL
        } else {
            TICK.alpha(DIM)
        };
        let width = if major { STRONG } else { LIGHT };
        c.line(polar(x, y, (RADIUS - length) * s, angle), polar(x, y, RADIUS * s, angle), color, width * s);
        if major {
            let (cx, cy) = polar(x, y, NUMBER_R * s, angle);
            let cell = rect(cx - CELL_W * HALF * s, cy - CELL_H * HALF * s, CELL_W * s, CELL_H * s);
            c.text(
                &format!("{i:02}"),
                cell,
                Font::Number((NUMERAL_SIZE * s).round() as i32),
                color,
                Align::Center,
            );
        }
    }
}

fn hub(c: &Canvas, x: f32, y: f32, s: f32) {
    const LAYERS: &[(f32, Color, Color)] = &[
        (93., GUIDE, OBSIDIAN),
        (91., OBSIDIAN, SLATE),
        (87., LAVENDER, INDIGO),
        (84., LILAC, NIGHT_BLUE),
        (76., SKY, GUIDE),
        (73., AZURE, DEEP_BLUE),
    ];
    const RIM_DETAIL: usize = 120;
    const INNER: f32 = 78.;
    const OUTER: f32 = 84.;
    const KNURL: f32 = 1.7;
    const ENGRAVING: u8 = 112;
    const FACE_RINGS: [f32; 4] = [72., 69., 64., 57.];
    const EDGE_ALPHA: u8 = 82;
    const HAIRLINE: f32 = 0.7;
    const SEAL: f32 = 44.;
    const SEAL_INNER: f32 = 42.;
    const DEPTH: f32 = 1.7;
    const SHIMMER: u8 = 115;
    const CAP: f32 = 12.5;
    const CAP_OFFSET: f32 = 8.;
    const TRUNK: [Point; 4] = [(-5., -6.), (5., -6.), (9., 20.), (-9., 20.)];
    let disk = |r| circle(x, y, r * s);
    for &(r, a, b) in LAYERS {
        c.metal(disk(r), a, b);
    }
    for i in 0..RIM_DETAIL {
        let angle = i as f32 / RIM_DETAIL as f32 * TAU;
        c.line(polar(x, y, INNER * s, angle), polar(x, y, OUTER * s, angle), SKY.alpha(ENGRAVING), KNURL * s);
    }
    for r in FACE_RINGS {
        c.ring(disk(r), WHITE.alpha(EDGE_ALPHA), HAIRLINE * s);
    }
    rosette(c, x, y, s);
    c.metal(disk(SEAL), LAVENDER, INDIGO);
    c.metal(disk(SEAL_INNER), LILAC, DEEP_BLUE);
    for (offset, col) in [(DEPTH, GLINT.alpha(SHIMMER)), (0., OBSIDIAN)] {
        c.disc(circle(x, y + (offset - CAP_OFFSET) * s, CAP * s), col);
        c.polygon(&TRUNK.map(|(a, b)| (x + s * a, y + s * (b + offset))), col);
    }
}

fn rosette(c: &Canvas, x: f32, y: f32, s: f32) {
    const CURVES: usize = 15;
    const PETALS: f32 = 15.;
    const STEPS: usize = 400;
    const BASE: f32 = 56.;
    const DEPTH: f32 = 10.;
    const LINE: f32 = 0.65;
    const ALPHA: u8 = 64;
    for n in 0..CURVES {
        let phase = TAU * n as f32 / CURVES as f32;
        let points: Vec<_> = (0..=STEPS)
            .map(|i| {
                let a = TAU * i as f32 / STEPS as f32;
                let r = BASE + (a * PETALS + phase).sin() * DEPTH;
                polar(x, y, r * s, a)
            })
            .collect();
        c.path(&points, GLINT.alpha(ALPHA), LINE * s);
    }
}
