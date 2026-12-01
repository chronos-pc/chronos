import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';

// The site reuses the app's logo drawing and icons (../src/lib), so the dev server may read
// the parent folder. `base: './'` keeps every link relative: the site works from any folder
// (GitHub Pages serves it under /<repository>/).
const repository = fileURLToPath(new URL('..', import.meta.url));

export default defineConfig({
  base: './',
  server: { port: 5180, strictPort: true, fs: { allow: [repository] } },
  preview: { port: 5181, strictPort: true },
  build: { target: 'es2022', assetsInlineLimit: 0, chunkSizeWarningLimit: 900 },
});
