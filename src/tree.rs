//! The tree outline: pure geometry, no SolidCraft calls, so it can be tested natively.
//! Sketch coordinates in mm, x across, y up the tree, y = 0 at the foot.

use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub height: f64,
    pub width: f64,
    pub branches: u32,
    pub thickness: f64,
    /// How far the branch tips hang below their inner corner, percent.
    pub droop: f64,
    /// How deep the gaps between branches cut towards the middle, percent.
    pub depth: f64,
    /// Needle points under each branch.
    pub needles: u32,
    /// Random variation, percent.
    pub irregularity: f64,
    pub seed: u32,
    pub trunk_height: f64,
    pub trunk_width: f64,
    pub stars: u32,
    pub star_size: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            height: 600.0, width: 360.0, branches: 9, thickness: 6.0,
            droop: 45.0, depth: 65.0, needles: 1, irregularity: 30.0, seed: 1,
            trunk_height: 60.0, trunk_width: 45.0, stars: 3, star_size: 50.0,
        }
    }
}

impl Params {
    pub fn from_json(v: &Value) -> Result<Params, (String, String)> {
        let d = Params::default();
        let num = |key: &str, def: f64, lo: f64, hi: f64| -> Result<f64, (String, String)> {
            let x = match v.get(key) {
                None | Some(Value::Null) => def,
                Some(x) => x.as_f64().ok_or((key.to_string(), "not a number".to_string()))?,
            };
            if !(lo..=hi).contains(&x) {
                return Err((key.to_string(), format!("must be between {lo} and {hi}")));
            }
            Ok(x)
        };
        let p = Params {
            height: num("height", d.height, 50.0, 5000.0)?,
            width: num("width", d.width, 30.0, 3000.0)?,
            branches: num("branches", d.branches as f64, 2.0, 25.0)? as u32,
            thickness: num("thickness", d.thickness, 0.5, 100.0)?,
            droop: num("droop", d.droop, 0.0, 100.0)?,
            depth: num("depth", d.depth, 10.0, 100.0)?,
            needles: num("needles", d.needles as f64, 0.0, 3.0)? as u32,
            irregularity: num("irregularity", d.irregularity, 0.0, 100.0)?,
            seed: num("seed", d.seed as f64, 0.0, 1_000_000.0)? as u32,
            trunk_height: num("trunk_height", d.trunk_height, 0.0, 2000.0)?,
            trunk_width: num("trunk_width", d.trunk_width, 5.0, 1000.0)?,
            stars: num("stars", d.stars as f64, 0.0, 12.0)? as u32,
            star_size: num("star_size", d.star_size, 8.0, 500.0)?,
        };
        if p.trunk_height > p.height * 0.5 {
            return Err(("trunk_height".into(), "must be at most half the height".into()));
        }
        if p.trunk_height > 0.0 && p.trunk_width > p.width * 0.5 {
            return Err(("trunk_width".into(), "must be at most half the width".into()));
        }
        Ok(p)
    }
}

pub type Pt = [f64; 2];

#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Line(Pt, Pt),
    /// Start, a point passed through, end.
    Arc(Pt, Pt, Pt),
}

impl Seg {
    fn reversed_mirrored(self) -> Seg {
        let m = |p: Pt| [if p[0] == 0.0 { 0.0 } else { -p[0] }, p[1]];
        match self {
            Seg::Line(a, b) => Seg::Line(m(b), m(a)),
            Seg::Arc(a, t, b) => Seg::Arc(m(b), m(t), m(a)),
        }
    }
}

pub struct Tree {
    /// 1 when the outline got its full curves and needles; less when they had to be trimmed.
    pub detail: f64,
    pub outline: Vec<Seg>,
    pub stars: Vec<Vec<Seg>>,
}

/// splitmix64: the same seed always gives the same tree.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// -1 to 1.
    fn sym(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }
}

fn round(p: Pt) -> Pt {
    [(p[0] * 1000.0).round() / 1000.0, (p[1] * 1000.0).round() / 1000.0]
}
fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
fn len(a: Pt) -> f64 {
    a[0].hypot(a[1])
}
fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Unit normal to the left of a -> b.
fn left(a: Pt, b: Pt) -> Pt {
    let d = sub(b, a);
    let l = len(d).max(1e-9);
    [-d[1] / l, d[0] / l]
}

/// An arc from a to b whose middle stands `sag` x chord off to the left (negative: right).
fn arc(a: Pt, b: Pt, sag: f64) -> Seg {
    let (a, b) = (round(a), round(b));
    let chord = len(sub(b, a));
    if (sag * chord).abs() < 0.2 {
        return Seg::Line(a, b);
    }
    let n = left(a, b);
    let m = lerp(a, b, 0.5);
    Seg::Arc(a, round([m[0] + n[0] * sag * chord, m[1] + n[1] * sag * chord]), b)
}

/// Extra height of the top point, in branch spacings.
const SPIRE: f64 = 0.9;

/// The right half, from the apex down to the foot (x >= 0).
/// `fluff` scales the curvature and the needles; it is lowered when the outline would cross itself.
fn side(p: &Params, rng: &mut Rng, fluff: f64) -> Vec<Seg> {
    let n = p.branches as usize;
    let h = p.height;
    let yb = p.trunk_height;
    let half = p.width / 2.0;
    let irr = p.irregularity / 100.0;

    // Branch tips, top to bottom. Index 0 is the apex.
    let mut y = vec![h; n + 1];
    let mut w = vec![0.0; n + 1];
    for i in 1..=n {
        let t = i as f64 / n as f64;
        // The first branch starts lower than an even share would, leaving a long point on top.
        let down = (i as f64 + SPIRE) / (n as f64 + SPIRE);
        y[i] = h - (h - yb) * down.powf(1.12);
        w[i] = half * (0.15 + 0.85 * t.powf(0.92));
    }
    let even = y.clone();
    for i in 1..n {
        let s = (even[i - 1] - even[i]).min(even[i] - even[i + 1]);
        y[i] += irr * 0.3 * s * rng.sym();
        w[i] = (w[i] * (1.0 + irr * 0.22 * rng.sym())).min(half);
    }

    // Inner corners below each tip.
    let cut = 0.8 * p.depth / 100.0;
    let mut corner = vec![[0.0, h]; n + 1];
    for i in 1..n {
        let s = (y[i - 1] - y[i]).min(y[i] - y[i + 1]);
        let jitter = 1.0 + irr * 0.2 * rng.sym();
        let x = (w[i] * (1.0 - cut) * jitter).min(w[i].min(w[i + 1]) * 0.85);
        corner[i] = [x, y[i] + 0.85 * p.droop / 100.0 * s];
    }

    let mut out = Vec::new();
    for i in 1..=n {
        let from = corner[i - 1];
        let tip = [w[i], y[i]];
        // Upper edge: hollow, bowing towards the inside of the tree (right of travel),
        // so it leaves the corner steeply and flattens out towards the tip.
        let mut sag = 0.12 * fluff;
        if i == 1 {
            // Hollow the top point only so far that each side stays 8 degrees off upright,
            // or the two would cross. An arc's end turns from its chord by 2 atan(2 sag).
            let spare = (tip[0].atan2(h - tip[1]) - 8f64.to_radians()).max(0.0);
            sag = (0.085 * fluff).min((spare / 2.0).tan() / 2.0);
        }
        let top = arc(from, tip, -sag);
        out.push(top);
        let mut upper = Vec::new();
        sample(&top, &mut upper);
        upper.push(round(tip));
        // The way back from the tip along the upper edge; the underside leaves at TIP from it.
        let edge = sub(tip, from);
        let back = edge[1].atan2(edge[0]) + 2.0 * (2.0 * sag).atan() + std::f64::consts::PI;
        // Under the top point, needles are sized like their neighbours', not after its length.
        let spacing = if i == 1 { (y[0] - y[1]).min(y[1] - y[2]) } else { y[i - 1] - y[i] };
        if i < n {
            // The inner corner stays well inside the branch, below the edge above it.
            let x = corner[i][0];
            let above = upper.windows(2).find(|s| s[0][0] <= x && x <= s[1][0]).map_or(from[1], |s| {
                s[0][1] + (s[1][1] - s[0][1]) * (x - s[0][0]) / (s[1][0] - s[0][0]).max(1e-9)
            });
            corner[i][1] = corner[i][1].min(tip[1] + 0.5 * (above - tip[1]));
            under(&mut out, &upper, tip, corner[i], back + TIP, spacing, p.needles, rng, irr, fluff);
        } else if yb > 0.0 {
            // The last underside runs into the trunk, the trunk down to the foot.
            let joint = [p.trunk_width / 2.0, yb + 0.85 * p.droop / 100.0 * spacing];
            under(&mut out, &upper, tip, joint, back + TIP, spacing, p.needles, rng, irr, fluff);
            let foot = round([p.trunk_width / 2.0, 0.0]);
            out.push(Seg::Line(round(joint), foot));
            out.push(Seg::Line(foot, [0.0, 0.0]));
        } else {
            // No trunk: a flat foot to stand on.
            out.push(Seg::Line(round(tip), [0.0, 0.0]));
        }
    }
    out
}

/// The angle of a branch tip.
const TIP: f64 = 24.0 * std::f64::consts::PI / 180.0;

/// Start, a point passed through, end; a line when that is all but straight.
fn arc3(a: Pt, t: Pt, b: Pt) -> Seg {
    let (a, t, b) = (round(a), round(t), round(b));
    let n = left(a, b);
    if ((t[0] - a[0]) * n[0] + (t[1] - a[1]) * n[1]).abs() < 0.2 {
        Seg::Line(a, b)
    } else {
        Seg::Arc(a, t, b)
    }
}

/// The underside of a branch, from its tip back in to the inner corner, with needle points.
/// It follows a curve that leaves the tip in the direction `heading`.
#[allow(clippy::too_many_arguments)]
fn under(out: &mut Vec<Seg>, upper: &[Pt], tip: Pt, corner: Pt, heading: f64, spacing: f64, needles: u32, rng: &mut Rng, irr: f64, fluff: f64) {
    let chord = len(sub(corner, tip));
    let reach = 0.45 * chord;
    let pull = [tip[0] + reach * heading.cos(), tip[1] + reach * heading.sin()];
    let base = |t: f64| lerp(lerp(tip, pull, t), lerp(pull, corner, t), t);
    // Travel runs inwards, so the left of it is down, out of the branch.
    let at = |t: f64, off: f64| {
        let n = left(base((t - 0.01).max(0.0)), base((t + 0.01).min(1.0)));
        let q = base(t);
        [q[0] + n[0] * off, q[1] + n[1] * off]
    };
    let places: &[f64] = match needles {
        0 => &[],
        1 => &[0.50],
        2 => &[0.36, 0.66],
        _ => &[0.30, 0.52, 0.74],
    };
    // Where the last needle left off: how far along and how far off the curve.
    let (mut t0, mut off0) = (0.0, 0.0);
    for (k, &place) in places.iter().enumerate() {
        let t = place + irr * 0.04 * rng.sym();
        let (tv, tq) = (t + 0.07, t - 0.04);
        let size = fluff * 0.19 * spacing.min(chord) * (1.0 - 0.12 * k as f64) * (1.0 + irr * 0.35 * rng.sym())
            / (1.0 + 0.3 * (needles as f64 - 1.0));
        // A needle cuts into the branch: never more than the branch has room for there.
        let size = size.min(0.55 * distance(base(tv), upper));
        if size < 2.0 {
            continue;
        }
        let (v, q) = (at(tv, -size * 0.6), at(tq, size));
        let tm = (t0 + tv) / 2.0;
        // The first stretch keeps to the curve, so the tip stays as broad as it should.
        let through = if t0 == 0.0 { at(tm, 0.0) } else { at(tm, (off0 - size * 0.6) / 2.0) };
        out.push(arc3(at(t0, off0), through, v));
        out.push(Seg::Line(round(v), round(q)));
        (t0, off0) = (tq, size);
    }
    out.push(arc3(at(t0, off0), at((t0 + 1.0) / 2.0, off0 / 3.0), corner));
}

/// Points along a segment, without its end.
fn sample(s: &Seg, out: &mut Vec<Pt>) {
    match *s {
        Seg::Line(a, _) => out.push(a),
        Seg::Arc(a, t, b) => {
            let (c, ccw) = circle(a, t, b);
            let r = len(sub(a, c));
            let ang = |p: Pt| (p[1] - c[1]).atan2(p[0] - c[0]);
            let tau = std::f64::consts::TAU;
            let to_end = (ang(b) - ang(a)).rem_euclid(tau);
            let sweep = if ccw { to_end } else { to_end - tau };
            for i in 0..8 {
                let g = ang(a) + sweep * i as f64 / 8.0;
                out.push([c[0] + r * g.cos(), c[1] + r * g.sin()]);
            }
        }
    }
}

/// The centre of the circle through three points, and whether a -> t -> b runs counter-clockwise.
fn circle(a: Pt, t: Pt, b: Pt) -> (Pt, bool) {
    // Worked from `a`, so that a long flat arc far from the origin keeps its precision.
    let (u, v) = (sub(t, a), sub(b, a));
    let d = 2.0 * (u[0] * v[1] - u[1] * v[0]);
    let (uu, vv) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    let c = [a[0] + (v[1] * uu - u[1] * vv) / d, a[1] + (u[0] * vv - v[0] * uu) / d];
    (c, d > 0.0)
}

fn polygon(segs: &[Seg]) -> Vec<Pt> {
    let mut pts = Vec::new();
    for s in segs {
        sample(s, &mut pts);
    }
    pts
}

pub fn crosses_itself(pts: &[Pt]) -> bool {
    let n = pts.len();
    let o = |a: Pt, b: Pt, c: Pt| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    // Sweep from left to right, so only pieces that share some x are compared.
    let mut pieces: Vec<(f64, f64, usize)> = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            (a[0].min(b[0]), a[0].max(b[0]), i)
        })
        .collect();
    pieces.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (k, &(_, right, i)) in pieces.iter().enumerate() {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        for &(_, _, j) in pieces[k + 1..].iter().take_while(|p| p.0 <= right) {
            let (c, d) = (pts[j], pts[(j + 1) % n]);
            // Neighbours share an end.
            if (i + 1) % n == j || (j + 1) % n == i {
                continue;
            }
            if a[1].max(b[1]) < c[1].min(d[1]) || c[1].max(d[1]) < a[1].min(b[1]) {
                continue;
            }
            if o(a, b, c) * o(a, b, d) <= 0.0 && o(c, d, a) * o(c, d, b) <= 0.0 {
                return true;
            }
        }
    }
    false
}

fn inside(p: Pt, poly: &[Pt]) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            c = !c;
        }
    }
    c
}

fn distance(p: Pt, poly: &[Pt]) -> f64 {
    let mut best = f64::MAX;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let ab = sub(b, a);
        let t = ((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12);
        best = best.min(len(sub(p, lerp(a, b, t.clamp(0.0, 1.0)))));
    }
    best
}

/// Whether the outline comes within `limit` of `p`.
fn near(p: Pt, poly: &[Pt], limit: f64) -> bool {
    (0..poly.len()).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        a[0].min(b[0]) - limit < p[0]
            && a[0].max(b[0]) + limit > p[0]
            && a[1].min(b[1]) - limit < p[1]
            && a[1].max(b[1]) + limit > p[1]
            && distance(p, &[a, b]) < limit
    })
}

/// A four-point star, `size` tall.
fn star(c: Pt, size: f64) -> Vec<Seg> {
    let r = size / 2.0;
    let tips = [[0.0, r], [0.72 * r, 0.0], [0.0, -r], [-0.72 * r, 0.0]];
    let at = |p: Pt| [c[0] + p[0], c[1] + p[1]];
    // Clockwise, so a negative sag bows each side in towards the middle.
    (0..4).map(|i| arc(at(tips[i]), at(tips[(i + 1) % 4]), -0.12)).collect()
}

/// Spread the stars over the foliage, each with wood all round. Fewer when they do not fit.
fn place_stars(p: &Params, poly: &[Pt]) -> Vec<Vec<Seg>> {
    let mut rng = Rng(p.seed as u64 ^ 0x5EED_57A2);
    let r = p.star_size / 2.0;
    let margin = (p.star_size * 0.25).max(p.thickness * 2.0);
    let mut placed: Vec<Pt> = Vec::new();
    for _ in 0..p.stars {
        let mut best: Option<(f64, Pt)> = None;
        let mut found = 0;
        for _ in 0..4000 {
            let c = [rng.sym() * p.width / 2.0, p.trunk_height + rng.unit() * (p.height - p.trunk_height)];
            if !inside(c, poly) || near(c, poly, r + margin) {
                continue;
            }
            let apart = placed.iter().map(|&q| len(sub(c, q))).fold(f64::MAX, f64::min);
            if apart < p.star_size + margin {
                continue;
            }
            // Far from the other stars, with a little chance so they do not line up.
            let score = apart.min(p.width) * (0.7 + 0.3 * rng.unit());
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, c));
            }
            found += 1;
            if found == 24 {
                break;
            }
        }
        match best {
            Some((_, c)) => placed.push(c),
            None => break,
        }
    }
    placed.iter().map(|&c| star(c, p.star_size)).collect()
}

pub fn generate(p: &Params) -> Result<Tree, String> {
    for fluff in [1.0, 0.7, 0.45, 0.2, 0.0] {
        let right = side(p, &mut Rng(p.seed as u64), fluff);
        let mirrored = side(p, &mut Rng(p.seed as u64 ^ 0xA5A5_0000_0000), fluff);
        let mut outline = right;
        outline.extend(mirrored.into_iter().rev().map(Seg::reversed_mirrored));
        // The two halves of the foot are one line.
        join_foot(&mut outline);
        let poly = polygon(&outline);
        if !crosses_itself(&poly) {
            let stars = place_stars(p, &poly);
            return Ok(Tree { detail: fluff, outline, stars });
        }
    }
    Err("the branches run into each other: use fewer branches, less droop or less irregularity".into())
}

fn join_foot(outline: &mut Vec<Seg>) {
    let at = outline.windows(2).position(|w| {
        matches!((w[0], w[1]), (Seg::Line(_, m), Seg::Line(n, _)) if m == [0.0, 0.0] && n == [0.0, 0.0])
    });
    if let Some(i) = at {
        if let (Seg::Line(a, _), Seg::Line(_, b)) = (outline[i], outline[i + 1]) {
            outline[i] = Seg::Line(a, b);
            outline.remove(i + 1);
        }
    }
}

/// The whole drawing as one sketch feature for `timeline.add`: one call however many
/// branches there are. Neighbouring curves share their end points, so the loops are closed.
pub fn sketch_feature(tree: &Tree) -> Value {
    let mut points = vec![json!({"id": "origin", "pos": [0.0, 0.0], "fixed": true})];
    let mut shared: HashMap<(i64, i64), usize> = HashMap::from([((0, 0), 0)]);
    let mut point = |points: &mut Vec<Value>, p: Pt| -> usize {
        let key = ((p[0] * 1000.0).round() as i64, (p[1] * 1000.0).round() as i64);
        *shared.entry(key).or_insert_with(|| {
            points.push(json!({"id": format!("p{}", points.len()), "pos": p, "fixed": false}));
            points.len() - 1
        })
    };
    let mut curves = Vec::new();
    let (mut lines, mut arcs) = (0, 0);
    for s in tree.outline.iter().chain(tree.stars.iter().flatten()) {
        match *s {
            Seg::Line(a, b) => {
                lines += 1;
                let (a, b) = (point(&mut points, a), point(&mut points, b));
                curves.push(json!({"id": format!("l{lines}"), "type": "line", "a": a, "b": b, "construction": false}));
            }
            Seg::Arc(start, through, end) => {
                arcs += 1;
                // An arc is stored counter-clockwise from `a` to `b` about `c`.
                let (c, ccw) = circle(start, through, end);
                let (a, b) = (point(&mut points, start), point(&mut points, end));
                points.push(json!({"id": format!("a{arcs}.center"), "pos": c, "fixed": false}));
                let mut arc = json!({"id": format!("a{arcs}"), "type": "arc", "c": points.len() - 1,
                    "a": if ccw { a } else { b }, "b": if ccw { b } else { a }, "construction": false});
                if !ccw {
                    arc["reversed"] = json!(true);
                }
                curves.push(arc);
            }
        }
    }
    json!({
        "type": "sketch",
        "name": "Tree outline",
        "plane": {"type": "origin", "name": "XY"},
        "suppressed": false,
        "sketch": {"constraints": [], "counters": {"l": lines, "a": arcs}, "points": points, "curves": curves},
    })
}

/// The extrude that gives the drawing its thickness; regions inside the outline stay holes.
pub fn extrude(p: &Params, sketch: Value) -> Value {
    json!({"sketch": sketch, "distance": format!("{} mm", p.thickness), "operation": "new"})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many settings: every one that is accepted gives one outline that does not cross itself,
    /// closes, and has its stars inside.
    #[test]
    fn settings_sweep() {
        let mut rng = Rng(7);
        let (mut built, mut trimmed, mut refused) = (0, 0, 0);
        for _ in 0..600 {
            let height = 100.0 + rng.unit() * 1900.0;
            let width = height * (0.3 + rng.unit() * 0.6);
            let trunk = if rng.unit() < 0.3 { 0.0 } else { height * 0.1 };
            let p = Params {
                height,
                width,
                branches: 3 + (rng.unit() * 15.0) as u32,
                droop: rng.unit() * 100.0,
                depth: 20.0 + rng.unit() * 80.0,
                needles: (rng.unit() * 4.0) as u32,
                irregularity: rng.unit() * 100.0,
                seed: (rng.unit() * 1000.0) as u32,
                trunk_height: trunk,
                trunk_width: width * 0.13,
                stars: (rng.unit() * 6.0) as u32,
                star_size: height * 0.07,
                ..Params::default()
            };
            match generate(&p) {
                Err(_) => refused += 1,
                Ok(t) => {
                    built += 1;
                    if t.detail < 1.0 {
                        trimmed += 1;
                    }
                    let poly = polygon(&t.outline);
                    assert!(!crosses_itself(&poly), "{p:?}");
                    let ends = |s: &Seg| match *s {
                        Seg::Line(a, b) | Seg::Arc(a, _, b) => (a, b),
                    };
                    for i in 0..t.outline.len() {
                        let next = (i + 1) % t.outline.len();
                        assert_eq!(ends(&t.outline[i]).1, ends(&t.outline[next]).0, "open at {i}: {p:?}");
                    }
                    for star in &t.stars {
                        assert!(polygon(star).iter().all(|&q| inside(q, &poly)), "star outside: {p:?}");
                    }
                }
            }
        }
        println!("built {built}, trimmed {trimmed}, refused {refused}");
    }
}
