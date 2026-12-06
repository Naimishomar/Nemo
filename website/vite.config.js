import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'node:path'

// Three static pages, each its own entry, so URLs stay /, /download.html, /privacy.html.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  build: {
    rollupOptions: {
      input: {
        home: resolve(import.meta.dirname, 'index.html'),
        download: resolve(import.meta.dirname, 'download.html'),
        privacy: resolve(import.meta.dirname, 'privacy.html'),
      },
    },
  },
})
