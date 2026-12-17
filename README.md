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
  - **Albums** — Le vinyle sort de sa pochette au survol. Un clic sur la pochette ouvre le détail de l’album.
  - **Lecteur adaptatif** — Dès 1 340 px, la piste en cours et la file restent à gauche de la bibliothèque. En dessous, les commandes flottent au-dessus de la liste. Le compteur disparaît sur petit écran et peut être masqué dans Paramètres → Apparence → Nombre de lectures.
  - **File d’attente** — Faites glisser une ligne vers la gauche ou cliquez sur la croix au survol pour retirer un morceau de la file. La piste active reste en place. La bibliothèque et les playlists sont conservées.
  - **Paroles locales** — Placez `Titre.lrc` ou `Titre.txt` en UTF-8 à côté de `Titre.mp3`, puis ouvrez le lecteur agrandi et sélectionnez **Paroles**. Les lignes horodatées au format `[01:23.45]` suivent la lecture. Cliquez sur une ligne pour rejoindre ce passage. Les fichiers sont limités à 128 Kio et 2 000 lignes affichées.
  - **Favoris** : accès immédiat à vos morceaux aimés.
  - **Playlists** : création, suppression, ajout/retrait de titres et mosaïques 2×2 de pochettes arrondies.
  - **Vue immersive (*En cours de lecture*)** : vue exclusive (aucune fuite de clic ni d'arrière-plan visible), grande pochette aux coins arrondis, fond 100 % opaque flouté par flou gaussien sur la pochette active et file d'attente.
  - **Paramètres** : personnalisation en direct (thèmes, accent, opacité des cartes, flou gaussien d'album, sortie audio, dossiers surveillés).
- **3 thèmes glassy natifs opaques** : *Glassy Blanc Crème*, *Noir Profond*, *Darcula Crémeux*.
- **Intégration bureau Linux** : logo officiel Sonydy associé au processus Wayland/GNOME (`io.github.LambertMondo.Sonydy`), raccourci `.desktop`, contrôle par touches multimédia via MPRIS D-Bus et surveillance automatique des dossiers musicaux.

## Installation rapide & lancement depuis le terminal

```bash
./install.sh
```

Le script compile Sonydy en mode `--release`, installe le binaire dans `~/.local/bin/sonydy`, ainsi que son logo SVG officiel et son lanceur `.desktop` dans `~/.local/share/`.

Vous pouvez ensuite lancer l'application directement depuis n'importe quel terminal :

```bash
sonydy
```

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
├── assets/            # Logo officiel sonydy.svg & icônes SVG vectorielles
├── install.sh         # Script d'installation rapide (`sonydy` + logo + .desktop)
└── src/
    ├── models/        # Entités pures (Track, Album, Playlist, Settings)
    ├── theme/         # 3 thèmes glassy natifs & tokens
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
sudo apt install pkg-config libasound2-dev libpipewire-0.3-dev libpulse-dev \
  libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libfreetype6-dev
```

*(Par défaut, Sonydy compile avec les backends natifs **Wayland** et **X11**.)*
