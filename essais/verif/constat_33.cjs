// Constat 33 : installateur.
//  a. (installateur.js) Copie finie en moins de 560 ms (260 ms vers la progression + 300 ms
//     vers la barre) : la dernière `installateur:progression` (octets = total) arrive pendant
//     le départ, puis `lancerBarre()` remet `reel = 0`. Le cœur n'envoie « pret » qu'après la
//     vérification, le raccourci, l'inscription et le lancement de l'app (jusqu'à
//     DELAI_LANCEMENT) : on laisse 2 s sans « pret ». Attendu : la barre avance (la copie est
//     faite à 100 %). Témoin : même scénario avec la progression envoyée après le départ.
//  b. (installateur.rs) « Plus récente installée » + WebView2 > DELAI_MONTRER : la fenêtre
//     est montrée avant que la page ait reçu son état. Dépend du démarrage réel de WebView2 et
//     de la décision Rust (bouton « Installer » ignoré dans l'état Pret) → NON PROUVÉ ici ; on
//     relève seulement l'écran affiché par la page tant qu'aucun état n'est reçu.
//   node essais/verif/constat_33.cjs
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
const TOTAL = 15519744;

(async () => {
  await new Promise(ok => serveur.listen(0, ok));
  const base = `http://127.0.0.1:${serveur.address().port}/installateur/installateur.html`;
  const nav = await chromium.launch();
  const erreurs = [];
  async function page() {
    const ctx = await nav.newContext({ viewport: { width: 800, height: 560 } });
    const p = await ctx.newPage();
    p.on('pageerror', e => erreurs.push(String(e)));
    await p.addInitScript(() => {
      window.__appels = []; const ecouteurs = {};
      window.__TAURI__ = {
        core: { invoke: (c, a) => { window.__appels.push([c, a]); return Promise.resolve(); } },
        event: { listen: (n, f) => { ecouteurs[n] = f; return Promise.resolve(() => {}); } },
      };
      window.__emettre = (n, payload) => { if (ecouteurs[n]) ecouteurs[n]({ payload }); };
    });
    await p.goto(base);
    await p.waitForFunction(() => window.__appels.some(a => a[0] === 'installateur_pret'), null, { timeout: 5000 });
    return p;
  }
  const emettre = (p, n, c) => p.evaluate(([n, c]) => window.__emettre(n, c), [n, c]);
  const barre = (p) => p.evaluate(() => ({ s: document.getElementById('win').dataset.s, now: Number(document.getElementById('pbar').getAttribute('aria-valuenow')), pct: document.getElementById('pct').textContent }));

  /** Installe ; la copie complète est annoncée à `apresMs` du clic ; mesure 2 s après le départ. */
  async function scenario(apresMs) {
    const p = await page();
    await emettre(p, 'installateur:etat', { etat: 'accueil', cause: '', total: TOTAL, direct: false });
    await p.click('#install');
    const t0 = Date.now();
    if (apresMs > 0) await p.waitForTimeout(apresMs);
    // Copie SSD : quelques progressions puis la dernière (tout est copié).
    for (const k of [0.3, 0.7, 1]) await emettre(p, 'installateur:progression', { octets: Math.round(TOTAL * k), total: TOTAL });
    const pendant = await barre(p);
    await p.waitForFunction(() => document.getElementById('win').dataset.s === 'installing', null, { timeout: 3000 });
    await p.waitForTimeout(Math.max(0, 2560 - (Date.now() - t0)));
    const apres = await barre(p);
    await p.context().close();
    return { pendant, apres };
  }

  const rapide = await scenario(100);   // copie finie 100 ms après le clic (< 560 ms)
  const temoin = await scenario(800);   // copie finie après le départ de la barre
  console.log('a. copie finie à 100 ms :', JSON.stringify(rapide));
  console.log('   témoin, copie finie à 800 ms :', JSON.stringify(temoin));

  // b. Écran montré par la page tant qu'aucun état du cœur n'est arrivé.
  const p = await page();
  const avantEtat = await p.evaluate(() => {
    const s = [...document.querySelectorAll('[data-step]')].map(x => !x.hidden);
    return { ecranVisible: s.indexOf(true), installerVisible: getComputedStyle(document.getElementById('install')).display !== 'none', etat: document.getElementById('win').dataset.s };
  });
  await p.click('#install');
  await p.waitForTimeout(50);
  const actions = await p.evaluate(() => __appels.filter(a => a[0] === 'installateur_action').map(a => a[1].action));
  await emettre(p, 'installateur:etat', { etat: 'pret', cause: '', total: TOTAL, direct: true });
  await p.waitForTimeout(400);
  const final = await p.evaluate(() => ({ etat: document.getElementById('win').dataset.s, ecran: [...document.querySelectorAll('[data-step]')].findIndex(x => !x.hidden) }));
  console.log(`b. sans état reçu, la page montre l'écran ${avantEtat.ecranVisible} (0 = accueil), « Installer » visible : ${avantEtat.installerVisible} ; clic → actions ${JSON.stringify(actions)} ; puis « pret » direct → ${JSON.stringify(final)}`);
  console.log('   Le cas réel (fenêtre montrée à DELAI_MONTRER avant la page, action ignorée par agir() en Pret) dépend de WebView2 et du Rust : NON PROUVÉ.');
  await p.context().close();

  await nav.close(); serveur.close();
  if (erreurs.length) console.log('erreurs page :', JSON.stringify(erreurs));
  if (temoin.apres.now <= 0 || erreurs.length) {
    console.log('CONSTAT 33 : NON PROUVÉ — harnais non concluant (le témoin n\'avance pas)');
    process.exit(3);
  }
  if (rapide.apres.now === 0) {
    console.log(`CONSTAT 33 : CONFIRMÉ — volet a : copie finie en 100 ms, la barre reste à ${rapide.apres.pct} 2 s plus tard (témoin : ${temoin.apres.pct}) ; volet b (DELAI_MONTRER, Rust/WebView2) non prouvé`);
    process.exit(1);
  }
  console.log(`CONSTAT 33 : RÉFUTÉ — volet a : la barre avance (${rapide.apres.pct}) ; volet b non prouvé`);
  process.exit(0);
})().catch((e) => { console.error('essai interrompu :', e); console.log('CONSTAT 33 : NON PROUVÉ — essai interrompu (harnais)'); process.exit(3); });
