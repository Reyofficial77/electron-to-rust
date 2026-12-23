import { defineConfig } from 'vite';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('.', import.meta.url));
const aliases = __ETR_ALIASES__;

export default defineConfig({
  resolve: { alias: aliases.map(({ find, replacement }) => ({ find, replacement: resolve(root, replacement) })) },
  esbuild: { jsx: 'automatic' },
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  build: { target: 'esnext' },
});
