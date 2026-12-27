//! Monitor-independent positioning for the settings sheet. All distances are
//! in DIPs, the two positions are fractions of the remaining travel.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for Placement {
    fn default() -> Self {
        Self { x: 0.5, y: 0.5, width: 880., height: 620. }
    }
}
fn finite(value: f32, otherwise: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        otherwise
    }
}
impl Placement {
    pub fn clean(self) -> Self {
        Self { x: finite(self.x, 0.5).clamp(0., 1.), y: finite(self.y, 0.5).clamp(0., 1.), width: finite(self.width, 880.).clamp(680., 1600.), height: finite(self.height, 620.).clamp(440., 1400.) }
    }
    pub fn bounds(self, area: Rect) -> Rect {
        let p = self.clean();
        let (w, h) = (p.width.min(area.w), p.height.min(area.h));
        rect(area.x + ((area.w - w) * p.x).round().min(area.w - w), area.y + ((area.h - h) * p.y).round().min(area.h - h), w, h)
    }
    pub fn place(self, area: Rect, x: f32, y: f32) -> Self {
        let r = self.bounds(area);
        let fraction = |d: f32, space: f32, old: f32| if space <= 0. { old } else { (d / space).clamp(0., 1.) };
        Self { x: fraction(x - area.x, area.w - r.w, self.x), y: fraction(y - area.y, area.h - r.h, self.y), ..self }.clean()
    }
    pub fn resize(self, area: Rect, origin: Rect, edge: Handle, delta: (f32, f32)) -> Self {
        let (dx, dy) = delta;
        let (hx, hy) = (edge.0 as f32, edge.1 as f32);
        let limit = |s: f32, max: f32, min: f32| s.clamp(min.min(max), max);
        let max_w = if hx < 0. { origin.right() - area.x } else { area.right() - origin.x };
        let max_h = if hy < 0. { origin.bottom() - area.y } else { area.bottom() - origin.y };
        let w = if hx == 0. { self.width } else { limit(origin.w + dx * hx, max_w.min(1600.), 680.) };
        let h = if hy == 0. { self.height } else { limit(origin.h + dy * hy, max_h.min(1400.), 440.) };
        let x = if hx < 0. { origin.right() - w } else { origin.x };
        let y = if hy < 0. { origin.bottom() - h } else { origin.y };
        Self { width: w, height: h, ..self }.place(area, x, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle(pub i8, pub i8);
impl Handle {
    pub const MOVE: Self = Self(0, 0);
    /// Call only after checking buttons and fields in the sheet.
    pub fn hit(r: Rect, x: f32, y: f32) -> Option<Self> {
        if !r.contains(x, y) {
            return None;
        }
        let (x, y) = (x - r.x, y - r.y);
        let edge = |pos: f32, len: f32| {
            if pos < 7. {
                -1
            } else if pos > len - 7. {
                1
            } else {
                0
            }
        };
        if x > r.w - 30. && y > r.h - 30. {
            return Some(Self(1, 1));
        }
        let e = Self(edge(x, r.w), edge(y, r.h));
        (e != Self::MOVE || y < 58.).then_some(e)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_and_restore_across_displays() {
        let a = rect(12., 64., 1896., 1004.);
        let b = rect(12., 12., 800., 523.);
        let p = Placement::default().place(a, -100., 3000.);
        let r = p.bounds(a);
        assert_eq!((r.x, r.bottom()), (a.x, a.bottom()));
        assert_eq!(p.bounds(b), b);
        assert_eq!(p.place(b, 0., 0.).bounds(a), r);
        assert_eq!(Handle::hit(r, r.cx(), r.y + 20.), Some(Handle::MOVE));
        assert_eq!(Handle::hit(r, r.cx(), r.cy()), None);
        assert_eq!(Handle::hit(r, r.right() - 17., r.bottom() - 17.), Some(Handle(1, 1)));
    }
    #[test]
    fn bounds_are_finite_and_restore_a_valid_header() {
        let a = rect(12., 12., 790., 516.);
        let p = Placement { x: f32::NAN, y: f32::INFINITY, width: f32::NAN, height: -50. };
        let r = p.bounds(a);
        assert_eq!(r.w, a.w);
        assert_eq!(r.h, 440.);
        assert!(r.x >= a.x && r.y >= a.y && r.bottom() <= a.bottom());
    }
    #[test]
    fn resize_keeps_opposite_edges_and_fits() {
        let p = Placement::default();
        for a in [rect(12., 12., 1896., 1020.), rect(12., 12., 846., 471.), rect(8., 8., 600., 310.)] {
            let r = p.bounds(a);
            for d in [-2000., -50., 0., 50., 2000.] {
                for i in [-1, 0, 1] {
                    for j in [-1, 0, 1] {
                        let end = p.resize(a, r, Handle(i, j), (d, -d)).bounds(a);
                        assert!(end.x >= a.x && end.right() <= a.right() && end.y >= a.y && end.bottom() <= a.bottom());
                        assert_eq!(if i < 0 { end.right() - r.right() } else { end.x - r.x }, 0.);
                        assert_eq!(if j < 0 { end.bottom() - r.bottom() } else { end.y - r.y }, 0.);
                    }
                }
            }
        }
    }
}
