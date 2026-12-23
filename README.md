<div align="center">

<img src="design/icones/breezyshot-128.png" alt="Logo BreezyShot" width="96" height="96" />

# BreezyShot

**Capture d'écran pour Windows 11, écrite entièrement en Rust.**

[![CI](https://github.com/Moon-ItachiDEV/BreezyShot/actions/workflows/app.yml/badge.svg)](https://github.com/Moon-ItachiDEV/BreezyShot/actions/workflows/app.yml)
[![Version](https://img.shields.io/github/v/release/Moon-ItachiDEV/BreezyShot?include_prereleases&label=version&color=FF7E6B)](https://github.com/Moon-ItachiDEV/BreezyShot/releases)
[![Windows 11](https://img.shields.io/badge/Windows%2011-natif-0067C0)](https://github.com/Moon-ItachiDEV/BreezyShot/releases)
[![Rust](https://img.shields.io/badge/Rust-100%20%25-DEA584?logo=rust&logoColor=white)](docs/ARCHITECTURE.md)
[![Licence](https://img.shields.io/badge/Licence-FSL--1.1--MIT-2ea44f)](LICENSE.md)

[Fonctions](#fonctions) · [Installer](#installer) · [Raccourcis](#raccourcis) · [Mesures](#mesures) · [Développement](#développement) · [Licence](#licence)

</div>

---

BreezyShot fige l'écran, vous laisse choisir, et met l'image dans le presse-papiers. Une vignette
propose la suite : enregistrer, annoter, épingler, ou glisser l'image vers une autre application.

L'app n'embarque pas de navigateur : ses fenêtres sont dessinées par elle-même avec Direct2D.
Elle n'utilise jamais le réseau, ne demande pas de compte, et son journal ne contient ni image, ni
texte lu, ni contenu du presse-papiers.

## Fonctions

**Capturer**
- Zone, fenêtre (coins arrondis gardés), plein écran, dernière zone.
- Pipette : la couleur d'un pixel, en `#RRGGBB`, `rgb()` ou `hsl()`.
- Retardateur de 3, 5 ou 10 secondes, pointeur dans l'image, icônes du bureau masquées.
- Barre de capture en haut de l'écran, menu près de l'horloge, `Impr. écran` et `Win + Maj + S`
  au choix.

**Annoter**
- Flèches droites ou courbées, formes, texte, numéros, stylo, surligneur, gomme au pixel.
- Pixeliser, flouter ou masquer un détail ; projecteur ; recadrage.
- Fond en dégradé ou en couleur unie, avec marge, coins arrondis et ombre.

**Garder sous la main**
- Vignette après chaque capture, avec glisser-déposer vers les autres applications.
- Captures épinglées au-dessus des fenêtres, à agrandir ou à rendre transparentes.
- PNG, JPG ou WebP, avec le dossier et le nom de votre choix.

**Avec la licence Pro**, dans la même app :

| | |
| --- | --- |
| Historique | Les 50 dernières captures, à copier, annoter, épingler ou glisser. |
| Copier le texte | Le texte d'une zone ou d'une image, et les QR codes. Lu sur l'ordinateur. |
| Capture défilante | Une page entière, qui défile seule ou à la molette, jusqu'à 16 000 px de haut. |
| Vidéo et GIF | MP4 (H.264) avec le son de l'ordinateur et le micro, ou GIF. |
| Fichiers `.breezy` | L'image et ses annotations, à rouvrir et à modifier plus tard. |

La licence est vérifiée hors ligne. Avant la 1.0, une licence d'essai est donnée dans
[`essais/licence-essai.txt`](essais/licence-essai.txt) : Réglages › Général › Licence.

## Installer

1. Prenez le fichier `.exe` de la dernière [version](https://github.com/Moon-ItachiDEV/BreezyShot/releases).
2. Ouvrez-le, puis **Installer**. Les versions d'essai ne sont pas signées : Windows peut demander
   une confirmation.

Rien d'autre à installer, et pas de droits d'administrateur. Pour retirer l'app : Paramètres ›
Applications › Applications installées.

## Raccourcis

Tous se changent dans Réglages › Raccourcis.

| Action | Raccourci | |
| --- | --- | --- |
| Zone | `Ctrl + Maj + 1` | |
| Plein écran | `Ctrl + Maj + 2` | |
| Fenêtre | `Ctrl + Maj + 3` | |
| Dernière zone | `Ctrl + Maj + 4` | |
| Pipette | `Ctrl + Maj + C` | |
| Capture défilante | `Ctrl + Maj + 5` | Pro |
| Vidéo | `Ctrl + Maj + 6` | Pro |
| GIF | `Ctrl + Maj + 7` | Pro |
| Copier le texte | `Ctrl + Maj + T` | Pro |
| Historique | `Ctrl + Maj + H` | Pro |

<details>
<summary><strong>Dans l'éditeur, la pipette et les épingles</strong></summary>

| Où | Geste | Effet |
| --- | --- | --- |
| Éditeur | `A` `R` `T` `N` `P` `H` `B` `G` | Flèche, forme, texte, numéro, stylo, surligneur, flou, gomme |
| Éditeur | `F` | Fond |
| Éditeur | `Ctrl + Z`, `Ctrl + Y` | Annuler, rétablir |
| Éditeur | `Maj + clic`, `Ctrl + A` | Choisir plusieurs annotations |
| Éditeur | `Entrée`, `Maj + Entrée` | Poser le texte, aller à la ligne |
| Éditeur | Molette, `Ctrl + 0`, `Ctrl + 1` | Zoomer, image entière, taille réelle |
| Éditeur | `Espace` tenu, bouton du milieu | Déplacer l'image |
| Éditeur | `Ctrl + C` | Copier sans fermer |
| Éditeur | `Ctrl + S`, `Ctrl + Maj + S` | Enregistrer, Enregistrer sous… |
| Pipette | Molette, `Tab` | Changer de format |
| Pipette | Flèches | Avancer d'un pixel |
| Épingle | Molette, `Alt + molette` | Taille, transparence |
| Épingle | `0` | Revenir à la taille d'origine |
| Épingle | Double-clic, `Échap` | Fermer |

</details>

<details>
<summary><strong>En ligne de commande</strong></summary>

L'app tourne en un seul exemplaire : un second lancement passe l'ordre au premier.

| Commande | Effet |
| --- | --- |
| `breezyshot.exe` | Ouvre l'app et la barre de capture. |
| `breezyshot.exe --discret` | Démarre sans rien ouvrir (au démarrage de Windows). |
| `breezyshot.exe --capturer <mode>` | `zone`, `plein_ecran`, `fenetre`, `derniere_zone`, `pipette`, `texte`, `defilante`, `video` ou `gif`. |
| `breezyshot.exe image.breezy` | Rouvre un fichier modifiable. |
| `breezyshot.exe --quitter` | Ferme l'app. |
| `breezyshot.exe --desinstaller` | Retire l'app. |

Les réglages sont dans `%APPDATA%\BreezyShot\reglages.json`, le journal dans
`%LOCALAPPDATA%\BreezyShot\Journal\breezyshot.log`.

</details>

## Mesures

La 0.9 est une réécriture complète. Face à la 0.8.5, dernière version avec Tauri et WebView2, sur
la même machine et avec la même épreuve :

| | 0.8.5 | 0.9.0 |
| --- | --- | --- |
| Taille de l'exe | 14,6 Mo | 3,4 Mo |
| Processus | 10 | 1 |
| Mémoire au repos | 175 Mo | 4 Mo |
| Processeur au repos | environ 1 % | 0 % |
| Du lancement à la première capture | 0,9 à 1,4 s | 0,5 s |
| Du raccourci à l'écran figé | 23 à 34 ms | 12 à 19 ms |

Médianes de huit épreuves. Elles se rejouent à chaque envoi dans [la CI](.github/workflows/app.yml),
sur une machine virtuelle sans carte graphique : seul l'écart compte. Pour la refaire chez vous :

```powershell
cargo build --release --example essai_windows
target\release\examples\essai_windows.exe --mesure "0.9.0" chemin\vers\breezyshot.exe
```

## Développement

Il faut Rust, dont la version est fixée par `rust-toolchain.toml`. L'exe se construit sous Windows :

```bash
cargo build --release        # target/release/breezyshot.exe
```

La logique, les vues et leur dessin ne dépendent pas de Windows. Sous Linux ou macOS, on peut donc
jouer les essais et voir chaque fenêtre :

```bash
cargo test --lib
cargo run --example apercus            # toutes les fenêtres, en images, dans apercus/
cargo run --example apercus editeur    # ou une seule
```

Les essais réels ouvrent l'app sur un vrai bureau Windows, la pilotent à la souris et au clavier, et
relisent ce qu'elle produit. Ils utilisent un dossier et un registre à part :

```powershell
cargo build --release --bin breezyshot --example essai_windows
target\release\examples\essai_windows.exe target\release\breezyshot.exe resultats
```

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) décrit l'organisation du code et ses règles.

## Licence

[FSL-1.1-MIT](LICENSE.md) : chaque version passe en licence MIT deux ans après sa sortie. D'ici là,
tout est permis sauf en faire un produit concurrent.
