import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { svelteTesting } from '@testing-library/svelte/vite'
import { precompress } from './scripts/precompress.js'

export default defineConfig({
  plugins: [svelte(), svelteTesting(), precompress()],
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8080',
      '/mcp': 'http://127.0.0.1:8080',
    },
  },
  build: {
    emptyOutDir: true,
    // Screens load lazily to keep the main chunk small; every supported browser has native modulepreload.
    modulePreload: { polyfill: false },
    // The entry chunk lists every lazy chunk's file name for preloading, so each hash character costs every screen.
    rolldownOptions: {
      output: { chunkFileNames: 'assets/[name]-[hash:7].js', assetFileNames: 'assets/[name]-[hash:7][extname]' },
    },
  },
  test: {
    environment: 'happy-dom',
    testTimeout: 20000,
    setupFiles: ['./src/test-setup.js'],
  },
})
