// Constat 22 : « Autre couleur » pendant la saisie d'un texte. Le rapport dit que le clic sur
// la roue chromatique déclenche `blur` sur #saisie et valide le texte avant le choix (car
// <input type="color" id="autre-couleur"> est hors de #socle), si bien que la couleur choisie
// ensuite n'est pas appliquée au texte.
// L'essai fait le vrai geste : outil Texte, clic dans l'image, frappe, clic à la souris sur la
// roue « Autre couleur » du socle (focus, blur, showPicker réels de Chromium), puis le choix
// de couleur simulé comme le fait essais/pages/editeur.cjs (value + input + change sur
// #autre-couleur), puis Entrée. Attendu : la saisie reste ouverte jusqu'au choix et le texte
// posé a la couleur choisie.
// Limite : le sélecteur natif de WebView2 (fenêtre de Windows) n'existe pas ici ; la perte de
// focus de la fenêtre qu'il provoquerait est jouée à part (blur de la fenêtre).
//   node essais/verif/constat_22.cjs
const H = require('./harnais_editeur.cjs');

const CHOISIE = '#8e4ec6';

async function scenario(page, { blurFenetre }) {
  const p = await page();
  // Le sélecteur de Chromium sans tête resterait ouvert et prendrait le clavier (Entrée ne
  // parviendrait plus à la page) : son ouverture est seulement notée. Dans l'application, le
  // sélecteur est fermé quand `change` arrive.
  await p.evaluate(() => {
    const i = document.querySelector('#autre-couleur');
    window.__picker = 0;
    i.showPicker = () => (window.__picker += 1);
  });
  await H.outil(p, 'Texte');
  await H.cliquer(p, 120, 150);
  const ouverte0 = await p.evaluate(() => __ed.outils.saisieOuverte());
  await p.keyboard.type('Secret');
  // La roue « Autre couleur » du pli de l'outil Texte (le texte en saisie le déplie).
  const roue = p.locator('#socle .rg-zone').getByRole('button', { name: 'Autre couleur', exact: true });
  await roue.click();
  await H.uneImage(p);
  const apresClic = await p.evaluate(() => ({
    ouverte: __ed.outils.saisieOuverte(),
    actif: document.activeElement?.id || document.activeElement?.getAttribute('aria-label'),
    textes: __ed.h.doc.objets.filter((o) => o.type === 'texte').length,
    picker: window.__picker,
  }));
  if (blurFenetre) {
    // Le sélecteur natif prend le focus de la fenêtre : la page reçoit les blur.
    await p.evaluate(() => {
      const a = document.activeElement;
      a?.dispatchEvent(new FocusEvent('blur', { relatedTarget: null }));
      window.dispatchEvent(new FocusEvent('blur'));
    });
  }
  await p.$eval(
    '#autre-couleur',
    (i, c) => {
      i.value = c;
      i.dispatchEvent(new Event('input', { bubbles: true }));
      i.dispatchEvent(new Event('change', { bubbles: true }));
    },
    CHOISIE,
  );
  await H.uneImage(p);
  const ouverteApresChoix = await p.evaluate(() => __ed.outils.saisieOuverte());
  await p.keyboard.press('Enter');
  await H.uneImage(p);
  const textes = await p.evaluate(() =>
    __ed.h.doc.objets.filter((o) => o.type === 'texte').map((o) => ({ texte: o.texte, couleur: o.couleur })),
  );
  return { blurFenetre, ouverte0, apresClic, ouverteApresChoix, textes, erreurs: p.erreurs };
}

H.lancer('22', async () => {
  const { page, fermer } = await H.demarrer();
  try {
    const a = await scenario(page, { blurFenetre: false });
    console.log('clic sur la roue :', JSON.stringify(a));
    const b = await scenario(page, { blurFenetre: true });
    console.log('clic sur la roue + perte de focus de la fenêtre :', JSON.stringify(b));
    if (!a.ouverte0 || !b.ouverte0) {
      H.conclure('22', 'NON PROUVÉ', 'harnais : la saisie de texte ne s’est pas ouverte');
      return;
    }
    const bon = (r) =>
      r.apresClic.ouverte && r.textes.length === 1 && r.textes[0].texte === 'Secret' &&
      r.textes[0].couleur === CHOISIE.toUpperCase();
    if (bon(a) && bon(b)) {
      H.conclure(
        '22',
        'RÉFUTÉ',
        'le clic sur la roue passe le focus à un bouton de #socle (blur ignoré), la saisie reste ouverte et le texte prend la couleur choisie (aussi après un blur de fenêtre)',
      );
    } else {
      H.conclure(
        '22',
        'CONFIRMÉ',
        `saisie validée avant le choix ou couleur non appliquée (${JSON.stringify({ a: bon(a), b: bon(b) })})`,
      );
    }
  } finally {
    await fermer();
  }
});
