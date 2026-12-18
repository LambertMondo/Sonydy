# Adaptations de GPUI pour Sonydy

Sources de la crate gpui 0.2.2, sous licence Apache-2.0. Le manifeste local omet les exemples et les tests amont. Les modifications locales sont repérées par le commentaire « Sonydy » dans les six fichiers concernés.

- Les clients Wayland et X11 gardent la boucle active sans fenêtre. Sonydy appelle explicitement `cx.quit()` quand la session se termine. Recréer `Application` après chaque masquage laissait les anciens threads et des ressources graphiques dans le processus.
- Le dispatcher Linux démarre au plus quatre workers. Le moteur audio et le scan utilisent leurs propres threads.
- L’atlas Blade commence avec des pages de 512 × 512 pixels. Une tuile plus grande demande une page adaptée, sans redimensionner son contenu.
- Dans `scene.rs` et `window.rs`, les rectangles de l’égaliseur changent de hauteur au moment de présenter la scène. La mise en page, le masque et l’ordre des calques restent en cache.

Après une mise à jour de GPUI, compiler avec `cargo build --release` puis exécuter `python3 scripts/test-background.py` depuis la racine du dépôt dans une session graphique Linux avec sortie audio. Le test lance un lecteur isolé et lit un WAV silencieux.
