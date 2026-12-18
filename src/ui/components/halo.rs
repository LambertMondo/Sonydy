//! Textures du morceau actif. Le filtrage est fait une fois hors du thread de rendu.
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

pub struct Textures {
    rest: Arc<RenderImage>,
    peak: Arc<RenderImage>,
    pub transport: Arc<RenderImage>,
    pub dock: Arc<RenderImage>,
}

impl SonydyApp {
    pub fn refresh_halo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self
            .current_track()
            .filter(|_| self.settings.ambient_glow)
            .and_then(|t| t.artwork_path.as_ref());
        if source == self.halo.source.as_ref() {
            return;
        }
        let source = source.cloned();
        self.halo.source = source.clone();
        if let Some(old) = self.halo.textures.take() {
            for image in [old.rest, old.peak, old.transport, old.dock] {
                cx.drop_image(image, Some(window));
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
        let panel = image::open(ensure_blurred_artwork(&square)?)
            .ok()?
            .into_rgb8();
        let strip = blurred_colors(&image::open(square).ok()?, 3., 2.);
        let render = |image| Arc::new(RenderImage::new([image::Frame::new(image)]));
        let dock = RgbaImage::from_fn(128, 24, |x, y| {
            let [r, g, b] = panel.get_pixel(x + 8, y + 60).0;
            let fade = 1. - (x as f32 / 128.).powf(1.45);
            Rgba([b, g, r, (255. * fade) as u8])
        });
        Some(Self {
            dock: render(dock),
            rest: render(project(&panel, 1.08, false)),
            peak: render(project(&panel, 1.22, false)),
            transport: render(project(&strip, 1.14, true)),
        })
    }

    // Le mélange des deux cadrages approxime le zoom CSS sans sortir du masque arrondi.
    // GPUI compose les calques successivement, le deuxième atténue le premier.
    pub fn panel(&self, beat: f32) -> [(Arc<RenderImage>, f32); 2] {
        let upper = 0.92 * beat;
        [
            (self.rest.clone(), 0.48 * (1. - beat) / (1. - upper)),
            (self.peak.clone(), upper),
        ]
    }
}

fn project(source: &RgbImage, zoom: f32, strip: bool) -> RgbaImage {
    let (w, h) = if strip { (192, 42) } else { (96, 96) };
    let side = (w as f32 * zoom).round() as u32;
    let scaled = image::imageops::resize(source, side, side, FilterType::Triangle);
    RgbaImage::from_fn(w, h, |x, y| {
        let [b, g, r] = scaled.get_pixel(x + (side - w) / 2, y + (side - h) / 2).0;
        let nx = ((x as f32 + 0.5) / w as f32 - 0.5).abs();
        let ny = ((y as f32 + 0.5) / h as f32 - 0.5).abs();
        let alpha = if strip {
            // Masque radial elliptique CSS, transparent à 73 % du rayon vers les coins.
            (1. - nx.hypot(ny) * std::f32::consts::SQRT_2 / 0.73).max(0.)
        } else {
            // Un flou CSS prend aussi en compte les pixels transparents hors de la pochette.
            let edge = |v: f32| 1. / (1. + (-16. * (0.5 - v / zoom)).exp());
            edge(nx) * edge(ny)
        };
        Rgba([r, g, b, (alpha * 255.).round() as u8])
    })
}

#[test]
fn transport_samples_middle_and_fades_at_edges() {
    let cover = RgbImage::from_fn(56, 56, |_, y| image::Rgb([255, (y * 4) as u8, 0]));
    let glow = project(&cover, 1.14, true);
    assert_eq!(glow.get_pixel(0, 0)[3], 0);
    let middle = glow.get_pixel(96, 21);
    assert_eq!(middle[2], 255);
    assert!((105..120).contains(&middle[1]));
    assert!(middle[3] > 245);
}
