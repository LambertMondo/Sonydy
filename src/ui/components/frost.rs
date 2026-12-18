//! GPUI ne fournit pas de backdrop-filter. On recompose les pochettes derrière
//! chaque capsule à 1/6 de la résolution, sans relire l'écran ni décoder de fichier.
use super::image_cache::LruImageCache;
use crate::{app::SonydyApp, theme::ThemePalette};
use gpui::{Bounds, Corners, Div, Pixels, RenderImage, canvas, div, img, prelude::*, px};
use image::{Rgba, RgbaImage};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub enum Bar {
    Player,
    Nav,
    Search,
}

#[derive(Default)]
pub struct Frost {
    pub collecting: bool,
    samples: Vec<Sample>,
    pub sources: Vec<(Bounds<Pixels>, u64)>,
    pub layers: [Option<(u64, Arc<RenderImage>)>; 3],
}

pub fn glass(app: &SonydyApp, palette: &ThemePalette, bar: Bar, radius: f32) -> Div {
    let cache = app.image_cache.clone();
    let player = matches!(bar, Bar::Player);
    let base = palette.surface_rgb;
    let strength = 1. - palette.glass_alpha;
    let beat = app.visual_beat.clamp(0., 1.);
    // Une faible transmission des détails laisse les textes du dessous en retrait.
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .bg(palette.surface.opacity(1. - strength * 0.28))
        .child(
            // GPUI applique l'opacité sur le Div parent du canvas.
            div()
                .absolute()
                .inset_0()
                .opacity((strength * if player { 1.48 } else { 1.22 }).min(0.46))
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            cache.update(cx, |cache, cx| {
                                cache.frosted_image(bar, bounds, base, window, cx)
                            })
                        },
                        move |bounds, layer, window, _| {
                            if let Some(image) = layer {
                                let _ = window.paint_image(
                                    bounds,
                                    Corners::all(px(radius)),
                                    image,
                                    0,
                                    false,
                                );
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                ),
        )
        .when_some(app.halo.textures.as_ref(), |d, textures| {
            let opacity = if player { 0.91 + 0.58 * beat } else { 0.32 };
            d.child(
                img(textures.dock.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(px(radius))
                    .object_fit(gpui::ObjectFit::Fill)
                    .opacity((strength * opacity).min(0.44)),
            )
        })
}

const STEP: i32 = 6;
const MARGIN: i32 = 10;
type Sample = ([i32; 4], Arc<RenderImage>);

impl LruImageCache {
    fn frosted_image(
        &mut self,
        bar: Bar,
        bounds: Bounds<Pixels>,
        base: [u8; 3],
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Option<Arc<RenderImage>> {
        self.frost.collecting = false;
        let w = (f32::from(bounds.size.width) / STEP as f32).ceil() as i32;
        let h = (f32::from(bounds.size.height) / STEP as f32).ceil() as i32;
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut samples = std::mem::take(&mut self.frost.samples);
        for &(area, key) in &self.frost.sources {
            let x = f32::from(area.origin.x - bounds.origin.x).round() as i32;
            let y = f32::from(area.origin.y - bounds.origin.y).round() as i32;
            let width = f32::from(area.size.width).round() as i32;
            let height = f32::from(area.size.height).round() as i32;
            if x < (w + MARGIN) * STEP
                && y < (h + MARGIN) * STEP
                && x + width > -MARGIN * STEP
                && y + height > -MARGIN * STEP
                && let Some(image) = self.loaded(key)
            {
                samples.push(([x, y, width, height], image));
            }
        }
        let slot = bar as usize;
        if samples.is_empty() {
            self.frost.samples = samples;
            if let Some((_, old)) = self.frost.layers[slot].take() {
                self.schedule_drop(old, window, cx);
            }
            return None;
        }
        let signature = samples.iter().fold(gpui::hash(&(w, h, base)), |hash, (rect, image)| {
            gpui::hash(&(hash, rect, image.id))
        });
        let cached = self.frost.layers[slot].as_ref().filter(|(key, _)| *key == signature);
        let pixels = cached.is_none().then(|| blur(w, h, base, &samples));
        samples.clear();
        self.frost.samples = samples;
        let Some(pixels) = pixels else {
            return cached.map(|(_, image)| image.clone());
        };
        let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
        if let Some((_, old)) = self.frost.layers[slot].replace((signature, image.clone())) {
            self.schedule_drop(old, window, cx);
        }
        Some(image)
    }
}

fn blur(w: i32, h: i32, [r, g, b]: [u8; 3], samples: &[Sample]) -> RgbaImage {
    let mut strip = RgbaImage::from_pixel(
        (w + 2 * MARGIN) as u32,
        (h + 2 * MARGIN) as u32,
        Rgba([b, g, r, 255]),
    );
    for &([x, y, width, height], ref image) in samples {
        let Some(data) = image.as_bytes(0) else {
            continue;
        };
        let size = image.size(0);
        let (sw, sh) = (size.width.0, size.height.0);
        if sw <= 0 || sh <= 0 || width <= 0 || height <= 0 {
            continue;
        }
        for j in -MARGIN..h + MARGIN {
            let dy = j * STEP + STEP / 2 - y;
            if !(0..height).contains(&dy) {
                continue;
            }
            for i in -MARGIN..w + MARGIN {
                let dx = i * STEP + STEP / 2 - x;
                if !(0..width).contains(&dx) {
                    continue;
                }
                let offset = ((dy * sh / height * sw + dx * sw / width) * 4) as usize;
                let pixel = strip.get_pixel_mut((i + MARGIN) as u32, (j + MARGIN) as u32);
                pixel.0[..3].copy_from_slice(&data[offset..offset + 3]);
            }
        }
    }
    let soft = image::imageops::fast_blur(&strip, 22. / STEP as f32);
    RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let mut p = *soft.get_pixel(x + MARGIN as u32, y + MARGIN as u32);
        let light = p[0] as f32 * 0.072 + p[1] as f32 * 0.715 + p[2] as f32 * 0.213;
        for c in &mut p.0[..3] {
            *c = (light + (*c as f32 - light) * 1.45).round() as u8;
        }
        p
    })
}

#[test]
fn moving_cover_diffuses_beyond_its_bounds() {
    let image = Arc::new(RenderImage::new([image::Frame::new(
        RgbaImage::from_pixel(32, 32, Rgba([0, 0, 255, 255])),
    )]));
    let first = blur(60, 10, [0; 3], &[([36, 0, 48, 48], image.clone())]);
    let second = blur(60, 10, [0; 3], &[([228, 0, 48, 48], image)]);
    assert!(first[(5, 4)][2] > 0 && first[(5, 4)][2] < first[(9, 4)][2]);
    assert_eq!(second[(5, 4)][2], 0);
    assert_eq!(first[(9, 4)], second[(41, 4)]);
}
