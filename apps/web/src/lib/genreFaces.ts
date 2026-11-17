export type GenreFace = {
  stamp: string
  hi: string
  mid: string
  low: string
  deep: string
  ink: string
}

export const GENRE_FACES: Record<string, GenreFace> = {
  renaissance: { stamp: 'ВОЗРОЖДЕНИЕ', hi: '#fff8d6', mid: '#f0c44a', low: '#c48a12', deep: '#8a5a0b', ink: '#5a3a09' },
  baroque: { stamp: 'БАРОККО', hi: '#ffe7c4', mid: '#e0a04a', low: '#a86420', deep: '#6a3810', ink: '#4a280c' },
  neobaroque: { stamp: 'НЕОБАРОККО', hi: '#ffe0ea', mid: '#d46a8a', low: '#8a3050', deep: '#4e1830', ink: '#3a1024' },
  'dutch-golden-age': { stamp: 'ГОЛЛАНДИЯ', hi: '#ffffff', mid: '#d5dee8', low: '#8f9bab', deep: '#556270', ink: '#243040' },
  rococo: { stamp: 'РОКОКО', hi: '#fff1df', mid: '#f2c9a0', low: '#d3926a', deep: '#a86448', ink: '#6a3c2a' },
  romanticism: { stamp: 'РОМАНТИЗМ', hi: '#f8dcc0', mid: '#d48448', low: '#8d4a28', deep: '#5a2c16', ink: '#3d1c10' },
  realism: { stamp: 'РЕАЛИЗМ', hi: '#f3d7b0', mid: '#c48b4c', low: '#7d5230', deep: '#4e311c', ink: '#3a2414' },
  impressionism: { stamp: 'ИМПРЕССИОНИЗМ', hi: '#fff7c8', mid: '#f2d35a', low: '#d4a31a', deep: '#8a6a10', ink: '#4e3c08' },
  'post-impressionism': { stamp: 'ПОСТ', hi: '#ffe0c8', mid: '#e08a48', low: '#b85a28', deep: '#6e3018', ink: '#4a2010' },
  cubism: { stamp: 'КУБИЗМ', hi: '#f3e6c8', mid: '#c4a06a', low: '#6e5840', deep: '#3a3028', ink: '#241c16' },
  daily: { stamp: 'ДАР', hi: '#f6ecff', mid: '#c9b0ea', low: '#7d5cb8', deep: '#432868', ink: '#2c1a4a' },
}

export const FALLBACK_FACE: GenreFace = {
  stamp: 'СТИЛЬ',
  hi: '#fff4d0',
  mid: '#e2b34a',
  low: '#a87820',
  deep: '#6a4810',
  ink: '#3e2a08',
}

export function genreFace(slug: string, fallbackStamp = ''): GenreFace {
  const known = GENRE_FACES[slug]
  if (known) return known
  const stamp = fallbackStamp.trim().slice(0, 12).toUpperCase()
  return { ...FALLBACK_FACE, stamp: stamp || FALLBACK_FACE.stamp }
}
