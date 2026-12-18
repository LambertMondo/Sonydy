# Sonydy

Lecteur de musique natif haute fluidité écrit en **Rust** avec **GPUI**, pensé autour d'une esthétique *glassy* apaisante, d'une simplicité profonde et d'une prise en charge universelle des formats audio.

## Fonctionnalités

- **Tous formats audio** : MP1/MP2/MP3, FLAC, WAV, AIFF, OGG Vorbis, OPUS, AAC/M4A/MP4, ALAC, MKV/WebM, CAF, PCM/ADPCM en pur Rust (`symphonia` + `symphonia-opus`), avec fallback transparent `ffmpeg` pour les formats rares (WMA, APE, MPC, WavPack, DSD).
- **Moteur audio temps réel** : rééchantillonnage haute précision (`rubato`), tampon lock-free (`ringbuf`) et sortie audio matérielle (`cpal` — PipeWire / PulseAudio / ALSA).
- **Fenêtre native CSD & disposition adaptative** :
  - Cadre arrondi avec ombre portée, barre de titre déplaçable (glisser pour déplacer, double-clic pour maximiser, clic droit pour le menu bureau) et redimensionnement fluide sur les 8 bords et coins.
  - **Mode bureau / tablette / mobile léger** : la mise en page s'adapte automatiquement à la largeur (`≥ 880 px` bureau complet, `600–880 px` rail fin, `< 600 px` vue mobile légère avec barre de navigation basse) et un bouton **Mini** en barre de titre bascule instantanément en lecteur compact.
- **Vues essentielles & épurées** :
  - **Plus écoutés** : mise en avant du titre #1 et classement persistant des morceaux les plus joués.
  - **Albums** — Le vinyle sort de sa pochette au survol. Un clic sur la pochette ouvre le détail de l’album. Cliquez sur le nom d’un album ou d’un artiste pour parcourir et écouter ses titres dans un panneau au bas de la fenêtre.
  - **Métadonnées** — Faites un clic droit sur un morceau de la liste ou utilisez le crayon pour modifier le titre, l’artiste, l’album, l’artiste de l’album, le genre, l’année, les numéros de piste et de disque ou la pochette (JPEG ou PNG). **Enregistrer** remplace le fichier audio original après vérification des modifications sur une copie temporaire. Les fichiers liés et ceux en lecture seule sont exclus.
  - **Lecteur adaptatif** — Dès 981 px, la piste en cours et la file restent à gauche de la bibliothèque. En dessous, les commandes flottent au-dessus de la liste. Le compteur disparaît sur petit écran et peut être masqué dans Paramètres → Apparence → Nombre de lectures.
  - **File d’attente** — Faites glisser une ligne vers la gauche ou cliquez sur la croix au survol pour retirer un morceau de la file. La piste active reste en place. La bibliothèque et les playlists sont conservées.
  - **Paroles locales** — Dans le lecteur agrandi, sélectionnez **Paroles**. Pour `Titre.mp3`, Sonydy cherche dans le même dossier `Titre.lrc`, `Titre_private.lrc` puis `Titre.txt` en UTF-8, avant de lire les paroles intégrées au morceau. Les lignes horodatées au format `[01:23.45]` suivent la lecture. Cliquez sur une ligne pour rejoindre ce passage. Le texte sans horodatage défile manuellement. Les paroles sont limitées à 128 Kio et 2 000 lignes affichées.
  - **Favoris** : accès immédiat à vos morceaux aimés.
  - **Playlists** : création, suppression, ajout/retrait de titres et mosaïques 2×2 de pochettes arrondies.
  - **Vue immersive (*En cours de lecture*)** : vue exclusive (aucune fuite de clic ni d'arrière-plan visible), grande pochette aux coins arrondis, fond 100 % opaque flouté par flou gaussien sur la pochette active et file d'attente.
  - **Paramètres** : personnalisation en direct (thèmes, accent, opacité des cartes, flou gaussien d'album, sortie audio, dossiers surveillés).
- **Osmose** — Dès 981 px, les trois pastilles en haut de la fenêtre permettent de choisir Graphite, Argent ou Minuit. Les six thèmes restent accessibles dans Paramètres → Apparence, y compris Blanc Crème, Noir Profond et Darcula Crémeux. Sélectionnez « Natif du thème » pour retrouver les accents de la maquette.
- **Halo et forme d’onde** — Pendant la lecture, la lumière autour de la pochette réagit aux basses. Dans la colonne de gauche et le lecteur agrandi, cliquez ou glissez sur la forme d’onde pour vous déplacer dans le morceau. Sonydy utilise le curseur classique si FFmpeg est indisponible, pendant l’analyse ou pour les pistes de plus de 20 minutes.
- **Intégration bureau Linux** : logo officiel Sonydy associé au processus Wayland/GNOME (`io.github.LambertMondo.Sonydy`), raccourci `.desktop`, contrôle par touches multimédia via MPRIS D-Bus et surveillance automatique des dossiers musicaux.

## Installation rapide & lancement depuis le terminal

```bash
./install.sh
```

Le script compile Sonydy en mode `--release`, installe le binaire dans `~/.local/bin/sonydy`, ainsi que son logo SVG officiel et son lanceur `.desktop` dans `~/.local/share/`.

### Ouvrir des fichiers audio sous Linux

Après l’installation, sélectionnez un ou plusieurs fichiers dans votre gestionnaire de fichiers et choisissez **Ouvrir avec → Sonydy**. Le premier titre démarre et les autres rejoignent la file de lecture. Sonydy réutilise la fenêtre existante, même en arrière-plan. Vous pouvez écouter des fichiers sans les importer dans votre bibliothèque.

L’installation standard respecte les associations que vous avez définies. Pour ouvrir les fichiers audio par double-clic dans Sonydy, utilisez `./install.sh --default-audio` à l’installation ou `sonydy --default-audio` après installation. Ce choix s’applique à votre compte et laisse les associations vidéo intactes.

Vous pouvez également lancer la lecture depuis un terminal.

```bash
sonydy "Mon titre.flac" "Autre titre.mp3"
```

Lors d’une mise à jour depuis une version qui ignorait les fichiers, quittez complètement Sonydy une fois avant de rouvrir un titre.

*(Options utiles : `./install.sh --debug` pour une installation rapide en debug, `./install.sh --uninstall` pour désinstaller en conservant vos réglages et statistiques.)*

## Raccourcis clavier

| Raccourci | Action |
|---|---|
| `Espace` | Lecture / Pause |
| `Ctrl+K` | Rechercher un titre, un artiste ou un album |
| `←` / `→` | Reculer / Avancer de 5 s |
| `Shift+←` / `Shift+→` | Piste précédente / suivante |
| `↑` / `↓` | Augmenter / Baisser le volume |
| `M` | Couper / Rétablir le son |
| `Échap` | Fermer la vue *En cours*, une modale ou la recherche |

## Structure du projet

```text
├── docs/              # Étude technique & architecture
├── design/mockups/    # Maquettes HTML/CSS/JS validées
├── assets/            # Logos (brand/) & icônes SVG vectorielles
├── install.sh         # Script d'installation rapide (`sonydy` + logo + .desktop)
└── src/
    ├── models/        # Entités pures (Track, Album, Playlist, Settings)
    ├── theme/         # 6 thèmes natifs & tokens
    ├── storage/       # Base SQLite (pistes, stats, favoris, playlists) & config JSON
    ├── audio/         # Décodeur universel, rééchantillonneur & sortie CPAL
    ├── library/       # Scanner récursif, cache pochettes + flou gaussien & surveillance dossiers
    ├── integrations/  # MPRIS D-Bus Linux & intégration .desktop / icône processus
    └── ui/
        ├── components/# Composants verre réutilisables (pochettes arrondies, modales étanches)
        ├── layout/    # Cadre CSD draggable/redimensionnable, shell responsive, sidebar, dock lecteur
        └── views/     # Plus écoutés, Albums, Favoris, Playlists, En cours, Paramètres
```

## Prérequis Linux (Ubuntu/Debian)

```bash
sudo apt install desktop-file-utils xdg-utils ffmpeg pkg-config libasound2-dev libpipewire-0.3-dev libpulse-dev \
  libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libfreetype6-dev
```

*(Par défaut, Sonydy compile avec les backends natifs **Wayland** et **X11**.)*
