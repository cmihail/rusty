//! Ring geometry in logical pixels, relative to the menu center. All slots sit on one ring. Past 8
//! slots the ring widens, icons shrink and the label moves below the ring.

pub const MAX_ACTIONS: usize = 8;
/// Fits every system preset, so the system submenu never needs a second ring.
pub const MAX_SLOTS: usize = 12;
pub const HUB_RADIUS: f64 = 28.0;
const MIN_INNER_GAP: f64 = 30.0;
const OUTER_GAP: f64 = 22.0;
const MIN_ITEM_SPACING: f64 = 20.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance(self, o: Point) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

#[derive(Debug, Clone, Default)]
pub struct Ring {
    pub count: usize,
    pub radius: f64,
    /// Degrees added to every slot angle.
    pub offset: f64,
    pub hit_inner: f64,
    pub hit_outer: f64,
    /// Index of the ring's first slot.
    pub first: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Slot {
    /// Degrees, 0 = right, -90 = up.
    pub angle: f64,
    pub x: f64,
    pub y: f64,
    pub ring: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub rings: Vec<Ring>,
    pub slots: Vec<Slot>,
    pub item_size: f64,
    /// Radius of the outermost hit area.
    pub outer: f64,
    /// Radius of the background disc.
    pub plate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    None,
    Hub,
    Slot(usize),
}

pub fn compute_layout(count: usize) -> Layout {
    let count = count.clamp(1, MAX_SLOTS);
    let mut l = Layout::default();
    single_ring(&mut l, count);
    place_slots(&mut l);
    l.plate = l.outer - 4.0;
    l
}

fn single_ring(l: &mut Layout, count: usize) {
    l.item_size = match count {
        0..=6 => 46.0,
        7..=8 => 44.0,
        _ => 40.0,
    };
    let half = l.item_size / 2.0;
    let mut r = HUB_RADIUS + MIN_INNER_GAP + half;
    if count > 1 {
        let half_angle = std::f64::consts::PI / count as f64;
        let spread = (l.item_size + MIN_ITEM_SPACING) / (2.0 * half_angle.sin());
        r = r.max(spread);
    }
    // The solid hub reads heavier than the faint plate edge, so the inner gap is kept larger for
    // the two to look balanced.
    l.outer = r + half + OUTER_GAP + 4.0;
    l.rings.push(Ring {
        count,
        radius: r,
        offset: 0.0,
        hit_inner: HUB_RADIUS + 8.0,
        hit_outer: l.outer,
        first: 0,
    });
}

fn place_slots(l: &mut Layout) {
    for (ri, ring) in l.rings.iter().enumerate() {
        for j in 0..ring.count {
            let a = -90.0 + ring.offset + j as f64 * 360.0 / ring.count as f64;
            let rad = a.to_radians();
            l.slots.push(Slot {
                angle: a,
                x: ring.radius * rad.cos(),
                y: ring.radius * rad.sin(),
                ring: ri,
            });
        }
    }
}

/// Selection is by direction: the whole wedge of a slot is its target, plus some slack past the
/// outer edge, so a quick flick towards an icon is enough.
pub fn hit_test(l: &Layout, dx: f64, dy: f64) -> Hit {
    let dist = dx.hypot(dy);
    if dist <= HUB_RADIUS + 6.0 {
        return Hit::Hub;
    }
    if dist > l.outer + 60.0 || l.rings.is_empty() {
        return Hit::None;
    }
    let ring = &l.rings[0];
    let step = 360.0 / ring.count as f64;
    let ang = dy.atan2(dx).to_degrees();
    let rel = (ang + 90.0 - ring.offset).rem_euclid(360.0);
    let idx = ring.first + ((rel / step).round() as usize) % ring.count;
    if idx < l.slots.len() {
        Hit::Slot(idx)
    } else {
        Hit::None
    }
}

/// Moves the center so the plate stays inside the monitor, leaving room below for the label.
pub fn clamp_center(l: &Layout, want: Point, mon: Rect) -> Point {
    let m = l.plate + 12.0;
    let bottom = l.plate + 52.0;
    Point {
        x: want.x.clamp(mon.x + m, (mon.x + m).max(mon.x + mon.w - m)),
        y: want
            .y
            .clamp(mon.y + m, (mon.y + m).max(mon.y + mon.h - bottom)),
    }
}

/// The shortest rotation from `from` to `to`, so the hover wedge never spins the long way round.
pub fn unwrap_angle(from: f64, to: f64) -> f64 {
    let mut d = (to - from) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    from + d
}
