use crate::audio::decoder::DecodedSource;
use crate::audio::output::{AudioOutput, OutputShared};
use crate::audio::resampler::StereoResampler;
use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapCons, HeapRb};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const RING_CAPACITY_SAMPLES: usize = 48_000 * 2; // ~1 seconde stéréo @ 48 kHz (384 Ko)
fn no_output() -> &'static str { crate::i18n::tr("Aucune sortie audio disponible", "No audio output available") }

#[derive(Debug, Clone)]
pub enum AudioCommand {
    LoadAndPlay {
        track_id: i64,
        path: PathBuf,
        duration_secs: f64,
    },
    Play,
    Pause,
    TogglePlay,
    Seek(f64),
    SetVolume(f32),
    SetMuted(bool),
    SetOutputDevice(Option<String>),
    SetHighPrecisionResampling(bool),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    pub track_id: Option<i64>,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f32,
    pub muted: bool,
    pub active_device: String,
    pub finished_track_id: Option<i64>,
    pub counted_play_track_id: Option<i64>,
    pub last_error: Option<String>,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            track_id: None,
            is_playing: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 0.78,
            muted: false,
            active_device: crate::i18n::tr("Sortie système par défaut", "System default").to_string(),
            finished_track_id: None,
            counted_play_track_id: None,
            last_error: None,
        }
    }
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    output_shared: Arc<OutputShared>,
}

impl AudioEngine {
    pub fn spawn(
        initial_volume: f32,
        output_device: Option<String>,
        high_precision: bool,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot {
            volume: initial_volume.clamp(0.0, 1.0),
            ..Default::default()
        }));
        let output_shared = Arc::new(OutputShared::new(initial_volume));
        let snap_clone = Arc::clone(&snapshot);
        let shared_clone = Arc::clone(&output_shared);

        thread::Builder::new()
            .name("sonydy-audio".to_string())
            .spawn(move || {
                audio_thread_main(
                    rx,
                    snap_clone,
                    shared_clone,
                    output_device,
                    high_precision,
                    |preferred, consumer, shared| {
                        let output = AudioOutput::open(preferred, consumer, shared)?;
                        let rate = output.sample_rate;
                        let name = output.device_name.clone();
                        Ok((output, rate, name))
                    },
                );
            })
            .expect("Impossible de lancer le thread audio");

        Self {
            tx,
            snapshot,
            output_shared,
        }
    }

    /// Niveau rythmique instantané `[0.0 ..= 1.0]` (lecture atomique sans verrou).
    pub fn beat_energy(&self) -> f32 {
        self.output_shared.beat_energy()
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn pulse_position(&self) -> (bool, Option<i64>, f64) {
        let s = self.snapshot.lock().expect("Audio snapshot mutex poisoned");
        (s.is_playing && !s.muted, s.track_id, s.position_secs)
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot
            .lock()
            .expect("Audio snapshot mutex poisoned")
            .clone()
    }

    /// Consomme les événements ponctuels (fin de morceau, compteur d'écoute déclenché, erreur).
    pub fn take_events(&self) -> (Option<i64>, Option<i64>, Option<String>) {
        let mut s = self.snapshot.lock().expect("Audio snapshot mutex poisoned");
        (
            s.finished_track_id.take(),
            s.counted_play_track_id.take(),
            s.last_error.take(),
        )
    }
}

struct ActiveTrack {
    track_id: i64,
    source: DecodedSource,
    resampler: StereoResampler,
    base_position_secs: f64,
    duration_secs: f64,
    eof_reached: bool,
    play_counted: bool,
    listened_secs: f64,
    last_observed_pos: f64,
}

impl ActiveTrack {
    fn restore_output(
        &mut self,
        position: f64,
        rate: u32,
        high_precision: bool,
    ) -> anyhow::Result<()> {
        let resampler = StereoResampler::new(self.source.sample_rate(), rate, high_precision)?;
        let position = self.source.seek(position)?;
        self.resampler = resampler;
        self.base_position_secs = position;
        self.last_observed_pos = position;
        self.eof_reached = false;
        Ok(())
    }
}

fn audio_thread_main<S>(
    rx: Receiver<AudioCommand>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    shared: Arc<OutputShared>,
    mut preferred_device: Option<String>,
    mut high_precision: bool,
    mut open_device: impl FnMut(
        Option<&str>,
        HeapCons<f32>,
        Arc<OutputShared>,
    ) -> anyhow::Result<(S, u32, String)>,
) {
    let mut open_output = |preferred: Option<&str>, report_error: bool| {
        shared.output_failed.store(false, Ordering::Release);
        shared.flush_requested.store(false, Ordering::Release);
        let (prod, cons) = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES).split();
        let result = open_device(preferred, cons, Arc::clone(&shared));
        let mut s = snapshot.lock().unwrap();
        match result {
            Ok((stream, rate, name)) => {
                s.active_device = name;
                s.last_error = None;
                Some((stream, prod, rate))
            }
            Err(err) => {
                log::error!("Impossible d'ouvrir la sortie audio : {err}");
                s.active_device = no_output().to_string();
                s.is_playing = false;
                if report_error {
                    s.last_error = Some(format!("{} · {err}", no_output()));
                }
                None
            }
        }
    };
    let mut output = open_output(preferred_device.as_deref(), false);

    let mut active: Option<ActiveTrack> = None;
    let mut decoded_scratch: Vec<f32> = Vec::with_capacity(8192);
    let mut resampled_scratch: Vec<f32> = Vec::with_capacity(16_384);
    let mut overflow_queue: Vec<f32> = Vec::with_capacity(16_384);
    let mut overflow_offset: usize = 0;

    loop {
        if shared.output_failed.swap(false, Ordering::AcqRel) {
            shared.is_playing.store(false, Ordering::Release);
            drop(output.take());
            overflow_queue.clear();
            overflow_offset = 0;
            shared.frames_played.store(0, Ordering::Release);
            let mut s = snapshot.lock().unwrap();
            s.is_playing = false;
            s.active_device = no_output().to_string();
            s.last_error =
                Some(crate::i18n::tr("Sortie audio interrompue. Relancez la lecture pour réessayer.", "Audio output interrupted. Press Play to try again.").into());
        }

        // 1. Traiter toutes les commandes en attente sans bloquer
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                AudioCommand::LoadAndPlay {
                    track_id,
                    path,
                    duration_secs,
                } => {
                    shared.is_playing.store(false, Ordering::Release);
                    shared.flush_requested.store(true, Ordering::Release);
                    shared.frames_played.store(0, Ordering::Release);
                    overflow_queue.clear();
                    overflow_offset = 0;
                    active = None;
                    {
                        let mut s = snapshot.lock().unwrap();
                        s.track_id = None;
                        s.is_playing = false;
                        s.position_secs = 0.0;
                        s.duration_secs = 0.0;
                        s.finished_track_id = None;
                    }

                    if output.is_none() {
                        output = open_output(preferred_device.as_deref(), true);
                    }
                    let Some((_, _, out_rate)) = output.as_ref() else {
                        continue;
                    };
                    let out_rate = *out_rate;

                    match DecodedSource::open(&path, out_rate) {
                        Ok(source) => {
                            let src_rate = source.sample_rate();
                            let effective_dur = source
                                .duration_secs()
                                .filter(|&d| d > 0.1)
                                .unwrap_or(duration_secs.max(0.0));
                            match StereoResampler::new(src_rate, out_rate, high_precision) {
                                Ok(resampler) => {
                                    // Attend brièvement que le callback RT vide le ring
                                    thread::sleep(Duration::from_millis(8));
                                    shared.frames_played.store(0, Ordering::Release);
                                    shared.is_playing.store(true, Ordering::Release);
                                    active = Some(ActiveTrack {
                                        track_id,
                                        source,
                                        resampler,
                                        base_position_secs: 0.0,
                                        duration_secs: effective_dur,
                                        eof_reached: false,
                                        play_counted: false,
                                        listened_secs: 0.0,
                                        last_observed_pos: 0.0,
                                    });
                                    let mut s = snapshot.lock().unwrap();
                                    s.track_id = Some(track_id);
                                    s.is_playing = true;
                                    s.position_secs = 0.0;
                                    s.duration_secs = effective_dur;
                                    s.last_error = None;
                                }
                                Err(err) => {
                                    snapshot.lock().unwrap().last_error =
                                        Some(crate::tf!("Erreur resampler : {err}", "Resampling failed · {err}"));
                                }
                            }
                        }
                        Err(err) => {
                            log::error!("Échec lecture {} : {err}", path.display());
                            let mut s = snapshot.lock().unwrap();
                            s.is_playing = false;
                            s.last_error = Some(crate::tf!("Impossible de lire le fichier : {err}", "Could not play file · {err}"));
                        }
                    }
                }
                AudioCommand::Play | AudioCommand::TogglePlay | AudioCommand::SetOutputDevice(_) => {
                    let was_playing = shared.is_playing.load(Ordering::Acquire);
                    let should_play = match cmd {
                        AudioCommand::SetOutputDevice(device) => {
                            preferred_device = device;
                            shared.is_playing.store(false, Ordering::Release);
                            drop(output.take());
                            overflow_queue.clear();
                            overflow_offset = 0;
                            shared.frames_played.store(0, Ordering::Release);
                            was_playing
                        }
                        _ if active.is_none() => continue,
                        AudioCommand::TogglePlay => !was_playing,
                        _ => true,
                    };

                    if output.is_none() {
                        output = open_output(preferred_device.as_deref(), true);
                        let Some((_, _, rate)) = output.as_ref() else {
                            continue;
                        };
                        if let Some(track) = active.as_mut() {
                            let position = snapshot.lock().unwrap().position_secs;
                            let restored = track.restore_output(position, *rate, high_precision);
                            let mut s = snapshot.lock().unwrap();
                            match restored {
                                Ok(()) => s.position_secs = track.base_position_secs,
                                Err(err) => {
                                    active = None;
                                    s.track_id = None;
                                    s.position_secs = 0.0;
                                    s.duration_secs = 0.0;
                                    s.is_playing = false;
                                    s.last_error =
                                        Some(crate::tf!("Impossible de reprendre la piste : {err}", "Could not resume track · {err}"));
                                }
                            }
                        }
                    }
                    let playing = should_play && active.is_some();
                    shared.is_playing.store(playing, Ordering::Release);
                    snapshot.lock().unwrap().is_playing = playing;
                }
                AudioCommand::Pause => {
                    shared.is_playing.store(false, Ordering::Release);
                    snapshot.lock().unwrap().is_playing = false;
                }
                AudioCommand::Seek(target_secs) => {
                    if let Some(tr) = &mut active {
                        let was_playing = shared.is_playing.load(Ordering::Acquire);
                        shared.is_playing.store(false, Ordering::Release);
                        shared.flush_requested.store(true, Ordering::Release);
                        overflow_queue.clear();
                        overflow_offset = 0;

                        match tr.source.seek(target_secs) {
                            Ok(actual_secs) => {
                                tr.resampler.reset();
                                tr.base_position_secs = actual_secs;
                                tr.last_observed_pos = actual_secs;
                                tr.eof_reached = false;
                                thread::sleep(Duration::from_millis(8));
                                shared.frames_played.store(0, Ordering::Release);
                                shared.is_playing.store(was_playing, Ordering::Release);
                                snapshot.lock().unwrap().position_secs = actual_secs;
                            }
                            Err(err) => {
                                log::warn!("Erreur seek : {err}");
                                shared.is_playing.store(was_playing, Ordering::Release);
                            }
                        }
                    }
                }
                AudioCommand::SetVolume(vol) => {
                    let v = vol.clamp(0.0, 1.0);
                    shared.set_volume(v);
                    snapshot.lock().unwrap().volume = v;
                }
                AudioCommand::SetMuted(muted) => {
                    shared.muted.store(muted, Ordering::Relaxed);
                    snapshot.lock().unwrap().muted = muted;
                }
                AudioCommand::SetHighPrecisionResampling(hp) => {
                    high_precision = hp;
                    if let Some(tr) = &mut active
                        && let Some((_, _, rate)) = output.as_ref()
                        && let Ok(r) =
                            StereoResampler::new(tr.source.sample_rate(), *rate, high_precision)
                    {
                        tr.resampler = r;
                    }
                }
                AudioCommand::Stop => {
                    shared.is_playing.store(false, Ordering::Release);
                    shared.flush_requested.store(true, Ordering::Release);
                    shared.frames_played.store(0, Ordering::Release);
                    active = None;
                    overflow_queue.clear();
                    overflow_offset = 0;
                    let mut s = snapshot.lock().unwrap();
                    s.is_playing = false;
                    s.position_secs = 0.0;
                }
                AudioCommand::Shutdown => {
                    shared.is_playing.store(false, Ordering::Release);
                    return;
                }
            }
        }

        // 2. Remplir le tampon lock-free si une piste est active
        let mut did_work = false;
        if let (Some(tr), Some((_, prod, out_rate))) = (&mut active, &mut output) {
            let out_rate = *out_rate;
            // D'abord pousser le reliquat non écrit dans le ring buffer
            if overflow_offset < overflow_queue.len() && prod.vacant_len() >= 2 {
                let remaining = &overflow_queue[overflow_offset..];
                let writable = prod.vacant_len() & !1; // toujours des paires stéréo
                let to_push = remaining.len().min(writable);
                if to_push > 0 {
                    let pushed = prod.push_slice(&remaining[..to_push]);
                    overflow_offset += pushed;
                    did_work = true;
                }
                if overflow_offset >= overflow_queue.len() {
                    overflow_queue.clear();
                    overflow_offset = 0;
                }
            }

            // Décoder tant que le ring a de la place
            while overflow_queue.is_empty() && !tr.eof_reached && prod.vacant_len() >= 4096 {
                match tr.source.next_stereo_samples(&mut decoded_scratch) {
                    Ok(true) => {
                        let current_src_rate = tr.source.sample_rate();
                        if !tr.resampler.matches(current_src_rate, out_rate)
                            && let Ok(r) =
                                StereoResampler::new(current_src_rate, out_rate, high_precision)
                        {
                            tr.resampler = r;
                        }
                        resampled_scratch.clear();
                        tr.resampler.process(&decoded_scratch, &mut resampled_scratch);
                        if !resampled_scratch.is_empty() {
                            let writable = prod.vacant_len() & !1;
                            let to_push = resampled_scratch.len().min(writable);
                            let pushed = if to_push > 0 {
                                prod.push_slice(&resampled_scratch[..to_push])
                            } else {
                                0
                            };
                            if pushed < resampled_scratch.len() {
                                overflow_queue.extend_from_slice(&resampled_scratch[pushed..]);
                                overflow_offset = 0;
                            }
                            did_work = true;
                        }
                    }
                    Ok(false) => {
                        tr.eof_reached = true;
                        break;
                    }
                    Err(err) => {
                        log::error!("Erreur de décodage en cours de lecture : {err}");
                        tr.eof_reached = true;
                        snapshot.lock().unwrap().last_error = Some(err.to_string());
                        break;
                    }
                }
            }

            // Mise à jour de la position et détection compteur d'écoute / fin de morceau
            let played_frames = shared.frames_played.load(Ordering::Relaxed);
            let pos = tr.base_position_secs + (played_frames as f64 / out_rate.max(1) as f64);
            let delta = (pos - tr.last_observed_pos).clamp(0.0, 1.0);
            tr.last_observed_pos = pos;
            if shared.is_playing.load(Ordering::Relaxed) {
                tr.listened_secs += delta;
            }

            let count_threshold = if tr.duration_secs > 6.0 {
                (tr.duration_secs * 0.45).min(30.0)
            } else {
                2.0
            };

            let mut just_counted = false;
            if !tr.play_counted && tr.listened_secs >= count_threshold {
                tr.play_counted = true;
                just_counted = true;
            }

            let track_finished = tr.eof_reached && overflow_queue.is_empty() && prod.is_empty();

            {
                let mut s = snapshot.lock().unwrap();
                s.position_secs = if tr.duration_secs > 0.0 {
                    pos.min(tr.duration_secs)
                } else {
                    pos
                };
                if just_counted {
                    s.counted_play_track_id = Some(tr.track_id);
                }
                if track_finished {
                    s.finished_track_id = Some(tr.track_id);
                    s.is_playing = false;
                }
            }

            if track_finished {
                shared.is_playing.store(false, Ordering::Release);
                active = None;
            }
        }

        if !did_work {
            thread::sleep(Duration::from_millis(12));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    #[test]
    fn playback_recovers_when_audio_output_returns() {
        let dir = std::env::temp_dir().join(format!("sonydy-output-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("silence.wav");
        let sample_rate = 48_000u32;
        let data_len = sample_rate * 2 * 3;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data_len).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(sample_rate.to_le_bytes());
        wav.extend((sample_rate * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(data_len.to_le_bytes());
        wav.resize(44 + data_len as usize, 0);
        std::fs::write(&path, wav).unwrap();

        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot::default()));
        let shared = Arc::new(OutputShared::new(0.78));
        let available = Arc::new(AtomicBool::new(false));
        let worker = {
            let snapshot = Arc::clone(&snapshot);
            let shared = Arc::clone(&shared);
            let available = Arc::clone(&available);
            thread::spawn(move || {
                audio_thread_main(rx, snapshot, shared, None, false, |_, consumer, _| {
                    if !available.load(Ordering::Acquire) {
                        anyhow::bail!("Sortie de test débranchée");
                    }
                    Ok((consumer, sample_rate, "Sortie de test".into()))
                });
            })
        };
        let wait_for = |predicate: &dyn Fn(&PlaybackSnapshot) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let state = snapshot.lock().unwrap().clone();
                if predicate(&state) {
                    return state;
                }
                assert!(Instant::now() < deadline, "État audio inattendu : {state:?}");
                thread::sleep(Duration::from_millis(5));
            }
        };
        let load = AudioCommand::LoadAndPlay {
            track_id: 42,
            path,
            duration_secs: 3.0,
        };

        tx.send(load.clone()).unwrap();
        let unavailable = wait_for(&|s| s.last_error.is_some());
        assert_eq!(unavailable.active_device, no_output());
        assert_eq!(unavailable.track_id, None);
        assert!(!unavailable.is_playing);
        assert!(!shared.is_playing.load(Ordering::Acquire));

        available.store(true, Ordering::Release);
        tx.send(load).unwrap();
        assert_eq!(wait_for(&|s| s.is_playing).track_id, Some(42));
        tx.send(AudioCommand::Seek(0.5)).unwrap();
        let position_before_loss = wait_for(&|s| (s.position_secs - 0.5).abs() < 0.05).position_secs;

        available.store(false, Ordering::Release);
        shared.output_failed.store(true, Ordering::Release);
        let disconnected = wait_for(&|s| !s.is_playing && s.last_error.is_some());
        assert_eq!(disconnected.position_secs, position_before_loss);
        assert_eq!(disconnected.active_device, no_output());
        assert_eq!(disconnected.track_id, Some(42));
        assert!(disconnected.finished_track_id.is_none());

        tx.send(AudioCommand::TogglePlay).unwrap();
        wait_for(&|s| {
            s.last_error
                .as_deref()
                .is_some_and(|err| err.starts_with(no_output()))
        });
        assert!(!shared.is_playing.load(Ordering::Acquire));

        available.store(true, Ordering::Release);
        tx.send(AudioCommand::TogglePlay).unwrap();
        let resumed = wait_for(&|s| s.is_playing);
        assert_eq!(resumed.track_id, Some(42));
        assert!((resumed.position_secs - position_before_loss).abs() < 0.05);
        assert!(resumed.last_error.is_none());

        available.store(false, Ordering::Release);
        tx.send(AudioCommand::SetOutputDevice(Some("Débranchée".into())))
            .unwrap();
        let switch_failed = wait_for(&|s| !s.is_playing && s.last_error.is_some());
        assert_eq!(switch_failed.active_device, no_output());
        assert_eq!(switch_failed.position_secs, resumed.position_secs);
        assert!(!shared.is_playing.load(Ordering::Acquire));

        tx.send(AudioCommand::Shutdown).unwrap();
        worker.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
