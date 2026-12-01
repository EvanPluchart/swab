<p align="center">
  <img src="assets/icon/swab.svg" alt="" width="112">
</p>

<h1 align="center">Swab</h1>

<p align="center">
  Libérez de l'espace sur votre Mac, sans risque.<br>
  Il montre ce qui peut partir et ne supprime que ce que vous cochez. Écrit en Rust. Open source.
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Français</b> · <a href="README.es.md">Español</a> · <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="https://evanpluchart.github.io/swab/?lang=fr">Site et démo à essayer</a> ·
  <a href="https://github.com/EvanPluchart/swab/releases/latest">Télécharger</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/v3-panel-dark.png">
  <img src="docs/screenshots/v3-panel-light.png" alt="Le panneau de Swab : jauges de mémoire, de processeur et de GPU, espace libre et ce qui peut partir, catégories à cocher et apps les plus gourmandes" width="440">
</picture>

Swab vit dans la barre des menus, avec l'espace libre à côté de son icône. Un clic ouvre son panneau :
des jauges de mémoire, de processeur et de GPU, l'espace libre et ce qui peut partir, une phrase qui dit
d'où ça vient, et la liste à cocher. Rien n'est supprimé avant votre confirmation, et les fichiers des
apps ouvertes sont laissés tranquilles.

Il reste léger : panneau fermé, 0,03 % de processeur et 31 Mo de mémoire (37 Mo au plus) ; panneau ouvert, 0,95 % de processeur et 72 Mo. Moyennes sur 5 minutes, sur un MacBook Pro à puce Apple, build release.

## Sommaire

- [Installer](#installer)
- [Ce qu'il fait](#ce-quil-fait)
- [Ce qu'il nettoie](#ce-quil-nettoie)
- [Sécurité](#sécurité)
- [Compiler depuis les sources](#compiler-depuis-les-sources)
- [Licence](#licence)

## Installer

Téléchargez `Swab-<version>-macos-arm64.dmg` (la première version est la 2026.11.1) depuis la [dernière version](https://github.com/EvanPluchart/swab/releases/latest).
Il faut macOS 11 ou plus récent, sur un Mac à puce Apple.

1. Ouvrez le `.dmg` et glissez Swab dans Applications.
2. La première fois, macOS dit qu'il ne peut pas vérifier l'app, parce qu'elle n'est pas notarisée par
   Apple. Ouvrez Réglages Système ▸ Confidentialité et sécurité et cliquez sur **Ouvrir quand même**.
   Depuis un terminal : `xattr -dr com.apple.quarantine /Applications/Swab.app`.
3. Swab n'a pas d'icône dans le Dock : il est dans la barre des menus, à côté de l'espace libre, et son
   panneau s'ouvre tout de suite.
4. Pour voir le contenu de la Corbeille, macOS demande l'accès complet au disque. Swab le signale en une
   ligne, avec les étapes et un bouton qui le relance.

## Ce qu'il fait

1. Analyse le disque à l'ouverture du panneau (sauf si la dernière analyse date de moins de 5 minutes),
   en lecture seule : les catégories apparaissent au fur et à mesure.
2. Donne d'abord la réponse : l'espace libre, ce qui peut partir, les catégories qui pèsent le plus, et
   un seul bouton pour faire le ménage.
3. Affiche chaque catégorie avec un nom simple, le nombre d'éléments, leur dernière utilisation et leur
   taille ; (i) explique ce que c'est et ce qui se passe une fois supprimé. Une catégorie ouverte montre
   chaque app avec son nom et son icône, et **Show in Finder** montre où elle se trouve.
4. Laisse tranquilles les fichiers des apps ouvertes, en disant de quitter l'app d'abord.
5. Demande avant de supprimer quoi que ce soit : combien d'éléments, combien d'espace, ce qui est
   définitif. Entrée et Échap annulent ; seul un clic sur **Clean Up**, ou ⌘⌫, nettoie.
6. Montre le nettoyage en cours, avec **Stop**, puis l'espace libéré, l'espace libre avant et après
   mesuré par macOS, ce qui est parti à la Corbeille et ce qui est resté, en mots simples.
7. Affiche l'utilisation de la mémoire, du processeur et du GPU, et les cinq apps qui consomment le plus
   de mémoire ou de processeur, en lecture seule. Si le pilote graphique ne publie pas son utilisation, la jauge GPU le dit.

Clavier : ↑/↓ pour se déplacer, Espace pour cocher, →/Entrée pour ouvrir, ← pour fermer, ⌘R pour
relancer l'analyse, ⌘⌫ pour nettoyer, Échap pour fermer le panneau, ⌘Q pour quitter.

| Analyse | Une catégorie d'apps | Confirmation | Nettoyage | Résultat |
| --- | --- | --- | --- | --- |
| ![](docs/screenshots/v2-scanning-light.png) | ![](docs/screenshots/v2-expanded-light.png) | ![](docs/screenshots/v2-confirmation-light.png) | ![](docs/screenshots/v2-cleaning-light.png) | ![](docs/screenshots/v2-result-light.png) |

L'interface est en anglais.

## Ce qu'il nettoie

| Catégorie (nom dans l'app) | Où | Niveau | Ce qui se passe |
| --- | --- | --- | --- |
| Corbeille (Trash) | `~/.Trash` | À vérifier | supprimé pour de bon |
| Fichiers temporaires des apps (App temporary files) | `~/Library/Caches/*` | Sûr | supprimé pour de bon |
| Journaux et rapports de plantage (Activity and crash reports) | `~/Library/Logs/*` | Sûr | supprimé pour de bon |
| Fichiers de compilation Xcode (Xcode build files) | DerivedData, DeviceSupport iOS/watchOS/tvOS/visionOS, caches de CoreSimulator | Sûr | supprimé pour de bon |
| Builds Xcode archivés (Saved Xcode builds) | `~/Library/Developer/Xcode/Archives/*` | À vérifier | mis à la Corbeille |
| Téléchargements de développement (Developer downloads) | npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo | Sûr | vidé, le dossier reste |
| Vieux installeurs (Old installers) | `.dmg`, `.pkg`, `.zip` de `~/Downloads` non touchés depuis 30 jours | À vérifier | mis à la Corbeille |

Ce qui est « sûr » se recrée tout seul et part coché ; ce qui est « à vérifier » vous appartient et part
décoché.

Swab ne supprime jamais rien en dehors de ces dossiers, jamais les dossiers eux-mêmes, ne suit jamais un
lien symbolique et ne touche jamais un élément que vous n'avez pas coché. Il ne désinstalle pas d'apps,
ne les quitte pas et ne nettoie jamais de lui-même.

## Sécurité

- **Seulement ce que vous cochez, après confirmation.** Le moteur refuse tout chemin hors des dossiers
  d'une règle et tout lien symbolique ; chacune de ces vérifications a son test.
- **Les apps ouvertes sont épargnées.** Leurs caches sont décochés, ne peuvent pas être cochés, et sont
  ignorés même s'ils l'étaient par un autre moyen.
- **Vos fichiers vont à la Corbeille.** Ce qui se recrée est supprimé pour de bon ; les installeurs et
  les archives Xcode partent à la Corbeille, d'où vous pouvez les récupérer.
- **Les tailles sont ce que la suppression libère.** Un fichier qui a aussi un lien physique, ou un
  clone (comme pnpm installe ses paquets), en dehors de l'élément ne compte pas. L'écran de résultat
  compare le chiffre de Swab à l'espace libre mesuré par macOS.
- **Rien sur votre Mac n'en sort.** Pas de compte, pas de télémétrie. La seule requête réseau est la
  recherche de mise à jour : à l'ouverture du panneau, au plus toutes les six heures, Swab demande à GitHub
  sa dernière version, en ne donnant que la sienne.

## Compiler depuis les sources

Il faut la chaîne Rust indiquée dans `rust-toolchain.toml` (rustup l'installe) et les outils en ligne de
commande de Xcode.

```sh
cargo run --release -p swab        # le lancer
cargo test                         # tests du moteur et de la fenêtre, sur des dossiers temporaires uniquement
scripts/bundle-macos.sh            # dist/Swab.app (profil release-lto), lancé une fois pour vérifier qu'il s'ouvre
scripts/timing.sh                  # première image et durée d'analyse du binaire release
scripts/capture.sh out.png         # analyser ce Mac (lecture seule) et capturer la fenêtre
```

Les décisions sont dans [docs/DECISIONS.md](docs/DECISIONS.md), les mesures dans
[docs/BENCH.md](docs/BENCH.md) (en anglais). Le site est dans [`site/`](site/), en HTML, CSS et
JavaScript simples.

## Licence

MIT OR Apache-2.0, au choix : [LICENSE-MIT](LICENSE-MIT) et [LICENSE-APACHE](LICENSE-APACHE). Les icônes
des catégories viennent de [Lucide](https://lucide.dev) (ISC).
