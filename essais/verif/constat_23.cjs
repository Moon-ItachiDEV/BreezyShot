// Constat 23, deux volets (editeur.js).
// (a) Course `ed.exports.set` / `editeur:resultat` : `ed.exporter` n'inscrit le numéro dans
//     `ed.exports` qu'après la réponse de `editeur_exporter` ; si `editeur:resultat` (ici
//     « deja_fait », que geste_editeur.rs poste « au tour suivant ») est traité par la page
//     avant cette réponse, `resultat()` ne trouve pas l'export. Le cœur simulé rend cet ordre
//     d'arrivée (l'événement et la réponse passent par deux canaux distincts de Tauri : leur
//     ordre dans la page n'est pas garanti, mais il n'est pas prouvé ici sur WebView2).
//     Attendu : `ed.exportee` = version exportée, `ed.exports` vide.
// (b) `createImageBitmap` rejeté dans `charger()` : attendu, comme pour une image illisible,
//     `editeur_fermer { force: true }` (le cœur ferme et montre son bandeau). Le rejet du
//     navigateur est simulé (window.createImageBitmap remplacé) ; le reste est le vrai code.
//   node essais/verif/constat_23.cjs
const H = require('./harnais_editeur.cjs');

H.lancer('23', async () => {
  const { page, fermer } = await H.demarrer();
  try {
    // ---- (a) ----
    // Témoin : ordre habituel (réponse puis événement).
    const t = await page();
    const temoin = await t.evaluate(async () => {
      __ed.modifier((d) => __ed.modele.ajouter(d, { type: 'numero', x: 50, y: 50, rayon: 16, couleur: '#E5484D', opacite: 1 }));
      const v = __ed.h.version;
      const n = await __ed.exporter('enregistrer');
      window.__emettre('editeur:resultat', { id: 7, numero: n, but: 'enregistrer', etat: 'deja_fait', message: null });
      return { version: v, exportee: __ed.exportee, restants: __ed.exports.size };
    });
    const p = await page({ resultatAvantNumero: true });
    const a = await p.evaluate(async () => {
      __ed.modifier((d) => __ed.modele.ajouter(d, { type: 'numero', x: 50, y: 50, rayon: 16, couleur: '#E5484D', opacite: 1 }));
      const v = __ed.h.version;
      const n = await __ed.exporter('enregistrer');
      await new Promise((r) => setTimeout(r, 50));
      return {
        version: v,
        numero: n,
        exportee: __ed.exportee,
        restants: [...__ed.exports.keys()],
        exportEnCours: __ed.exportEnCours(),
      };
    });
    console.log('(a) témoin (réponse puis événement) :', JSON.stringify(temoin));
    console.log('(a) événement avant la réponse      :', JSON.stringify(a));
    const temoinOk = temoin.exportee === temoin.version && temoin.restants === 0;
    const aOk = a.exportee === a.version && a.restants.length === 0;

    // ---- (b) ----
    const q = await page({ bitmapEchec: true, sansAttente: true });
    await q
      .waitForFunction(() => __appels.some((x) => x[0] === 'editeur_fermer'), null, { timeout: 2000 })
      .catch(() => {});
    const b = await q.evaluate(() => ({
      appels: __appels.map((x) => x[0]),
      fermerForce: __appels.some((x) => x[0] === 'editeur_fermer' && x[1].force === true),
      base: !!__ed.base,
      fond: !!__ed.fond,
      rejets: window.__rejets,
    }));
    console.log('(b) createImageBitmap rejeté :', JSON.stringify(b), 'erreurs page :', JSON.stringify(q.erreurs));
    const imageDemandee = b.appels.includes('editeur_image');
    const bOk = b.fermerForce;

    if (!temoinOk || !imageDemandee) {
      H.conclure('23', 'NON PROUVÉ', 'harnais : témoin d’export ou chargement de l’image en échec');
      return;
    }
    const volets = [];
    if (!aOk) volets.push(`(a) résultat avant la réponse : exportee=${a.exportee} au lieu de ${a.version}, numéro ${a.restants.join(',')} resté dans ed.exports`);
    if (!bOk) volets.push(`(b) createImageBitmap rejeté : rejet non géré (${b.rejets.length}), aucun editeur_fermer, éditeur laissé vide`);
    if (volets.length) H.conclure('23', 'CONFIRMÉ', volets.join(' ; '));
    else H.conclure('23', 'RÉFUTÉ', 'résultat précoce et échec de createImageBitmap bien traités');
  } finally {
    await fermer();
  }
});
