/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Quartz path construction, hit testing and stroke geometry.
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_skia::{FillRule, Mask, Path, PathBuilder, Point, Stroke, Transform};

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

pub(super) fn stroked(path: Path, mut stroke: Stroke, t: Transform, scale: f32) -> Option<Path> {
    // Construct each dash in user space. Path::stroke itself ignores dash
    // settings. For a hairline, only the final outline has a device width.
    if stroke.width == 0. && stroke.dash.is_none() {
        stroke.width = 1.;
        return path.stroke(&stroke, 1.);
    }
    let mut user = path.transform(t.invert()?)?;
    if let Some(pattern) = stroke.dash.take() {
        user = user.dash(&pattern, scale)?;
    }
    if stroke.width == 0. {
        stroke.width = 1.;
        user.transform(t)?.stroke(&stroke, 1.)
    } else {
        user.stroke(&stroke, scale)?.transform(t)
    }
}

pub(super) fn contains(p: &Path, x: f32, y: f32, even_odd: bool) -> bool {
    // Center the point on a single sample so curves and winding are
    // evaluated the same way as a non-antialiased path fill.
    let rule = if even_odd {
        FillRule::EvenOdd
    } else {
        FillRule::Winding
    };
    let mut sample = Mask::new(1, 1).unwrap();
    sample.fill_path(p, rule, false, Transform::from_translate(0.5 - x, 0.5 - y));
    sample.data()[0] > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winding_and_dashes_match_pixel_centers() {
        let mut triangle = PathBuilder::new();
        triangle.move_to(0., 0.);
        triangle.line_to(12., 0.);
        triangle.line_to(0., 12.);
        triangle.close();
        let single = triangle.clone().finish().unwrap();
        triangle.push_path(&single);
        let double = triangle.finish().unwrap();
        assert!(contains(&single, 2., 2., false));
        assert!(!contains(&single, 11., 11., false));
        assert!(contains(&double, 2., 2., false));
        assert!(!contains(&double, 2., 2., true));

        let mut line = PathBuilder::new();
        line.move_to(0., 1.5);
        line.line_to(8., 1.5);
        let stroke = Stroke {
            dash: tiny_skia::StrokeDash::new(vec![2., 2.], 0.),
            ..Default::default()
        };
        let ink = stroked(line.finish().unwrap(), stroke, Transform::identity(), 1.).unwrap();
        for i in 0..8 {
            assert_eq!(contains(&ink, i as f32 + 0.5, 1.5, false), i % 4 < 2);
        }
    }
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
