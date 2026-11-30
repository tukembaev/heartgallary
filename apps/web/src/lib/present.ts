import type { PackCard } from '@heartgallery/ui'

import type { Artwork, OpenedCard, Rarity } from '../api/types'

export const MISSING_IMAGE = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="50"><rect width="100%" height="100%" fill="#e7e0d2"/></svg>',
)}`

export function safeHttpUrl(value: string | null | undefined): string | null {
  if (!value) return null
  try {
    const url = new URL(value)
    if (url.protocol === 'http:' || url.protocol === 'https:') return url.toString()
  } catch {
    return null
  }
  return null
}

export function waitParts(seconds: number): { key: 'minutes' | 'hoursMinutes'; values: Record<string, number> } {
  const minutes = Math.max(1, Math.ceil(seconds / 60))
  if (minutes < 60) return { key: 'minutes', values: { count: minutes } }
  const hours = Math.floor(minutes / 60)
  return { key: 'hoursMinutes', values: { hours, minutes: minutes % 60 } }
}

const SQUARES_KEY = 'hg-daily-squares'

export function readSquares(): boolean[] {
  try {
    const raw = sessionStorage.getItem(SQUARES_KEY)
    const parsed: unknown = raw ? JSON.parse(raw) : []
    return Array.isArray(parsed) ? parsed.filter((item): item is boolean => typeof item === 'boolean') : []
  } catch {
    return []
  }
}

export function rememberSquare(correct: boolean): boolean[] {
  const next = [...readSquares(), correct]
  sessionStorage.setItem(SQUARES_KEY, JSON.stringify(next))
  return next
}

export function artworkAlt(
  artwork: Pick<Artwork, 'alt' | 'title' | 'artist'>,
  fallback: (values: { title: string; artist: string }) => string,
): string {
  if (artwork.alt.trim()) return artwork.alt.trim()
  if (!artwork.title && !artwork.artist) return ''
  return fallback({ title: artwork.title, artist: artwork.artist })
}

export function toPackCard(
  card: OpenedCard,
  text: {
    rarity: string
    alt: string
    artist: string
    year: string
    newLabel: string
    earlyLabel?: string
    duplicateText: string
  },
): PackCard {
  const shared = {
    id: card.id,
    imageUrl: card.artwork.imageUrl || MISSING_IMAGE,
    alt: text.alt,
    title: card.artwork.title,
    artist: card.artwork.artist || text.artist,
    year: card.artwork.year || text.year,
    rarity: card.artwork.rarity,
    rarityLabel: text.rarity,
    genreSlug: card.artwork.genreSlug,
  }
  if (card.isNew) {
    return { ...shared, badge: 'new', newLabel: card.early && text.earlyLabel ? text.earlyLabel : text.newLabel }
  }
  return { ...shared, badge: 'duplicate', duplicateText: text.duplicateText }
}

export function duplicateCaption(
  card: OpenedCard,
  line: (count: number, shards: number) => string,
  plain: string,
): string {
  if (card.count !== null && card.dismantleValue !== null) return line(card.count, card.dismantleValue)
  return plain
}

export const CRAFT_COST: Record<Rarity, number> = {
  common: 30,
  rare: 100,
  epic: 300,
  legendary: 900,
}

export function upcomingDays(count: number): string[] {
  const today = new Date()
  return Array.from({ length: count }, (_, index) => {
    const date = new Date(today)
    date.setDate(today.getDate() + index)
    const month = String(date.getMonth() + 1).padStart(2, '0')
    const day = String(date.getDate()).padStart(2, '0')
    return `${date.getFullYear()}-${month}-${day}`
  })
}
