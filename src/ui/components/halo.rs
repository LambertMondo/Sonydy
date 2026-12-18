//! Active-track textures, filtered once off the render thread.
use crate::app::SonydyApp;
use crate::library::artwork::{blurred_colors, ensure_blurred_artwork, resolve_display_artwork};
use gpui::{Context, RenderImage, Window};
use image::{RgbImage, Rgba, RgbaImage, imageops::FilterType};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub struct Halo {
    source: Option<PathBuf>,
    pub textures: Option<Textures>,
}

const ZOOMS: [f32; 2] = [1.08, 1.22];
type Frames = [Arc<RenderImage>; 2];

struct FittedBackdrop {
    size: (u32, u32),
    frames: Frames,
}

pub struct Textures {
    panel: Frames,
    blurred: RgbaImage,
    expanded: Option<FittedBackdrop>,
    pub dock: Arc<RenderImage>,
}

impl SonydyApp {
    // GPUI rounds the image before clipping it. Crop the small blurred texture
    // first so the rounded corners always coincide with the player bounds.
    pub fn fit_backdrop(
        &mut self,
        width: f32,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(textures) = self.halo.textures.as_mut() else {
            return;
        };
        let source = &textures.blurred;
        let side = source.width();
        let scale = side as f32 / width.max(height).max(1.);
        let w = (width * scale).round().clamp(1., side as f32) as u32;
        let h = (height * scale).round().clamp(1., side as f32) as u32;
        if textures
            .expanded
            .as_ref()
            .is_some_and(|bg| bg.size == (w, h))
        {
            return;
        }
        let frames = ZOOMS.map(|zoom| render(center_crop(source, w, h, zoom)));
        let fitted = FittedBackdrop {
            size: (w, h),
            frames,
        };
        if let Some(old) = textures.expanded.replace(fitted) {
            for image in old.frames {
                self.image_cache
                    .update(cx, |cache, cx| cache.schedule_drop(image, window, cx));
            }
        }
    }

    pub fn refresh_halo(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        let source = self
            .current_track()
            .filter(|_| visible && self.settings.ambient_glow)
            .and_then(|t| t.artwork_path.as_ref());
        if source == self.halo.source.as_ref() {
            return;
        }
        let source = source.cloned();
        self.halo.source = source.clone();
        if let Some(old) = self.halo.textures.take() {
            for image in old
                .panel
                .into_iter()
                .chain([old.dock])
                .chain(old.expanded.into_iter().flat_map(|bg| bg.frames))
            {
                self.image_cache
                    .update(cx, |cache, cx| cache.schedule_drop(image, window, cx));
            }
        }
        let Some(path) = source else { return };
        cx.spawn(async move |this, cx| {
            let (path, textures) = cx
                .background_executor()
                .spawn(async move {
                    let textures = Textures::load(&path);
                    (path, textures)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.halo.source.as_ref() == Some(&path) && app.halo.textures.is_none() {
                    app.halo.textures = textures;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Textures {
    fn load(path: &Path) -> Option<Self> {
        let square = resolve_display_artwork(path, true)?;
        // The full player needs the spatial detail lost in the small panel's diffuse halo.
        let blurred = expanded_blur(&image::open(&square).ok()?);
        let panel = image::open(ensure_blurred_artwork(&square)?)
            .ok()?
            .into_rgb8();
        let dock = RgbaImage::from_fn(128, 24, |x, y| {
            let [r, g, b] = panel.get_pixel(x + 8, y + 60).0;
            let fade = 1. - (x as f32 / 128.).powf(1.45);
            Rgba([b, g, r, (255. * fade) as u8])
        });
        Some(Self {
            blurred,
            expanded: None,
            dock: render(dock),
            panel: ZOOMS.map(|zoom| render(project(&panel, zoom))),
        })
    }

    pub fn layers(&self, expanded: bool, beat: f32) -> Option<[(Arc<RenderImage>, f32); 2]> {
        let [rest, peak] = if expanded {
            &self.expanded.as_ref()?.frames
        } else {
            &self.panel
        };
        let [lower, upper] = pulse_opacities(beat);
        Some([(rest.clone(), lower), (peak.clone(), upper)])
    }
}

fn render(image: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new([image::Frame::new(image)]))
}

// Compensate for the upper layer covering the lower one during the crossfade.
fn pulse_opacities(beat: f32) -> [f32; 2] {
    let upper = 0.92 * beat;
    [0.48 * (1. - beat) / (1. - upper), upper]
}

// GPUI stretches both center crops to the same rounded bounds. Only their
// opacities change during playback, so a beat never reallocates a texture.
fn center_crop(source: &RgbaImage, w: u32, h: u32, zoom: f32) -> RgbaImage {
    let width = ((w as f32 / zoom).round() as u32).max(1);
    let height = ((h as f32 / zoom).round() as u32).max(1);
    let x = (source.width() - width) / 2;
    let y = (source.height() - height) / 2;
    image::imageops::crop_imm(source, x, y, width, height).to_image()
}

fn expanded_blur(cover: &image::DynamicImage) -> RgbaImage {
    let blurred = blurred_colors(cover, 144, 4.2, 1.25);
    RgbaImage::from_fn(blurred.width(), blurred.height(), |x, y| {
        let [r, g, b] = blurred.get_pixel(x, y).0;
        Rgba([b, g, r, 255])
    })
}

fn project(source: &RgbImage, zoom: f32) -> RgbaImage {
    let (w, h) = (96, 96);
    let side = (w as f32 * zoom).round() as u32;
    let scaled = image::imageops::resize(source, side, side, FilterType::Triangle);
    RgbaImage::from_fn(w, h, |x, y| {
        let [b, g, r] = scaled.get_pixel(x + (side - w) / 2, y + (side - h) / 2).0;
        let nx = ((x as f32 + 0.5) / w as f32 - 0.5).abs();
        let ny = ((y as f32 + 0.5) / h as f32 - 0.5).abs();
        let edge = |v: f32| 1. / (1. + (-16. * (0.5 - v / zoom)).exp());
        let alpha = edge(nx) * edge(ny);
        Rgba([r, g, b, (alpha * 255.).round() as u8])
    })
}

#[test]
fn panel_fades_towards_edges() {
    let cover = RgbImage::from_pixel(56, 56, image::Rgb([255, 0, 0]));
    let glow = project(&cover, 1.08);
    assert_eq!(glow.get_pixel(48, 48)[2], 255);
    assert!(glow.get_pixel(0, 0)[3] < glow.get_pixel(48, 48)[3]);
}

#[test]
fn expanded_blur_softens_edges_without_flattening_the_cover() {
    let cover = RgbImage::from_fn(144, 144, |x, _| {
        image::Rgb(if x < 72 { [255, 0, 0] } else { [0, 0, 255] })
    });
    let result = expanded_blur(&image::DynamicImage::ImageRgb8(cover));
    let center = result.get_pixel(72, 72);
    assert!(center[0] > 80 && center[2] > 80);
    assert_eq!(result.get_pixel(48, 72).0, [0, 0, 255, 255]);
    assert_eq!(result.get_pixel(96, 72).0, [255, 0, 0, 255]);
}

#[test]
fn bass_crossfade_increases_composited_opacity() {
    for step in 0..=100 {
        let beat = step as f32 / 100.;
        let [lower, upper] = pulse_opacities(beat);
        assert!((0. ..=1.).contains(&lower) && (0. ..=1.).contains(&upper));
        let opacity = upper + lower * (1. - upper);
        assert!((opacity - (0.48 + 0.44 * beat)).abs() < 1e-6);
    }
}

#[test]
fn bass_zoom_preserves_center_in_landscape_and_portrait() {
    let source = RgbaImage::from_fn(144, 144, |x, y| Rgba([x as u8, y as u8, 0, 255]));
    for (w, h) in [(144, 82), (72, 144)] {
        let [rest, peak] = ZOOMS.map(|zoom| center_crop(&source, w, h, zoom));
        assert!(peak.width() < rest.width() && peak.height() < rest.height());
        for frame in [rest, peak] {
            let center = frame.get_pixel(frame.width() / 2, frame.height() / 2);
            assert!(center[0].abs_diff(72) <= 1 && center[1].abs_diff(72) <= 1);
        }
    }
}
