const STYLES = new Set([
  'renaissance',
  'baroque',
  'neo-baroque',
  'neobaroque',
  'dutch-golden-age',
  'rococo',
  'romanticism',
  'realism',
  'impressionism',
  'post-impressionism',
  'cubism',
])

export function cardStyle(slug: string | null | undefined) {
  return slug && STYLES.has(slug) ? slug : 'default'
}
