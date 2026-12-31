// Puts the files of a release into `dist`: the setup file, its checksum, and the note that installed copies read to update.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const version = readFileSync('Cargo.toml', 'utf8').match(/^version = "(.+)"/m)[1], from = 'target/release/bundle/nsis/';
const exe = readdirSync(from).find(f => f.endsWith(`_${version}_x64-setup.exe`)), name = `Skill-Hunter-${version}-setup.exe`;
mkdirSync('dist', { recursive: true });
copyFileSync(from + exe, `dist/${name}`);
writeFileSync('dist/SHA256.txt', `${createHash('sha256').update(readFileSync(from + exe)).digest('hex')}  ${name}\n`);
const url = `https://github.com/PrakalTech/skill-hunter/releases/download/v${version}/${name}`;
writeFileSync('dist/latest.json', JSON.stringify({ version, notes: readFileSync(`docs/releases/${version}.md`, 'utf8').trim(), pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature: readFileSync(`${from + exe}.sig`, 'utf8').trim(), url } } }, null, 2));
