# Sonydy

Lecteur de musique natif haute fluidité écrit en **Rust** avec **GPUI**, pensé autour d'une esthétique *glassy* apaisante, d'une simplicité profonde et d'une prise en charge universelle des formats audio.

## Fonctionnalités

- **Tous formats audio** : MP1/MP2/MP3, FLAC, WAV, AIFF, OGG Vorbis, OPUS, AAC/M4A/MP4, ALAC, MKV/WebM, CAF, PCM/ADPCM en pur Rust (`symphonia` + `symphonia-opus`), avec fallback transparent `ffmpeg` pour les formats rares (WMA, APE, MPC, WavPack, DSD).
- **Moteur audio temps réel** : rééchantillonnage haute précision (`rubato`), tampon lock-free (`ringbuf`) et sortie audio matérielle (`cpal` — PipeWire / PulseAudio / ALSA).
- **Vues essentielles & épurées** :
  - **Plus écoutés** : mise en avant du titre #1 et classement persistant des morceaux les plus joués.
  - **Albums** : grille de pochettes + vue détaillée avec métadonnées audio et liste des pistes.
  - **Favoris** : accès immédiat à vos morceaux aimés.
  - **Playlists** : création, suppression, ajout/retrait de titres et mosaïques de pochettes.
  - **Vue immersive** : pochette grand format, spécifications audio et file d'attente.
  - **Paramètres** : personnalisation en direct (thèmes, accent, opacité du verre, halo ambiant, sortie audio, dossiers surveillés).
- **3 thèmes glassy natifs** : *Glassy Blanc Crème*, *Noir Profond*, *Darcula Crémeux*.
- **Intégration bureau Linux** : contrôle par touches multimédia via MPRIS D-Bus et surveillance automatique des dossiers musicaux.

## Structure du projet

```text
├── docs/              # Étude technique & architecture
├── design/mockups/    # Maquettes HTML/CSS/JS validées
├── assets/icons/      # Icônes SVG vectorielles
└── src/
    ├── models/        # Entités pures (Track, Album, Playlist, Settings)
    ├── theme/         # 3 thèmes glassy natifs & tokens
    ├── storage/       # Base SQLite (pistes, stats, favoris, playlists) & config JSON
    ├── audio/         # Décodeur universel, rééchantillonneur & sortie CPAL
    ├── library/       # Scanner récursif, cache pochettes & surveillance dossiers
    ├── integrations/  # MPRIS D-Bus Linux
    └── ui/
        ├── components/# Composants verre réutilisables
        ├── layout/    # Shell, barre latérale, dock lecteur
        └── views/     # Plus écoutés, Albums, Favoris, Playlists, En cours, Paramètres
```

## Compilation & Lancement

```bash
cargo run --release
```

### Prérequis Linux (Ubuntu/Debian)

```bash
sudo apt install pkg-config libasound2-dev libpipewire-0.3-dev libpulse-dev \
  libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libfreetype6-dev
```

*(Par défaut, Sonydy compile avec le backend natif **Wayland**. Pour activer aussi le backend X11 : `cargo run --release --features x11`.)*
