// Builds a release: the installer signed for the updater, and the latest.json that tells
// the installed apps about it (see src-tauri/src/updates.rs).
//
//   $env:TAURI_SIGNING_PRIVATE_KEY = "<path of the private key>"
//   npm run release -- --notes "What changed" --base https://github.com/<owner>/<repo>/releases/download
//
// Then publish a GitHub release named v<version> with both files from
// src-tauri/target/release/bundle/nsis/: Chronos_<version>_x64-setup.exe and latest.json.
import { execSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};

if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
  console.error("Indique d'abord la clé privée : $env:TAURI_SIGNING_PRIVATE_KEY = \"<chemin de la clé>\"");
  process.exit(1);
}
const base = (arg('base') ?? process.env.CHRONOS_RELEASE_BASE ?? '').replace(/\/+$/, '');
if (!base) console.warn('Sans --base, latest.json aura une adresse de téléchargement à compléter.');

execSync('npx tauri build', { cwd: root, stdio: 'inherit' });

const { version } = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
const folder = join(root, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
const installer = `Chronos_${version}_x64-setup.exe`;
const signature = join(folder, `${installer}.sig`);
if (!existsSync(signature)) {
  console.error(`Signature introuvable : ${signature}`);
  process.exit(1);
}

const latest = {
  version,
  notes: arg('notes') ?? `Chronos ${version}`,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: readFileSync(signature, 'utf8').trim(),
      url: `${base || '<adresse des versions>'}/v${version}/${installer}`,
    },
  },
};
writeFileSync(join(folder, 'latest.json'), JSON.stringify(latest, null, 2) + '\n');
console.log(`\nPrêt : ${installer} et latest.json dans ${folder}`);
