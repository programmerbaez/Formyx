import { createHash } from 'node:crypto';
import { createReadStream, existsSync, mkdirSync, readdirSync, statSync, copyFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const [platform, target] = process.argv.slice(2);
if (!platform || !target) {
  console.error('Uso: node scripts/collect-release.mjs <plataforma> <target>');
  process.exit(2);
}

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const bundleDir = join(root, 'src-tauri', 'target', target, 'release', 'bundle');
const outDir = join(root, 'release-assets');
const allowedExtensions = ['.dmg', '.pkg', '.exe', '.msi', '.deb', '.rpm', '.appimage'];
const safeName = /^[A-Za-z0-9][A-Za-z0-9._-]{0,179}$/;

function isArtifact(name) {
  const lower = name.toLowerCase();
  return allowedExtensions.some((extension) => lower.endsWith(extension));
}

function collect(dir, found) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!entry.name.toLowerCase().endsWith('.app')) collect(path, found);
    } else if (entry.isFile() && isArtifact(entry.name)) {
      found.push(path);
    }
  }
}

function sha256File(path) {
  return new Promise((resolveHash, reject) => {
    const hash = createHash('sha256');
    const stream = createReadStream(path);
    stream.on('error', reject);
    stream.on('data', (chunk) => hash.update(chunk));
    stream.on('end', () => resolveHash(hash.digest('hex')));
  });
}

if (!existsSync(bundleDir) || !statSync(bundleDir).isDirectory()) {
  console.error(`No se encontró el directorio de artefactos: ${bundleDir}`);
  process.exit(1);
}

const files = [];
collect(bundleDir, files);
if (files.length === 0) {
  console.error(`No hay artefactos para ${platform} en ${bundleDir}`);
  process.exit(1);
}
files.sort((left, right) => left.localeCompare(right));

mkdirSync(outDir, { recursive: true });
const sums = [];
for (const source of files) {
  const name = source.split(/[\\/]/).pop();
  if (!name || !safeName.test(name)) {
    console.error(`Nombre de artefacto no permitido por el actualizador: ${name}`);
    process.exit(1);
  }
  const destination = join(outDir, name);
  copyFileSync(source, destination);
  const hash = await sha256File(destination);
  writeFileSync(join(outDir, `${name}.sha256`), `${hash}  ${name}\n`, 'utf8');
  sums.push(`${hash}  ${name}\n`);
  console.log(`${name}  ${hash}`);
}
writeFileSync(join(outDir, 'SHA256SUMS.txt'), sums.join(''), 'utf8');
console.log(`${files.length} artefacto(s) de ${platform} preparados en ${outDir}`);
