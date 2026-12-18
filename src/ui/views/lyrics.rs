use crate::{app::SonydyApp, theme::ThemePalette};
use gpui::{div, prelude::*, px, Context, ScrollHandle, SharedString};
use std::{io::Read, path::Path};
use lofty::{file::TaggedFileExt, tag::ItemKey};

type Line = (Option<f64>, SharedString);

fn timestamp(tag: &str) -> Option<f64> {
    let (m, s) = tag.split_once(':')?;
    let seconds: f64 = s.parse().ok()?;
    (0.0..60.0)
        .contains(&seconds)
        .then_some(m.parse::<u32>().ok()? as f64 * 60.0 + seconds)
}

fn parse(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let mut body = raw.trim();
        let mut stamps = Vec::new();
        while let Some((tag, rest)) = body.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(time) = timestamp(tag) {
                stamps.push(time);
            } else if !tag.contains(':') {
                break;
            }
            body = rest.trim();
        }
        if body.is_empty() {
            continue;
        }
        let body: SharedString = body.to_owned().into();
        if stamps.is_empty() {
            lines.push((None, body));
        } else {
            lines.extend(stamps.into_iter().map(|time| (Some(time), body.clone())));
        }
        if lines.len() > 2000 {
            return Vec::new();
        }
    }
    if lines.iter().all(|l| l.0.is_some()) {
        lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    }
    lines
}

fn load(path: &Path) -> Vec<Line> {
    let mut private = path.file_stem().unwrap_or_default().to_owned();
    private.push("_private.lrc");
    let private = path.with_file_name(private);
    for file in [
        path.with_extension("lrc"),
        path.with_extension("LRC"),
        private.clone(),
        private.with_extension("LRC"),
        path.with_extension("txt"),
        path.with_extension("TXT"),
    ] {
        if !file.is_file() {
            continue;
        }
        let mut text = String::new();
        if let Ok(f) = std::fs::File::open(file)
            && f.take(131073).read_to_string(&mut text).is_ok()
            && text.len() <= 131072
        {
            let lines = parse(&text);
            if !lines.is_empty() {
                return lines;
            }
        }
    }
    if let Ok(audio) = lofty::read_from_path(path) {
        for tag in audio.tags() {
            for key in [ItemKey::Lyrics, ItemKey::UnsyncLyrics] {
                for text in tag.get_strings(key).filter(|s| s.len() <= 131072) {
                    let lines = parse(text);
                    if !lines.is_empty() {
                        return lines;
                    }
                }
            }
        }
    }
    Vec::new()
}

#[derive(Default)]
pub struct Lyrics {
    pub open: bool,
    pub side: Option<bool>,
    track: Option<i64>,
    lines: Option<Vec<Line>>,
    scroll: ScrollHandle,
    active: Option<usize>,
}

impl Lyrics {
    pub fn available(&self) -> bool {
        self.lines.as_ref().is_some_and(|lines| !lines.is_empty())
    }

    pub fn beside_cover(&self, width: f32) -> bool {
        width >= 920. && self.available() && self.side.unwrap_or(true)
    }
}

impl SonydyApp {
    pub fn refresh_lyrics(&mut self, cx: &mut Context<Self>) {
        if !self.now_playing_open {
            if self.lyrics.open || self.lyrics.track.is_some() {
                self.lyrics = Lyrics::default();
            }
            return;
        }
        let id = self.current_track_id;
        if self.lyrics.track != id {
            self.lyrics = Lyrics {
                open: false,
                track: id,
                ..Default::default()
            };
            let Some(path) = self.current_track().map(|t| t.path.clone()) else {
                return;
            };
            cx.spawn(async move |this, cx| {
                let lines = cx
                    .background_executor()
                    .spawn(async move { load(&path) })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    if app.lyrics.track == id {
                        app.lyrics.lines = Some(lines);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        if let Some(lines) = &self.lyrics.lines {
            let active = lines
                .iter()
                .rposition(|l| l.0.is_some_and(|t| t <= self.playback.position_secs));
            if active != self.lyrics.active {
                self.lyrics.active = active;
                self.lyrics
                    .scroll
                    .scroll_to_top_of_item(active.unwrap_or_default().saturating_sub(2));
            }
        }
    }
}

pub fn view(
    app: &SonydyApp,
    height: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let state = &app.lyrics;
    let mut panel = div()
        .id("lyrics")
        .w_full()
        .max_w(px(480.))
        .h(px(height))
        .flex_shrink_0()
        .track_scroll(&state.scroll)
        .overflow_y_scroll()
        .text_color(palette.text_secondary);
    match &state.lines {
        None if state.track.is_some() => panel.child(crate::i18n::tr("Lecture des paroles…", "Loading lyrics…")),
        Some(lines) if !lines.is_empty() => {
            for (i,(time,text)) in lines.iter().enumerate() {
                panel = panel.child(div().id(("verse",i)).py(px(6.)).text_size(px(18.))
                    .when(state.active == Some(i), |d| d.text_color(palette.accent).font_weight(gpui::FontWeight::BOLD))
                    .when_some(*time, |d,t| d.cursor_pointer().on_click(cx.listener(move |this,_,_,cx| {
                        cx.stop_propagation();
                        this.seek_to(t);
                        cx.notify();
                    }))).child(text.clone()));
            }
            panel
        }
        _ => panel.child(crate::i18n::tr("Aucune parole intégrée ou associée. Placez un fichier .lrc, _private.lrc ou .txt à côté du morceau avec le même nom.", "No lyrics found. Place a matching .lrc, _private.lrc or .txt file next to the track.")),
    }
}

#[test]
fn repeated_verses_and_plain_text() {
    let lines = parse("[ar:Test]\n[01:00][00:02.50]Refrain\n[00:11]Couplet");
    assert_eq!(
        lines.iter().map(|l| l.0).collect::<Vec<_>>(),
        vec![Some(2.5), Some(11.), Some(60.)]
    );
    assert_eq!(parse("Bonjour\nDouala")[1].0, None);
    assert_eq!(timestamp("00:NaN"), None);
}

#[test]
fn private_sidecar_and_exact_match_priority() {
    let d = tempfile::tempdir().unwrap();
    let song = d.path().join("Mon titre.v2(MP3_320K).mp3");
    std::fs::write(
        d.path().join("Mon titre.v2(MP3_320K)_private.lrc"),
        "Refrain",
    )
    .unwrap();
    assert_eq!(load(&song)[0].1.as_ref(), "Refrain");
    std::fs::write(song.with_extension("lrc"), "[00:13]Couplet").unwrap();
    assert_eq!(load(&song)[0].0, Some(13.));
}

#[test]
fn only_show_lyrics_when_loaded_and_respect_panel_choice() {
    let mut lyrics = Lyrics::default();
    assert!(!lyrics.available());
    lyrics.lines = Some(Vec::new());
    assert!(!lyrics.beside_cover(1200.));
    lyrics.lines = Some(parse("[00:01]Music"));
    assert!(lyrics.available());
    assert!(!lyrics.beside_cover(500.));
    assert!(lyrics.beside_cover(1200.));
    lyrics.side = Some(false);
    assert!(!lyrics.beside_cover(1200.));
}
