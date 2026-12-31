// Gets the extra files for the setup file ready: the connector, under the name the builder expects,
// and the licence texts of every library that is part of the two programs.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';

const run = (...a) => execFileSync(a[0], a.slice(1), { maxBuffer: 1 << 28 }).toString();
const host = run('rustc', '-vV').match(/host: (\S+)/)[1], ext = process.platform === 'win32' ? '.exe' : '';
mkdirSync('app/binaries', { recursive: true });
copyFileSync(`target/release/skill-hunter-connector${ext}`, `app/binaries/skill-hunter-connector-${host}${ext}`);

const meta = JSON.parse(run('cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', host));
const texts = new Map(), bare = [];
for (const p of meta.packages.filter(p => p.source).sort((a, b) => a.name.localeCompare(b.name))) {
  const dir = dirname(p.manifest_path), files = readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense)/i.test(f)).map(f => join(dir, f)).filter(f => existsSync(f) && !readdirSafe(f));
  if (!files.length) bare.push(`${p.name} ${p.version}: ${p.license ?? 'see its repository'} ${p.repository ?? ''}`);
  for (const f of files) { const t = readFileSync(f, 'utf8').replace(/\r/g, '').trim(); texts.set(t, [...(texts.get(t) ?? []), `${p.name} ${p.version}`]); }
}
function readdirSafe(f) { try { readdirSync(f); return true } catch { return false } }
const line = '\n\n' + '-'.repeat(80) + '\n';
writeFileSync('app/binaries/THIRD-PARTY-LICENSES.txt', readFileSync('THIRD_PARTY_NOTICES.md', 'utf8').trim() + line + 'Rust libraries inside Skill Hunter' + [...texts].map(([t, names]) => `${line}${[...new Set(names)].join(', ')}\n\n${t}`).join('') + `${line}Libraries that name their licence without a text file\n\n${bare.join('\n')}\n`);
console.log(`${texts.size} licence texts, ${bare.length} by name`);
