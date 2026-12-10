// Harnais commun des vérifications de l'éditeur (constats 04, 11, 22, 23, 24, 37, 38).
// Repris de essais/pages/editeur.cjs et essais/pages/editeur-modele.cjs : serveur local qui
// sert app/interface avec la CSP de tauri.conf.json, cœur Tauri simulé, vrais modules de la
// page (editeur.js, barre.js, outils.js, document.js, dessin.js, texte.js) dans Chromium.
const http = require('http');
const fs = require('fs');
const path = require('path');
// Playwright est installé dans app/node_modules : pris là s'il n'est pas résolu autrement.
const { chromium } = (() => {
  try {
    return require('playwright');
  } catch {
    return require(path.join(__dirname, '..', '..', 'app', 'node_modules', 'playwright'));
  }
})();

const RACINE = path.join(__dirname, '..', '..', 'app', 'interface');
const CONF = path.join(__dirname, '..', '..', 'app', 'coeur', 'tauri.conf.json');
const CSP = Object.entries(JSON.parse(fs.readFileSync(CONF, 'utf8')).app.security.csp)
  .map(([k, v]) => `${k} ${v}`)
  .join('; ');
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' };
const PAGE_VIDE = '<!doctype html><meta charset="utf-8"><title>essai</title><body>';

function serveur() {
  return http.createServer((q, r) => {
    const nom = decodeURIComponent(new URL(q.url, 'http://x').pathname);
    if (nom === '/essai.html') {
      r.writeHead(200, { 'content-security-policy': CSP, 'content-type': 'text/html' });
      return r.end(PAGE_VIDE);
    }
    const p = path.join(RACINE, nom);
    if (!p.startsWith(RACINE) || !fs.existsSync(p) || fs.statSync(p).isDirectory()) {
      r.writeHead(404);
      return r.end();
    }
    r.writeHead(200, {
      'content-security-policy': CSP,
      'content-type': types[path.extname(p)] || 'text/plain',
    });
    fs.createReadStream(p).pipe(r);
  });
}

// Cœur simulé (comme essais/pages/editeur.cjs), avec deux options pour le constat 23 :
// `resultatAvantNumero` : `editeur:resultat` arrive avant la réponse de `editeur_exporter` ;
// `bitmapEchec` : `createImageBitmap` du navigateur rejette (mémoire, image refusée…).
function simulerCoeur({ charge, graine, resultatAvantNumero, bitmapEchec }) {
  window.__essaiEditeur = true;
  window.__appels = [];
  window.__ecouteurs = {};
  window.__charge = charge;
  window.__rejets = [];
  window.addEventListener('unhandledrejection', (e) => window.__rejets.push(String(e.reason)));
  if (bitmapEchec) {
    window.createImageBitmap = () => Promise.reject(new DOMException('simulé', 'InvalidStateError'));
  }
  const image = (c, g) => {
    const n = c.largeur * c.hauteur * 4;
    const o = new Uint8Array(n);
    let s = g >>> 0;
    for (let i = 0; i < n; i++) {
      s = (s * 1664525 + 1013904223) >>> 0;
      o[i] = s >>> 24;
    }
    for (let i = 3; i < n; i += 4) o[i] = 255;
    return o;
  };
  let numero = 0;
  window.__TAURI__ = {
    core: {
      invoke: (c, a, opt) => {
        if (c === 'editeur_exporter') {
          numero += 1;
          const n = numero;
          const but = opt.headers['x-editeur-but'];
          window.__appels.push([c, { but, version: Number(opt.headers['x-editeur-version']) }]);
          if (resultatAvantNumero) {
            // L'événement est traité par la page avant la réponse de la commande.
            window.__emettre('editeur:resultat', {
              id: window.__charge.id,
              numero: n,
              but,
              etat: 'deja_fait',
              message: null,
            });
            return new Promise((ok) => setTimeout(() => ok(n), 0));
          }
          return Promise.resolve(n);
        }
        window.__appels.push([c, a]);
        if (c === 'editeur_pret') return Promise.resolve(window.__charge);
        if (c === 'editeur_image') return Promise.resolve(image(window.__charge, graine).buffer);
        if (c === 'editeur_fermer') return Promise.resolve(a.force ? 'fermee' : 'demander');
        return Promise.resolve(null);
      },
    },
    event: {
      listen: (n, f) => {
        window.__ecouteurs[n] = f;
        return Promise.resolve(() => {});
      },
    },
  };
  window.__emettre = (n, payload) => window.__ecouteurs[n] && window.__ecouteurs[n]({ payload });
}

const CHARGE = {
  id: 7,
  largeur: 400,
  hauteur: 300,
  transparence: false,
  reduites: true,
  preferences: null,
  texte: false,
  pro: false,
  depuis_breezy: false,
};

async function demarrer() {
  const srv = serveur();
  await new Promise((ok) => srv.listen(0, ok));
  const base = `http://127.0.0.1:${srv.address().port}`;
  const nav = await chromium.launch();
  const ctxs = [];
  async function page(o = {}) {
    const ctx = await nav.newContext({
      viewport: { width: o.largeur || 1200, height: o.hauteur || 800 },
      deviceScaleFactor: 1,
      reducedMotion: 'reduce',
    });
    ctxs.push(ctx);
    const p = await ctx.newPage();
    p.setDefaultTimeout(5000);
    p.erreurs = [];
    p.on('pageerror', (e) => p.erreurs.push(String(e)));
    p.on('console', (m) => {
      if (m.type() === 'error') p.erreurs.push(m.text());
    });
    await p.addInitScript(simulerCoeur, {
      charge: { ...CHARGE, ...(o.charge || {}) },
      graine: 12345,
      resultatAvantNumero: !!o.resultatAvantNumero,
      bitmapEchec: !!o.bitmapEchec,
    });
    await p.goto(`${base}/editeur/editeur.html`);
    if (o.sansAttente) return p;
    await p.waitForFunction(() => window.__appels.some((a) => a[0] === 'editeur_affiche'), null, {
      timeout: 5000,
    });
    return p;
  }
  // Page vide sous la CSP, avec document.js (D) et dessin.js (M) chargés.
  async function pageModules(avant) {
    const ctx = await nav.newContext({ viewport: { width: 400, height: 300 } });
    ctxs.push(ctx);
    const p = await ctx.newPage();
    p.erreurs = [];
    p.on('pageerror', (e) => p.erreurs.push(String(e)));
    if (avant) await p.addInitScript(avant);
    await p.goto(`${base}/essai.html`);
    await p.evaluate(async () => {
      window.D = await import('/editeur/document.js');
      window.M = await import('/editeur/dessin.js');
    });
    return p;
  }
  async function fermer() {
    for (const c of ctxs) await c.close().catch(() => {});
    await nav.close();
    srv.close();
  }
  return { page, pageModules, fermer };
}

const uneImage = (p) =>
  p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
// Pixels de l'image → point CSS de la page.
async function point(p, x, y) {
  const v = await p.evaluate(() => ({ ...window.__ed.vue }));
  const r = await p.$eval('#vue', (t) => {
    const b = t.getBoundingClientRect();
    return [b.left, b.top];
  });
  return [r[0] + (v.x + x * v.echelle) / v.dpr, r[1] + (v.y + y * v.echelle) / v.dpr];
}
async function glisser(p, a, b, pas = 6) {
  const [x1, y1] = await point(p, a[0], a[1]);
  const [x2, y2] = await point(p, b[0], b[1]);
  await p.mouse.move(x1, y1);
  await p.mouse.down();
  for (let i = 1; i <= pas; i++) await p.mouse.move(x1 + ((x2 - x1) * i) / pas, y1 + ((y2 - y1) * i) / pas);
  await p.mouse.up();
  await uneImage(p);
}
async function cliquer(p, x, y) {
  const [a, b] = await point(p, x, y);
  await p.mouse.click(a, b);
  await uneImage(p);
}
const bouton = (p, nom) => p.getByRole('button', { name: nom, exact: true });
async function outil(p, nom) {
  await p.locator('#socle [data-outil]').and(bouton(p, nom)).click();
  await uneImage(p);
}
async function reglage(p, nom) {
  await p.locator('#socle .rg-zone').getByRole('button', { name: nom, exact: true }).click();
  await uneImage(p);
}

// Verdict : 1 CONFIRMÉ, 0 RÉFUTÉ, 2 NON PROUVÉ.
function conclure(nn, verdict, raison) {
  console.log(`CONSTAT ${nn} : ${verdict} — ${raison}`);
  process.exitCode = verdict === 'CONFIRMÉ' ? 1 : verdict === 'RÉFUTÉ' ? 0 : 2;
}
function lancer(nn, corps) {
  corps().catch((e) => {
    console.error('essai interrompu :', e);
    conclure(nn, 'NON PROUVÉ', `harnais en échec (${String(e).split('\n')[0]})`);
    process.exit(2);
  });
}

module.exports = {
  demarrer,
  uneImage,
  point,
  glisser,
  cliquer,
  bouton,
  outil,
  reglage,
  conclure,
  lancer,
};
