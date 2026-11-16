import { Buffer } from 'node:buffer'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'

const root = fileURLToPath(new URL('.', import.meta.url))

function extractInlinedFonts(): Plugin {
  return {
    name: 'extract-inlined-fonts',
    apply: 'build',
    writeBundle(options) {
      const outDir = options.dir ?? 'dist'
      const cssPath = join(outDir, 'style.css')
      const css = readFileSync(cssPath, 'utf8')
      const assetsDir = join(outDir, 'assets')
      mkdirSync(assetsDir, { recursive: true })
      let index = 0
      const next = css.replace(/url\("?data:font\/woff2;base64,([A-Za-z0-9+/=]+)"?\)/g, (_match, encoded: string) => {
        const fileName = `hg-font-${index}.woff2`
        index += 1
        writeFileSync(join(assetsDir, fileName), Buffer.from(encoded, 'base64'))
        return `url(./assets/${fileName})`
      })
      if (next !== css) writeFileSync(cssPath, next)
    },
  }
}

function injectStyleImport(): Plugin {
  return {
    name: 'inject-style-import',
    apply: 'build',
    generateBundle(_options, bundle) {
      const file = bundle['index.js']
      if (file && file.type === 'chunk') {
        file.code = `import './style.css';\n${file.code}`
      }
    },
  }
}

export default defineConfig({
  plugins: [react(), extractInlinedFonts(), injectStyleImport()],
  root,
  server: {
    port: 5183,
    strictPort: false,
  },
  build: {
    lib: {
      entry: fileURLToPath(new URL('./src/index.ts', import.meta.url)),
      formats: ['es'],
      fileName: 'index',
      cssFileName: 'style',
    },
    rollupOptions: {
      external: ['react', 'react-dom', 'react/jsx-runtime'],
    },
    assetsInlineLimit: 0,
    sourcemap: true,
    emptyOutDir: true,
  },
})
