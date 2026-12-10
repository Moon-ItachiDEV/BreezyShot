// Constat 36 (volets epingle.js) : la VRAIE page epingle/epingle.html (CSP de l'app) avec un
// cœur Tauri simulé qui tient l'échelle comme le cœur (echelle × facteur) et répond à
// `epingle_redimensionner` après 250 ms (un aller-retour IPC + set_size réel).
//  a. Épingle 20 × 20 qui bondit ×4 au premier zoom arrière : la page envoie-t-elle un mauvais
//     facteur, ou affiche-t-elle autre chose que la réponse du cœur ? Si la page envoie
//     1/1,1 et affiche la réponse telle quelle, le saut vient du cœur (application/epingle.rs,
//     plancher de `redimensionner`) → NON PROUVÉ ici (volet Rust).
//  b. Touche « 0 » pendant un zoom en vol : attendu, l'épingle revient à 100 % (échelle 1)
//     une fois tout répondu. Deux départs : échelle 1 et échelle 2.
//   node essais/verif/constat_36.cjs
// Sortie : 1 = CONFIRMÉ, 0 = RÉFUTÉ, 2 = NON PROUVÉ, 3 = essai non concluant (harnais).
const http = require('http'), fs = require('fs'), path = require('path');
const { chromium } = require(require.resolve('playwright', { paths: [path.join(__dirname, '..', '..', 'app')] }));

const RACINE = path.join(__dirname, '..', '..', 'app', 'interface');
const CSP = Object.entries(JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'app', 'coeur', 'tauri.conf.json'), 'utf8')).app.security.csp)
  .map(([k, v]) => `${k} ${v}`).join('; ');
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' };
const serveur = http.createServer((q, r) => {
  const p = path.join(RACINE, decodeURIComponent(new URL(q.url, 'http://x').pathname));
  if (!p.startsWith(RACINE) || !fs.existsSync(p)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': types[path.extname(p)] || 'text/plain', 'content-security-policy': CSP });
  fs.createReadStream(p).pipe(r);
});

(async () => {
  await new Promise(ok => serveur.listen(0, ok));
  const base = `http://127.0.0.1:${serveur.address().port}/epingle/epingle.html`;
  const nav = await chromium.launch();
  const erreurs = [];

  async function page({ l, h, echelle, delai, reponse }) {
    const ctx = await nav.newContext({ viewport: { width: 360, height: 260 } });
    const p = await ctx.newPage();
    p.on('pageerror', e => erreurs.push(String(e)));
    await p.addInitScript(({ l, h, echelle, delai, reponse }) => {
      window.__appels = []; window.__coeur = { echelle };
      const rgba = new Uint8Array(l * h * 4).fill(200);
      window.__TAURI__ = {
        core: { invoke: (c, a) => {
          window.__appels.push([c, a]);
          if (c === 'epingle_pret') return Promise.resolve({ id: 3, image_largeur: l, image_hauteur: h, largeur: Math.round(l * echelle), hauteur: Math.round(h * echelle), echelle, opacite: 1 });
          if (c === 'epingle_image') return Promise.resolve(rgba.buffer);
          if (c === 'epingle_redimensionner') {
            // Réponse imposée (volet a) ou échelle du cœur × facteur (volet b).
            const e = reponse ? reponse : Math.max(0.2, Math.min(4, window.__coeur.echelle * a.facteur));
            window.__coeur.echelle = e;
            const r = { largeur: Math.round(l * e), hauteur: Math.round(h * e), echelle: e };
            return new Promise(ok => setTimeout(() => ok(r), delai));
          }
          return Promise.resolve();
        } },
        event: { listen: () => Promise.resolve(() => {}) },
        window: { getCurrentWindow: () => ({ startDragging: () => Promise.resolve() }) },
      };
    }, { l, h, echelle, delai, reponse });
    await p.goto(base);
    await p.waitForFunction(() => __appels.some(a => a[0] === 'epingle_image'), null, { timeout: 5000 });
    await p.waitForTimeout(50);
    return p;
  }
  const etatPage = (p) => p.evaluate(() => epingleApercu.etat());

  // ---- a. 20 × 20, premier zoom arrière ----
  let voletA;
  {
    // Le cœur répond ici ce qu'il répondrait d'après le rapport (échelle 4, 80 × 80) : la
    // page ne fait que l'afficher. On relève ce que la page DEMANDE.
    const p = await page({ l: 20, h: 20, echelle: 1, delai: 10, reponse: 4 });
    await p.mouse.move(150, 100);
    await p.mouse.wheel(0, 100); // zoom arrière
    await p.waitForTimeout(200);
    const demandes = await p.evaluate(() => __appels.filter(a => a[0] === 'epingle_redimensionner').map(a => a[1].facteur));
    const e = await etatPage(p);
    const pilule = await p.$eval('#pilule', x => x.textContent);
    console.log(`a. facteurs demandés ${JSON.stringify(demandes)} ; la page affiche la réponse du cœur : échelle ${e.echelle}, ${e.largeur}×${e.hauteur}, pilule « ${pilule} »`);
    const facteurJuste = demandes.length === 1 && Math.abs(demandes[0] - 1 / 1.1) < 1e-9;
    voletA = facteurJuste ? 'NON PROUVÉ' : 'CONFIRMÉ';
    console.log(facteurJuste
      ? '   la page demande bien ×1/1,1 : un saut ×4 ne peut venir que du cœur (application/epingle.rs) → volet a NON PROUVÉ ici (Rust)'
      : '   la page demande un facteur faux → volet a CONFIRMÉ côté JS');
    await p.context().close();
  }

  // ---- b. touche 0 pendant un zoom en vol ----
  const resultats = [];
  for (const depart of [1, 2]) {
    const p = await page({ l: 200, h: 120, echelle: depart, delai: 250 });
    await p.mouse.move(150, 100);
    await p.mouse.wheel(0, -100); // zoom avant : epingle_redimensionner { 1,1 } en vol 250 ms
    await p.waitForTimeout(40);
    await p.keyboard.press('0');   // « 100 % » demandé pendant le vol
    await p.waitForTimeout(1200);  // tout est répondu
    const e = await etatPage(p);
    const coeur = await p.evaluate(() => __coeur.echelle);
    const demandes = await p.evaluate(() => __appels.filter(a => a[0] === 'epingle_redimensionner').map(a => +a[1].facteur.toFixed(4)));
    const pilule = await p.$eval('#pilule', x => x.textContent);
    resultats.push({ depart, finale: +e.echelle.toFixed(4), coeur: +coeur.toFixed(4), demandes, pilule });
    await p.context().close();
  }
  // Témoin : « 0 » sans zoom en vol depuis 2 → revient à 1.
  let temoin;
  {
    const p = await page({ l: 200, h: 120, echelle: 2, delai: 250 });
    await p.keyboard.press('0'); await p.waitForTimeout(600);
    temoin = +(await etatPage(p)).echelle.toFixed(4);
    await p.context().close();
  }
  for (const r of resultats) {
    const ok = Math.abs(r.finale - 1) < 1e-3;
    console.log(`b. départ ${r.depart * 100} %, zoom avant puis « 0 » en vol : échelle finale ${r.finale} (cœur ${r.coeur}), facteurs ${JSON.stringify(r.demandes)}, pilule « ${r.pilule} » → ${ok ? 'OK' : 'ECHEC (attendu 1)'}`);
  }
  console.log(`   témoin : « 0 » sans zoom en vol depuis 200 % → ${temoin}`);

  await nav.close(); serveur.close();
  if (erreurs.length) console.log('erreurs page :', JSON.stringify(erreurs));
  if (Math.abs(temoin - 1) > 1e-3 || erreurs.length) {
    console.log('CONSTAT 36 : NON PROUVÉ — harnais non concluant (le témoin ne revient pas à 100 %)');
    process.exit(3);
  }
  const voletB = resultats.some(r => Math.abs(r.finale - 1) > 1e-3) ? 'CONFIRMÉ' : 'RÉFUTÉ';
  console.log(`volets JS : a ${voletA}, b ${voletB} (volets multi-DPI et set_position : Rust, hors de ce test)`);
  if (voletB === 'CONFIRMÉ' || voletA === 'CONFIRMÉ') {
    console.log(`CONSTAT 36 : CONFIRMÉ — « 0 » pendant un zoom en vol laisse l'épingle à ${resultats.map(r => Math.round(r.finale * 100) + ' %').join(' / ')} au lieu de 100 % ; volet 20×20 : ${voletA === 'CONFIRMÉ' ? 'JS en cause' : 'pas côté JS (Rust, non prouvé ici)'}`);
    process.exit(1);
  }
  console.log('CONSTAT 36 : RÉFUTÉ — volet b : « 0 » ramène à 100 % même pendant un zoom en vol ; volet a non prouvé (Rust)');
  process.exit(0);
})().catch((e) => { console.error('essai interrompu :', e); console.log('CONSTAT 36 : NON PROUVÉ — essai interrompu (harnais)'); process.exit(3); });
