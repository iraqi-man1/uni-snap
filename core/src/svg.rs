//! A small reader for the path data of the icons.
use crate::{pt, Point};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

/// Next number. Arc flags may be written without a space after them ("a2 2 0 012 2").
fn number(s: &mut &str, flag: bool) -> Option<f64> {
    *s = s.trim_start_matches([' ', ',']);
    let mut end = 0;
    let mut dot = false;
    for (i, c) in s.char_indices() {
        match c {
            '0'..='9' => {}
            '-' | '+' if i == 0 => {}
            '.' if !dot => dot = true,
            _ => break,
        }
        end = i + 1;
        if flag {
            break;
        }
    }
    let (n, rest) = s.split_at(end);
    let n = n.parse().ok()?;
    *s = rest;
    Some(n)
}

/// Part of a circle, as curves of at most a quarter turn each.
fn arc(from: Point, to: Point, r: f64, large: bool, sweep: bool, out: &mut Vec<Seg>) {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let half = (to - from) * 0.5;
    let r = r.max(half.length()); // the format asks for this when a radius is too small
    let height = (r * r - half.dot(half)).max(0.0).sqrt() / half.length();
    let center = from + half + half.turned() * if large == sweep { -height } else { height };
    let angle = |p: Point| (p.y - center.y).atan2(p.x - center.x);
    let start = angle(from);
    let mut turn = (angle(to) - start).rem_euclid(TAU);
    if !sweep {
        turn -= TAU;
    }
    let parts = (turn.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0);
    let step = turn / parts;
    let reach = 4.0 / 3.0 * (step / 4.0).tan() * r;
    let on = |a: f64| pt(a.cos(), a.sin());
    for i in 0..parts as u32 {
        let (a, b) = (start + step * i as f64, start + step * (i + 1) as f64);
        let end = if i + 1 == parts as u32 { to } else { center + on(b) * r };
        out.push(Seg::Cubic(center + on(a) * r + on(a).turned() * reach, center + on(b) * r - on(b).turned() * reach, end));
    }
}

/// Supports M, L, H, V, C, A and Z, absolute and relative.
pub fn parse(mut s: &str) -> Vec<Seg> {
    let (mut out, mut at, mut start, mut cmd) = (Vec::new(), pt(0.0, 0.0), pt(0.0, 0.0), 'M');
    loop {
        s = s.trim_start_matches([' ', ',']);
        let Some(c) = s.chars().next() else { return out };
        if c.is_ascii_alphabetic() {
            cmd = c;
            s = &s[1..];
        }
        let from = if cmd.is_ascii_lowercase() { at } else { pt(0.0, 0.0) };
        let mut n = || number(&mut s, false).expect("icon data is fixed");
        match cmd.to_ascii_uppercase() {
            'M' => {
                at = from + pt(n(), n());
                start = at;
                out.push(Seg::Move(at));
                cmd = if cmd == 'm' { 'l' } else { 'L' };
            }
            'L' => {
                at = from + pt(n(), n());
                out.push(Seg::Line(at));
            }
            'H' => {
                at.x = from.x + n();
                out.push(Seg::Line(at));
            }
            'V' => {
                at.y = from.y + n();
                out.push(Seg::Line(at));
            }
            'C' => {
                let (a, b, c) = (from + pt(n(), n()), from + pt(n(), n()), from + pt(n(), n()));
                at = c;
                out.push(Seg::Cubic(a, b, c));
            }
            'A' => {
                let (rx, ry, turn) = (n(), n(), n());
                let mut flag = || number(&mut s, true).expect("icon data is fixed") != 0.0;
                let (large, sweep) = (flag(), flag());
                let mut n = || number(&mut s, false).expect("icon data is fixed");
                let to = from + pt(n(), n());
                assert!(rx == ry && turn == 0.0, "the icons only use circles");
                arc(at, to, rx, large, sweep, &mut out);
                at = to;
            }
            'Z' => {
                at = start;
                out.push(Seg::Close);
            }
            other => panic!("unsupported path command {other}"),
        }
    }
}

#[test]
fn reads_relative_and_packed_numbers() {
    use Seg::*;
    assert_eq!(parse("m15 14 5-5-5-5"), [Move(pt(15.0, 14.0)), Line(pt(20.0, 9.0)), Line(pt(15.0, 4.0))]);
    assert_eq!(parse("M10 8h.01"), [Move(pt(10.0, 8.0)), Line(pt(10.01, 8.0))]);
    let corner = parse("M4 7V5a1 1 0 0 1 1-1z");
    assert!(matches!(corner[..], [Move(_), Line(_), Cubic(_, _, end), Close] if end == pt(5.0, 4.0)));
    assert_eq!(parse("M1 1c-1.1 0-2-.9-2-2")[1], Cubic(pt(-0.10000000000000009, 1.0), pt(-1.0, 1.0 - 0.9), pt(-1.0, -1.0)));
}

#[test]
fn arcs_stay_on_their_circle() {
    // Three quarters of a circle around (5, 5), and the short way round.
    for (path, count) in [("M10 5A5 5 0 1 1 5 0", 3), ("M10 5A5 5 0 0 0 5 0", 1), ("M0 5a5 5 0 1 0 10 0", 2)] {
        let mut at = pt(0.0, 0.0);
        let mut curves = 0;
        for seg in parse(path) {
            if let Seg::Cubic(a, b, c) = seg {
                let middle = (at + a * 3.0 + b * 3.0 + c) * 0.125;
                assert!((middle.distance(pt(5.0, 5.0)) - 5.0).abs() < 0.01, "{path}: {middle:?}");
                curves += 1;
                at = c;
            } else if let Seg::Move(p) = seg {
                at = p;
            }
        }
        assert_eq!(curves, count, "{path}");
    }
}
