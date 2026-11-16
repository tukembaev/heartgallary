import { readdir, readFile, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const dist = join(dirname(fileURLToPath(import.meta.url)), '../dist')

async function strip(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  for (const entry of entries) {
    const full = join(directory, entry.name)
    if (entry.isDirectory()) {
      await strip(full)
      continue
    }
    if (!entry.name.endsWith('.d.ts')) continue
    const text = await readFile(full, 'utf8')
    const next = text
      .split('\n')
      .filter((line) => !/^import ['"].+\.css['"];?$/.test(line.trim()))
      .join('\n')
    if (next !== text) await writeFile(full, next)
  }
}

await strip(dist)
