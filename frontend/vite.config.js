import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { readdirSync } from 'node:fs'
import { resolve } from 'node:path'

// Every .html file at the root is a page, so URLs stay /features.html, /guide.html and so on.
const dir = import.meta.dirname
const input = Object.fromEntries(readdirSync(dir).filter(f => f.endsWith('.html')).map(f => [f.slice(0, -5), resolve(dir, f)]))

export default defineConfig({ plugins: [react(), tailwindcss()], build: { rollupOptions: { input } } })
