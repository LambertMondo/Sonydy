//! Édition des tags sur une copie de travail, puis remplacement après relecture.
use crate::models::Track;
use anyhow::{Context, Result, ensure};
use lofty::{
    config::WriteOptions,
    file::TaggedFileExt,
    picture::{Picture, PictureType},
    tag::{Tag, TagExt, Accessor, ItemKey},
};
use std::{fs, path::PathBuf, os::unix::fs::MetadataExt, time::SystemTime};

pub fn labels() -> [&'static str; 8] { [
    crate::i18n::tr("Titre", "Title"),
    crate::i18n::tr("Artiste", "Artist"),
    "Album",
    crate::i18n::tr("Artiste de l’album", "Album artist"),
    "Genre",
    crate::i18n::tr("Année", "Year"),
    crate::i18n::tr("Piste", "Track number"),
    crate::i18n::tr("Disque", "Disc number"),
] }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub id: i64,
    pub values: [String; 8],
    pub cover: Option<std::sync::Arc<[u8]>>,
    pub preview: Option<PathBuf>,
    pub selected: bool,
    original: [String; 8],
    path: PathBuf,
    modified: Option<SystemTime>,
}

impl Draft {
    pub fn new(t: &Track) -> Self {
        let values = [
            t.title.clone(),
            t.artist.clone(),
            t.album.clone(),
            t.album_artist.clone().unwrap_or_default(),
            t.genre.clone().unwrap_or_default(),
            t.year.map(|v| v.to_string()).unwrap_or_default(),
            t.track_number.map(|v| v.to_string()).unwrap_or_default(),
            t.disc_number.map(|v| v.to_string()).unwrap_or_default(),
        ];
        Self {
            id: t.id,
            original: values.clone(),
            values,
            cover: None,
            preview: None,
            selected: false,
            path: t.path.clone(),
            modified: fs::metadata(&t.path).and_then(|m| m.modified()).ok(),
        }
    }

    pub fn changed(&self) -> bool {
        self.values != self.original || self.cover.is_some()
    }

    pub fn save(&self) -> Result<Track> {
        let path = &self.path;
        let info = fs::symlink_metadata(path)?;
        ensure!(
            info.is_file() && info.nlink() == 1 && !info.permissions().readonly(),
            crate::i18n::tr("Fichier lié ou en lecture seule", "This file is linked or read-only")
        );
        ensure!(
            Some(info.modified()?) == self.modified,
            crate::i18n::tr("Fichier modifié depuis l’ouverture", "This file has changed since you opened it")
        );
        let mut tagged = lofty::read_from_path(path).context(crate::i18n::tr("Format non modifiable avec Lofty", "Lofty cannot edit this format"))?;
        let kind = tagged.primary_tag_type();
        if tagged.primary_tag().is_none() {
            let mut primary = tagged
                .first_tag()
                .cloned()
                .unwrap_or_else(|| Tag::new(kind));
            primary.re_map(kind);
            tagged.insert_tag(primary);
        }
        let tag = tagged
            .primary_tag_mut()
            .context(crate::i18n::tr("Écriture des tags non prise en charge", "Writing tags is unsupported"))?;
        let keys = [
            ItemKey::TrackTitle,
            ItemKey::TrackArtist,
            ItemKey::AlbumTitle,
            ItemKey::AlbumArtist,
            ItemKey::Genre,
            ItemKey::RecordingDate,
            ItemKey::TrackNumber,
            ItemKey::DiscNumber,
        ];
        for (i, key) in keys.into_iter().enumerate() {
            if self.original[i] == self.values[i] {
                continue;
            }
            let value = self.values[i].trim();
            ensure!(i >= 3 || !value.is_empty(), crate::tf!("{} est obligatoire", "{} is required", labels()[i]));
            if i == 5 {
                tag.remove_key(ItemKey::Year);
                if value.is_empty() {
                    tag.remove_key(ItemKey::ReleaseDate);
                }
            }
            if value.is_empty() {
                tag.remove_key(key);
                continue;
            }
            if i >= 5 {
                let number = value
                    .parse::<u32>()
                    .with_context(|| crate::tf!("{} invalide", "Invalid value for {}", labels()[i]))?;
                ensure!(
                    number > 0 && (i != 5 || (1000..=9999).contains(&number)),
                    crate::tf!("{} invalide", "Invalid value for {}",
                    labels()[i])
                );
                if i == 6 {
                    tag.set_track(number);
                    continue;
                }
                if i == 7 {
                    tag.set_disk(number);
                    continue;
                }
            }
            ensure!(
                tag.insert_text(key, value.into()),
                crate::tf!("{} non pris en charge", "{} is unsupported",
                labels()[i])
            );
        }
        if let Some(cover) = &self.cover {
            let mut pic = Picture::from_reader(&mut std::io::Cursor::new(cover.as_ref()))?;
            pic.set_pic_type(PictureType::CoverFront);
            tag.remove_picture_type(PictureType::CoverFront);
            tag.push_picture(pic);
        }
        let temp = tempfile::Builder::new()
            .prefix(".sonydy-")
            .tempfile_in(path.parent().context(crate::i18n::tr("Dossier introuvable", "Folder not found"))?)?;
        fs::copy(path, temp.path())?;
        tag.save_to_path(temp.path(), WriteOptions::default())
            .context(crate::i18n::tr("Écriture impossible dans ce format", "Cannot write this format"))?;
        temp.as_file().sync_all()?;
        let verify = lofty::read_from(&mut fs::File::open(temp.path())?)?;
        let saved = verify
            .primary_tag()
            .context(crate::i18n::tr("Tags illisibles après modification", "Cannot read tags after editing"))?;
        for (i, key) in keys.into_iter().enumerate() {
            if self.original[i] == self.values[i] {
                continue;
            }
            let expected = self.values[i].trim();
            let ok = match i {
                6 => saved.track() == expected.parse().ok(),
                7 => saved.disk() == expected.parse().ok(),
                _ => saved.get_string(key).unwrap_or_default() == expected,
            };
            ensure!(ok, crate::tf!("Impossible de vérifier le champ {}", "Could not verify {}", labels()[i]));
        }
        if self.cover.is_some() {
            ensure!(
                saved
                    .get_picture_type(PictureType::CoverFront)
                    .or_else(|| saved.pictures().first())
                    .is_some_and(|p| tag
                        .get_picture_type(PictureType::CoverFront)
                        .is_some_and(|q| p.data() == q.data())),
                crate::i18n::tr("Ce format ne conserve pas la pochette", "This format does not retain cover art")
            );
        }
        let now = fs::symlink_metadata(path)?;
        ensure!(
            now.ino() == info.ino()
                && now.modified()? == info.modified()?
                && now.len() == info.len(),
            crate::i18n::tr("Le fichier a changé, réouvrez l’éditeur", "The file has changed. Reopen the editor.")
        );
        temp.persist(path)?;
        super::scanner::scan_track_file(path)
    }
}

#[test]
fn edit_tags_and_art_on_private_copies() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let art = dir.path().join("photo.png");
    image::RgbImage::from_pixel(40, 40, image::Rgb([230, 90, 45])).save(&art)?;
    for ext in ["mp3", "flac", "m4a"] {
        let path = dir.path().join(format!("essai.{ext}"));
        ensure!(
            std::process::Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=1"
                ])
                .arg(&path)
                .status()?
                .success(),
            "ffmpeg"
        );
        let track = super::scanner::scan_track_file(&path)?;
        let mut draft = Draft::new(&track);
        draft.values = [
            "Été", crate::i18n::tr("Artiste", "Artist"), "Album", "Groupe", "Jazz", "2024", "2", "1",
        ]
        .map(str::to_owned);
        draft.cover = Some(fs::read(&art)?.into());
        let changed = draft.save().with_context(|| ext)?;
        assert_eq!(Draft::new(&changed).values, draft.values);
        assert!(changed.artwork_path.is_some() && changed.duration_secs > 0.9);
        let mut rename = Draft::new(&changed);
        rename.values[0] = "Second titre".into();
        let again = rename.save()?;
        assert_eq!(again.artwork_path, changed.artwork_path);
        let original = fs::read(&path)?;
        let mut invalid = Draft::new(&again);
        invalid.values[5] = "oops".into();
        assert!(invalid.save().is_err());
        assert_eq!(fs::read(path)?, original);
    }
    Ok(())
}
