import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri expects a fixed dev port and serves the built files from ../dist in release.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1430, strictPort: true },
  // index.html = the Yeacrew window; phone.html = the page a paired phone gets (served by remote.rs)
  build: { outDir: 'dist', target: 'es2021', rollupOptions: { input: ['index.html', 'phone.html'] } },
});
