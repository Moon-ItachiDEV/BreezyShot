// Constat 01 : détournement de DLL au lancement de l'installateur (BreezyShot-*.exe lancé depuis
// Téléchargements). Windows résout les imports STATIQUES d'un .exe avant main() en cherchant
// d'abord dans le dossier de l'exe, sauf pour les DLL de KnownDLLs (et les jeux d'API api-ms-*/ext-ms-*).
// Le test lit la table d'import du vrai .exe (imports statiques, hors /DELAYLOAD) et la liste
// KnownDLLs de cette machine. Comportement attendu : aucune DLL importée statiquement hors KnownDLLs
// (sinon une DLL de même nom posée à côté de l'exe est chargée à sa place, avant main()).
//   node essais/verif/constat_01.cjs <chemin du .exe>
// Sortie : 1 = CONFIRMÉ, 0 = RÉFUTÉ, 2 = NON PROUVÉ.
const fs = require('fs');
const { execFileSync } = require('child_process');

const exe = process.argv[2];
if (!exe || !fs.existsSync(exe)) {
  console.log('CONSTAT 01 : NON PROUVÉ — .exe introuvable : ' + exe);
  process.exit(2);
}
const b = fs.readFileSync(exe);
const pe = b.readUInt32LE(0x3c);
if (b.toString('latin1', pe, pe + 4) !== 'PE\0\0') throw new Error('pas un PE');
const nSections = b.readUInt16LE(pe + 6);
const tailleOpt = b.readUInt16LE(pe + 20);
const opt = pe + 24;
const pe32plus = b.readUInt16LE(opt) === 0x20b;
const dirs = opt + (pe32plus ? 112 : 96);
const sections = [];
for (let i = 0; i < nSections; i++) {
  const s = opt + tailleOpt + i * 40;
  sections.push({ va: b.readUInt32LE(s + 12), vs: b.readUInt32LE(s + 8), raw: b.readUInt32LE(s + 20), rs: b.readUInt32LE(s + 16) });
}
const off = (rva) => {
  const s = sections.find((s) => rva >= s.va && rva < s.va + Math.max(s.vs, s.rs));
  if (!s) throw new Error('RVA hors section ' + rva.toString(16));
  return rva - s.va + s.raw;
};
const nom = (rva) => {
  let o = off(rva), f = o;
  while (b[f]) f++;
  return b.toString('latin1', o, f);
};
function liste(indexDir, taille, champNom) {
  const rva = b.readUInt32LE(dirs + indexDir * 8);
  const out = [];
  if (!rva) return out;
  for (let o = off(rva); ; o += taille) {
    const n = b.readUInt32LE(o + champNom);
    if (!n) break;
    out.push(nom(n).toLowerCase());
  }
  return out;
}
const statiques = liste(1, 20, 12); // IMAGE_DIRECTORY_ENTRY_IMPORT : Name à +12
const differees = liste(13, 32, 4); // IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT : DllNameRVA à +4

const known = new Set(
  execFileSync('reg', ['query', 'HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\KnownDLLs'], { encoding: 'utf8' })
    .split(/\r?\n/)
    .map((l) => l.trim().split(/\s+/))
    .filter((p) => p.length >= 3 && p[1] === 'REG_SZ')
    .map((p) => p[2].toLowerCase()),
);
// ntdll.dll est toujours projetée par le noyau, jamais cherchée dans le dossier de l'exe.
const exposees = [...new Set(statiques)].filter((d) => !known.has(d) && d !== 'ntdll.dll' && !/^(api|ext)-ms-/.test(d));
console.log('Imports statiques :', statiques.join(', '));
console.log('Imports différés  :', differees.join(', '));
for (const d of ['dwmapi.dll', 'shcore.dll', 'wtsapi32.dll']) {
  const s = statiques.includes(d) ? 'statique' : differees.includes(d) ? 'différé' : 'absent';
  console.log(`  ${d} : ${s}, ${known.has(d) ? 'dans KnownDLLs (protégée)' : 'hors KnownDLLs'}`);
}
console.log('DLL statiques hors KnownDLLs (chargées depuis le dossier de l\'exe si présentes) :', exposees.join(', ') || 'aucune');
if (exposees.length) {
  console.log(`CONSTAT 01 : CONFIRMÉ — ${exposees.length} DLL importées statiquement hors KnownDLLs, dont ${['dwmapi.dll', 'wtsapi32.dll', 'shcore.dll'].filter((d) => exposees.includes(d)).join(', ') || '(aucune des trois citées)'}`);
  process.exit(1);
}
console.log('CONSTAT 01 : RÉFUTÉ — aucune DLL statique hors KnownDLLs');
process.exit(0);
