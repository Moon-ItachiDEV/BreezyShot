// Constat 04 (volet JS seulement) : après retrait de la licence, le bouton « Texte » (Copier
// le texte, fonction Pro) d'un éditeur déjà ouvert doit disparaître (ou ne plus lancer l'OCR).
// Au retrait (`Evenement::LicenceChangee`, application/mod.rs), le cœur n'envoie à l'éditeur
// que `editeur:pro` avec `breezy_ouvert(app)` (false sans licence) ; c'est ce que l'essai
// émet. Le test affirme le comportement attendu : bouton caché et aucun export « texte ».
//   node essais/verif/constat_04.cjs
const H = require('./harnais_editeur.cjs');

H.lancer('04', async () => {
  const { page, fermer } = await H.demarrer();
  try {
    // Éditeur ouvert avec licence : « Texte » montré (ChargeEditeur.texte = Copier le texte
    // construit et ouvert, `pro` vrai).
    const p = await page({ charge: { texte: true, pro: true } });
    const texte = p.locator('#barre-haut').getByRole('button', { name: 'Copier le texte', exact: true });
    const avant = await texte.isVisible();
    if (!avant) {
      H.conclure('04', 'NON PROUVÉ', 'harnais : le bouton « Texte » n’est pas montré avec la licence');
      return;
    }
    // Retrait de la licence : l'unique événement que le cœur envoie à l'éditeur.
    await p.evaluate(() => window.__emettre('editeur:pro', false));
    await H.uneImage(p);
    const breezyPro = await p.$eval('[data-act="enregistrer_breezy"]', (b) => b.classList.contains('pro'));
    const visible = await texte.isVisible();
    let exporte = false;
    if (visible) {
      await texte.click();
      await p
        .waitForFunction(() => __appels.some((a) => a[0] === 'editeur_exporter' && a[1].but === 'texte'), null, {
          timeout: 2000,
        })
        .catch(() => {});
      exporte = await p.evaluate(() =>
        __appels.some((a) => a[0] === 'editeur_exporter' && a[1].but === 'texte'),
      );
    }
    console.log(
      JSON.stringify({ texteVisibleAvant: avant, editeurPro_recu: breezyPro, texteVisibleApres: visible, exportTexteApresRetrait: exporte }),
    );
    if (!breezyPro) {
      H.conclure('04', 'NON PROUVÉ', 'harnais : editeur:pro false non pris en compte par la page');
    } else if (visible || exporte) {
      H.conclure(
        '04',
        'CONFIRMÉ',
        `après editeur:pro=false (seul événement du retrait), « Texte » reste visible${exporte ? ' et son clic lance l’export « texte » (OCR)' : ''} ; editeur.js ne le traite que par poserBreezy`,
      );
    } else {
      H.conclure('04', 'RÉFUTÉ', '« Texte » est caché après le retrait de licence');
    }
  } finally {
    await fermer();
  }
});
