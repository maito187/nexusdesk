import fs from 'node:fs';
import path from 'node:path';
const metadata = JSON.parse(fs.readFileSync('.tools/cargo-metadata.json', 'utf8').replace(/^\uFEFF/, ''));
const lock = JSON.parse(fs.readFileSync('package-lock.json', 'utf8'));
let rows = ['# Dependencias fijadas', '', 'Inventario generado desde Cargo.lock y package-lock.json. Incluye herramientas de desarrollo; no sustituye una revisión legal o de vulnerabilidades.', '', '| Ecosistema | Paquete | Versión | Licencia declarada |', '|---|---|---|---|'];
let notices = ['NexusDesk — Third-party license notices\n\nOriginal NexusDesk code: Apache-2.0. Dependencies retain their licenses.\n'];
function append(kind, name, version, license, dir) {
  rows.push(`| ${kind} | ${name} | ${version} | ${(license ?? 'No declarada').replaceAll('|', '\\|')} |`);
  if (!fs.existsSync(dir)) return;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.isFile() && /^(licen[sc]e|copying|notice)([.\-_]|$)/i.test(entry.name)) {
      notices.push(`\n${'='.repeat(72)}\n${name} ${version} — ${entry.name}\n${'='.repeat(72)}\n`);
      notices.push(fs.readFileSync(path.join(dir, entry.name), 'utf8'));
    }
  }
}
for (const p of metadata.packages.filter(p => p.source).sort((a,b) => a.name.localeCompare(b.name))) {
  let license = p.license;
  if (!license && p.license_file) {
    const text = fs.readFileSync(path.join(path.dirname(p.manifest_path),p.license_file),'utf8');
    license = /Apache License\s+Version 2\.0/.test(text) ? 'Apache-2.0 (archivo LICENSE)' : `Consultar ${p.license_file}`;
  }
  append('Cargo',p.name,p.version,license,path.dirname(p.manifest_path));
}
for (const [dir,p] of Object.entries(lock.packages)) {
  if (!dir || !fs.existsSync(path.join(dir, 'package.json'))) continue;
  const pkg=JSON.parse(fs.readFileSync(path.join(dir,'package.json'),'utf8'));
  append('npm',pkg.name,p.version,typeof pkg.license==='string'?pkg.license:JSON.stringify(pkg.license),dir);
}
fs.writeFileSync('docs/DEPENDENCIES.md', rows.join('\n')+'\n');
fs.writeFileSync('docs/THIRD_PARTY_NOTICES.txt', notices.join('\n'));
console.log(`Inventario: ${rows.length-6} dependencias; avisos: ${notices.join('\n').length} caracteres.`);
