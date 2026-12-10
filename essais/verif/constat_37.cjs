// Constat 37, deux volets (dessin.js / document.js).
// (a) Flèche réduite sous fort zoom : `redimensionner` borne la corde à `12 / s` px de
//     l'image (s = px CSS par px de l'image), soit 1,5 px à 800 %, alors que
//     `dessinerFleche` ne dessine rien sous 3 px. Vrai geste dans la page : flèche tracée,
//     zoom 800 %, poignée de bout tirée contre l'autre bout. Attendu : une flèche gardée dans
//     le document est dessinée (au moins un pixel peint par `dessinerObjet`, la fonction
//     qu'appelle la vue).
// (b) Flèche courbée double : la tige part de (x1, y1), donc passe sous/sur la pointe de
//     départ, alors que la tige d'une flèche droite double s'arrête dans la pointe. Une flèche
//     courbe double symétrique (x1, x2 de part et d'autre de x = 200, poignée sur l'axe) doit
//     être dessinée symétrique ; on compte les pixels qui diffèrent de son miroir, avec pour
//     témoin la flèche droite double (symétrique par construction).
//   node essais/verif/constat_37.cjs
const H = require('./harnais_editeur.cjs');

H.lancer('37', async () => {
  const { page, pageModules, fermer } = await H.demarrer();
  try {
    // ---- (a) ----
    const p = await page();
    await H.glisser(p, [190, 150], [220, 150]); // Flèche : l'outil par défaut
    const tracee = await p.evaluate(() => __ed.h.doc.objets.map((o) => o.type));
    // Zoom 800 % centré sur la flèche.
    await p.evaluate(() => {
      const v = __ed.vue;
      __ed.zoomer(8, (v.x + 205 * v.echelle) / v.dpr, (v.y + 150 * v.echelle) / v.dpr);
    });
    await H.uneImage(p);
    const zoom = await p.evaluate(() => __ed.vue.echelle / __ed.vue.dpr);
    const [hx, hy] = await H.point(p, 220, 150);
    const [cx, cy] = await H.point(p, 190.4, 150);
    await p.mouse.move(hx, hy);
    await p.mouse.down();
    for (let i = 1; i <= 8; i++) await p.mouse.move(hx + ((cx - hx) * i) / 8, hy);
    await p.mouse.up();
    await H.uneImage(p);
    const a = await p.evaluate(() => {
      const o = __ed.h.doc.objets.find((x) => x.type === 'fleche');
      if (!o) return { fleche: false };
      const corde = Math.hypot(o.x2 - o.x1, o.y2 - o.y1);
      // Ce que la vue dessinerait pour cet objet, à l'échelle de la vue (800 %).
      const t = document.createElement('canvas');
      t.width = 600;
      t.height = 600;
      const c = t.getContext('2d');
      const e = __ed.vue.echelle;
      c.setTransform(e, 0, 0, e, 300 - o.x1 * e, 300 - o.y1 * e);
      __ed.dessin.dessinerObjet(c, __ed.h.doc, o);
      const d = c.getImageData(0, 0, 600, 600).data;
      let peints = 0;
      for (let i = 3; i < d.length; i += 4) if (d[i] > 0) peints++;
      return { fleche: true, corde, peints };
    });
    console.log('(a)', JSON.stringify({ tracee, zoom, ...a, erreurs: p.erreurs }));

    // ---- (b) ----
    const q = await pageModules();
    const b = await q.evaluate(() => {
      const asym = (o) => {
        const t = document.createElement('canvas');
        t.width = 400;
        t.height = 300;
        const c = t.getContext('2d');
        const doc = D.nouveauDocument(400, 300);
        D.ajouter(doc, o);
        M.dessinerObjet(c, doc, o);
        const d = c.getImageData(0, 0, 400, 300).data;
        let peints = 0;
        let differents = 0;
        let pointes = 0; // dont près des pointes (x < 130 ou x > 270)
        for (let y = 0; y < 300; y++) {
          for (let x = 0; x < 400; x++) {
            const i = (y * 400 + x) * 4;
            const j = (y * 400 + (399 - x)) * 4;
            if (d[i + 3] > 0) peints++;
            let ecart = 0;
            for (let k = 0; k < 4; k++) ecart = Math.max(ecart, Math.abs(d[i + k] - d[j + k]));
            if (ecart > 24) {
              differents++;
              if (x < 130 || x > 270) pointes++;
            }
          }
        }
        return { peints, differents, pointes };
      };
      const base = { type: 'fleche', x1: 80, y1: 200, x2: 320, y2: 200, double: true, couleur: '#0090FF', epaisseur: 2 };
      return {
        droite: asym({ ...base, opacite: 0.6 }),
        courbe: asym({ ...base, cx: 200, cy: 60, opacite: 0.6 }),
        courbeOpaque: asym({ ...base, cx: 200, cy: 60, opacite: 1 }),
        courbeSimple: asym({ ...base, double: false, cx: 200, cy: 60, opacite: 0.6 }),
      };
    });
    console.log('(b)', JSON.stringify(b), 'erreurs :', JSON.stringify(q.erreurs));

    if (!a.fleche || tracee.length !== 1 || Math.abs(zoom - 8) > 1e-6 || b.droite.peints === 0) {
      H.conclure('37', 'NON PROUVÉ', 'harnais : flèche non tracée, zoom non appliqué ou dessin vide');
      return;
    }
    const volets = [];
    if (a.corde < 3 && a.peints === 0)
      volets.push(`(a) à 800 %, corde ramenée à ${a.corde.toFixed(2)} px : la flèche reste dans le document mais rien n’est dessiné`);
    // Seuil : le témoin droit + 1 % des pixels peints de la flèche courbe.
    const seuil = b.droite.differents + Math.ceil(b.courbe.peints * 0.01);
    if (b.courbe.differents > seuil)
      volets.push(`(b) flèche courbe double asymétrique : ${b.courbe.differents} px différents de son miroir, dont ${b.courbe.pointes} autour des pointes (témoin droit : ${b.droite.differents})`);
    if (volets.length) H.conclure('37', 'CONFIRMÉ', volets.join(' ; '));
    else H.conclure('37', 'RÉFUTÉ', 'flèche dessinée sous fort zoom et flèche courbe double symétrique');
  } finally {
    await fermer();
  }
});
