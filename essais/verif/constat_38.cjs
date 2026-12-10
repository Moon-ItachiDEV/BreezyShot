// Constat 38 (volet JS seulement) : toiles de travail de la gomme (`travail.calque`,
// `travail.rendu`, dessin.js) agrandies au besoin par `prendre(nom, l, h)` à
// max(largeur) × max(hauteur), jamais réduites avant `relacherCalque` (fermeture).
// L'essai charge le vrai dessin.js sous la CSP ; `OffscreenCanvas` (que dessin.js utilise
// pour ses toiles de travail) est seulement observé (sous-classe qui note chaque toile créée).
// Une image de N × N, deux traits de stylo fins perpendiculaires (horizontal puis vertical),
// chacun gommé en un point, passés par `composer` (l'export) ; puis un document avec un seul
// petit trait gommé.
// Attendu : les toiles de travail restent de l'ordre de la boîte du plus grand trait gommé
// (ici ≈ N × 40 px), pas N × N ; et elles ne gardent pas N × N pour un petit trait ensuite.
//   node essais/verif/constat_38.cjs
const H = require('./harnais_editeur.cjs');

const N = 4000;

H.lancer('38', async () => {
  const { pageModules, fermer } = await H.demarrer();
  try {
    const p = await pageModules(() => {
      window.__toiles = [];
      const Origine = window.OffscreenCanvas;
      window.OffscreenCanvas = class extends Origine {
        constructor(l, h) {
          super(l, h);
          window.__toiles.push(this);
        }
      };
    });
    const r = await p.evaluate((N) => {
      const vivantes = () =>
        window.__toiles.filter((t) => t.width * t.height > 0).map((t) => [t.width, t.height]);
      const fond = document.createElement('canvas');
      fond.width = N;
      fond.height = N;
      const c = fond.getContext('2d', { willReadFrequently: true });
      c.fillStyle = '#cfd8e3';
      c.fillRect(0, 0, N, N);
      const trait = (points, gomme) => ({
        type: 'crayon', points, couleur: '#E5484D', epaisseur: 0, opacite: 1,
        gommes: [{ largeur: 12, points: [gomme] }],
      });
      const doc = D.nouveauDocument(N, N);
      const h = trait([[100, N / 2], [N - 100, N / 2]], [N / 4, N / 2]);
      const v = trait([[N / 2, 100], [N / 2, N - 100]], [N / 2, N / 4]);
      D.ajouter(doc, h);
      const boiteH = D.boite(h);
      M.composer(doc, fond);
      const apresH = vivantes();
      D.ajouter(doc, v);
      const boiteV = D.boite(v);
      M.composer(doc, fond);
      const apresHV = vivantes();
      // Un nouveau document : un seul petit trait gommé.
      const petit = D.nouveauDocument(N, N);
      D.ajouter(petit, trait([[50, 50], [150, 60]], [100, 55]));
      M.composer(petit, fond);
      const apresPetit = vivantes();
      return { boiteH, boiteV, apresH, apresHV, apresPetit };
    }, N);
    console.log(JSON.stringify(r), 'erreurs :', JSON.stringify(p.erreurs));
    const aire = (l) => l.reduce((s, [w, h]) => s + w * h, 0);
    const besoin = Math.max(r.boiteH.largeur * r.boiteH.hauteur, r.boiteV.largeur * r.boiteV.hauteur);
    if (!r.apresH.length) {
      H.conclure('38', 'NON PROUVÉ', 'harnais : aucune toile de travail créée (OffscreenCanvas non utilisé ?)');
      return;
    }
    const mo = (px) => `${Math.round((px * 4) / 1e6)} Mo`;
    const bornee = aire(r.apresHV) <= 4 * besoin;
    const reduite = aire(r.apresPetit) <= 4 * besoin;
    if (!bornee || !reduite) {
      H.conclure(
        '38',
        'CONFIRMÉ',
        `deux traits ${Math.round(r.boiteH.largeur)}×${Math.round(r.boiteH.hauteur)} et ${Math.round(r.boiteV.largeur)}×${Math.round(r.boiteV.hauteur)} : toiles de travail ${JSON.stringify(r.apresHV)} (${mo(aire(r.apresHV))}), toujours ${JSON.stringify(r.apresPetit)} après un petit trait`,
      );
    } else {
      H.conclure('38', 'RÉFUTÉ', `toiles de travail bornées (${JSON.stringify(r.apresHV)})`);
    }
  } finally {
    await fermer();
  }
});
