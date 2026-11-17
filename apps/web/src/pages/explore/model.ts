import type { Artwork, GalleryCard } from '../../api/types'

export type Mode = 'gesture' | 'flop' | 'ramp'
export type Mark = 'like' | 'hunt'
export type MoodId = 'clear' | 'drama' | 'quiet' | 'light' | 'storm' | 'earth' | 'heat'
export type PeriodId = 'rebirth' | 'c17' | 'c18' | 'c19' | 'c20'

export type ExploreCard = {
  id: string
  artwork: Artwork
  ownersPercent: number | null
  period: PeriodId | null
  mood: MoodId | null
  fresh: boolean
}

export const MOODS: MoodId[] = ['clear', 'drama', 'quiet', 'light', 'storm', 'earth', 'heat']
export const PERIODS: PeriodId[] = ['rebirth', 'c17', 'c18', 'c19', 'c20']

const MOOD_BY_GENRE: Record<string, MoodId> = {
  renaissance: 'clear',
  baroque: 'drama',
  'dutch-golden-age': 'quiet',
  rococo: 'light',
  romanticism: 'storm',
  realism: 'earth',
  impressionism: 'light',
  'post-impressionism': 'heat',
}

export function genreKey(artwork: Artwork): string {
  return artwork.genreSlug || artwork.genreId || artwork.genreName || ''
}

export function firstYear(value: string): number | null {
  const match = value.match(/\d{3,4}/)
  if (!match) return null
  const year = Number(match[0])
  if (!Number.isFinite(year) || year < 500 || year > 2100) return null
  return year
}

export function periodOf(artwork: Artwork): PeriodId | null {
  const year = firstYear(artwork.year)
  if (year !== null) {
    if (year < 1600) return 'rebirth'
    if (year < 1700) return 'c17'
    if (year < 1800) return 'c18'
    if (year < 1900) return 'c19'
    return 'c20'
  }
  const slug = artwork.genreSlug
  if (slug === 'renaissance') return 'rebirth'
  if (slug === 'baroque' || slug === 'dutch-golden-age') return 'c17'
  if (slug === 'rococo') return 'c18'
  if (
    slug === 'romanticism' ||
    slug === 'realism' ||
    slug === 'impressionism' ||
    slug === 'post-impressionism'
  ) {
    return 'c19'
  }
  return null
}

export function moodOf(artwork: Artwork): MoodId | null {
  const slug = artwork.genreSlug
  if (!slug) return null
  return MOOD_BY_GENRE[slug] ?? null
}

export function cardFromArtwork(artwork: Artwork, ownersPercent: number | null, fresh = false): ExploreCard {
  return {
    id: artwork.id,
    artwork,
    ownersPercent,
    period: periodOf(artwork),
    mood: moodOf(artwork),
    fresh,
  }
}

export function cardFromGallery(card: GalleryCard): ExploreCard {
  return cardFromArtwork(card.artwork, card.ownersPercent)
}

export function shuffle<T>(items: T[]): T[] {
  const next = [...items]
  for (let index = next.length - 1; index > 0; index -= 1) {
    const swap = Math.floor(Math.random() * (index + 1))
    const current = next[index] as T
    next[index] = next[swap] as T
    next[swap] = current
  }
  return next
}

export function mergeOrder(saved: string[] | null, ids: string[]): string[] {
  if (!saved || saved.length === 0) return shuffle(ids)
  const known = new Set(ids)
  const kept = saved.filter((id) => known.has(id))
  const extra = ids.filter((id) => !kept.includes(id))
  return extra.length > 0 ? [...kept, ...shuffle(extra)] : kept
}

export function matches(card: ExploreCard, genres: string[], periods: PeriodId[], moods: MoodId[]): boolean {
  if (genres.length > 0 && !genres.includes(genreKey(card.artwork))) return false
  if (periods.length > 0 && (!card.period || !periods.includes(card.period))) return false
  if (moods.length > 0 && (!card.mood || !moods.includes(card.mood))) return false
  return true
}

export function toggleValue<T>(list: T[], value: T): T[] {
  return list.includes(value) ? list.filter((item) => item !== value) : [...list, value]
}

export function isMode(value: unknown): value is Mode {
  return value === 'gesture' || value === 'flop' || value === 'ramp'
}

export function isMood(value: unknown): value is MoodId {
  return typeof value === 'string' && MOODS.includes(value as MoodId)
}

export function isPeriod(value: unknown): value is PeriodId {
  return typeof value === 'string' && PERIODS.includes(value as PeriodId)
}

export function motionMs(ms: number): number {
  if (typeof document === 'undefined') return ms
  if (document.documentElement.dataset.reduceMotion === 'true') return 0
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return 0
  return ms
}
