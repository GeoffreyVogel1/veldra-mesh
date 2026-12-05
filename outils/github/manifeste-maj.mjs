// Prépare les mises à jour par GitHub d'une plateforme (lancé par le
// workflow « Paquets ») : copie chaque binaire dans le dossier de sortie sous
// le nom maj-<plateforme>-<nom>, puis écrit maj-<plateforme>.json avec le
// numéro de version, l'empreinte SHA-256 et la taille de chacun.
// Le service veldrad lit ce manifeste (service/src/update/github.rs).
//
// Usage : node manifeste-maj.mjs <plateforme> <sortie> <veldrad> <binaire>…
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const [platform, out, veldrad, ...binaries] = process.argv.slice(2);
if (!platform || !out || !veldrad || binaries.length === 0) {
    console.error('usage : manifeste-maj.mjs <plateforme> <sortie> <veldrad> <binaire>…');
    process.exit(2);
}
const build = Number(execFileSync(veldrad, ['build-id']).toString().trim());
if (!Number.isSafeInteger(build) || build <= 0) {
    console.error(`numéro de version invalide : ${build}`);
    process.exit(1);
}
const git = (...args) => execFileSync('git', args).toString().trim();
const files = binaries.map((path) => {
    const name = basename(path);
    const bytes = readFileSync(path);
    const asset = `maj-${platform}-${name}`;
    copyFileSync(path, join(out, asset));
    return { name, sha256: createHash('sha256').update(bytes).digest('hex'), size: bytes.length, asset };
});
const manifest = { build, commit: git('rev-parse', '--short=12', 'HEAD'), notes: git('log', '-1', '--format=%s'), files };
writeFileSync(join(out, `maj-${platform}.json`), JSON.stringify(manifest, null, 2) + '\n');
console.log(JSON.stringify(manifest, null, 2));
