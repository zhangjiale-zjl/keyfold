//! Icons are stroked on one 24-unit drawing grid, at the monitor's real DPI.
use super::{mark, paint::*, theme::*};
use crate::vault::Kind;
use Primitive::{Arc, Boxed, Dot, Line, Loop};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Key,
    Lock,
    Token,
    Note,
    Grid,
    Globe,
    Star,
    Gear,
    Search,
    Plus,
    Arrow,
    Eye,
    EyeOff,
    Copy,
    Pencil,
    Trash,
    Check,
    Cross,
    Back,
    Right,
    Down,
    Tray,
    Exit,
    CloudOff,
    Shield,
    Folder,
    Backup,
    Restore,
    Shuffle,
    Clock,
    Sort,
    Alpha,
    Minus,
    Maximize,
    Unmaximize,
    Alert,
    File,
    Paste,
    Select,
}

impl From<Kind> for Icon {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Password => Self::Lock,
            Kind::ApiKey => Self::Key,
            Kind::Token => Self::Token,
            Kind::Text => Self::Note,
        }
    }
}

enum Primitive {
    Line(&'static [Point]),
    Boxed(Rect, f32),
    Loop(f32, f32, f32),
    Dot(f32, f32, f32),
    Arc(Rect, f32, f32),
}

const GRID: f32 = 24.;
const STROKE: f32 = 1.85;
const STAR_PATH: &[Point] = &[
    (12., 2.),
    (15.2, 8.4),
    (22.3, 9.4),
    (17.1, 14.4),
    (18.4, 21.5),
    (12., 18.1),
    (5.6, 21.5),
    (6.9, 14.4),
    (1.7, 9.4),
    (8.8, 8.4),
    (12., 2.),
];
const FACE: Color = Color::rgb(0x9badff);
const FOLD: Color = Color::rgb(0x627eff);
const LOCK: &[Primitive] = &[
    Boxed(rect(4., 10., 16., 12.), 2.5),
    Arc(rect(7., 2., 10., 12.), 180., 180.),
    Line(&[(7., 8.), (7., 10.)]),
    Line(&[(17., 8.), (17., 10.)]),
    Line(&[(12., 15.), (12., 17.)]),
];
const KEY: &[Primitive] = &[
    Loop(15.8, 8.3, 6.1),
    Dot(17., 7., 1.2),
    Line(&[(10., 10.4), (2., 18.4), (2., 22.), (6., 22.), (6., 19.), (9., 19.), (9., 16.5), (12.3, 13.3)]),
];
const TOKEN: &[Primitive] = &[
    Line(&[(12., 1.7), (21., 7.), (21., 17.), (12., 22.3), (3., 17.), (3., 7.), (12., 1.7)]),
    Loop(12., 12., 3.5),
];
const NOTE: &[Primitive] = &[
    Line(&[(5., 2.), (14., 2.), (20., 8.), (20., 22.), (5., 22.), (5., 2.)]),
    Line(&[(14., 2.), (14., 8.), (20., 8.)]),
    Line(&[(9., 12.), (16., 12.)]),
    Line(&[(9., 16.), (14., 16.)]),
];
const GRID_ICON: &[Primitive] = &[
    Boxed(rect(3., 3., 7., 7.), 1.5),
    Boxed(rect(14., 3., 7., 7.), 1.5),
    Boxed(rect(3., 14., 7., 7.), 1.5),
    Boxed(rect(14., 14., 7., 7.), 1.5),
];
const GLOBE: &[Primitive] =
    &[Loop(12., 12., 9.7), Arc(rect(7.6, 2.3, 8.8, 19.4), 0., 360.), Line(&[(2.3, 12.), (21.7, 12.)])];
const STAR: &[Primitive] = &[Line(STAR_PATH)];
const GEAR: &[Primitive] = &[
    Loop(12., 12., 3.2),
    Line(&[
        (10., 2.),
        (14., 2.),
        (14.7, 4.5),
        (17., 5.7),
        (19.5, 5.),
        (21.6, 8.5),
        (19.6, 10.5),
        (19.6, 13.5),
        (21.6, 15.5),
        (19.5, 19.),
        (17., 18.3),
        (14.7, 19.5),
        (14., 22.),
        (10., 22.),
        (9.3, 19.5),
        (7., 18.3),
        (4.5, 19.),
        (2.4, 15.5),
        (4.4, 13.5),
        (4.4, 10.5),
        (2.4, 8.5),
        (4.5, 5.),
        (7., 5.7),
        (9.3, 4.5),
        (10., 2.),
    ]),
];
const SEARCH: &[Primitive] = &[Loop(10.3, 10.3, 7.1), Line(&[(15.5, 15.5), (21., 21.)])];
const PLUS: &[Primitive] = &[Line(&[(4., 12.), (20., 12.)]), Line(&[(12., 4.), (12., 20.)])];
const ARROW: &[Primitive] = &[Line(&[(3., 12.), (21., 12.)]), Line(&[(14., 5.), (21., 12.), (14., 19.)])];
const EYE: &[Primitive] = &[
    Line(&[
        (1.5, 12.),
        (4., 8.5),
        (7., 6.),
        (10., 5.),
        (14., 5.),
        (17., 6.),
        (20., 8.5),
        (22.5, 12.),
        (20., 15.5),
        (17., 18.),
        (14., 19.),
        (10., 19.),
        (7., 18.),
        (4., 15.5),
        (1.5, 12.),
    ]),
    Loop(12., 12., 3.2),
];
const EYE_OFF: &[Primitive] = &[
    Line(&[(2., 2.), (22., 22.)]),
    Line(&[(9., 5.3), (14., 5.), (17., 6.), (20., 8.5), (22.5, 12.), (20., 15.5)]),
    Line(&[(17., 18.), (14., 19.), (10., 19.), (7., 18.), (4., 15.5), (1.5, 12.), (4., 8.5), (6., 7.)]),
    Arc(rect(9., 9., 6., 6.), 50., 178.),
];
const COPY: &[Primitive] = &[
    Boxed(rect(8., 8., 13., 13.), 2.4),
    Line(&[(4.5, 16.), (3., 15.), (3., 5.), (4., 3.), (15., 3.), (16., 4.5)]),
];
const PENCIL: &[Primitive] = &[
    Line(&[(3., 21.), (4.2, 15.7), (16.5, 3.4), (18.4, 2.8), (21., 5.5), (20.6, 7.6), (8.2, 20.), (3., 21.)]),
    Line(&[(14.5, 5.7), (18.4, 9.6)]),
];
const TRASH: &[Primitive] = &[
    Line(&[(3., 6.), (21., 6.)]),
    Line(&[(9., 6.), (9., 3.), (15., 3.), (15., 6.)]),
    Line(&[(5., 6.), (6.5, 21.), (17.5, 21.), (19., 6.)]),
    Line(&[(10., 10.), (10., 17.)]),
    Line(&[(14., 10.), (14., 17.)]),
];
const CHECK: &[Primitive] = &[Line(&[(4., 12.4), (9.2, 17.5), (20., 6.7)])];
const CROSS: &[Primitive] = &[Line(&[(5., 5.), (19., 19.)]), Line(&[(5., 19.), (19., 5.)])];
const BACK: &[Primitive] = &[Line(&[(14.5, 5.), (7.5, 12.), (14.5, 19.)])];
const RIGHT: &[Primitive] = &[Line(&[(9., 5.), (16., 12.), (9., 19.)])];
const DOWN: &[Primitive] = &[Line(&[(5., 9.), (12., 16.), (19., 9.)])];
const TRAY: &[Primitive] = &[
    Line(&[(12., 3.), (12., 14.)]),
    Line(&[(7., 9.), (12., 14.), (17., 9.)]),
    Line(&[(3., 14.), (3., 20.), (21., 20.), (21., 14.)]),
];
const EXIT: &[Primitive] = &[
    Line(&[(10., 4.), (3., 4.), (3., 20.), (10., 20.)]),
    Line(&[(9., 12.), (21., 12.)]),
    Line(&[(16., 7.), (21., 12.), (16., 17.)]),
];
const CLOUD_OFF: &[Primitive] = &[
    Line(&[(2., 2.), (22., 22.)]),
    Line(&[(16., 19.), (6., 19.), (3., 18.), (1.8, 15.), (2.6, 12.), (5.8, 10.), (6.4, 7.)]),
    Line(&[(10., 5.), (13., 4.5), (16.5, 6.), (18.5, 10.), (21., 11.5), (22., 15.), (21., 17.)]),
];
const SHIELD: &[Primitive] = &[
    Line(&[
        (12., 2.),
        (20., 5.5),
        (20., 12.),
        (18.4, 16.3),
        (15.5, 19.7),
        (12., 22.),
        (8.5, 19.7),
        (5.6, 16.3),
        (4., 12.),
        (4., 5.5),
        (12., 2.),
    ]),
    Line(&[(8., 11.8), (11., 14.5), (16., 9.)]),
];
const FOLDER: &[Primitive] =
    &[Line(&[(2., 5.), (9., 5.), (11.5, 8.), (22., 8.), (22., 20.), (2., 20.), (2., 5.)])];
const BACKUP: &[Primitive] = &[
    Boxed(rect(3., 15., 18., 6.), 2.),
    Line(&[(12., 2.), (12., 12.)]),
    Line(&[(7., 7.), (12., 12.), (17., 7.)]),
    Dot(17., 18., 1.),
];
const RESTORE: &[Primitive] = &[
    Arc(rect(3., 3., 18., 18.), 214., 296.),
    Line(&[(3., 3.), (3., 9.), (9., 9.)]),
    Line(&[(12., 8.), (12., 12.), (15., 14.)]),
];
const SHUFFLE: &[Primitive] = &[
    Line(&[(4., 20.), (16., 8.), (13., 5.), (1., 17.), (4., 20.)]),
    Line(&[(9., 9.), (12., 12.)]),
    Line(&[(19., 2.), (19., 7.)]),
    Line(&[(16.5, 4.5), (21.5, 4.5)]),
    Line(&[(18., 14.), (18., 20.)]),
    Line(&[(15., 17.), (21., 17.)]),
];
const CLOCK: &[Primitive] = &[Loop(12., 12., 9.2), Line(&[(12., 6.), (12., 12.), (16., 14.5)])];
const SORT: &[Primitive] =
    &[Line(&[(3., 6.), (21., 6.)]), Line(&[(3., 12.), (16., 12.)]), Line(&[(3., 18.), (11., 18.)])];
const ALPHA: &[Primitive] = &[
    Line(&[(4., 6.), (8., 2.), (12., 6.)]),
    Line(&[(8., 2.), (8., 22.)]),
    Line(&[(13., 18.), (17., 22.), (21., 18.)]),
    Line(&[(17., 2.), (17., 22.)]),
];
const MINUS: &[Primitive] = &[Line(&[(4., 12.), (20., 12.)])];
const MAXIMIZE: &[Primitive] = &[Boxed(rect(5., 5., 14., 14.), 1.)];
const UNMAXIMIZE: &[Primitive] =
    &[Boxed(rect(4., 8., 12., 12.), 1.), Line(&[(8., 8.), (8., 4.), (20., 4.), (20., 16.), (16., 16.)])];
const ALERT_SIGN: &[Primitive] = &[Loop(12., 12., 9.5), Line(&[(12., 7.), (12., 13.)]), Dot(12., 16.6, 1.1)];
const FILE: &[Primitive] = &[
    Boxed(rect(3., 3., 18., 18.), 3.),
    Line(&[(7., 8.), (17., 8.)]),
    Line(&[(7., 12.), (17., 12.)]),
    Line(&[(7., 16.), (12., 16.)]),
];
const PASTE: &[Primitive] = &[
    Boxed(rect(4., 5., 16., 17.), 2.),
    Boxed(rect(8., 2., 8., 5.), 1.5),
    Line(&[(8., 12.), (16., 12.)]),
    Line(&[(8., 16.), (13., 16.)]),
];
const SELECT: &[Primitive] = &[Boxed(rect(3., 3., 18., 18.), 2.), Line(&[(7., 12.), (11., 16.), (17., 9.)])];

impl Icon {
    fn primitives(self) -> &'static [Primitive] {
        match self {
            Self::Lock => LOCK,
            Self::Key => KEY,
            Self::Token => TOKEN,
            Self::Note => NOTE,
            Self::Grid => GRID_ICON,
            Self::Globe => GLOBE,
            Self::Star => STAR,
            Self::Gear => GEAR,
            Self::Search => SEARCH,
            Self::Plus => PLUS,
            Self::Arrow => ARROW,
            Self::Eye => EYE,
            Self::EyeOff => EYE_OFF,
            Self::Copy => COPY,
            Self::Pencil => PENCIL,
            Self::Trash => TRASH,
            Self::Check => CHECK,
            Self::Cross => CROSS,
            Self::Back => BACK,
            Self::Right => RIGHT,
            Self::Down => DOWN,
            Self::Tray => TRAY,
            Self::Exit => EXIT,
            Self::CloudOff => CLOUD_OFF,
            Self::Shield => SHIELD,
            Self::Folder => FOLDER,
            Self::Backup => BACKUP,
            Self::Restore => RESTORE,
            Self::Shuffle => SHUFFLE,
            Self::Clock => CLOCK,
            Self::Sort => SORT,
            Self::Alpha => ALPHA,
            Self::Minus => MINUS,
            Self::Maximize => MAXIMIZE,
            Self::Unmaximize => UNMAXIMIZE,
            Self::Alert => ALERT_SIGN,
            Self::File => FILE,
            Self::Paste => PASTE,
            Self::Select => SELECT,
        }
    }

    pub fn draw(self, c: &Canvas, x: f32, y: f32, size: f32, color: Color) {
        let s = size / GRID;
        let ox = x - size * HALF;
        let oy = y - size * HALF;
        let width = STROKE * s;
        let area = |r: &Rect| rect(ox + r.x * s, oy + r.y * s, r.w * s, r.h * s);
        for shape in self.primitives() {
            match shape {
                Line(v) => {
                    let points = map_points(v, ox, oy, s);
                    if self == Icon::Star && color == AMBER {
                        c.polygon(&points, color);
                    }
                    c.path(&points, color, width);
                }
                Boxed(r, rad) => c.border(area(r), rad * s, color, width),
                Loop(x, y, rad) => c.ring(circle(ox + x * s, oy + y * s, rad * s), color, width),
                Dot(x, y, rad) => c.disc(circle(ox + x * s, oy + y * s, rad * s), color),
                Arc(r, start, sweep) => c.arc(area(r), *start, *sweep, color, width),
            }
        }
    }

    pub fn at(self, c: &Canvas, r: Rect, size: f32, color: Color) {
        self.draw(c, r.cx(), r.cy(), size, color);
    }
}

fn map_points(v: &[Point], ox: f32, oy: f32, s: f32) -> Vec<Point> {
    v.iter().map(|(x, y)| (ox + x * s, oy + y * s)).collect()
}

pub fn brand(c: &Canvas, x: f32, y: f32, compact: bool) {
    const WORD_GAP: f32 = 11.;
    const WORD_WIDTH: f32 = 125.;
    for (path, color) in [(mark::STEM, WHITE), (mark::TOP, FACE), (mark::BOTTOM, FOLD)] {
        c.polygon(&map_points(path, x, y, 1.), color);
    }
    if !compact {
        c.text(
            "Keyfold",
            rect(x + mark::GRID + WORD_GAP, y - 1., WORD_WIDTH, mark::GRID),
            MARK,
            WHITE,
            Align::Left,
        );
    }
}
