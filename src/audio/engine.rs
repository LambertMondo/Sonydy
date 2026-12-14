use crate::audio::decoder::DecodedSource;
use crate::audio::output::{AudioOutput, OutputShared};
use crate::audio::resampler::StereoResampler;
use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapProd, HeapRb};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const RING_CAPACITY_SAMPLES: usize = 48_000 * 2; // ~1 seconde stéréo @ 48 kHz (384 Ko)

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
            active_device: "Sortie système par défaut".to_string(),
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

fn open_output_with_ring(
    preferred_device: Option<&str>,
    shared: Arc<OutputShared>,
) -> (Option<AudioOutput>, HeapProd<f32>, u32, String) {
    let rb = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES);
    let (prod, cons) = rb.split();
    match AudioOutput::open(preferred_device, cons, shared) {
        Ok(out) => {
            let sr = out.sample_rate;
            let name = out.device_name.clone();
            (Some(out), prod, sr, name)
        }
        Err(err) => {
            log::error!("Impossible d'ouvrir la sortie audio CPAL : {err}");
            (
                None,
                prod,
                48_000,
                "Aucune sortie audio détectée".to_string(),
            )
        }
    }
}

fn audio_thread_main(
    rx: Receiver<AudioCommand>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    shared: Arc<OutputShared>,
    mut preferred_device: Option<String>,
    mut high_precision: bool,
) {
    let (mut output, mut prod, mut out_rate, active_device) =
        open_output_with_ring(preferred_device.as_deref(), Arc::clone(&shared));

    {
        let mut s = snapshot.lock().unwrap();
        s.active_device = active_device;
    }

    let mut active: Option<ActiveTrack> = None;
    let mut decoded_scratch: Vec<f32> = Vec::with_capacity(8192);
    let mut resampled_scratch: Vec<f32> = Vec::with_capacity(16_384);
    let mut overflow_queue: Vec<f32> = Vec::with_capacity(16_384);
    let mut overflow_offset: usize = 0;

    loop {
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

                    if output.is_none() {
                        let (o, p, sr, name) =
                            open_output_with_ring(preferred_device.as_deref(), Arc::clone(&shared));
                        output = o;
                        prod = p;
                        out_rate = sr;
                        snapshot.lock().unwrap().active_device = name;
                    }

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
                                        Some(format!("Erreur resampler : {err}"));
                                }
                            }
                        }
                        Err(err) => {
                            log::error!("Échec lecture {} : {err}", path.display());
                            let mut s = snapshot.lock().unwrap();
                            s.is_playing = false;
                            s.last_error = Some(format!("Impossible de lire le fichier : {err}"));
                        }
                    }
                }
                AudioCommand::Play => {
                    if active.is_some() {
                        shared.is_playing.store(true, Ordering::Release);
                        snapshot.lock().unwrap().is_playing = true;
                    }
                }
                AudioCommand::Pause => {
                    shared.is_playing.store(false, Ordering::Release);
                    snapshot.lock().unwrap().is_playing = false;
                }
                AudioCommand::TogglePlay => {
                    if active.is_some() {
                        let next = !shared.is_playing.load(Ordering::Acquire);
                        shared.is_playing.store(next, Ordering::Release);
                        snapshot.lock().unwrap().is_playing = next;
                    }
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
                AudioCommand::SetOutputDevice(dev) => {
                    preferred_device = dev;
                    let was_playing = shared.is_playing.load(Ordering::Acquire);
                    shared.is_playing.store(false, Ordering::Release);
                    drop(output.take());
                    overflow_queue.clear();
                    overflow_offset = 0;

                    let (o, p, sr, name) =
                        open_output_with_ring(preferred_device.as_deref(), Arc::clone(&shared));
                    output = o;
                    prod = p;
                    out_rate = sr;
                    if let Some(tr) = &mut active {
                        if let Ok(r) =
                            StereoResampler::new(tr.source.sample_rate(), out_rate, high_precision)
                        {
                            tr.resampler = r;
                        }
                        tr.base_position_secs = snapshot.lock().unwrap().position_secs;
                        shared.frames_played.store(0, Ordering::Release);
                    }
                    shared.is_playing.store(was_playing && active.is_some(), Ordering::Release);
                    snapshot.lock().unwrap().active_device = name;
                }
                AudioCommand::SetHighPrecisionResampling(hp) => {
                    high_precision = hp;
                    if let Some(tr) = &mut active
                        && let Ok(r) =
                            StereoResampler::new(tr.source.sample_rate(), out_rate, high_precision)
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
        if let Some(tr) = &mut active {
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
