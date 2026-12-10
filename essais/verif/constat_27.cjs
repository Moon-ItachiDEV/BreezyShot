// Constat 27 (volets JavaScript) : pipette de selection/selection.js.
// La VRAIE page selection/selection.html est chargée dans Chromium (CSP de l'app), cœur Tauri
// simulé. Un sous-test par volet ; chaque sous-test affirme le comportement CORRECT.
//  a. Loupe : souris près du bas d'un écran 1080p accolé (en haut) à un 1440p ; la fenêtre de
//     sélection couvre 4480 × 1440. Attendu : la loupe reste sur l'écran sous la souris
//     (aucune partie sous y = 1080, zone qui n'existe sur aucun écran).
//  b. Flèches puis clic : la loupe est déplacée de 3 pixels à la flèche droite, puis clic
//     gauche sans bouger la souris. Attendu : `selection_pipette` porte le pixel montré par la
//     loupe (pipettePoint), pas celui sous la souris.
//  c. `.finally()` périmé : un échantillon A de la pipette précédente est encore en vol quand
//     la pipette est relancée ; l'échantillon B de la nouvelle est en vol, la souris bouge
//     (demande mise en attente), puis A, puis B répondent. Attendu : la dernière position de
//     la souris finit par être échantillonnée.
//  d. Fin asynchrone de `pipette-copie` / `SuppressionFaite` qui écrase un disque de
//     retardateur : décision prise dans le cœur (application/mod.rs) → NON PROUVÉ ici ; on
//     montre seulement le côté page (un `bandeau:afficher` efface le disque, par contrat).
//   node essais/verif/constat_27.cjs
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

const verdicts = {};
const harnais = [];

(async () => {
  await new Promise(ok => serveur.listen(0, ok));
  const base = `http://127.0.0.1:${serveur.address().port}`;
  const nav = await chromium.launch();
  const erreurs = [];

  /** Page de sélection ; `differer` : les `selection_echantillon` attendent `__repondre(i)`. */
  async function page(l, h, differer = false) {
    const ctx = await nav.newContext({ viewport: { width: l, height: h }, deviceScaleFactor: 1 });
    const p = await ctx.newPage();
    p.on('pageerror', e => erreurs.push(String(e)));
    await p.addInitScript((differer) => {
      window.__appels = []; window.__refus = []; window.__vol = []; const ecouteurs = {};
      document.addEventListener('securitypolicyviolation', e => window.__refus.push(e.violatedDirective));
      const echantillon = (a) => {
        const cote = (a.rayon || 7) * 2 + 1;
        const buf = new Uint8Array(cote * cote * 4);
        for (let i = 0; i < cote * cote; i++) buf.set([10, 20, 30, 255], i * 4);
        return buf.buffer;
      };
      window.__TAURI__ = {
        core: { invoke: (c, a) => {
          window.__appels.push([c, JSON.parse(JSON.stringify(a ?? null))]);
          if (c === 'selection_echantillon') {
            if (!differer) return Promise.resolve(echantillon(a));
            return new Promise((ok) => window.__vol.push({ a, repondre: () => ok(echantillon(a)) }));
          }
          return Promise.resolve();
        } },
        event: { listen: (n, f) => { ecouteurs[n] = f; return Promise.resolve(() => {}); } },
      };
      window.__emettre = (nom, payload) => ecouteurs[nom]({ payload });
      window.__repondre = (i) => window.__vol[i].repondre();
    }, differer);
    await p.goto(base + '/selection/selection.html');
    await p.waitForFunction(() => __appels.some(a => a[0] === 'selection_chargee'), null, { timeout: 5000 });
    return p;
  }
  const montrerPipette = async (p, id, ecrans, souris) => {
    await p.evaluate(([id, ecrans, souris]) => __emettre('selection:montrer', {
      id, numero: id, largeur: innerWidth, hauteur: innerHeight, ecrans, cote_min: 3, mode: 'pipette', souris,
    }), [id, ecrans, souris]);
    await p.waitForFunction((id) => __appels.some(a => a[0] === 'selection_prete' && a[1].id === id), id, { timeout: 5000 });
    await p.waitForTimeout(80);
  };
  const echantillons = (p) => p.evaluate(() => __appels.filter(a => a[0] === 'selection_echantillon').map(a => a[1]));

  // ---- a. loupe près du bas d'un écran 1080p accolé à un 1440p ----
  {
    const ECRANS = [{ x: 0, y: 0, largeur: 1920, hauteur: 1080 }, { x: 1920, y: 0, largeur: 2560, hauteur: 1440 }];
    const p = await page(4480, 1440);
    await montrerPipette(p, 1, ECRANS, { x: 900, y: 1070 });
    await p.mouse.move(900, 1070); await p.waitForTimeout(150);
    const r = await p.evaluate(() => {
      const b = document.getElementById('pipette');
      if (!b || b.hidden) return null;
      const r = b.getBoundingClientRect();
      return { x: Math.round(r.x), y: Math.round(r.y), bas: Math.round(r.bottom), droite: Math.round(r.right), innerHeight };
    });
    console.log('a. loupe (souris 900,1070 sur l\'écran 1920×1080) :', JSON.stringify(r));
    if (!r) { harnais.push('a: loupe absente'); }
    else {
      const ok = r.y >= 0 && r.bas <= 1080 && r.x >= 0 && r.droite <= 1920;
      verdicts.a = ok ? 'RÉFUTÉ' : 'CONFIRMÉ';
      console.log(`   ${ok ? 'OK   ' : 'ECHEC'} loupe dans l'écran sous la souris (0..1920 × 0..1080) → volet a ${verdicts.a}` +
        (ok ? '' : ` (bornée sur innerHeight=${r.innerHeight} : loupe ${r.y >= 1080 ? 'entièrement' : 'en partie'} sous le bas de l'écran 1080p, y ${r.y}..${r.bas}, hors de tout écran)`));
    }
    await p.context().close();
  }

  // ---- b. flèches puis clic gauche ----
  {
    const p = await page(1280, 400);
    await montrerPipette(p, 1, [{ x: 0, y: 0, largeur: 1280, hauteur: 400 }], { x: 400, y: 200 });
    await p.mouse.move(400, 200); await p.waitForTimeout(80);
    for (let i = 0; i < 3; i++) { await p.keyboard.press('ArrowRight'); await p.waitForTimeout(30); }
    const montre = (await echantillons(p)).pop();
    // Clic sans bouger la souris (appui et relâchement sur place, aucun pointermove).
    await p.mouse.down(); await p.mouse.up(); await p.waitForTimeout(80);
    const envoi = (await p.evaluate(() => __appels.filter(a => a[0] === 'selection_pipette').map(a => a[1]))).pop();
    console.log('b. loupe montrée après 3 × flèche droite :', JSON.stringify(montre), '; clic → selection_pipette', JSON.stringify(envoi));
    if (!montre || !envoi || montre.x !== 403) harnais.push('b: flèches non prises ou clic non envoyé');
    else {
      const ok = envoi.x === montre.x && envoi.y === montre.y;
      verdicts.b = ok ? 'RÉFUTÉ' : 'CONFIRMÉ';
      console.log(`   ${ok ? 'OK   ' : 'ECHEC'} le clic copie le pixel montré (${montre.x}, ${montre.y}) → volet b ${verdicts.b}` +
        (ok ? '' : ` (copie (${envoi.x}, ${envoi.y}), le pixel sous la souris)`));
    }
    await p.context().close();
  }

  // ---- c. .finally() périmé ----
  {
    const p = await page(1280, 400, true);
    const E = [{ x: 0, y: 0, largeur: 1280, hauteur: 400 }];
    await montrerPipette(p, 1, E, { x: 100, y: 100 });          // A en vol (pipette 1)
    await p.evaluate(() => __emettre('selection:cachee', null)); // relance rapide
    await montrerPipette(p, 2, E, { x: 200, y: 100 });          // B en vol (pipette 2)
    await p.mouse.move(300, 150); await p.waitForTimeout(60);   // mise en attente (echantillonSuivant)
    const avant = await echantillons(p);
    await p.evaluate(() => __repondre(0)); await p.waitForTimeout(60); // A répond (périmé)
    await p.evaluate(() => __repondre(1)); await p.waitForTimeout(60); // B répond
    // Toute demande lancée ensuite est servie aussitôt.
    for (let i = 2; i < 6; i++) { await p.evaluate((i) => { if (__vol[i]) __repondre(i); }, i); await p.waitForTimeout(40); }
    const apres = await echantillons(p);
    console.log('c. échantillons demandés :', JSON.stringify(apres.map(a => [a.id, a.x, a.y])));
    if (avant.length !== 2 || avant[0].id !== 1 || avant[1].id !== 2) harnais.push('c: A et B pas en vol comme prévu ' + JSON.stringify(avant));
    else {
      const ok = apres.some(a => a.id === 2 && a.x === 300 && a.y === 150);
      verdicts.c = ok ? 'RÉFUTÉ' : 'CONFIRMÉ';
      console.log(`   ${ok ? 'OK   ' : 'ECHEC'} la dernière position (300, 150) est échantillonnée → volet c ${verdicts.c}` +
        (ok ? '' : ' (le finally de A a vidé echantillonSuivant puis l\'a jeté : la loupe reste sur (200, 100))'));
    }
    await p.context().close();
    // Témoin (même page, sans relance) : une demande mise en attente est bien servie au retour
    // de l'échantillon en vol. Prouve que le harnais différé reproduit le mécanisme normal.
    const t = await page(1280, 400, true);
    await montrerPipette(t, 1, E, { x: 100, y: 100 });
    await t.mouse.move(300, 150); await t.waitForTimeout(60);
    await t.evaluate(() => __repondre(0)); await t.waitForTimeout(60);
    const tem = await echantillons(t);
    console.log('   témoin sans relance :', JSON.stringify(tem.map(a => [a.id, a.x, a.y])));
    if (!tem.some(a => a.x === 300 && a.y === 150)) harnais.push('c: témoin sans relance non servi');
    await t.context().close();
  }

  // ---- d. côté page seulement : un message efface le disque du retardateur ----
  {
    const ctx = await nav.newContext({ viewport: { width: 560, height: 220 } });
    const p = await ctx.newPage();
    await p.addInitScript(() => {
      window.__appels = []; const ecouteurs = {};
      window.__TAURI__ = { core: { invoke: (c, a) => { __appels.push([c, a]); return Promise.resolve(); } },
        event: { listen: (n, f) => { ecouteurs[n] = f; return Promise.resolve(() => {}); } } };
      window.__emettre = (nom, payload) => ecouteurs[nom]({ payload });
    });
    await p.goto(base + '/vignette/bandeau.html');
    await p.waitForFunction(() => __appels.some(a => a[0] === 'bandeau_pret'), null, { timeout: 5000 });
    await p.evaluate(() => __emettre('bandeau:decompte', { id: 5, secondes: 5, restant_ms: 5000, diametre: 80, reduites: false }));
    await p.waitForTimeout(200);
    const vu = () => p.evaluate(() => { const d = document.getElementById('decompte'); return !!d && !d.hidden && getComputedStyle(d).display !== 'none'; });
    const avant = await vu();
    await p.evaluate(() => __emettre('bandeau:afficher', { id: 6, genre: 'reussite', titre: '#0A141E copié' }));
    await p.waitForTimeout(200);
    const apres = await vu();
    console.log(`d. (côté page) disque visible ${avant} → après « #0A141E copié » : ${apres}. Le cœur décide seul d'envoyer ce message pendant Etat::Decompte (mod.rs copier_couleur / SuppressionFaite) : non testable sans Rust.`);
    verdicts.d = 'NON PROUVÉ';
    await ctx.close();
  }

  await nav.close(); serveur.close();
  if (erreurs.length) harnais.push('erreurs page ' + JSON.stringify(erreurs));
  console.log('volets :', JSON.stringify(verdicts));
  if (harnais.length) console.log('harnais :', harnais.join(' | '));
  const confirmes = Object.entries(verdicts).filter(([, v]) => v === 'CONFIRMÉ').map(([k]) => k);
  if (confirmes.length) {
    console.log(`CONSTAT 27 : CONFIRMÉ — volets ${confirmes.join(', ')} reproduits sur le vrai selection.js ; volet d (cœur) non prouvé`);
    process.exit(1);
  }
  if (harnais.length) { console.log('CONSTAT 27 : NON PROUVÉ — harnais non concluant'); process.exit(3); }
  console.log('CONSTAT 27 : RÉFUTÉ — volets JS a, b, c non reproduits ; volet d (cœur) non prouvé');
  process.exit(0);
})().catch((e) => { console.error('essai interrompu :', e); console.log('CONSTAT 27 : NON PROUVÉ — essai interrompu (harnais)'); process.exit(3); });
