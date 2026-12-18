use crate::audio::decoder::DecodedSource;
use crate::audio::resampler::StereoResampler;
use crate::integrations::desktop;
use crate::library::artwork::{cache_artwork_bytes, ensure_blurred_artwork, resolve_display_artwork};
use crate::library::scanner::{scan_folders, scan_track_file};
use crate::models::{AccentPreset, Album, AppSettings, ThemeId, Track};
use crate::storage::Database;
use crate::theme::tokens::{contrast_ratio_rgb, paper_tint_for};
use crate::theme::ThemePalette;
use crate::ui::layout::window_frame::{resize_edge, LayoutMode};
use gpui::{point, px, size, ResizeEdge};
use std::path::PathBuf;
use std::process::Command;

fn temp_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sonydy-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn test_sqlite_tracks_favorites_play_counts_and_playlists() {
    let db = Database::open_in_memory().expect("open in-memory db");

    let track_a = Track {
        id: 0,
        path: PathBuf::from("/music/album1/01_matin.flac"),
        title: "Matin sur le Canal".to_string(),
        artist: "Camille Moreau".to_string(),
        album: "Lueur d'Ivoire".to_string(),
        album_artist: None,
        track_number: Some(1),
        disc_number: Some(1),
        year: Some(2025),
        genre: Some("Néo-Classique".to_string()),
        duration_secs: 248.0,
        format: "FLAC".to_string(),
        sample_rate: Some(96_000),
        bit_depth: Some(24),
        bitrate_kbps: None,
        play_count: 0,
        last_played_at: None,
        is_favorite: false,
        artwork_path: None,
        ambient_rgb: Some([217, 151, 104]),
        ambient_secondary_rgb: Some([143, 107, 86]),
        file_mtime: 100,
    };

    let track_b = Track {
        path: PathBuf::from("/music/album1/02_etude.opus"),
        title: "Étude en Crème".to_string(),
        track_number: Some(2),
        format: "OPUS".to_string(),
        sample_rate: Some(48_000),
        bit_depth: None,
        bitrate_kbps: Some(192),
        duration_secs: 186.0,
        ..track_a.clone()
    };

    let id_a = db.upsert_track(&track_a).expect("insert track A");
    let id_b = db.upsert_track(&track_b).expect("insert track B");

    // Incrément d'écoutes + favoris
    assert_eq!(db.increment_play_count(id_b).unwrap().0, 1);
    assert_eq!(db.increment_play_count(id_b).unwrap().0, 2);
    let (count, played_at) = db.increment_play_count(id_a).unwrap();
    assert_eq!(count, 1);
    db.set_favorite(id_a, true).unwrap();

    // Re-upsert (rescan) doit préserver play_count et is_favorite !
    let mut updated_a = track_a.clone();
    updated_a.file_mtime = 200;
    db.upsert_track(&updated_a).unwrap();

    let all = db.list_all_tracks().unwrap();
    assert_eq!(all.len(), 2);
    // Tri par play_count DESC : track_b (2) avant track_a (1)
    assert_eq!(all[0].id, id_b);
    assert_eq!(all[0].play_count, 2);
    assert_eq!(all[1].id, id_a);
    assert_eq!(all[1].play_count, 1);
    assert_eq!(all[1].last_played_at, Some(played_at));
    assert!(all[1].is_favorite);

    // Agrégation d'album
    let albums = Album::build_from_tracks(&all);
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].track_count, 2);
    assert_eq!(albums[0].track_ids, vec![id_a, id_b]);

    // Playlists CRUD
    let pl = db.create_playlist("Nuit Calme", "Piano doux").unwrap();
    assert!(db.add_track_to_playlist(pl.id, id_a).unwrap());
    assert!(!db.add_track_to_playlist(pl.id, id_a).unwrap()); // pas de doublon
    assert!(db.add_track_to_playlist(pl.id, id_b).unwrap());

    let pls = db.list_playlists().unwrap();
    assert_eq!(pls.len(), 1);
    assert_eq!(pls[0].track_ids, vec![id_a, id_b]);

    db.remove_track_from_playlist(pl.id, id_a).unwrap();
    assert_eq!(db.list_playlists().unwrap()[0].track_ids, vec![id_b]);

    db.delete_playlist(pl.id).unwrap();
    assert!(db.list_playlists().unwrap().is_empty());
}

#[test]
fn test_rescan_preserves_tracks_from_an_unavailable_folder() {
    let db = Database::open_in_memory().expect("open in-memory db");
    let dir = temp_test_dir("unavailable-music-folder");
    let external = dir.join("external");
    let local = dir.join("local");
    let detached = dir.join("detached");
    std::fs::create_dir(&external).unwrap();
    std::fs::create_dir(&local).unwrap();
    let favorite = external.join("favorite.wav");
    let deleted = local.join("deleted.wav");
    let remaining = local.join("remaining.wav");
    for path in [&favorite, &deleted, &remaining] {
        std::fs::File::create(path).unwrap();
    }
    let folders = [external.clone(), local];
    assert_eq!(scan_folders(&folders, &db).added_or_updated, 3);

    let track = db
        .list_all_tracks()
        .unwrap()
        .into_iter()
        .find(|track| track.path == favorite)
        .unwrap();
    db.set_favorite(track.id, true).unwrap();
    db.increment_play_count(track.id).unwrap();
    let playlist = db.create_playlist("Voyage", "").unwrap();
    db.add_track_to_playlist(playlist.id, track.id).unwrap();

    std::fs::rename(&external, &detached).unwrap();
    std::fs::remove_file(&deleted).unwrap();
    assert_eq!(scan_folders(&folders, &db).removed, 1);
    std::fs::create_dir(&external).unwrap();
    assert_eq!(scan_folders(&folders, &db).removed, 0);
    std::fs::remove_dir(&external).unwrap();
    std::fs::rename(&detached, &external).unwrap();
    assert_eq!(scan_folders(&folders, &db).added_or_updated, 0);

    let tracks = db.list_all_tracks().unwrap();
    assert_eq!(tracks.len(), 2);
    let restored = tracks.iter().find(|item| item.path == favorite).unwrap();
    assert_eq!(restored.id, track.id);
    assert!(restored.is_favorite);
    assert_eq!(restored.play_count, 1);
    assert!(restored.last_played_at.is_some());
    assert_eq!(db.list_playlists().unwrap()[0].track_ids, vec![track.id]);

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn test_resampler_high_precision_and_fast() {
    for high_precision in [true, false] {
        let mut r = StereoResampler::new(44_100, 48_000, high_precision).unwrap();
        let mut input = Vec::with_capacity(4096 * 2);
        for i in 0..4096 {
            let s = (i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 0.5;
            input.push(s);
            input.push(s);
        }
        let mut output = Vec::new();
        r.process(&input, &mut output);
        assert!(output.len() > 2000, "resampler should output stereo samples");
        assert!(output.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn test_all_themes_and_accents() {
    for theme in ThemeId::ALL {
        for accent in AccentPreset::ALL {
            let settings = AppSettings {
                theme,
                accent,
                glass_opacity: 76,
                ambient_glow: true,
                window_transparency: true,
                ..Default::default()
            };
            let palette = ThemePalette::resolve(&settings, Some(([200, 120, 80], [90, 70, 60])));
            assert_eq!(palette.is_dark, theme.is_dark());
            assert!(palette.surface.a >= 0.49 && palette.surface.a <= 1.0);
        }
    }
}

#[test]
fn test_universal_audio_decoding_and_metadata_scanning() {
    // Vérifie si ffmpeg est présent pour générer des fichiers de test multi-formats
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        eprintln!("ffmpeg absent : test multi-formats ignoré");
        return;
    }

    let dir = temp_test_dir("formats");
    let cover_png = dir.join("cover.png");
    let img = image::RgbImage::from_fn(64, 64, |x, y| {
        image::Rgb([210u8, (100 + x as u8).min(255), (70 + y as u8).min(255)])
    });
    img.save(&cover_png).expect("write test cover png");

    // Génère des échantillons réels dans tous les formats majeurs + un format exotique (WMA)
    let cases: &[(&str, &[&str])] = &[
        ("sample.wav", &["-c:a", "pcm_s16le"]),
        ("sample.flac", &["-c:a", "flac"]),
        ("sample.mp3", &["-c:a", "libmp3lame", "-b:a", "192k"]),
        ("sample.ogg", &["-c:a", "libvorbis", "-q:a", "4"]),
        ("sample.opus", &["-c:a", "libopus", "-b:a", "128k"]),
        ("sample.m4a", &["-c:a", "aac", "-b:a", "192k"]),
        ("sample.aiff", &["-c:a", "pcm_s16be"]),
        ("sample.wma", &["-c:a", "wmav2", "-b:a", "128k"]),
    ];

    for (filename, codec_args) in cases {
        let out_path = dir.join(filename);
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=1.2",
                "-metadata",
                "title=Étoile de Verre",
                "-metadata",
                "artist=Camille Moreau",
                "-metadata",
                "album=Lueur d'Ivoire",
                "-metadata",
                "date=2025",
            ])
            .args(*codec_args)
            .arg(&out_path)
            .status()
            .expect("run ffmpeg");

        assert!(
            status.success(),
            "ffmpeg a échoué pour le format {filename}"
        );

        // 1. Test décodage universel (Symphonia + Opus + fallback FFmpeg)
        let mut src = DecodedSource::open(&out_path, 48_000)
            .unwrap_or_else(|e| panic!("Échec ouverture {filename} : {e}"));
        let mut buf = Vec::new();
        let mut total_samples = 0usize;
        for _ in 0..8 {
            if src
                .next_stereo_samples(&mut buf)
                .unwrap_or_else(|e| panic!("Échec décodage {filename} : {e}"))
            {
                total_samples += buf.len();
            } else {
                break;
            }
        }
        assert!(
            total_samples > 0,
            "Aucun échantillon audio décodé pour {filename}"
        );

        // 2. Test seek
        let _ = src.seek(0.4);
        let got_after_seek = src
            .next_stereo_samples(&mut buf)
            .unwrap_or_else(|e| panic!("Échec décodage après seek pour {filename} : {e}"));
        assert!(got_after_seek, "Aucune donnée après seek pour {filename}");

        // 3. Test scan métadonnées + détection pochette locale + extraction couleur ambiante
        let scanned = scan_track_file(&out_path).unwrap();
        let art = scanned
            .artwork_path
            .as_ref()
            .expect("Pochette non mise en cache");
        assert!(art.exists(), "Pochette non mise en cache pour {filename}");
        assert!(
            ensure_blurred_artwork(art).is_some_and(|p| p.exists()),
            "Variante floutée gaussienne manquante pour {filename}"
        );
        assert!(
            scanned.ambient_rgb.is_some(),
            "Teinte ambiante absente pour {filename}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_desktop_entry_and_responsive_window_geometry() {
    let entry = desktop::desktop_entry(
        "/home/mondo/.local/bin/sonydy",
        "/home/mondo/.local/share/icons/hicolor/scalable/apps/io.github.LambertMondo.Sonydy.svg",
    );
    assert!(entry.contains("Name=Sonydy\n"));
    assert!(entry.contains("StartupWMClass=io.github.LambertMondo.Sonydy\n"));
    assert!(entry.contains("Exec=/home/mondo/.local/bin/sonydy %F\n"));
    assert!(desktop::ICON_SVG.starts_with("<svg"));

    assert_eq!(LayoutMode::from_width(px(420.0)), LayoutMode::Mobile);
    assert_eq!(LayoutMode::from_width(px(720.0)), LayoutMode::Tablet);
    assert_eq!(LayoutMode::from_width(px(980.0)), LayoutMode::Desktop);
    assert_eq!(LayoutMode::from_width(px(981.0)), LayoutMode::Wide);
    assert_eq!(LayoutMode::from_width(px(1240.0)), LayoutMode::Wide);
    assert_eq!(LayoutMode::from_width(px(1440.0)), LayoutMode::Wide);

    let win = size(px(1000.0), px(700.0));
    let inset = px(10.0);
    assert_eq!(resize_edge(point(px(4.0), px(4.0)), inset, win), Some(ResizeEdge::TopLeft));
    assert_eq!(resize_edge(point(px(995.0), px(695.0)), inset, win), Some(ResizeEdge::BottomRight));
    assert_eq!(resize_edge(point(px(500.0), px(5.0)), inset, win), Some(ResizeEdge::Top));
    assert_eq!(resize_edge(point(px(500.0), px(350.0)), inset, win), None);
}

#[test]
fn test_square_cropped_artwork_and_lightweight_thumbnails() {
    // Crée une image rectangulaire 16:9 (320×180) et vérifie le recadrage 1:1 strict
    let rect_img = image::RgbImage::from_fn(320, 180, |x, y| {
        image::Rgb([(x % 255) as u8, (y % 255) as u8, 128])
    });
    let mut png_bytes = Vec::new();
    image::DynamicImage::ImageRgb8(rect_img)
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .expect("encode png");

    let processed = cache_artwork_bytes(&png_bytes).expect("cache artwork");
    let sq_path = resolve_display_artwork(&processed.cached_path, true).expect("square path");
    let th_path = resolve_display_artwork(&processed.cached_path, false).expect("thumb path");
    let blur_path = ensure_blurred_artwork(&processed.cached_path).expect("blur path");

    let (sq_w, sq_h) = image::image_dimensions(&sq_path).expect("sq dims");
    let (th_w, th_h) = image::image_dimensions(&th_path).expect("th dims");
    let (bl_w, bl_h) = image::image_dimensions(&blur_path).expect("blur dims");

    assert_eq!((sq_w, sq_h), (400, 400), "Grande pochette doit être 400x400");
    assert_eq!((th_w, th_h), (144, 144), "Miniature doit être 144x144");
    assert_eq!((bl_w, bl_h), (144, 144), "Fond flouté doit être 144x144");
}

#[test]
fn test_memory_reclaim_and_sqlite_shrink() {
    let db = Database::open_in_memory().expect("open memory db");
    db.shrink_memory();
    crate::perf::reclaim_unused_heap();
    // Si une ICD Wayland est résolue, elle doit pointer sur un fichier JSON existant
    if let Some(icd) = crate::perf::select_lightweight_wayland_vulkan_icd() {
        assert!(
            std::path::Path::new(&icd).is_file(),
            "ICD Vulkan résolue introuvable : {icd}"
        );
    }
}

#[test]
fn test_theme_wcag_contrast_charter() {
    let extreme_covers = [
        [0, 0, 0],
        [255, 0, 0],
        [0, 80, 255],
        [250, 230, 40],
        [40, 200, 120],
    ];

    for theme in ThemeId::ALL {
        for accent in AccentPreset::ALL {
            for cover in extreme_covers {
                let settings = AppSettings {
                    theme,
                    accent,
                    ambient_glow: true,
                    ..AppSettings::default()
                };
                let p = ThemePalette::resolve(&settings, Some((cover, cover)));

                // Invariant Noir OLED pur (CamerInd)
                if theme == ThemeId::DeepBlack {
                    assert_eq!(p.window_bg_rgb, [0, 0, 0], "DeepBlack doit être #000000 OLED");
                    assert!(p.no_shadows, "DeepBlack doit être sans ombres portées");
                    assert_eq!(
                        p.surface_rgb[0], p.surface_rgb[1],
                        "Surfaces DeepBlack doivent être gris neutres R=G=B"
                    );
                    assert_eq!(
                        p.surface_rgb[1], p.surface_rgb[2],
                        "Surfaces DeepBlack doivent être gris neutres R=G=B"
                    );
                }

                // Contraste WCAG AA (>= 4.5:1) garanti sur window_bg et surface
                for (bg_name, bg) in [("window_bg", p.window_bg_rgb), ("surface", p.surface_rgb)] {
                    let c_prim = contrast_ratio_rgb(p.text_primary_rgb, bg);
                    let c_sec = contrast_ratio_rgb(p.text_secondary_rgb, bg);
                    let c_mut = contrast_ratio_rgb(p.text_muted_rgb, bg);
                    let c_acc = contrast_ratio_rgb(p.accent_rgb, bg);

                    assert!(
                        c_prim >= 7.0,
                        "{theme:?}/{accent:?} text_primary sur {bg_name}: {c_prim:.2}:1 < 7.0"
                    );
                    assert!(
                        c_sec >= 4.5,
                        "{theme:?}/{accent:?} text_secondary sur {bg_name}: {c_sec:.2}:1 < 4.5"
                    );
                    assert!(
                        c_mut >= 4.5,
                        "{theme:?}/{accent:?} text_muted sur {bg_name}: {c_mut:.2}:1 < 4.5"
                    );
                    assert!(
                        c_acc >= 4.5,
                        "{theme:?}/{accent:?} accent sur {bg_name}: {c_acc:.2}:1 < 4.5"
                    );
                }
            }
        }
    }

    // Test direct de paper_tint_for avec couleur très sombre
    let tinted = paper_tint_for([253, 251, 247], [15, 30, 80], [108, 101, 94], [164, 88, 49], 4.5);
    assert!(contrast_ratio_rgb([108, 101, 94], tinted) >= 4.5);
    assert!(contrast_ratio_rgb([164, 88, 49], tinted) >= 4.5);
}

#[test]
fn test_shuffle_queue_reversible_back_and_next() {
    let base: Vec<i64> = (1..=50).collect();
    let shuffled = crate::app::build_shuffled_queue(&base, Some(17));

    assert_eq!(shuffled.len(), base.len());
    assert_eq!(shuffled[0], 17, "Le titre en cours doit rester en index 0");

    let mut sorted = shuffled.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, base, "La file mélangée doit être une permutation exacte");

    // Navigation avant puis retour arrière déterministe sur la liste mélangée
    let mut idx = 0usize;
    let first = shuffled[idx];
    idx = (idx + 1) % shuffled.len();
    let second = shuffled[idx];
    idx = (idx + 1) % shuffled.len();
    let third = shuffled[idx];

    // Retour arrière exact : third -> second -> first
    idx = (idx + shuffled.len() - 1) % shuffled.len();
    assert_eq!(shuffled[idx], second);
    idx = (idx + shuffled.len() - 1) % shuffled.len();
    assert_eq!(shuffled[idx], first);
    // Retour avant exact : first -> second -> third
    idx = (idx + 1) % shuffled.len();
    assert_eq!(shuffled[idx], second);
    idx = (idx + 1) % shuffled.len();
    assert_eq!(shuffled[idx], third);
}

#[test]
fn test_format_badges_default_off_and_subtitle_dedup() {
    let defaults = AppSettings::default();
    assert!(
        !defaults.show_format_badges,
        "Les badges de format audio doivent être désactivés par défaut"
    );

    let duplicate_album = Track {
        id: 1,
        path: PathBuf::from("/music/a.mp3"),
        title: "Aenigmata de larmes".to_string(),
        artist: "HOYO-MiX - Topic".to_string(),
        album: "HOYO-MiX - Topic".to_string(),
        album_artist: None,
        track_number: None,
        disc_number: None,
        year: None,
        genre: None,
        duration_secs: 163.0,
        format: "MP3".to_string(),
        sample_rate: Some(48_000),
        bit_depth: None,
        bitrate_kbps: Some(320),
        play_count: 0,
        last_played_at: None,
        is_favorite: false,
        artwork_path: None,
        ambient_rgb: None,
        ambient_secondary_rgb: None,
        file_mtime: 0,
    };
    assert_eq!(
        duplicate_album.display_subtitle(true, " · "),
        "HOYO-MiX - Topic"
    );
    assert_eq!(
        duplicate_album.display_subtitle(false, " · "),
        "HOYO-MiX - Topic"
    );

    let distinct_album = Track {
        album: "Fontaine OST".to_string(),
        ..duplicate_album
    };
    assert_eq!(
        distinct_album.display_subtitle(true, " · "),
        "HOYO-MiX - Topic · Fontaine OST"
    );
    assert_eq!(
        distinct_album.display_subtitle(false, " · "),
        "HOYO-MiX - Topic"
    );
}

#[test]
fn test_close_behavior_and_tray_icon_pixmap() {
    use crate::integrations::tray::render_tray_icon_argb32;
    use crate::models::CloseBehavior;

    let defaults = AppSettings::default();
    assert_eq!(
        defaults.close_behavior,
        CloseBehavior::Ask,
        "Par défaut, Sonydy demande quoi faire à la fermeture"
    );

    for behavior in CloseBehavior::ALL {
        let json = serde_json::to_string(&behavior).expect("serialize CloseBehavior");
        let parsed: CloseBehavior = serde_json::from_str(&json).expect("deserialize CloseBehavior");
        assert_eq!(parsed, behavior);
    }

    // L'icône ARGB32 générée pour la barre système doit être non vide et de taille exacte 32×32×4
    let pix = render_tray_icon_argb32(32);
    assert_eq!(pix.len(), 32 * 32 * 4);
    let opaque_pixels = pix.chunks_exact(4).filter(|px| px[0] > 200).count();
    assert!(opaque_pixels > 400, "L'icône tray doit contenir le disque visible");

    // Les icônes PNG personnalisées du menu barre système doivent être des PNG valides
    for kind in ["sonydy", "heart-filled", "heart", "play", "pause", "next", "prev", "hide", "quit"] {
        let png = crate::integrations::tray::render_menu_icon_png(kind);
        assert!(
            png.starts_with(&[0x89, b'P', b'N', b'G']),
            "Icône menu '{kind}' doit être un PNG valide"
        );
    }
}

#[test]
fn test_sub_bass_detector_selectivity_and_vocal_rejection() {
    use crate::audio::output::SubBassDetector;

    let sr = 48_000u32;
    let measure = |freq_hz: f32| -> f32 {
        let mut det = SubBassDetector::new(sr);
        let mut last_env = 0.0f32;
        let block = 960usize; // 20 ms
        for b in 0..18 {
            let mut sq = 0.0f32;
            for i in 0..block {
                let n = (b * block + i) as f32;
                let s = (n * freq_hz * std::f32::consts::TAU / sr as f32).sin() * 0.5;
                let y = det.filter_sample(s);
                sq += y * y;
            }
            last_env = det.finish_block(sq, block as u64, false);
        }
        last_env
    };

    // Un kick/sous-basse à 75 Hz doit provoquer un rebond net
    let kick_env = measure(75.0);
    // Une voix/mélodie aiguë à 1500 Hz doit être quasi totalement ignorée (0 rebond)
    let vocal_env = measure(1_500.0);

    assert!(
        kick_env > 0.55,
        "Les sous-basses (75 Hz) doivent déclencher un rebond net : got {kick_env:.3}"
    );
    assert!(
        vocal_env < 0.02,
        "Les médiums/voix (1500 Hz) ne doivent pas faire rebondir la pochette : got {vocal_env:.4}"
    );
}

#[test]
fn test_track_table_sort_cycling_and_most_played_family() {
    use crate::models::AllTracksSort;
    use crate::theme::PageFamily;

    // Clics sur les en-têtes de colonnes : Nom, Lecture, Durée (asc / desc réversible)
    assert_eq!(AllTracksSort::AlphaAsc.next_alpha(), AllTracksSort::AlphaDesc);
    assert_eq!(AllTracksSort::AlphaDesc.next_alpha(), AllTracksSort::AlphaAsc);
    assert_eq!(AllTracksSort::PlaysDesc.next_alpha(), AllTracksSort::AlphaAsc);

    assert_eq!(AllTracksSort::AlphaAsc.next_plays(), AllTracksSort::PlaysDesc);
    assert_eq!(AllTracksSort::PlaysDesc.next_plays(), AllTracksSort::PlaysAsc);
    assert_eq!(AllTracksSort::PlaysAsc.next_plays(), AllTracksSort::PlaysDesc);

    assert_eq!(AllTracksSort::AlphaAsc.next_duration(), AllTracksSort::DurationDesc);
    assert_eq!(AllTracksSort::DurationDesc.next_duration(), AllTracksSort::DurationAsc);
    assert_eq!(AllTracksSort::DurationAsc.next_duration(), AllTracksSort::DurationDesc);

    // Vérifie que la famille chromatique `MostPlayed` existe sur tous les thèmes
    for theme in ThemeId::ALL {
        let p = ThemePalette::resolve(&AppSettings { theme, ..Default::default() }, None);
        let (fg, bg) = p.family_colors(PageFamily::MostPlayed);
        assert!(fg.a > 0.99);
        assert!(bg.a > 0.05 && bg.a < 0.5);
    }
}

#[test]
fn test_settings_load_with_legacy_gapless_field() {
    let settings: AppSettings = serde_json::from_str(
        r#"{"settings_schema_version":2,"gapless":true,"volume":0.25,
            "high_precision_resampling":false,"output_device":"DAC USB"}"#,
    )
    .unwrap();

    assert_eq!(settings.volume, 0.25);
    assert!(!settings.high_precision_resampling);
    assert_eq!(settings.output_device.as_deref(), Some("DAC USB"));
    assert!(serde_json::to_value(settings).unwrap().get("gapless").is_none());
}

#[test]
fn test_playlist_edit_and_ux_defaults() {
    use crate::app::{AlbumSort, SearchFilter, SettingsTab};

    let db = Database::open_in_memory().expect("open in-memory db");
    let pl = db.create_playlist("Brouillon", "Ancienne desc").unwrap();
    db.update_playlist(pl.id, "Matins Calmes", "Piano & café")
        .unwrap();
    let all = db.list_playlists().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "Matins Calmes");
    assert_eq!(all[0].description, "Piano & café");

    // Paramètres : 4 onglets sans filtre « Tout », démarrage direct sur Apparence
    assert_eq!(SettingsTab::ALL.len(), 4);
    assert_eq!(SettingsTab::ALL[0], SettingsTab::Appearance);
    assert_eq!(AlbumSort::ALL.len(), 3);
    assert_eq!(SearchFilter::Tracks, SearchFilter::Tracks);

    // Compartiments alphabétiques # A–Z (accents français et symboles)
    use crate::app::alpha_bucket;
    assert_eq!(alpha_bucket("Étoile de Verre"), 'E');
    assert_eq!(alpha_bucket("à la lune"), 'A');
    assert_eq!(alpha_bucket("Ça plane"), 'C');
    assert_eq!(alpha_bucket("Keep You"), 'K');
    assert_eq!(alpha_bucket("60%的日常悠闲"), '#');
    assert_eq!(alpha_bucket("\"En-Nah\""), '#');
}
