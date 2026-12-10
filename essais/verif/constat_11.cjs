// Constat 11 : la gomme commencée dans un masque (Pixeliser, Flouter, Bloc noir) puis glissée
// sur un trait d'encre. outils.js prend le masque comme « objet entier » à l'appui
// (`g.entier`) et le supprime au relâchement (finirGomme), mais la vue ne le cache pas
// pendant le geste (les masques sont peints dans le fond, l'option `cacher` de peindreVue ne
// les touche pas). L'essai fait le vrai geste à la souris et lit la toile de la vue pendant
// le geste puis après le relâchement.
// Comportement attendu (contrat, docs/ARCHITECTURE.md : l'objet entier est « caché dès
// l'appui ») : ce que montre la vue pendant le geste est ce que donne le relâchement ; un
// masque montré intact pendant tout le geste ne doit pas disparaître au relâchement.
//   node essais/verif/constat_11.cjs
const H = require('./harnais_editeur.cjs');

// Pixels RGBA de la vue sur un carré de l'image (x, y, côté en px de l'image).
const lireVue = (p, x, y, c) =>
  p.evaluate(
    ([x, y, c]) => {
      const v = __ed.vue;
      const d = __ed.ctx.getImageData(
        Math.round(v.x + x * v.echelle),
        Math.round(v.y + y * v.echelle),
        Math.max(1, Math.round(c * v.echelle)),
        Math.max(1, Math.round(c * v.echelle)),
      ).data;
      return Array.from(d);
    },
    [x, y, c],
  );
const ecart = (a, b) => {
  let n = 0;
  for (let i = 0; i < a.length; i++) if (Math.abs(a[i] - b[i]) > 2) n++;
  return n;
};

H.lancer('11', async () => {
  const { page, fermer } = await H.demarrer();
  const res = [];
  try {
    for (const [variante, nom] of [
      ['pixeliser', 'Pixeliser'],
      ['flouter', 'Flouter'],
      ['bloc', 'Bloc noir'],
    ]) {
      const p = await page();
      // Un trait de stylo, puis un masque à côté.
      await H.outil(p, 'Stylo');
      await H.glisser(p, [200, 200], [360, 200]);
      await H.outil(p, 'Flou');
      await H.reglage(p, nom);
      await H.glisser(p, [40, 40], [160, 140]);
      const types0 = await p.evaluate(() => __ed.h.doc.objets.map((o) => o.type + (o.sorte ? ':' + o.sorte : '')));
      await H.outil(p, 'Gomme');
      const avant = await lireVue(p, 50, 50, 16);
      // Appui dans le masque, loin de l'encre, puis glissement jusque sur le trait.
      const [x1, y1] = await H.point(p, 100, 125);
      const [x2, y2] = await H.point(p, 280, 200);
      await p.mouse.move(x1, y1);
      await p.mouse.down();
      for (let i = 1; i <= 12; i++) await p.mouse.move(x1 + ((x2 - x1) * i) / 12, y1 + ((y2 - y1) * i) / 12);
      await H.uneImage(p);
      const pendant = await lireVue(p, 50, 50, 16);
      const etatPendant = await p.evaluate(() => ({
        entier: __ed.gommeEntier,
        masque: __ed.h.doc.objets.find((o) => o.type === 'masque')?.id ?? null,
        passages: __ed.gommes ? [...__ed.gommes.keys()] : [],
      }));
      await p.mouse.up();
      await H.uneImage(p);
      const apres = await lireVue(p, 50, 50, 16);
      const doc = await p.evaluate(() => ({
        types: __ed.h.doc.objets.map((o) => o.type + (o.sorte ? ':' + o.sorte : '')),
        gommes: __ed.h.doc.objets.map((o) => (o.gommes ? o.gommes.length : 0)),
      }));
      const r = {
        variante,
        types0,
        priseEntiere: etatPendant.entier != null && etatPendant.entier === etatPendant.masque,
        encreTouchee: etatPendant.passages.length > 0,
        masqueMontrePendant: ecart(pendant, avant) === 0,
        masqueApres: doc.types.some((t) => t.startsWith('masque')),
        vueChangeeAuRelachement: ecart(apres, avant) > 0,
        doc,
        erreurs: p.erreurs,
      };
      res.push(r);
      console.log(JSON.stringify(r));
    }
    const harnaisOk = res.every((r) => r.types0.length === 2 && r.types0[1].startsWith('masque') && r.priseEntiere && r.encreTouchee);
    if (!harnaisOk) {
      H.conclure('11', 'NON PROUVÉ', 'harnais : le geste n’a pas pris le masque ou n’a pas atteint l’encre');
      return;
    }
    const fautifs = res.filter((r) => r.masqueMontrePendant && !r.masqueApres);
    if (fautifs.length) {
      H.conclure(
        '11',
        'CONFIRMÉ',
        `masque ${fautifs.map((r) => r.variante).join(', ')} montré intact pendant le glissement puis supprimé au relâchement (avec le trait gommé), révélant la zone masquée`,
      );
    } else {
      H.conclure('11', 'RÉFUTÉ', 'le masque est caché pendant le geste ou conservé au relâchement');
    }
  } finally {
    await fermer();
  }
});
