// Vérifie les exécutables Windows avant publication (workflow « Paquets »).
// Un fichier tronqué, ou compilé pour une autre architecture que celle
// annoncée, donne sous Windows « Cette application ne peut pas s'exécuter
// sur votre PC ». Un exécutable qui dépend de vcruntime140.dll ne démarre
// pas sur un Windows neuf (Redistribuable Visual C++ absent).
//
// Usage : node verifier-pe.mjs <plateforme> <fichier.exe>…
//   plateforme : windows-x86_64, windows-x86 ou windows-aarch64
import { readFileSync } from 'node:fs';

const MACHINES = { 'windows-x86_64': 0x8664, 'windows-x86': 0x14c, 'windows-aarch64': 0xaa64 };
const [platform, ...files] = process.argv.slice(2);
const expected = MACHINES[platform];
if (expected === undefined || files.length === 0) {
    console.error('usage : verifier-pe.mjs <windows-x86_64|windows-x86|windows-aarch64> <fichier.exe>…');
    process.exit(2);
}

let failed = false;
for (const file of files) {
    const problem = check(readFileSync(file));
    if (problem) {
        failed = true;
        console.error(`${file} : ${problem}`);
    } else {
        console.log(`${file} : exécutable ${platform} valide`);
    }
}
process.exit(failed ? 1 : 0);

function check(b) {
    if (b.length < 0x40 || b.toString('latin1', 0, 2) !== 'MZ') return 'pas un exécutable Windows (en-tête MZ absent)';
    const pe = b.readUInt32LE(0x3c);
    if (pe + 24 > b.length || b.toString('latin1', pe, pe + 4) !== 'PE\0\0') return 'en-tête PE absent';
    const machine = b.readUInt16LE(pe + 4);
    if (machine !== expected) {
        return `architecture 0x${machine.toString(16)} au lieu de 0x${expected.toString(16)}`;
    }
    const sections = b.readUInt16LE(pe + 6);
    const optSize = b.readUInt16LE(pe + 20);
    let end = 0;
    for (let i = 0; i < sections; i++) {
        const s = pe + 24 + optSize + i * 40;
        if (s + 40 > b.length) return 'table des sections tronquée';
        const raw = b.readUInt32LE(s + 16);
        const ptr = b.readUInt32LE(s + 20);
        if (raw > 0) end = Math.max(end, ptr + raw);
    }
    if (end > b.length) return `fichier tronqué (${b.length} octets, ${end} attendus)`;
    if (b.toString('latin1').toLowerCase().includes('vcruntime140.dll')) {
        return 'dépend de vcruntime140.dll (CRT non statique : voir .cargo/config.toml)';
    }
    return null;
}
