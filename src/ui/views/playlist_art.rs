//! GPUI ne tourne pas les images. Composer les pochettes une fois hors du rendu.
use crate::{
    app::{ActiveView, SonydyApp},
    library::artwork::resolve_display_artwork,
};
use gpui::{Context, RenderImage, Window};
use image::{Rgba, RgbaImage};
use std::{path::PathBuf, sync::Arc};

#[derive(Default)]
pub struct PlaylistArt {
    sources: Vec<PathBuf>,
    pub image: Option<Arc<RenderImage>>,
}

impl SonydyApp {
    pub fn refresh_playlist_art(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut sources = Vec::new();
        if let ActiveView::PlaylistDetail(id) = self.active_view
            && !self.now_playing_open
            && self.search_query.is_empty()
            && let Some(playlist) = self.playlists.iter().find(|pl| pl.id == id)
        {
            for track in playlist
                .track_ids
                .iter()
                .filter_map(|&id| self.track_by_id(id))
            {
                if let Some(path) = &track.artwork_path
                    && !sources.contains(path)
                {
                    sources.push(path.clone());
                    if sources.len() == 5 {
                        break;
                    }
                }
            }
        }
        if self.playlist_art.sources == sources {
            return;
        }
        if let Some(image) = self.playlist_art.image.take() {
            cx.drop_image(image, Some(window));
        }
        self.playlist_art.sources = sources.clone();
        if sources.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let (sources, image) = cx
                .background_executor()
                .spawn(async move {
                    let covers: Vec<_> = sources
                        .iter()
                        .filter_map(|p| resolve_display_artwork(p, true))
                        .filter_map(|p| image::open(p).ok())
                        .map(|img| img.into_rgba8())
                        .collect();
                    let image = (!covers.is_empty())
                        .then(|| Arc::new(RenderImage::new([image::Frame::new(fan(&covers))])));
                    (sources, image)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.playlist_art.sources == sources && app.playlist_art.image.is_none() {
                    app.playlist_art.image = image;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn fan(covers: &[RgbaImage]) -> RgbaImage {
    let mut out = RgbaImage::new(800, 360);
    let mid = (covers.len() as f32 - 1.) / 2.;
    let mut indices: Vec<_> = (0..covers.len()).collect();
    indices.sort_by_key(|&i| std::cmp::Reverse((2 * i).abs_diff(covers.len() - 1)));
    for index in indices {
        let cover = &covers[index];
        let offset = index as f32 - mid;
        let tilt = if covers.len() == 1 {
            -0.09
        } else {
            offset * 0.155
        };
        let (sin, cos) = tilt.sin_cos();
        let center = 400. + offset * (210. - mid * 53.);
        let top = 183. + offset.abs() * 33.;
        for y in 0..360 {
            for x in (center - 200.).max(0.) as u32..((center + 200.) as u32).min(800) {
                let dx = x as f32 - center;
                let dy = y as f32 - top;
                let u = dx * cos + dy * sin;
                let v = dy * cos - dx * sin;
                // Rectangle de 304 px, coins de 18 px. Les cartes du centre passent devant.
                let a = (u.abs() - 134.).max(0.);
                let b = (v.abs() - 134.).max(0.);
                let d = a * a + b * b;
                if d >= 324. {
                    continue;
                }
                let color = if d > 256. {
                    Rgba([208, 206, 203, 255])
                } else {
                    let sx = ((u + 152.) / 304. * cover.width() as f32) as u32;
                    let sy = ((v + 152.) / 304. * cover.height() as f32) as u32;
                    let [r, g, b, _] = cover
                        .get_pixel(sx.min(cover.width() - 1), sy.min(cover.height() - 1))
                        .0;
                    Rgba([b, g, r, 255]) // GPUI stocke les pixels dans l’ordre BGRA.
                };
                out.put_pixel(x, y, color);
            }
        }
    }
    out
}

#[test]
fn fan_has_clear_corners_and_opaque_center() {
    let cover = RgbaImage::from_pixel(12, 12, Rgba([230, 80, 10, 255]));
    for count in 1..=5 {
        let image = fan(&vec![cover.clone(); count]);
        assert_eq!(image.get_pixel(0, 0).0[3], 0);
        assert_eq!(image.get_pixel(400, 170).0, [10, 80, 230, 255]);
    }
}
