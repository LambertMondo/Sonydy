use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone)]
pub enum MprisCommand {
    OpenFile(PathBuf),
    Raise,
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    SeekOffsetSecs(f64),
    SetPositionSecs(f64),
    SetVolume(f32),
}

#[derive(Debug, Clone, Default)]
pub struct TrackMetadata {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_path: Option<PathBuf>,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MprisStateUpdate {
    pub metadata: Option<std::sync::Arc<TrackMetadata>>,
    pub position_secs: f64,
    pub is_playing: bool,

    pub volume: f32,
}

pub struct MprisBridge {
    #[cfg(target_os = "linux")]
    update_tx: Option<Sender<MprisStateUpdate>>,
    cmd_rx: Receiver<MprisCommand>,
}

impl MprisBridge {
    #[cfg(target_os = "linux")]
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<MprisCommand>();
        let (update_tx, update_rx) = mpsc::channel::<MprisStateUpdate>();

        std::thread::Builder::new()
            .name("sonydy-mpris".to_string())
            .spawn(move || {
                futures_lite::future::block_on(run_mpris_loop(cmd_tx, update_rx));
            })
            .ok();

        Self {
            update_tx: Some(update_tx),
            cmd_rx,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn spawn() -> Self {
        let (_cmd_tx, cmd_rx) = mpsc::channel::<MprisCommand>();
        Self { cmd_rx }
    }

    pub fn push_update(&self, update: MprisStateUpdate) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.update_tx {
            let _ = tx.send(update);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = update;
    }

    pub fn drain_commands(&self) -> Vec<MprisCommand> {
        let mut cmds = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }
}

#[cfg(target_os = "linux")]
async fn run_mpris_loop(cmd_tx: Sender<MprisCommand>, update_rx: Receiver<MprisStateUpdate>) {
    use mpris_server::{Metadata, PlaybackStatus, Player, Time};
    use std::time::Duration;

    let player = match Player::builder("sonydy")
        .identity("Sonydy")
        .desktop_entry(super::desktop::APP_ID)
        .supported_uri_schemes(["file"])
        .supported_mime_types(super::desktop::AUDIO_MIME_TYPES.iter().copied())
        .can_raise(true)
        .can_play(true)
        .can_pause(true)
        .can_go_next(true)
        .can_go_previous(true)
        .can_seek(true)
        .build()
        .await
    {
        Ok(p) => p,
        Err(err) => {
            log::warn!("MPRIS D-Bus unavailable (non-blocking): {err}");
            return;
        }
    };

    {
        let tx = cmd_tx.clone();
        player.connect_open_uri(move |_, uri| {
            if let Some(path) = super::desktop::local_uri(uri) {
                let _ = tx.send(MprisCommand::OpenFile(path));
            }
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_raise(move |_| {
            let _ = tx.send(MprisCommand::Raise);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_play(move |_| {
            let _ = tx.send(MprisCommand::Play);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_pause(move |_| {
            let _ = tx.send(MprisCommand::Pause);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_play_pause(move |_| {
            let _ = tx.send(MprisCommand::PlayPause);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_stop(move |_| {
            let _ = tx.send(MprisCommand::Stop);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_next(move |_| {
            let _ = tx.send(MprisCommand::Next);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_previous(move |_| {
            let _ = tx.send(MprisCommand::Previous);
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_seek(move |_, offset| {
            let _ = tx.send(MprisCommand::SeekOffsetSecs(
                offset.as_micros() as f64 / 1_000_000.0,
            ));
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_set_position(move |_, _, pos| {
            let _ = tx.send(MprisCommand::SetPositionSecs(
                pos.as_micros() as f64 / 1_000_000.0,
            ));
        });
    }
    {
        let tx = cmd_tx.clone();
        player.connect_set_volume(move |_, vol| {
            let _ = tx.send(MprisCommand::SetVolume(vol as f32));
        });
    }

    let run_task = player.run();
    let updater = async {
        let mut previous = None;
        loop {
            // Drain up to the latest update
            let mut latest: Option<MprisStateUpdate> = None;
            while let Ok(u) = update_rx.try_recv() {
                latest = Some(u);
            }

            if let Some(u) = latest {
                let status = if u.metadata.is_none() {
                    PlaybackStatus::Stopped
                } else if u.is_playing {
                    PlaybackStatus::Playing
                } else {
                    PlaybackStatus::Paused
                };
                let _ = player.set_playback_status(status).await;
                let _ = player.set_volume(u.volume as f64).await;
                player.set_position(Time::from_micros((u.position_secs * 1_000_000.0) as i64));

                match u.metadata {
                    Some(track) => {
                        if !previous
                            .as_ref()
                            .is_some_and(|old| std::sync::Arc::ptr_eq(old, &track))
                        {
                            let mut meta = Metadata::builder()
                                .title(track.title.clone())
                                .artist([track.artist.clone()])
                                .album(track.album.clone())
                                .length(Time::from_micros(
                                    (track.duration_secs * 1_000_000.0) as i64,
                                ));
                            if let Some(art) = &track.artwork_path {
                                meta = meta.art_url(format!("file://{}", art.display()));
                            }
                            if player.set_metadata(meta.build()).await.is_ok() {
                                previous = Some(track);
                            }
                        }
                    }
                    None if previous.take().is_some() => {
                        let _ = player.set_metadata(Metadata::builder().build()).await;
                    }
                    None => {}
                }
            }

            smol::Timer::after(Duration::from_millis(120)).await;
        }
    };

    futures_lite::future::zip(run_task, updater).await;
}
