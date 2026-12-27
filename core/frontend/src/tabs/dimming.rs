//! How dark the tabs' backdrop is. Black takes away a share of the page's light, so a dark page, with
//! less to lose, takes more to look as dimmed.

/// The opacity of the pool under the tabs, over a white page and over a black one.
const LIGHT: f32 = 0.36;
const DARK: f32 = 0.45;

/// For a page whose lightness (its CIE L*) is `lightness` of 100.
pub fn pool_opacity(lightness: f32) -> f32 {
    DARK + (LIGHT - DARK) * (lightness / 100.).clamp(0., 1.)
}

/// Of a picture `width` across, in BGRA, the middle counting most, as the tabs are there.
pub fn lightness(pixels: &[u8], width: usize) -> Option<f32> {
    let height = pixels.len() / 4 / width.max(1);
    let (mut total, mut weights) = (0., 0.);
    for (index, pixel) in pixels.chunks_exact(4).enumerate() {
        let from_middle = |at: usize, of: usize| (at as f32 + 0.5) / of as f32 * 2. - 1.;
        let across = from_middle(index % width, width);
        let down = from_middle(index / width, height);
        let weight = 1. - (across * across + down * down) / 2.;
        let [b, g, r] = [pixel[0], pixel[1], pixel[2]].map(linear);
        total += weight * perceived(0.2126 * r + 0.7152 * g + 0.0722 * b);
        weights += weight;
    }
    (weights > 0.).then(|| total / weights)
}

fn linear(component: u8) -> f32 {
    let c = f32::from(component) / 255.;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn perceived(luminance: f32) -> f32 {
    if luminance > 216. / 24389. { 116. * luminance.cbrt() - 16. } else { luminance * 24389. / 27. }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(value: impl Fn(usize, usize) -> u8) -> f32 {
        let pixels = (0..64).flat_map(|i| [value(i % 8, i / 8); 4]).collect::<Vec<_>>();
        lightness(&pixels, 8).expect("it has pixels")
    }

    #[test]
    fn darkens_darker_pages_more() {
        assert_eq!([100., 0., 120., -5.].map(pool_opacity), [LIGHT, DARK, LIGHT, DARK]);
        assert!((pool_opacity(50.) - 0.405).abs() < 1e-5);
    }

    #[test]
    fn measures_lightness() {
        assert!((gray(|_, _| 255) - 100.).abs() < 0.5);
        assert!(gray(|_, _| 0).abs() < 0.5);
        assert!((gray(|_, _| 0x80) - 53.6).abs() < 0.5);
        let middle = |x, y| if (2..6).contains(&x) && (2..6).contains(&y) { 255 } else { 0 };
        assert!(gray(middle) > 25., "a quarter of the pixels, but the middle counts most");
        assert_eq!(lightness(&[], 0), None);
    }
}
