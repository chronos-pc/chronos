// Copies the extension's shared files from extension/firefox to extension/chromium.
// The scripts, pages and icons are the same for every browser; only manifest.json
// differs (Manifest V2 for Firefox, V3 for Chrome and Edge).
// `npm run ext:sync` copies; `npm run ext:sync -- --check` only reports differences.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const from = new URL('../extension/firefox/', import.meta.url);
const to = new URL('../extension/chromium/', import.meta.url);
const check = process.argv.includes('--check');
let differences = 0;

function sync(relative) {
  const source = join(from.pathname.slice(1), relative);
  const target = join(to.pathname.slice(1), relative);
  if (statSync(source).isDirectory()) {
    mkdirSync(target, { recursive: true });
    for (const name of readdirSync(source)) sync(join(relative, name));
    return;
  }
  let same = false;
  try {
    same = readFileSync(source).equals(readFileSync(target));
  } catch {
    same = false;
  }
  if (same) return;
  differences++;
  if (check) console.log(`différent : ${relative}`);
  else copyFileSync(source, target);
}

for (const name of readdirSync(from)) {
  if (name !== 'manifest.json') sync(name);
}
if (check && differences > 0) process.exit(1);
console.log(check ? 'Extensions identiques' : `${differences} fichier(s) copié(s)`);
