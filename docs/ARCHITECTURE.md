# Architecture

Un seul crate, un seul exécutable, un seul processus. L'app est coupée en deux :

- **tout ce qui se décide et se dessine** ne dépend d'aucun système : modèle, vues, éditeur, moteur
  de dessin. C'est ce que jouent les essais, sous Linux comme sous Windows ;
- **`src/windows/`** parle à Windows et ne décide de rien.

```
Windows ──► windows/hote ──► Ev ──► app ──► Effet ──► windows/hote ──► Windows
                                     │
                                     └─► vues ──► Toile ──► windows/peintre (Direct2D)
                                                        └─► logiciel (aperçus et essais)
```

## Les dossiers

| Où | Quoi |
| --- | --- |
| `src/app/` | Le chef d'orchestre. Il reçoit un `Ev`, change son état, pousse des `Effet` et note les fenêtres à redessiner. Aucun appel au système. |
| `src/vues/` | Une vue par fenêtre : voile, barre, menu, vignettes, bandeau, éditeur, réglages, historique, épingle, film, installateur. |
| `src/editeur/` | Le document de l'éditeur (annotations, recadrage, fond, annulation), les masques et le rendu, le même à l'écran et dans l'image finale. |
| `src/modele/` | Réglages, licence, raccourcis, fichiers, formats d'image, `.breezy`. |
| `src/ui.rs`, `composants.rs` | Interface en mode immédiat et ses composants : boutons, listes, champs, curseurs. |
| `src/dessin.rs`, `chemin.rs`, `texte.rs`, `theme.rs`, `icones.rs`, `anim.rs` | La toile, les tracés, le texte mis en page, les thèmes, les pictogrammes, les ressorts. |
| `src/pixels.rs`, `defilement.rs`, `gif_ecrit.rs`, `nv12.rs`, `qr.rs` | Le travail sur les images. |
| `src/logiciel.rs` | Rendu logiciel de la toile, hors de Windows seulement. |
| `src/windows/` | Fenêtres, carte graphique, capture, presse-papiers, vidéo, son, lecture du texte, installation. |
| `examples/apercus.rs` | Dessine chaque fenêtre dans une image, sans Windows. |
| `examples/essai_windows.rs` | Pilote le vrai exe sur un vrai bureau, et mesure. |

## Le contrat entre l'app et le système

`src/app/types.rs` le contient en entier.

- `App::recoit(Ev)` : une touche, un raccourci, une image prête, la fin d'un travail.
- `App::effets` : ce que l'hôte doit faire, dans l'ordre. `Effet::Fil` confie un travail long à un
  autre fil, dont le résultat revient en `Ev`.
- `App::sales` : les fenêtres à redessiner. `App::peindre` rend une `Passe` : la toile, le curseur,
  les zones qui répondent à la souris, et quand revenir si quelque chose bouge encore.

Rien ne tourne quand rien ne bouge : sans événement ni animation, la boucle dort.

## Une capture de zone

1. Le raccourci arrive par `WM_HOTKEY`. `gel` copie l'écran **sur la carte graphique**
   (duplication de bureau) et le voile le montre aussitôt.
2. Les pixels descendent en mémoire juste après, sur un autre fil.
3. Au relâché, la zone est découpée. Copie, fichier et historique se préparent en parallèle, pendant
   que l'image s'envole vers sa vignette.

Si la carte ne sait pas répondre (écran tourné, HDR, session à distance), `gel` passe par GDI.

## Les fenêtres

Chaque fenêtre est une surface Direct2D posée dans DirectComposition, avec sa transparence. Une
fenêtre flottante laisse passer la souris : une seconde fenêtre invisible, taillée sur les zones
utiles, la reçoit. Toutes les fenêtres outils sont exclues des captures et des films, sauf les
épingles.

Les coordonnées de l'écran sont des pixels réels (`RectPx`) ; celles des vues sont logiques
(`Rect`), multipliées par l'échelle de l'écran au moment de peindre.

## Films et défilante

- **Vidéo** : la zone arrive de la duplication de bureau, à cadence fixe ; Media Foundation écrit le
  H.264. Le son de l'ordinateur et du micro sont rangés à l'heure de chaque paquet : un trou devient
  du silence, jamais un décalage.
- **GIF** : seul le rectangle qui a changé s'écrit, avec sa palette.
- **Défilante** : chaque vue est recalée sur la précédente au pixel près. L'en-tête, le pied et le
  menu fixes ne sont gardés qu'une fois.

Un film ou une page en cours a l'écran pour lui : les autres captures attendent. Le verrouillage de
la session, la veille ou 30 minutes de pause arrêtent le film, qui est gardé.

## L'éditeur

Un seul à la fois ; la capture suivante attend dans une file. Ses sorties (copier, enregistrer,
épingler, glisser) passent l'une après l'autre : fermer, quitter ou ouvrir la suivante se fait quand
la dernière a abouti, et demande d'abord si des annotations ne sont sorties nulle part.

## Règles

- `windows` ne s'importe que dans `src/windows/`, et rien d'autre n'a de `cfg` par système que
  `lib.rs`, `main.rs` et le choix du rendu des essais.
- Aucun accès au réseau. Le journal dit ce qui s'est passé, jamais ce que contiennent une image, un
  texte lu ou le presse-papiers.
- Ce qui vient du disque ou d'une autre app n'est pas cru : réglages, `.breezy`, licence et images
  sont relus avec des bornes.
- Une fonction Pro s'ouvre à un seul endroit, `Action::pro`.
- Les couleurs viennent de `theme.rs`, les mouvements de `anim.rs`. « Mouvement réduit » et les
  contrastes élevés de Windows sont suivis.
- Les réglages gardent le format des versions précédentes : une clé inconnue reste dans le fichier.

## Vérifier

| Quoi | Où | Commande |
| --- | --- | --- |
| Style | partout | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` |
| Essais de l'app entière | Linux, macOS, Windows | `cargo test --lib` |
| Aperçu de chaque fenêtre | Linux, macOS | `cargo run --example apercus [section]` |
| Essais réels | Windows | `essai_windows <breezyshot.exe> <dossier> [scénario…]` |
| Mesures | Windows | `essai_windows --mesure <nom> <breezyshot.exe>` |
| Mise à jour | Windows | `essai_windows … migration`, l'ancien exe dans `BREEZYSHOT_ANCIENNE` |
| Aux vraies places du compte | CI seulement | `essai_windows … vrai`, même variable |

`BREEZYSHOT_DOSSIER_ESSAI=<dossier>` déplace réglages, images, journal, registre et programmes dans
ce dossier : l'app installée n'est pas touchée. Ses fenêtres s'y laissent photographier, sauf avec
`BREEZYSHOT_ESSAI_EXCLUES=1`, qui les sort des captures comme chez l'utilisateur.

La CI (`.github/workflows/app.yml`) joue tout cela à chaque envoi. Quand `main` avance, l'exe qui
vient de passer les essais devient la pré-version `v<version>-essai`.
