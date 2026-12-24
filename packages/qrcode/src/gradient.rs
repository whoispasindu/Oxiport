//! Colors a drawn image.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Where the color of a dark pixel comes from.
#[derive(FromPyObject)]
pub enum Source<'py> {
    /// Between two colors, by the way the gradient runs.
    Gradient((String, Vec<u16>, Vec<u16>)),
    /// The pixel at the same place in another image.
    Picture(Bound<'py, PyBytes>),
}

/// The background, and the color that the cells were drawn in.
struct Colors {
    back: Vec<u8>,
    paint: Vec<u8>,
    is_compensated: bool,
}

/// How far a pixel is on the way across the image or from its center.
#[derive(Clone, Copy)]
enum Way {
    Radial,
    Square,
    Horizontal,
    Vertical,
}

impl Way {
    fn new(name: &str) -> Option<Self> {
        match name {
            "RadialGradiantColorMask" => Some(Self::Radial),
            "SquareGradiantColorMask" => Some(Self::Square),
            "HorizontalGradiantColorMask" => Some(Self::Horizontal),
            "VerticalGradiantColorMask" => Some(Self::Vertical),
            _ => None,
        }
    }

    fn progress(self, x: f64, y: f64, width: f64) -> f64 {
        let (across, down) = (x - width / 2.0, y - width / 2.0);
        match self {
            Self::Radial => (across * across + down * down).sqrt() / (2f64.sqrt() * width / 2.0),
            Self::Square => across.abs().max(down.abs()) / (width / 2.0),
            Self::Horizontal => x / width,
            Self::Vertical => y / width,
        }
    }
}

/// Add numbers like `sum` does, which became more exact in Python 3.12.
fn sum(values: impl Iterator<Item = f64>, is_compensated: bool) -> f64 {
    let (mut total, mut lost) = (0.0f64, 0.0f64);
    for value in values {
        let next = total + value;
        lost += if total.abs() >= value.abs() {
            total - next + value
        } else {
            value - next + total
        };
        total = next;
    }
    if is_compensated { total + lost } else { total }
}

impl Colors {
    /// How far a pixel is from the background on the way to the cells.
    fn strength(&self, pixel: &[u8]) -> Option<f64> {
        let channels = self
            .back
            .iter()
            .zip(&self.paint)
            .zip(pixel)
            .filter(|((back, paint), _)| back != paint);
        let count = channels.clone().count();
        let shares = channels.map(|((back, paint), now)| {
            let back = f64::from(*back);
            (f64::from(*now) - back) / (f64::from(*paint) - back)
        });
        (count > 0).then(|| sum(shares, self.is_compensated) / count as f64)
    }
}

/// A color between two others. The second one is opaque if only the first one says how opaque it is.
fn between(first: &[u8], second: &[u8], share: f64, result: &mut Vec<u8>) -> Option<()> {
    result.clear();
    for (from, to) in first.iter().zip(second.iter().chain(std::iter::once(&255))) {
        let value = (f64::from(*to) * share + f64::from(*from) * (1.0 - share)) as i64;
        result.push(u8::try_from(value).ok()?);
    }
    (result.len() == first.len()).then_some(())
}

struct Gradient {
    way: Way,
    first: Vec<u8>,
    second: Vec<u8>,
}

fn color_pixels(
    pixels: &mut [u8],
    bands: usize,
    width: usize,
    colors: &Colors,
    wanted: impl Fn(usize, usize, &mut Vec<u8>) -> Option<()>,
) -> Option<()> {
    let (mut front, mut mixed) = (Vec::new(), Vec::new());
    for (y, row) in pixels.chunks_exact_mut(bands * width).enumerate() {
        for (x, pixel) in row.chunks_exact_mut(bands).enumerate() {
            if pixel == colors.back.as_slice() {
                continue;
            }
            let share = colors.strength(pixel)?;
            wanted(x, y, &mut front)?;
            between(&colors.back, &front, share, &mut mixed)?;
            for (slot, value) in pixel
                .iter_mut()
                .zip(mixed.iter().chain(std::iter::once(&255)))
            {
                *slot = *value;
            }
        }
    }
    Some(())
}

fn color_bytes(color: Vec<u16>) -> Option<Vec<u8>> {
    let color = color
        .into_iter()
        .map(|value| u8::try_from(value).ok())
        .collect::<Option<Vec<_>>>();
    color.filter(|color| matches!(color.len(), 3 | 4))
}

/// The colored pixels, or `None` if the original has to do it.
#[pyfunction]
pub fn tint<'py>(
    pixels: &Bound<'py, PyBytes>,
    bands: usize,
    width: usize,
    back: Vec<u16>,
    paint: Vec<u16>,
    source: Source<'py>,
) -> Option<Bound<'py, PyBytes>> {
    let py = pixels.py();
    let is_compensated = py.version_info() >= (3, 12);
    let colors = Colors {
        back: color_bytes(back)?,
        paint: color_bytes(paint)?,
        is_compensated,
    };
    if bands < colors.back.len()
        || bands > 4
        || width == 0
        || pixels.as_bytes().len() % bands.checked_mul(width)? != 0
    {
        return None;
    }
    let mut result = pixels.as_bytes().to_vec();
    match source {
        Source::Gradient((name, first, second)) => {
            let gradient = Gradient {
                way: Way::new(&name)?,
                first: color_bytes(first)?,
                second: color_bytes(second)?,
            };
            py.detach(|| {
                color_pixels(&mut result, bands, width, &colors, |x, y, color| {
                    let share = gradient.way.progress(x as f64, y as f64, width as f64);
                    between(&gradient.first, &gradient.second, share, color)
                })
            })?;
        }
        Source::Picture(picture) => {
            let picture = picture.as_bytes();
            py.detach(|| {
                color_pixels(&mut result, bands, width, &colors, |x, y, color| {
                    let start = (y * width + x) * bands;
                    color.clear();
                    color.extend(picture.get(start..start + bands)?);
                    Some(())
                })
            })?;
        }
    }
    Some(PyBytes::new(py, &result))
}
