//! Ring geometry in logical pixels, relative to the menu center. The first 6 slots are spread
//! evenly on an inner ring and the rest on an outer ring. The rings never overlap, so each slot's
//! target is a wedge of its own ring.

/// A full inner ring of 6 and a full outer ring of 12.
pub const MAX_SLOTS: usize = 18;
pub const HUB_RADIUS: f64 = 28.0;
pub const INNER_SLOTS: usize = 6;
pub const ITEM_SIZE: f64 = 40.0;
/// Space between the hub, the rings and the plate edge.
pub const RING_GAP: f64 = 14.0;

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
    let inner = count.min(INNER_SLOTS);
    let pitch = ITEM_SIZE + RING_GAP;
    let mut radius = HUB_RADIUS + RING_GAP + ITEM_SIZE / 2.0;
    let mut l = Layout::default();
    l.rings.push(Ring {
        count: inner,
        radius,
        offset: 0.0,
        hit_inner: HUB_RADIUS + RING_GAP / 2.0,
        hit_outer: radius + pitch / 2.0,
        first: 0,
    });
    if count > inner {
        let split = radius + pitch / 2.0;
        radius += pitch;
        l.rings.push(Ring {
            count: count - inner,
            radius,
            // Half a step, so 6 outer icons sit between the directions of the inner ones.
            offset: 180.0 / (count - inner) as f64,
            hit_inner: split,
            hit_outer: radius + pitch / 2.0,
            first: inner,
        });
    }
    l.plate = radius + ITEM_SIZE / 2.0 + RING_GAP;
    l.outer = l.plate;
    if let Some(ring) = l.rings.last_mut() {
        ring.hit_outer = l.outer;
    }
    place_slots(&mut l);
    l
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

/// The slot among the first `limit` whose direction is closest to (dx, dy), on the ring at that
/// distance from the center. Points past the outer ring count as on it.
pub fn slot_towards(l: &Layout, limit: usize, dx: f64, dy: f64) -> Option<usize> {
    let p = Point::new(dx, dy);
    let dist = dx.hypot(dy);
    let ring = l
        .rings
        .iter()
        .find(|r| dist <= r.hit_outer)
        .or(l.rings.last())?;
    let end = (ring.first + ring.count).min(limit).min(l.slots.len());
    let distance = |i: usize| p.distance(Point::new(l.slots[i].x, l.slots[i].y));
    (ring.first..end).min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
}

/// Selection is by direction: the whole wedge of a slot on its ring is its target.
pub fn hit_test(l: &Layout, dx: f64, dy: f64) -> Hit {
    let dist = dx.hypot(dy);
    if dist <= HUB_RADIUS + RING_GAP / 2.0 {
        return Hit::Hub;
    }
    if dist > l.outer {
        return Hit::None;
    }
    slot_towards(l, l.slots.len(), dx, dy).map_or(Hit::None, Hit::Slot)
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
