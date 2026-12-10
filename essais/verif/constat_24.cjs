// Constat 24 : Suppr ou Ctrl+D pressé pendant le glissement d'un objet (barre.js ne filtre
// pas ces touches par `gesteEnCours()`), puis Échap ou relâcher. Vrai geste à la souris et
// au clavier dans la page (outils.js, barre.js, document.js réels).
// Comportement attendu :
//  A. Suppr pendant le glissement puis relâcher : chaque pas d'annulation change le document
//     (aucun pas vide).
//  B. Suppr pendant le glissement puis Échap : l'objet n'est pas « ressuscité » à sa place de
//     mi-parcours (il est soit supprimé, soit revenu à son départ).
//  C. Ctrl+D pendant le glissement puis Échap : le geste abandonné ramène l'objet tiré à son
//     départ (« un déplacement … revient au départ », outils.js).
//   node essais/verif/constat_24.cjs
const H = require('./harnais_editeur.cjs');

const etat = (p) =>
  p.evaluate(() => ({
    objets: __ed.h.doc.objets.map((o) => ({ id: o.id, x1: Math.round(o.x1), y1: Math.round(o.y1) })),
    passe: __ed.h.passe.length,
  }));

// Un rectangle (outil Forme) de (100, 100) à (200, 160) ; l'outil reste Forme (il prend les
// objets). Appui sur son bord gauche, glissement de 60 px vers la droite, bouton tenu.
async function preparer(page) {
  const p = await page();
  await H.outil(p, 'Forme');
  await H.glisser(p, [100, 100], [200, 160]);
  await H.cliquer(p, 300, 250); // rien de choisi
  const depart = await etat(p);
  const [x, y] = await H.point(p, 100, 130);
  await p.mouse.move(x, y);
  await p.mouse.down();
  for (let i = 1; i <= 6; i++) await p.mouse.move(x + 10 * i, y);
  await H.uneImage(p);
  const mi = await etat(p);
  return { p, depart, mi, x, y };
}

// Annule pas à pas : rend le nombre de pas qui n'ont rien changé au document.
async function pasVides(p) {
  return p.evaluate(() => {
    let vides = 0;
    let total = 0;
    while (__ed.modele.peutAnnuler(__ed.h)) {
      const avant = JSON.stringify(__ed.h.doc.objets);
      __ed.annuler();
      total += 1;
      if (JSON.stringify(__ed.h.doc.objets) === avant) vides += 1;
    }
    return { vides, total };
  });
}

H.lancer('24', async () => {
  const { page, fermer } = await H.demarrer();
  try {
    // A : Suppr, encore un peu de glissement, relâcher.
    const A = await preparer(page);
    await A.p.keyboard.press('Delete');
    await A.p.mouse.move(A.x + 70, A.y);
    await A.p.mouse.move(A.x + 80, A.y);
    await A.p.mouse.up();
    await H.uneImage(A.p);
    const aFin = await etat(A.p);
    const aPas = await pasVides(A.p);
    const rA = { depart: A.depart, mi: A.mi, fin: aFin, annulation: aPas };
    console.log('A Suppr + relâcher :', JSON.stringify(rA));

    // B : Suppr puis Échap (bouton toujours tenu), puis relâcher.
    const B = await preparer(page);
    await B.p.keyboard.press('Delete');
    const bSuppr = await etat(B.p);
    await B.p.keyboard.press('Escape');
    await B.p.mouse.up();
    await H.uneImage(B.p);
    const bFin = await etat(B.p);
    const rB = { depart: B.depart, mi: B.mi, apresSuppr: bSuppr, fin: bFin };
    console.log('B Suppr + Échap     :', JSON.stringify(rB));

    // C : Ctrl+D puis Échap, puis relâcher.
    const C = await preparer(page);
    await C.p.keyboard.press('Control+d');
    const cDup = await etat(C.p);
    await C.p.keyboard.press('Escape');
    await C.p.mouse.up();
    await H.uneImage(C.p);
    const cFin = await etat(C.p);
    const rC = { depart: C.depart, mi: C.mi, apresDupliquer: cDup, fin: cFin };
    console.log('C Ctrl+D + Échap    :', JSON.stringify(rC));

    // Harnais : le rectangle a bien été tiré (mi-parcours ≠ départ) et la touche a agi.
    const x0 = A.depart.objets[0]?.x1;
    const tire = [A, B, C].every((s) => s.depart.objets.length === 1 && s.mi.objets[0].x1 > s.depart.objets[0].x1 + 20);
    const toucheVue = bSuppr.objets.length === 0 && cDup.objets.length === 2;
    if (!tire || !toucheVue) {
      H.conclure('24', 'NON PROUVÉ', 'harnais : glissement ou touche sans effet');
      return;
    }
    const mauvais = [];
    if (aPas.vides > 0) mauvais.push(`A : ${aPas.vides} pas d’annulation vide sur ${aPas.total}`);
    const bObj = bFin.objets[0];
    if (bObj && bObj.x1 !== x0) mauvais.push(`B : objet ressuscité à mi-parcours (x1=${bObj.x1}, départ ${x0})`);
    const cOrig = cFin.objets.find((o) => o.id === C.depart.objets[0].id);
    if (!cOrig || cOrig.x1 !== C.depart.objets[0].x1)
      mauvais.push(`C : original laissé à mi-parcours (x1=${cOrig?.x1}) et doublon ${cFin.objets.length === 1 ? 'supprimé' : 'gardé'}`);
    if (mauvais.length) H.conclure('24', 'CONFIRMÉ', mauvais.join(' ; '));
    else H.conclure('24', 'RÉFUTÉ', 'historique cohérent après Suppr/Ctrl+D pendant un glissement');
  } finally {
    await fermer();
  }
});
