//! Measuring a silkscreen export: what a layer draws and which character it is.

use std::collections::BTreeMap;

use etcharion_model::Layer;

use super::Wanted;
use super::table::Glyph;

/// A stroke of the layer, in millimetres.
pub(super) struct Stroke {
    points: Vec<[f64; 2]>,
}

impl Stroke {
    /// Where the stroke sits along one axis, for grouping.
    fn centre(&self, horizontal: bool) -> f64 {
        let axis = usize::from(!horizontal);
        let sum: f64 = self.points.iter().map(|point| point[axis]).sum();
        sum / self.points.len().max(1) as f64
    }

    /// The low corner of its bounding box.
    fn low(&self) -> [f64; 2] {
        let mut out = [f64::INFINITY; 2];
        for point in &self.points {
            for axis in 0..2 {
                out[axis] = out[axis].min(point[axis]);
            }
        }
        out
    }

    /// The high corner of its bounding box.
    fn high(&self) -> [f64; 2] {
        let mut out = [f64::NEG_INFINITY; 2];
        for point in &self.points {
            for axis in 0..2 {
                out[axis] = out[axis].max(point[axis]);
            }
        }
        out
    }

    /// The longest side of its bounding box.
    fn length(&self) -> f64 {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for point in &self.points {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        (high[0] - low[0]).max(high[1] - low[1])
    }
}

/// One character as the export draws it.
///
/// `x` runs across the character's own step and `y` up from the baseline, both
/// in units of the cap height, so a table measured from one face can be drawn
/// at any size.
#[derive(Clone, Default)]
struct Sample {
    strokes: Vec<Vec<[f64; 2]>>,
    ink: [f64; 2],
}

/// Every stroked object of a layer, in millimetres.
pub(super) fn read_strokes(layer: &Layer) -> Vec<Stroke> {
    let mut out = Vec::new();
    for object in &layer.objects {
        let points = layer.object_points(object);
        if points.len() < 2 {
            continue;
        }
        out.push(Stroke {
            points: points
                .iter()
                .map(|point| [point.x.get() as f64 / 1e6, point.y.get() as f64 / 1e6])
                .collect(),
        });
    }
    out
}

/// Measures every character of every string it can.
pub(super) fn measure(
    strokes: &[Stroke],
    wanted: &[Wanted],
    known: &[char],
) -> BTreeMap<char, Glyph> {
    let mut measured: Vec<(Wanted, Vec<Sample>, f64)> = Vec::new();
    for want in wanted {
        let Some((glyphs, ink, step)) = measure_line(strokes, want) else {
            continue;
        };
        if std::env::var_os("GLYPHS_DEBUG").is_some() {
            let [a, b, c, d] = want.area;
            eprintln!(
                "{:?} box {:.2}x{:.2} ink {:.3} step {:.3} glyphs {}",
                want.text,
                c - a,
                d - b,
                ink,
                step,
                glyphs.len()
            );
        }
        measured.push((want.clone(), glyphs, ink));
    }
    let mut seen: BTreeMap<char, Vec<Sample>> = BTreeMap::new();
    for (want, glyphs, _) in measured {
        for (character, glyph) in want.text.chars().zip(glyphs) {
            seen.entry(character).or_default().push(glyph);
        }
    }
    seen.into_iter()
        .map(|(character, samples)| {
            let picked = medoid(&samples);
            (
                character,
                Glyph {
                    strokes: picked.strokes.clone(),
                    ink: picked.ink,
                    samples: samples.len(),
                    spread: spread(&samples),
                    borrowed: known.contains(&character),
                },
            )
        })
        .collect()
}

/// The sample that agrees best with its fellows, cleaned of stray strokes.
///
/// A caption drawn tight against the artwork lands a stroke or two in the wrong
/// cell, so the glyph is the sample closest to the others - measured as the
/// distance from its strokes to theirs - and any stroke they do not support is
/// dropped.
fn medoid(samples: &[Sample]) -> Sample {
    if samples.len() == 1 {
        return samples[0].clone();
    }
    let clouds: Vec<Vec<[f64; 2]>> = samples.iter().map(cloud).collect();
    let fields: Vec<Vec<f32>> = clouds.iter().map(|points| distances(points)).collect();
    // What most samples draw is the character; a sample that is unlike the rest
    // - a piece of artwork in its cell, or a glyph of a different face - is not.
    let mut votes = vec![0_usize; GRID * GRID];
    for field in &fields {
        for (vote, distance) in votes.iter_mut().zip(field.iter()) {
            if *distance < 2.0 {
                *vote += 1;
            }
        }
    }
    let half = samples.len().div_ceil(2);
    let mut agreed = Vec::new();
    for (index, vote) in votes.iter().enumerate() {
        if *vote >= half {
            agreed.push([
                (index % GRID) as f64 / (GRID as f64 - 1.0),
                1.0 - (index / GRID) as f64 / (GRID as f64 - 1.0),
            ]);
        }
    }
    let support = distances(&agreed);
    let mut best = 0;
    let mut best_cost = f32::INFINITY;
    for (index, points) in clouds.iter().enumerate() {
        let cost = reach(points, &support);
        if cost < best_cost {
            best_cost = cost;
            best = index;
        }
    }
    let mut picked = samples[best].clone();
    picked.ink = ink_of(&picked.strokes);
    picked
}

/// A sample's points in its own ink box, which is how two samples of one
/// character are put on top of each other.
fn cloud(sample: &Sample) -> Vec<[f64; 2]> {
    let ink = ink_box(&sample.strokes);
    let mut out = Vec::new();
    for stroke in &sample.strokes {
        for pair in stroke.windows(2) {
            let steps = 8;
            for step in 0..=steps {
                let t = step as f64 / steps as f64;
                let point = [
                    pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                    pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                ];
                out.push(unit(point, ink));
            }
        }
    }
    out
}

/// A point of a glyph in the unit square its ink covers.
fn unit(point: [f64; 2], ink: [f64; 4]) -> [f64; 2] {
    [
        ((point[0] - ink[0]) / (ink[1] - ink[0]).max(1e-6)).clamp(0.0, 1.0),
        ((point[1] - ink[2]) / (ink[3] - ink[2]).max(1e-6)).clamp(0.0, 1.0),
    ]
}

/// How far a sample's points sit from another sample's strokes, in cells.
fn reach(points: &[[f64; 2]], field: &[f32]) -> f32 {
    if points.is_empty() {
        return f32::INFINITY;
    }
    let mut total = 0.0;
    for point in points {
        let column = (point[0] * (GRID as f64 - 1.0)).round() as usize;
        let row = ((1.0 - point[1]) * (GRID as f64 - 1.0)).round() as usize;
        total += field[row.min(GRID - 1) * GRID + column.min(GRID - 1)];
    }
    total / points.len() as f32
}

/// The distance, in cells, from every cell of the grid to the nearest stroke.
fn distances(points: &[[f64; 2]]) -> Vec<f32> {
    let mut field = vec![f32::INFINITY; GRID * GRID];
    for point in points {
        let column = (point[0] * (GRID as f64 - 1.0)).round() as usize;
        let row = ((1.0 - point[1]) * (GRID as f64 - 1.0)).round() as usize;
        field[row.min(GRID - 1) * GRID + column.min(GRID - 1)] = 0.0;
    }
    let step = 1.0_f32;
    let diagonal = std::f32::consts::SQRT_2;
    for row in 0..GRID {
        for column in 0..GRID {
            let mut value = field[row * GRID + column];
            if row > 0 {
                value = value.min(field[(row - 1) * GRID + column] + step);
                if column > 0 {
                    value = value.min(field[(row - 1) * GRID + column - 1] + diagonal);
                }
                if column + 1 < GRID {
                    value = value.min(field[(row - 1) * GRID + column + 1] + diagonal);
                }
            }
            if column > 0 {
                value = value.min(field[row * GRID + column - 1] + step);
            }
            field[row * GRID + column] = value;
        }
    }
    for row in (0..GRID).rev() {
        for column in (0..GRID).rev() {
            let mut value = field[row * GRID + column];
            if row + 1 < GRID {
                value = value.min(field[(row + 1) * GRID + column] + step);
                if column > 0 {
                    value = value.min(field[(row + 1) * GRID + column - 1] + diagonal);
                }
                if column + 1 < GRID {
                    value = value.min(field[(row + 1) * GRID + column + 1] + diagonal);
                }
            }
            if column + 1 < GRID {
                value = value.min(field[row * GRID + column + 1] + step);
            }
            field[row * GRID + column] = value;
        }
    }
    field
}

/// The spread of a character that was only drawn once, so nobody can say.
const UNKNOWN_SPREAD: f64 = 999.0;

/// How far a character's samples sit from one another, in cells.
///
/// A character drawn once is taken on trust; one drawn many times has to look
/// the same every time, and a low figure says the cells it came from were not
/// cut cleanly.
fn spread(samples: &[Sample]) -> f64 {
    if samples.len() < 2 {
        return UNKNOWN_SPREAD;
    }
    let fields: Vec<Vec<f32>> = samples
        .iter()
        .map(|sample| distances(&cloud(sample)))
        .collect();
    let mut scores: Vec<f32> = Vec::new();
    for (index, sample) in samples.iter().enumerate() {
        let points = cloud(sample);
        for (other, field) in fields.iter().enumerate() {
            if other != index {
                scores.push(reach(&points, field));
            }
        }
    }
    scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    f64::from(scores.get(scores.len() / 2).copied().unwrap_or(0.0))
}

/// The span of the ink of a set of strokes.
fn ink_of(strokes: &[Vec<[f64; 2]>]) -> [f64; 2] {
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for point in strokes.iter().flatten() {
        low = low.min(point[0]);
        high = high.max(point[0]);
    }
    if low > high { [0.0, 1.0] } else { [low, high] }
}

/// A glyph drawn into a fixed grid, for comparing shapes.
const GRID: usize = 48;

/// The box a glyph's ink covers: left, right, bottom, top.
fn ink_box(strokes: &[Vec<[f64; 2]>]) -> [f64; 4] {
    let mut out = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for point in strokes.iter().flatten() {
        out[0] = out[0].min(point[0]);
        out[1] = out[1].max(point[0]);
        out[2] = out[2].min(point[1]);
        out[3] = out[3].max(point[1]);
    }
    if out[0] > out[1] {
        [0.0, 1.0, 0.0, 1.0]
    } else {
        out
    }
}

/// The strokes that can belong to one string.
///
/// The box the file states is where the string sits, and a stroke of the
/// artwork that crosses it is longer than any glyph, so length is the sieve.
fn near_line<'a>(
    strokes: &'a [Stroke],
    want: &Wanted,
    horizontal: bool,
    cap: f64,
) -> Vec<&'a Stroke> {
    let [x0, y0, x1, y1] = want.area;
    let within =
        |value: f64, low: f64, high: f64| value >= low - 0.35 * cap && value <= high + 0.35 * cap;
    strokes
        .iter()
        .filter(|stroke| {
            let along = stroke.centre(horizontal);
            let across = stroke.centre(!horizontal);
            within(
                along,
                if horizontal { x0 } else { y0 },
                if horizontal { x1 } else { y1 },
            ) && within(
                across,
                if horizontal { y0 } else { x0 },
                if horizontal { y1 } else { x1 },
            ) && stroke.length() < 4.0 * cap
        })
        .collect()
}

/// One string: its strokes grouped into characters and normalized.
fn measure_line(strokes: &[Stroke], want: &Wanted) -> Option<(Vec<Sample>, f64, f64)> {
    let [x0, y0, x1, y1] = want.area;
    let horizontal = (x1 - x0) >= (y1 - y0);
    let cap = if horizontal { y1 - y0 } else { x1 - x0 };
    let count = want.text.chars().count();
    if cap <= 0.0 || count == 0 {
        return None;
    }
    let debug = std::env::var_os("GLYPHS_DEBUG").is_some();
    let (start, end) = if horizontal { (x0, x1) } else { (y0, y1) };
    let mut chosen = near_line(strokes, want, horizontal, cap);
    if chosen.len() < count {
        if debug {
            eprintln!(
                "skip {:?}: {} strokes for {count} characters",
                want.text,
                chosen.len()
            );
        }
        return None;
    }
    let mut groups = if count == 1 {
        // One character has no neighbours to be told apart from, and its own
        // strokes share a centre, so the whole line is its cell.
        vec![(end, chosen.to_vec())]
    } else {
        cut_by_ink(&chosen, horizontal, count)?
    };
    if want.mirror {
        // A bottom silkscreen is drawn as seen through the board: the string
        // runs the other way and every glyph is a mirror image.
        groups.reverse();
    }
    // Put each cell on the ink it holds: the cuts say where a character begins
    // and ends, and the middle of its own ink says where it sits in its step.
    for (centre, members) in &mut groups {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for member in members.iter() {
            for point in &member.points {
                let along = point[usize::from(!horizontal)];
                low = low.min(along);
                high = high.max(along);
            }
        }
        *centre = (low + high) / 2.0;
    }
    let step = if count > 1 {
        let low = groups
            .iter()
            .map(|(at, _)| *at)
            .fold(f64::INFINITY, f64::min);
        let high = groups
            .iter()
            .map(|(at, _)| *at)
            .fold(f64::NEG_INFINITY, f64::max);
        (high - low) / (count - 1) as f64
    } else {
        (end - start) / count as f64
    };
    if step < cap * 0.2 {
        if debug {
            eprintln!(
                "skip {:?}: step {step:.3} under a tenth of the cap",
                want.text
            );
        }
        return None;
    }
    chosen.clear();
    // The line's own ink sets the scale, but a stray stroke of the artwork can
    // land in a cell, so the height and the baseline are the medians over the
    // characters rather than the extremes of the whole line.
    let mut bottoms = Vec::with_capacity(count);
    let mut heights = Vec::with_capacity(count);
    for (_, members) in &groups {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for member in members {
            for point in &member.points {
                let across = if horizontal { point[1] } else { point[0] };
                low = low.min(across);
                high = high.max(across);
            }
        }
        bottoms.push(low);
        heights.push(high - low);
    }
    let ink_low = median(&mut bottoms.clone());
    let ink = cap_of(&heights, &want.text, debug)?;
    let mut out = Vec::with_capacity(count);
    for (centre, members) in groups {
        let cell = centre - step / 2.0;
        let mut glyph = Sample {
            ink: [f64::INFINITY, f64::NEG_INFINITY],
            ..Sample::default()
        };
        for member in members {
            let polyline: Vec<[f64; 2]> = member
                .points
                .iter()
                .map(|point| normalized(*point, horizontal, cell, ink_low, step, ink, want.mirror))
                .collect();
            for point in &polyline {
                glyph.ink[0] = glyph.ink[0].min(point[0]);
                glyph.ink[1] = glyph.ink[1].max(point[0]);
            }
            glyph.strokes.push(polyline);
        }
        if glyph.strokes.is_empty() {
            return None;
        }
        out.push(glyph);
    }
    Some((out, ink, step))
}

/// The height a line's capitals reach: its tallest cell.
///
/// Not the middle one: a line of mixed case has more small letters than
/// capitals, and scaling by their median would draw its capitals twice their
/// size. A cell far taller than the rest is a stroke of the artwork, not a
/// character, and the line is refused rather than cut short.
fn cap_of(heights: &[f64], text: &str, debug: bool) -> Option<f64> {
    let middle = median(&mut heights.to_vec());
    if middle <= 0.0 || middle.is_nan() {
        if debug {
            eprintln!("skip {text:?}: no ink");
        }
        return None;
    }
    let ceiling = 2.0 * middle;
    let mut kept = heights.to_vec();
    kept.retain(|height| *height <= ceiling);
    let ink = kept.iter().copied().fold(0.0, f64::max);
    if ink <= 0.0 { None } else { Some(ink) }
}

/// The middle of a list of measurements.
fn median(values: &mut [f64]) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

/// A point of a string in the character cell it belongs to.
///
/// A line that runs up the board is stated in the same cell as one that runs
/// across it: the two axes swap, so a table has one frame for every string.
fn normalized(
    point: [f64; 2],
    horizontal: bool,
    cell: f64,
    origin: f64,
    step: f64,
    ink: f64,
    mirror: bool,
) -> [f64; 2] {
    let (along, across) = if horizontal {
        ((point[0] - cell) / step, (point[1] - origin) / ink)
    } else {
        ((point[1] - cell) / step, (point[0] - origin) / ink)
    };
    [if mirror { 1.0 - along } else { along }, across]
}

/// Splits a line into its characters by the gaps in its own ink.
///
/// Counting strokes per cell cannot decide where a wall of a `0` belongs: it
/// stands on the very line the cells meet on. The ink can: between two
/// characters there is a stretch with nothing drawn, and the deepest few of
/// those stretches are the cuts. Every stroke then goes to the cell its ink
/// falls into.
fn cut_by_ink<'a>(
    strokes: &[&'a Stroke],
    horizontal: bool,
    count: usize,
) -> Option<Vec<(f64, Vec<&'a Stroke>)>> {
    if strokes.is_empty() || count == 0 {
        return None;
    }
    let debug = std::env::var_os("GLYPHS_DEBUG").is_some();
    let low = strokes
        .iter()
        .map(|stroke| stroke.low()[usize::from(!horizontal)])
        .fold(f64::INFINITY, f64::min);
    let high = strokes
        .iter()
        .map(|stroke| stroke.high()[usize::from(!horizontal)])
        .fold(f64::NEG_INFINITY, f64::max);
    if !high.gt(&low) {
        return None;
    }
    // A profile of the ink along the line, one bin per hundredth of its width.
    const BINS: usize = 512;
    let mut profile = [0.0_f64; BINS];
    for stroke in strokes {
        for pair in stroke.points.windows(2) {
            let from = pair[0][usize::from(!horizontal)];
            let to = pair[1][usize::from(!horizontal)];
            let steps = 8;
            for step in 0..=steps {
                let t = step as f64 / steps as f64;
                let at = from + (to - from) * t;
                let bin = (((at - low) / (high - low)) * (BINS - 1) as f64).round() as usize;
                profile[bin.min(BINS - 1)] += 1.0;
            }
        }
    }
    // The cuts are looked for around an even division of the line and pulled to
    // the emptiest bin nearby. A character is one step wide, so the gap between
    // two of them is never far from where that division puts it.
    let width = (high - low) / count as f64;
    let mut cuts: Vec<usize> = Vec::with_capacity(count.saturating_sub(1));
    for cell in 1..count {
        let expected = low + width * cell as f64;
        let middle = (((expected - low) / (high - low)) * (BINS - 1) as f64).round() as isize;
        let reach = (0.35 * width / (high - low) * (BINS - 1) as f64).max(1.0) as isize;
        let mut best = middle;
        let mut best_ink = f64::INFINITY;
        for bin in (middle - reach)..=(middle + reach) {
            if bin <= 0 || bin >= BINS as isize - 1 {
                continue;
            }
            // a bin with nothing in it wins, and the nearest one to the middle
            let ink = profile[bin as usize] + 0.001 * (bin - middle).abs() as f64;
            if ink < best_ink {
                best_ink = ink;
                best = bin;
            }
        }
        let last = cuts.last().copied().unwrap_or(0);
        if best as usize > last {
            cuts.push(best as usize);
        }
    }
    if cuts.len() != count - 1 {
        if debug {
            eprintln!("cut: {} cuts for {count} characters", cuts.len());
        }
        return None;
    }
    cuts.sort_unstable();
    let at = |bin: usize| low + (high - low) * bin as f64 / (BINS - 1) as f64;
    let edges: Vec<f64> = std::iter::once(low)
        .chain(cuts.iter().map(|bin| at(*bin)))
        .chain(std::iter::once(high))
        .collect();
    let mut buckets: Vec<(f64, Vec<&'a Stroke>)> = (0..count)
        .map(|cell| ((edges[cell] + edges[cell + 1]) / 2.0, Vec::new()))
        .collect();
    for stroke in strokes {
        // The cell that holds most of the stroke's ink, not most of its middle.
        let mut columns = vec![0_usize; count];
        for pair in stroke.points.windows(2) {
            let from = pair[0][usize::from(!horizontal)];
            let to = pair[1][usize::from(!horizontal)];
            for step in 0..=8 {
                let t = step as f64 / 8.0;
                let point = from + (to - from) * t;
                for cell in 0..count {
                    if point >= edges[cell] && point <= edges[cell + 1] {
                        columns[cell] += 1;
                        break;
                    }
                }
            }
        }
        let mut best = 0;
        for (cell, column) in columns.iter().enumerate() {
            if *column > columns[best] {
                best = cell;
            }
        }
        buckets[best].1.push(*stroke);
    }
    if buckets.iter().any(|(_, members)| members.is_empty()) {
        return None;
    }
    Some(buckets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: [f64; 2], to: [f64; 2]) -> Vec<[f64; 2]> {
        vec![from, to]
    }

    /// Two crossings and a stray stroke: the stray is not part of the character.
    #[test]
    fn a_stray_stroke_is_dropped_from_the_chosen_sample() {
        let sample = |stray: bool| {
            let mut strokes = vec![
                line([0.0, 0.0], [1.0, 0.0]),
                line([1.0, 0.0], [1.0, 1.0]),
                line([1.0, 1.0], [0.0, 1.0]),
                line([0.0, 1.0], [0.0, 0.0]),
            ];
            if stray {
                strokes.push(line([0.0, 0.0], [3.0, 3.0]));
            }
            Sample {
                ink: [0.0, 1.0],
                strokes,
            }
        };
        let samples = vec![sample(false), sample(false), sample(true)];
        let picked = medoid(&samples);
        assert_eq!(picked.strokes.len(), 4);
    }

    /// One character drawn in two cells is the same character; another shape
    /// is not.
    #[test]
    fn samples_of_one_character_agree_across_cells() {
        let with = |stroke: Vec<[f64; 2]>| Sample {
            ink: [0.1, 0.6],
            strokes: vec![stroke],
        };
        let same = spread(&[
            with(line([0.2, 0.0], [0.5, 0.0])),
            with(line([0.3, 0.1], [0.6, 0.1])),
        ]);
        let other = spread(&[
            with(line([0.2, 0.0], [0.5, 0.0])),
            with(line([0.2, 0.0], [0.5, 0.9])),
        ]);
        assert!(same < other, "{same} is not below {other}");
    }
}
