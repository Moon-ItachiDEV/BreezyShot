// Constat 41 : seulement les volets reglages.js (nom des fichiers) et README.md:39 (WebP).
// Les autres volets du constat (vignette.rs, lecture.rs, licence.rs) sont Rust : hors de ce test.
//  a. reglages.js : la VRAIE page reglages/reglages.html (CSP de l'app), vue réelle écrite par
//     le cœur (essais/pages/vue-reglages.json), cœur simulé fidèle à page_reglages.rs:241-242 :
//     un `modele_nom` vide est refusé « Nom vide » avec la vue inchangée (l'ancien nom reste
//     enregistré). On vide le champ puis on le quitte, de trois façons :
//       1. Tab aussitôt ;  2. pause > 400 ms (écriture automatique) puis Tab ;
//       3. Entrée puis Tab.
//     Attendu : une fois le champ quitté, il montre le nom réellement enregistré.
//  b. README : contrôle de LECTURE (absence structurelle) — README.md mentionne-t-il WebP alors
//     que `FormatImage` (reglages/modele.rs) et les choix de la vraie page n'offrent que PNG/JPG ?
//   node essais/verif/constat_41.cjs
// Sortie : 1 = CONFIRMÉ, 0 = RÉFUTÉ, 2 = NON PROUVÉ, 3 = essai non concluant (harnais).
const http = require('http'), fs = require('fs'), path = require('path');
const { chromium } = require(require.resolve('playwright', { paths: [path.join(__dirname, '..', '..', 'app')] }));

const DEPOT = path.join(__dirname, '..', '..');
const RACINE = path.join(DEPOT, 'app', 'interface');
const CSP = Object.entries(JSON.parse(fs.readFileSync(path.join(DEPOT, 'app', 'coeur', 'tauri.conf.json'), 'utf8')).app.security.csp)
  .map(([k, v]) => `${k} ${v}`).join('; ');
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' };
const serveur = http.createServer((q, r) => {
  const p = path.join(RACINE, decodeURIComponent(new URL(q.url, 'http://x').pathname));
  if (!p.startsWith(RACINE) || !fs.existsSync(p)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': types[path.extname(p)] || 'text/plain', 'content-security-policy': CSP });
  fs.createReadStream(p).pipe(r);
});
const REEL = JSON.parse(fs.readFileSync(path.join(DEPOT, 'essais', 'pages', 'vue-reglages.json'), 'utf8'));
const VUE = { ...REEL.vue, enregistrer: true };
const NOM = VUE.modele_nom;

(async () => {
  await new Promise(ok => serveur.listen(0, ok));
  const base = `http://127.0.0.1:${serveur.address().port}/reglages/reglages.html`;
  const nav = await chromium.launch();
  const erreurs = [];

  async function page() {
    const ctx = await nav.newContext({ viewport: { width: 1024, height: 768 } });
    const p = await ctx.newPage();
    p.on('pageerror', e => erreurs.push(String(e)));
    await p.addInitScript((vue) => {
      window.__appels = []; window.__vue = vue; window.__csp = [];
      document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective));
      window.__TAURI__ = {
        core: { invoke: (c, a) => {
          window.__appels.push([c, a]);
          if (c === 'reglages_apercu_nom') return Promise.resolve({ apercu: `aperçu:${a.modele}` });
          if (c === 'reglages_changer' && a.changement.cle === 'modele_nom') {
            const v = a.changement.valeur;
            // page_reglages.rs : nom vide (après trim) → Refus « Nom vide », vue inchangée.
            if (typeof v !== 'string' || v.trim() === '') return Promise.resolve({ vue: window.__vue, refus: { ligne: 'modele_nom', texte: 'Nom vide' } });
            window.__vue = { ...window.__vue, modele_nom: v };
          }
          return Promise.resolve({ vue: window.__vue, refus: null });
        } },
        event: { listen: () => Promise.resolve(() => {}) },
      };
    }, VUE);
    await p.goto(base);
    await p.waitForFunction(() => __appels.some(a => a[0] === 'reglages_lire'), null, { timeout: 5000 });
    await p.waitForTimeout(150);
    await p.click('#onglet-apres');
    await p.waitForTimeout(100);
    return p;
  }

  const CHAMP = '[data-controle="modele_nom"]';
  const scenarios = [
    ['1 vider puis Tab aussitôt', async (p) => { await p.keyboard.press('Tab'); }],
    ['2 vider, pause 600 ms, puis Tab', async (p) => { await p.waitForTimeout(600); await p.keyboard.press('Tab'); }],
    ['3 vider, Entrée, puis Tab', async (p) => { await p.keyboard.press('Enter'); await p.waitForTimeout(100); await p.keyboard.press('Tab'); }],
  ];
  const res = [];
  let harnais = false;
  for (const [nom, quitter] of scenarios) {
    const p = await page();
    const avant = await p.$eval(CHAMP, e => e.value).catch(() => null);
    if (avant !== NOM) { harnais = true; console.log(`a. ${nom} : champ introuvable ou valeur inattendue (${avant})`); await p.context().close(); continue; }
    await p.click(CHAMP);
    await p.keyboard.press('Control+A'); await p.keyboard.press('Delete');
    await quitter(p);
    await p.waitForTimeout(700); // toute écriture et toute réponse sont passées
    const r = await p.evaluate((s) => {
      const c = document.querySelector(s);
      const refus = c.closest('[data-reglage]').querySelector('[data-refus]');
      return { valeur: c.value, focus: document.activeElement === c, refus: refus.hidden ? '' : refus.textContent,
        ecrits: __appels.filter(a => a[0] === 'reglages_changer').map(a => a[1].changement.valeur), enregistre: __vue.modele_nom };
    }, CHAMP);
    const ok = !r.focus && r.valeur === r.enregistre;
    res.push({ nom, ok, ...r });
    console.log(`a. ${nom} : champ « ${r.valeur} » (focus ${r.focus}), nom enregistré « ${r.enregistre} », refus affiché « ${r.refus} », écritures ${JSON.stringify(r.ecrits)} → ${ok ? 'OK' : 'ECHEC'}`);
    await p.context().close();
  }

  // b. formats réellement proposés par la vraie page.
  const p = await page();
  const formatsPage = await p.$$eval('[data-controle="format_image"] [role="radio"]', bs => bs.map(b => b.dataset.valeur));
  const csp = await p.evaluate(() => __csp);
  await p.context().close();
  await nav.close(); serveur.close();

  const readme = fs.readFileSync(path.join(DEPOT, 'README.md'), 'utf8').split(/\r?\n/);
  const lignesWebp = readme.map((l, i) => [i + 1, l]).filter(([, l]) => /webp/i.test(l)).map(([n]) => n);
  const modele = fs.readFileSync(path.join(DEPOT, 'app', 'coeur', 'src', 'reglages', 'modele.rs'), 'utf8');
  const enumFormat = (modele.match(/pub enum FormatImage\s*\{([^}]*)\}/) || [, ''])[1].split(',').map(s => s.replace(/\/\/.*|#\[.*\]/g, '').trim()).filter(Boolean);
  const webpCode = [];
  (function parcourir(d) {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const f = path.join(d, e.name);
      if (e.isDirectory()) { if (e.name !== 'node_modules' && e.name !== 'target') parcourir(f); }
      else if (/\.(rs|js|html)$/.test(e.name) && /webp/i.test(fs.readFileSync(f, 'utf8'))) webpCode.push(path.relative(DEPOT, f));
    }
  })(path.join(DEPOT, 'app', 'coeur', 'src'));
  for (const f of fs.readdirSync(RACINE, { recursive: true })) if (/\.(js|html)$/.test(f) && /webp/i.test(fs.readFileSync(path.join(RACINE, f), 'utf8'))) webpCode.push('app/interface/' + f);
  console.log(`b. (lecture) README.md mentionne WebP aux lignes ${JSON.stringify(lignesWebp)} ; enum FormatImage = ${JSON.stringify(enumFormat)} ; choix de la page = ${JSON.stringify(formatsPage)} ; fichiers de code citant WebP : ${JSON.stringify(webpCode)}`);

  if (erreurs.length || csp.length) console.log('erreurs page :', JSON.stringify(erreurs), 'CSP :', JSON.stringify(csp));
  if (harnais || formatsPage.length === 0 || erreurs.length) {
    console.log('CONSTAT 41 : NON PROUVÉ — harnais non concluant (champ ou choix de format introuvables)');
    process.exit(3);
  }
  const voletA = res.some(r => !r.ok) ? 'CONFIRMÉ' : 'RÉFUTÉ';
  const voletB = lignesWebp.length && !formatsPage.includes('webp') && !enumFormat.some(v => /webp/i.test(v)) && webpCode.length === 0 ? 'CONFIRMÉ' : 'RÉFUTÉ';
  console.log(`volets : reglages.js ${voletA} (${res.filter(r => !r.ok).map(r => r.nom.split(' ')[0]).join(', ') || 'aucun scénario'} en échec) ; README ${voletB} (contrôle de lecture)`);
  if (voletA === 'CONFIRMÉ' || voletB === 'CONFIRMÉ') {
    console.log(`CONSTAT 41 : CONFIRMÉ — ${voletA === 'CONFIRMÉ' ? 'nom vidé : le champ quitté reste vide alors que l\'ancien nom reste enregistré (scénarios ' + res.filter(r => !r.ok).map(r => r.nom.split(' ')[0]).join(', ') + ')' : 'champ du nom correct'} ; ${voletB === 'CONFIRMÉ' ? 'README annonce WebP, seuls PNG et JPG existent' : 'README cohérent'} (volets Rust non testés ici)`);
    process.exit(1);
  }
  console.log('CONSTAT 41 : RÉFUTÉ — volets reglages.js et README non reproduits (volets Rust non testés ici)');
  process.exit(0);
})().catch((e) => { console.error('essai interrompu :', e); console.log('CONSTAT 41 : NON PROUVÉ — essai interrompu (harnais)'); process.exit(3); });
