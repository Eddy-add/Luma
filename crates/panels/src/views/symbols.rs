//! Resolution-independent marks, aligned to a common 22-unit grid.
use crate::state::Page;
use smooth_compose::Painter;
use smooth_core::color::{rgb, Color};
use smooth_core::{rect, Rect};

pub fn category(p: &Painter, page: Page, a: Rect) {
    use Page::*;
    let k = a.w / 22.;
    let col = rgb(match page {
        General => 0x727d95,
        Bar => 0x2573eb,
        Widgets => 0x7061dd,
        Glass => 0x069cbb,
        Look => 0xa354d8,
        Home => 0xe87a23,
        Search => 0x2887dd,
        Alerts => 0xeb4956,
        Keys => 0x686f85,
        Ai => 0x9056e5,
        Feeds => 0x2288d2,
        Privacy => 0x139974,
        About => 0x5076c7,
    });
    let r = |x: f32, y: f32, w: f32, h: f32| rect(a.x + x * k, a.y + y * k, w * k, h * k);
    let w = Color::WHITE;
    p.fill_gradient(a, k * 5.7, &[(0., col.mix(w, 0.22)), (1., col)], false);
    let stroke = |x, y, l, h, b| p.stroke(r(x, y, l, h), b * k, 1.35 * k, w);
    let dot = |x: f32, y: f32, b: f32| p.circle(a.x + x * k, a.y + y * k, b * k, w);
    let line = |x: f32, y: f32, u: f32, v: f32| p.segment((a.x + x * k, a.y + y * k), (a.x + u * k, a.y + v * k), 1.5 * k, w);
    match page {
        General => {
            for (x, y) in [(8., 6.), (14., 11.), (9.5, 16.)] {
                line(5., y, 17., y);
                dot(x, y, 1.95);
            }
        }
        Bar => {
            stroke(4., 5., 14., 12., 2.);
            for x in [7., 11., 15.] {
                dot(x, 13.4, 1.25);
            }
        }
        Widgets => {
            for x in [4.5, 12.] {
                for y in [4.5, 12.] {
                    p.fill(r(x, y, 5.4, 5.4), 1.5 * k, w);
                }
            }
        }
        Glass => {
            p.fill(r(4., 4., 11., 11.), 3. * k, w.alpha(0.52));
            stroke(7.5, 7.5, 10., 10., 3.);
            line(10., 11., 11., 10.);
        }
        Look => {
            stroke(4.5, 4.5, 13., 13., 6.5);
            p.arc(a.cx(), a.cy(), k * 3., 6. * k, 0.5, 1., w);
        }
        Home => {
            line(4., 10., 11., 4.5);
            line(11., 4.5, 18., 10.);
            stroke(6.5, 9.5, 9., 8., 1.4);
            p.fill(r(10., 13., 2., 4.), 0.5 * k, w);
        }
        Search => {
            stroke(4.5, 4.5, 10., 10., 5.);
            line(13., 13., 17.4, 17.4);
        }
        Alerts => {
            p.arc(a.cx(), a.y + 9. * k, 4.5 * k, 1.5 * k, 0.75, 1.25, w);
            line(6.5, 9., 5., 14.);
            line(15.5, 9., 17., 14.);
            line(5., 14., 17., 14.);
            line(10., 17., 12., 17.);
        }
        Keys => {
            stroke(3.5, 6., 15., 10., 1.8);
            for i in 0..4 {
                dot(6.5 + i as f32 * 3., 9.5, 0.84);
            }
            line(8., 13., 14., 13.);
        }
        Ai => {
            line(12., 4., 6., 12.);
            line(6., 12., 16., 10.);
            line(16., 10., 10., 18.);
        }
        Feeds => {
            stroke(4.5, 4.5, 13., 13., 6.5);
            stroke(8.5, 4.5, 5., 13., 2.5);
            line(5., 11., 17., 11.);
        }
        Privacy => {
            for side in [-1., 1.] {
                let x = 11. + side * 5.6;
                line(11., 4., x, 6.5);
                line(x, 6.5, x, 13.5);
                line(x, 13.5, 11., 18.);
            }
            line(8.5, 10.8, 10.5, 12.6);
            line(10.5, 12.6, 13.8, 9.);
        }
        About => {
            stroke(4., 4., 14., 14., 7.);
            dot(11., 7.5, 1.);
            line(11., 10.5, 11., 14.5);
        }
    }
}

/// Shared rounded stroke weight for the indicators at rest and under magnification.
pub fn indicator(p: &Painter, glyph: char, area: Rect, size: f32, c: Color) {
    use crate::ui::g;
    let a = area.center(size, size);
    let k = size / 16.;
    let pt = |x: f32, y: f32| (a.x + x * k, a.y + y * k);
    let r = |x: f32, y: f32, w: f32, h: f32| rect(a.x + x * k, a.y + y * k, w * k, h * k);
    let line = |x, y, l, h| p.segment(pt(x, y), pt(l, h), 1.42 * k, c);
    if let Some(bars) = g::WIFI.iter().position(|v| *v == glyph) {
        p.circle(a.cx(), a.y + 13. * k, 1.35 * k, c);
        for i in 1..=3 {
            p.arc(a.cx(), a.y + 13. * k, 3.55 * k * i as f32, 1.66 * k, 0.882, 1.118, if i <= bars { c } else { c.alpha(0.38) });
        }
    } else if let Some(v) = g::VOLUME.iter().position(|v| *v == glyph) {
        p.fill(r(0.7, 5.3, 4., 5.4), 0.8 * k, c);
        line(3.8, 6., 7., 3.);
        line(7., 3., 7., 13.);
        line(3.8, 10., 7., 13.);
        p.fill(r(4., 5., 3., 6.), 0.5 * k, c);
        for j in 0..v {
            p.arc(a.x + 6.6 * k, a.cy(), (3. + j as f32 * 2.6) * k, 1.33 * k, 0.145, 0.355, c);
        }
    } else if let Some(charge) = g::BATTERY.iter().position(|v| *v == glyph) {
        p.stroke(r(0.5, 4., 13., 8.), 2.1 * k, 1.1 * k, c.alpha(0.82));
        line(15.4, 7., 15.4, 9.);
        p.fill(r(1.95, 5.4, charge as f32 * 1.03, 5.2), k, c);
    } else {
        match glyph {
            g::DISK => {
                p.stroke(r(1., 4., 14., 8.), 2. * k, 1.55 * k, c);
                line(4., 8., 8., 8.);
                p.circle(a.x + 12. * k, a.cy(), k, c);
            }
            g::CPU => {
                p.stroke(r(3., 3., 10., 10.), 2. * k, 1.45 * k, c);
                p.fill(r(5.5, 5.5, 5., 5.), k, c);
                for i in [5., 8., 11.] {
                    line(0.8, i, 2.4, i);
                    line(13.6, i, 15.2, i);
                    line(i, 0.8, i, 2.4);
                    line(i, 13.6, i, 15.2);
                }
            }
            g::MEMORY => {
                p.stroke(r(1., 3., 14., 9.), 1.8 * k, 1.6 * k, c);
                for i in [4.5, 8., 11.5] {
                    line(i, 6., i, 8.5);
                    line(i, 12., i, 14.);
                }
            }
            g::ETHERNET => {
                p.stroke(r(1., 2., 14., 10.), 1.8 * k, 1.45 * k, c);
                line(8., 12., 8., 14.);
                line(5., 14.5, 11., 14.5);
            }
            _ => p.icon(glyph, area, size, c),
        }
    }
}

pub fn weather(p: &Painter, area: Rect, sky: smooth_core::feeds::Sky, day: bool, dark: bool) {
    use smooth_core::feeds::Sky::*;
    let (x, y) = (area.cx(), area.cy());
    if matches!(sky, Clear | Partly) {
        let (x, y) = if sky == Partly { (x + 2.6, y - 2.8) } else { (x, y) };
        if day {
            let col = rgb(if dark { 0xffd26b } else { 0xe5940f });
            p.circle(x, y, 4.2, col);
            for j in 0..8 {
                let (s, c) = (j as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                p.segment((x + 5.9 * s, y + 5.9 * c), (x + 7.5 * s, y + 7.5 * c), 1.4, col);
            }
        } else {
            p.arc(x, y, 4.2, 3.6, 0.19, 0.84, if dark { Color::WHITE } else { rgb(0x465785) });
        }
    }
    if sky != Clear {
        let col = if dark { rgb(0xe4eeff) } else { rgb(0x6683a4) };
        let base = if sky == Partly { y + 5.5 } else { y + 2.5 };
        p.fill(rect(x - 9., base - 6., 16., 6.), 3., col);
        p.circle(x - 2., base - 5., 4.7, col);
        let rain = if sky == Storm { rgb(0xffbe28) } else { rgb(0x44b7ff) };
        if matches!(sky, Rain | Storm | Snow) {
            for i in [x - 5., x, x + 5.] {
                p.segment((i, base + 2.), (i - 1., base + 4.), 1.6, rain);
            }
        }
        if sky == Fog {
            p.fill(rect(x - 6., base + 2., 12., 1.6), 0.8, col);
        }
    }
}
