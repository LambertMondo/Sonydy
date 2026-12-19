<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/sonydy-lilas.svg">
  <img src="assets/brand/sonydy-bleu-nuit.svg" alt="Sonydy" width="112">
</picture>

<h1>Sonydy</h1>

<p>Un lecteur de musique natif pour Linux.<br>Écrit en Rust, léger en mémoire, soigné dans le détail et à votre image.</p>

<a href="https://github.com/LambertMondo/Sonydy/releases"><img src="https://img.shields.io/github/v/release/LambertMondo/Sonydy?display_name=tag&color=801557" alt="Dernière version"></a>
<a href="https://github.com/LambertMondo/Sonydy/actions/workflows/ci.yml"><img src="https://github.com/LambertMondo/Sonydy/actions/workflows/ci.yml/badge.svg" alt="État de la compilation"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/licence-AGPL--3.0-801557" alt="Licence : AGPL-3.0"></a>
<img src="https://img.shields.io/badge/plateforme-Linux-171e40" alt="Plateforme : Linux">
<img src="https://img.shields.io/badge/Rust-GPUI-ce92b8?logo=rust&logoColor=white" alt="Écrit en Rust avec GPUI">
<a href="README.md"><img src="https://img.shields.io/badge/read_in-English-555" alt="Read in English"></a>

</div>

<p align="center"><img src="assets/readme/teaser.webp" alt="Sonydy en dix secondes : la bibliothèque, le halo des basses, les paroles synchronisées, les six thèmes et toutes les tailles de fenêtre"></p>

<p align="center"><a href="#sonydy-en-une-minute">▶ Voir la vidéo complète (1 min)</a></p>

## Pourquoi Sonydy

La plupart des lecteurs de musique sous Linux ont été conçus il y a plus de dix ans. Sonydy repart de zéro : un lecteur natif écrit en Rust et dessiné par la carte graphique avec GPUI, la bibliothèque d'interface de l'éditeur Zed.

- **Natif et léger.** Un seul binaire, sans navigateur embarqué. Environ 65 Mo de RAM pendant la lecture.
- **Soigné.** Les pochettes passent en premier, les commandes restent discrètes, et chaque vue garde son équilibre, du grand écran au mini-lecteur.
- **À votre image.** Six thèmes, six couleurs d'accent et une disposition qui suit votre fenêtre, en français ou en anglais.

Mémoire utilisée fenêtre ouverte, sans lecture en cours :

| Lecteur | Mémoire |
| --- | ---: |
| Sonydy | 45 Mo |
| Gapless | 170 Mo |

## Installation

```sh
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh
```

Cette commande télécharge la dernière version, vérifie sa somme de contrôle SHA-256, installe `sonydy` dans `~/.local/bin` et ajoute Sonydy au menu des applications. Ni droits administrateur ni Rust ne sont nécessaires. La même commande met Sonydy à jour.

```sh
# Faire aussi de Sonydy le lecteur audio par défaut
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh -s -- --default-audio
# Désinstaller (la bibliothèque et les réglages sont conservés)
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh -s -- --uninstall
```

Pour installer à la main, téléchargez l'archive correspondant à votre machine sur la page [Releases](https://github.com/LambertMondo/Sonydy/releases), placez `sonydy` dans `~/.local/bin`, puis lancez `sonydy --install-desktop`.

Sonydy fonctionne sur Debian 12, Ubuntu 24.04, Fedora 37 et les distributions plus récentes, en x86_64 et en ARM64. Il lui faut PipeWire et un pilote graphique Vulkan. Il lit seul le MP3, le FLAC, l'ALAC, l'AAC, l'Ogg Vorbis, l'Opus, le WAV et l'AIFF. Si FFmpeg est installé, il lit aussi le WMA, l'APE, le Musepack, le WavPack et le DSD, et il affiche la forme d'onde.

<details>
<summary><strong>Compiler depuis les sources</strong></summary>

Installez Rust avec [rustup](https://rustup.rs), puis les bibliothèques système. Sous Debian ou Ubuntu :

```sh
sudo apt install build-essential pkg-config clang libclang-dev libasound2-dev libpipewire-0.3-dev \
  libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libfontconfig-dev libfreetype-dev
```

Puis compilez et installez :

```sh
git clone https://github.com/LambertMondo/Sonydy.git
cd Sonydy
./install.sh --source
```

Sonydy compile GPUI et blade-graphics à partir des copies corrigées du dossier `patches/`. Cargo les utilise automatiquement.

</details>

## Visite guidée

Les images montrent l'interface en anglais. Sonydy s'affiche aussi en français.

### Toute votre bibliothèque d'un coup d'œil

<p align="center"><img src="assets/readme/library.webp" alt="La bibliothèque de Sonydy : le titre en cours à gauche, la liste des titres à droite"></p>

Indiquez vos dossiers de musique : Sonydy construit votre bibliothèque et la tient à jour quand des fichiers arrivent ou disparaissent. Pochettes, nombre d'écoutes et favoris se lisent côte à côte, et `Ctrl+K` trouve un titre, un artiste ou un album pendant que vous tapez. Vous pouvez aussi ouvrir des fichiers audio depuis votre gestionnaire de fichiers : Sonydy les lit tout de suite, dans sa fenêtre déjà ouverte s'il tourne, sans les ajouter à votre bibliothèque.

### En cours de lecture

<p align="center"><img src="assets/readme/now-playing.webp" alt="Le lecteur ouvert : la pochette s'illumine au rythme des basses au-dessus de la forme d'onde et des commandes" width="480"></p>

Ouvrez le lecteur et la pochette occupe la fenêtre. Ses couleurs se diffusent dans le fond, et la lumière qui l'entoure bat au rythme des basses. Cliquez ou glissez sur la forme d'onde pour vous déplacer dans le morceau.

### Des paroles qui suivent la chanson

<p align="center"><img src="assets/readme/lyrics.webp" alt="Des paroles synchronisées qui défilent à côté de la pochette"></p>

Sonydy lit le fichier `.lrc` placé à côté d'un morceau, ou les paroles intégrées au fichier. Les lignes synchronisées défilent avec la musique et s'allument quand elles sont chantées. Cliquez sur une ligne pour rejoindre ce passage.

### Albums, favoris et playlists

<p align="center"><img src="assets/readme/albums.webp" alt="Un mur de pochettes d'albums"></p>

Parcourez vos albums comme un mur de pochettes. Survolez-en une et son vinyle sort de la pochette ; cliquez pour ouvrir l'album. Vos favoris, vos titres les plus écoutés et vos playlists sont à un clic.

### Modifier les tags

<p align="center"><img src="assets/readme/edit.webp" alt="La fiche de modification d'un titre : titre, artiste, album, genre, année et pochette" width="460"></p>

Faites un clic droit sur un morceau pour corriger son titre, son artiste, son album, son genre, son année, ses numéros de piste ou sa pochette. Sonydy vérifie vos modifications sur une copie temporaire avant de les écrire dans le fichier.

### À votre image

<p align="center"><img src="assets/readme/themes.webp" alt="Sonydy passe de Graphite à Argent, puis à Minuit et revient, pendant la lecture"></p>

Passez de Graphite à Argent ou à Minuit depuis la barre de titre, sans couper la musique. Les réglages proposent les six thèmes, six couleurs d'accent, l'opacité des cartes et le flou derrière la pochette.

### Toutes les tailles

<p align="center"><img src="assets/readme/sizes.webp" alt="Sonydy dans une fenêtre large, une fenêtre étroite et le mini-lecteur"></p>

Sonydy se réorganise quand vous redimensionnez sa fenêtre : la piste en cours et la file à côté de la bibliothèque quand elle est large, une barre latérale ou un rail fin quand elle est moyenne, des onglets en bas quand elle est étroite. Le bouton Mini le transforme en lecteur compact.

## Sonydy en une minute

https://github.com/user-attachments/assets/eb0cbc2c-a1d5-4478-80e6-cdb0ddde582a

## Raccourcis clavier

| Raccourci | Action |
| --- | --- |
| `Espace` | Lecture ou pause |
| `Ctrl+K` | Rechercher un titre, un artiste ou un album |
| `←` / `→` | Reculer ou avancer de 5 secondes |
| `Maj+←` / `Maj+→` | Morceau précédent ou suivant |
| `↑` / `↓` | Monter ou baisser le volume |
| `M` | Couper ou rétablir le son |
| `Échap` | Fermer le lecteur, une fenêtre de dialogue ou la recherche |

Les touches multimédia et les commandes de lecture de votre bureau fonctionnent aussi, grâce à MPRIS.

## Feuille de route

- **Ensuite :** des paquets pour l'AUR et Flathub, puis `npx sonydy` et `cargo install sonydy`.
- **Plus tard :** Sonydy sur macOS et Windows.
- **À l'étude :** une application Android construite sur le même moteur audio.

Suivez l'avancement dans les [jalons](https://github.com/LambertMondo/Sonydy/milestones).

## Licence

Sonydy est un logiciel libre sous licence [GNU AGPL-3.0](LICENSE). Une licence commerciale est disponible pour les usages hors des conditions de l'AGPL : contactez [@LambertMondo](https://github.com/LambertMondo). En raison de cette double licence, il sera demandé aux contributeurs de signer un accord de licence de contribution.
