/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Convert Quartz circular arcs to cubic segments before applying the CTM.
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_skia::{PathBuilder, Point, Transform};

pub(super) fn point(t: Transform, x: f32, y: f32) -> Point {
    let mut p = Point::from_xy(x, y);
    t.map_point(&mut p);
    p
}

pub(super) fn arc(
    path: &mut PathBuilder,
    t: Transform,
    center: Point,
    r: f32,
    start: f32,
    end: f32,
    clockwise: bool,
) {
    if !(r >= 0.) || !r.is_finite() || !start.is_finite() || !end.is_finite() {
        return;
    }
    let delta = end - start;
    let sweep = if delta.abs() >= TAU {
        if clockwise {
            -TAU
        } else {
            TAU
        }
    } else if clockwise {
        -(-delta).rem_euclid(TAU)
    } else {
        delta.rem_euclid(TAU)
    };
    let steps = ((sweep.abs() / FRAC_PI_2).ceil() as u32).max(1);
    let step = sweep / steps as f32;
    let k = (4. / 3.) * (step / 4.).tan();
    let transform = |x, y| point(t, center.x + r * x, center.y + r * y);
    let (mut y, mut x) = start.sin_cos();
    let first = transform(x, y);
    if path.is_empty() {
        path.move_to(first.x, first.y);
    } else if path.last_point() != Some(first) {
        path.line_to(first.x, first.y);
    }
    if sweep == 0. || r == 0. {
        return;
    }
    for i in 1..=steps {
        let (ny, nx) = (start + step * i as f32).sin_cos();
        let a = transform(x - y * k, y + x * k);
        let b = transform(nx + ny * k, ny - nx * k);
        let dest = transform(nx, ny);
        path.cubic_to(a.x, a.y, b.x, b.y, dest.x, dest.y);
        (x, y) = (nx, ny);
    }
}

// Arc tangent to the current subpath and the two segments meeting at p1.
pub(super) fn arc_to(path: &mut PathBuilder, t: Transform, p1: Point, p2: Point, r: f32) {
    let dest = point(t, p1.x, p1.y);
    let Some(mut start) = path.last_point() else {
        path.move_to(dest.x, dest.y);
        return;
    };
    let Some(inv) = t.invert() else {
        return;
    };
    inv.map_point(&mut start);
    let unit = |p: Point| {
        let (x, y) = (p.x - p1.x, p.y - p1.y);
        let len = x.hypot(y);
        (x / len, y / len)
    };
    let (ax, ay) = unit(start);
    let (bx, by) = unit(p2);
    let cross = ax * by - ay * bx;
    let dot = (ax * bx + ay * by).clamp(-1., 1.);
    if !cross.is_finite() || cross.abs() < 1e-6 || r <= 0. || !r.is_finite() {
        path.line_to(dest.x, dest.y);
        return;
    }
    let dist = r * (1. + dot) / cross.abs();
    let s = Point::from_xy(p1.x + ax * dist, p1.y + ay * dist);
    let e = Point::from_xy(p1.x + bx * dist, p1.y + by * dist);
    let center = Point::from_xy(s.x - ay * r * cross.signum(), s.y + ax * r * cross.signum());
    arc(
        path,
        t,
        center,
        r,
        (s.y - center.y).atan2(s.x - center.x),
        (e.y - center.y).atan2(e.x - center.x),
        cross > 0.,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tangent_corners_and_degenerate_turns() {
        for y in [10., -10.] {
            let t = Transform::from_scale(2., 3.);
            let mut p = PathBuilder::new();
            p.move_to(0., 0.);
            arc_to(
                &mut p,
                t,
                Point::from_xy(10., 0.),
                Point::from_xy(10., y),
                3.,
            );
            let end = p.last_point().unwrap();
            assert!((end.x - 20.).abs() < 1e-4 && (end.y - y.signum() * 9.).abs() < 1e-4);
            let b = p.finish().unwrap().bounds();
            assert!(b.width() < 20.001 && b.height() < 9.001);
        }
        let mut p = PathBuilder::new();
        p.move_to(0., 0.);
        let x = Point::from_xy(1., 0.);
        arc_to(&mut p, Transform::identity(), x, x, 5.);
        assert_eq!(p.last_point(), Some(x));
    }
    #[test]
    fn both_directions_cover_a_circle() {
        for clockwise in [false, true] {
            let mut p = PathBuilder::new();
            arc(
                &mut p,
                Transform::identity(),
                Point::from_xy(10., 10.),
                8.,
                0.,
                TAU,
                clockwise,
            );
            let mut mask = tiny_skia::Mask::new(20, 20).unwrap();
            mask.fill_path(
                &p.finish().unwrap(),
                tiny_skia::FillRule::Winding,
                true,
                Transform::identity(),
            );
            assert_eq!(mask.data()[210], 255);
            assert_eq!(mask.data()[0], 0);
        }
    }
}
