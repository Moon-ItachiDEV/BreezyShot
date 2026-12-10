// Constat 09 (volet JavaScript) : bandeau.js invoque `bandeau_pret` une seule fois ; si cet
// appel est refusé (côté cœur : `State<Bandeau>` pas encore géré, Tauri rejette la commande),
// la page ne réessaie pas, contrairement à vignette.js, souffle.js, barre.js et menu.js.
// Le test charge la VRAIE page vignette/bandeau.html (CSP de l'app) avec un cœur Tauri simulé
// dont le PREMIER `bandeau_pret` est rejeté, puis compte les appels pendant 3 s.
// Comportement attendu : la page redit `bandeau_pret` (au moins un deuxième appel).
// Sous-test 2 (informatif) : après ce refus, ce que la page fait si le cœur lui envoie quand
// même un message ou un disque de retardateur (la page sait-elle encore les montrer ?).
//   node essais/verif/constat_09.cjs
// Sortie : 1 = CONFIRMÉ, 0 = RÉFUTÉ, 2 = NON PROUVÉ, 3 = essai non concluant (harnais).
const http = require('http'), fs = require('fs'), path = require('path');
// Playwright : celui de app/node_modules (NODE_PATH inutile).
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
  const base = `http://127.0.0.1:${serveur.address().port}`;
  const nav = await chromium.launch();
  const erreurs = [];

  // Témoin : barre.js, avec le même premier refus, réessaie-t-il ? (prouve que le harnais
  // simule bien un refus « réessayable » et que la comparaison du rapport tient).
  async function ouvrir(chemin, commandePret) {
    const ctx = await nav.newContext({ viewport: { width: 560, height: 220 } });
    const p = await ctx.newPage();
    p.on('pageerror', e => erreurs.push(String(e)));
    await p.addInitScript((cmd) => {
      window.__appels = []; window.__refus = []; const ecouteurs = {};
      document.addEventListener('securitypolicyviolation', e => window.__refus.push(e.violatedDirective));
      let premier = true;
      window.__TAURI__ = {
        core: { invoke: (c, a) => {
          window.__appels.push([c, a, performance.now()]);
          if (c === cmd && premier) {
            premier = false;
            // Message réel de Tauri quand l'état demandé par la commande n'est pas encore géré.
            return Promise.reject(`state not managed for field \`bandeau\` on command \`${cmd}\`. You must call \`.manage()\` before using this command`);
          }
          return Promise.resolve();
        } },
        event: { listen: (n, f) => { ecouteurs[n] = f; return Promise.resolve(() => {}); } },
      };
      window.__emettre = (nom, payload) => { if (!ecouteurs[nom]) throw new Error(`pas d'écoute ${nom}`); ecouteurs[nom]({ payload }); };
      window.__ecoutes = () => Object.keys(ecouteurs);
    }, commandePret);
    await p.goto(base + chemin);
    return p;
  }

  // 1. bandeau.js
  const p = await ouvrir('/vignette/bandeau.html', 'bandeau_pret');
  await p.waitForTimeout(3000);
  const ecoutes = await p.evaluate(() => __ecoutes());
  const appelsPret = await p.evaluate(() => __appels.filter(a => a[0] === 'bandeau_pret').length);
  console.log('bandeau.js : écoutes posées =', JSON.stringify(ecoutes));
  console.log('bandeau.js : appels bandeau_pret en 3 s (le 1er refusé) =', appelsPret);

  // 2. Après le refus : la page montre-t-elle encore un message et un disque si le cœur les envoie ?
  await p.evaluate(() => __emettre('bandeau:afficher', { id: 1, genre: 'erreur', titre: 'Impossible d\'enregistrer', detail: 'x', actions: [] }));
  await p.waitForTimeout(400);
  const messageVu = await p.evaluate(() => !document.getElementById('bandeau').hidden);
  await p.evaluate(() => __emettre('bandeau:decompte', { id: 2, secondes: 3, restant_ms: 3000, diametre: 80, reduites: false }));
  await p.waitForTimeout(300);
  const disqueVu = await p.evaluate(() => { const d = document.getElementById('decompte'); return !!d && !d.hidden && getComputedStyle(d).display !== 'none'; });
  const refus = await p.evaluate(() => __refus);
  console.log(`après le refus : un message émis s'affiche ? ${messageVu} ; un disque émis s'affiche ? ${disqueVu}`);
  console.log('  (la page reste capable de montrer ; c\'est le cœur qui, `page_prete` restant faux, ne les envoie pas : volet Rust, fenetres/mod.rs poser_contenu)');
  await p.context().close();

  // Témoin : barre.js avec le même premier refus.
  const t = await ouvrir('/barre/barre.html', 'barre_pret');
  await t.waitForTimeout(1500);
  const temoin = await t.evaluate(() => __appels.filter(a => a[0] === 'barre_pret').length);
  console.log('témoin barre.js : appels barre_pret en 1,5 s (le 1er refusé) =', temoin);
  await t.context().close();

  await nav.close(); serveur.close();
  console.log('erreurs page :', JSON.stringify(erreurs), 'refus CSP :', JSON.stringify(refus));

  const harnaisOk = ecoutes.includes('bandeau:afficher') && ecoutes.includes('bandeau:decompte') && appelsPret >= 1 && temoin >= 2 && refus.length === 0;
  if (!harnaisOk) {
    console.log('CONSTAT 09 : NON PROUVÉ — harnais non concluant (page non chargée ou témoin barre.js sans réessai)');
    process.exit(3);
  }
  console.log('NB : que le premier bandeau_pret soit réellement refusé (page plus rapide que app.manage(bandeau)) dépend de WebView2/Windows et n\'est pas reproduit ici.');
  if (appelsPret === 1) {
    console.log(`CONSTAT 09 : CONFIRMÉ — un bandeau_pret refusé n'est jamais redit (1 appel en 3 s, contre ${temoin} pour barre.js) ; la page sait encore afficher (message ${messageVu}, disque ${disqueVu}) mais le cœur ne lui enverra rien`);
    process.exit(1);
  }
  console.log(`CONSTAT 09 : RÉFUTÉ — bandeau.js redit bandeau_pret après un refus (${appelsPret} appels)`);
  process.exit(0);
})().catch((e) => { console.error('essai interrompu :', e); console.log('CONSTAT 09 : NON PROUVÉ — essai interrompu (harnais)'); process.exit(3); });
