import { ApiError } from './errors'
import type {
  AdminArtwork,
  AdminDay,
  AdminReport,
  AnswerResult,
  Artwork,
  ClaimResult,
  CollectionCard,
  CollectionGenre,
  GalleryCard,
  GalleryStyle,
  WorldGallery,
  AccessInfo,
  AccessHint,
  AccessTier,
  ArtworkNote,
  ArtistRef,
  EncyclopediaArtist,
  EncyclopediaArtwork,
  EncyclopediaGenre,
  Friend,
  FriendsView,
  GenreRef,
  CollectorCard,
  HomeView,
  Mastery,
  MuseumView,
  NamedRef,
  OpenedCard,
  PackOdds,
  PackOpenResult,
  ShopOffers,
  Privacy,
  Profile,
  Question,
  QuestionMode,
  TaskKind,
  Rarity,
  PathClaim,
  PathCredit,
  PathDetail,
  PathEnergy,
  PathMapTheme,
  PathAttempt,
  PathAttemptResult,
  PathNodeDetail,
  PathNodeKind,
  PathNodeStatus,
  PathPreview,
  PathTask,
  PathTaskChoice,
  UnlockedWork,
  PathRewardKind,
  PathSummary,
  PathTestResult,
  DailyQuestsView,
  QuestClaim,
  StyleSummary,
  StyleOpenResult,
  StylePatchResult,
  CalibrateResult,
  DismantleResult,
  MeltResult,
} from './types'

const RARITIES: readonly Rarity[] = ['common', 'rare', 'epic', 'legendary']
const MODES: readonly QuestionMode[] = [
  'style',
  'older_younger',
  'odd_one_out',
  'daily_genre',
  'daily_era',
  'daily_region',
  'bonus_author',
  'bonus_title',
  'trail',
]
const MASTERIES: readonly Mastery[] = ['seen', 'recognized', 'known', 'master']

export function asRecord(value: unknown): Record<string, unknown> | null {
  if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
    return value as Record<string, unknown>
  }
  return null
}

function pickString(source: Record<string, unknown> | null, keys: string[]): string | null {
  if (!source) return null
  for (const key of keys) {
    const value = source[key]
    if (typeof value === 'string' && value.trim()) return value.trim()
    if (typeof value === 'number' && Number.isFinite(value)) return String(value)
  }
  return null
}

function pickStringList(source: Record<string, unknown> | null, keys: string[]): string[] {
  if (!source) return []
  for (const key of keys) {
    const value = source[key]
    if (!Array.isArray(value)) continue
    return value.flatMap((item) => (typeof item === 'string' && item.trim() ? [item.trim()] : []))
  }
  return []
}

function pickNumber(source: Record<string, unknown> | null, keys: string[]): number | null {
  if (!source) return null
  for (const key of keys) {
    const value = source[key]
    if (typeof value === 'number' && Number.isFinite(value)) return value
    if (typeof value === 'string' && value.trim() && Number.isFinite(Number(value))) return Number(value)
  }
  return null
}

function pickBool(source: Record<string, unknown> | null, keys: string[]): boolean | null {
  if (!source) return null
  for (const key of keys) {
    if (typeof source[key] === 'boolean') return source[key] as boolean
  }
  return null
}

export function listFrom(payload: unknown, keys: string[]): unknown[] {
  if (Array.isArray(payload)) return payload
  const row = asRecord(payload)
  if (!row) return []
  for (const key of keys) {
    if (Array.isArray(row[key])) return row[key]
  }
  return []
}

function thumbPath(id: string | null): string {
  if (!id || !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(id)) return ''
  return `/media/images/${id}/thumb.jpg`
}

function mediaUrl(value: string | null): string {
  if (!value) return ''
  if (
    value.startsWith('data:') ||
    value.startsWith('blob:') ||
    value.startsWith('http://') ||
    value.startsWith('https://') ||
    value.startsWith('/')
  ) {
    return value
  }
  return `/media/${value.replace(/^\/+/, '')}`
}

function imageFrom(row: Record<string, unknown>): string {
  const direct = pickString(row, [
    'image_url',
    'imageUrl',
    'image',
    'thumb_url',
    'thumbnail',
    'src',
    'url',
  ])
  if (direct) return mediaUrl(direct)
  const images = row.images
  if (Array.isArray(images)) {
    const records = images.map(asRecord).filter((item): item is Record<string, unknown> => item !== null)
    const preferred =
      records.find((item) => pickString(item, ['role']) === 'medium') ??
      records.find((item) => pickString(item, ['role']) === 'thumb') ??
      records[0]
    if (preferred) {
      return mediaUrl(pickString(preferred, ['url', 'path', 'src']))
    }
  }
  return ''
}

export function parseRarity(value: unknown): Rarity {
  return typeof value === 'string' && RARITIES.includes(value as Rarity) ? (value as Rarity) : 'common'
}

function parseMode(value: unknown): QuestionMode | null {
  if (value === 'older' || value === 'older-younger') return 'older_younger'
  if (value === 'odd' || value === 'odd-one-out') return 'odd_one_out'
  if (typeof value === 'string' && MODES.includes(value as QuestionMode)) return value as QuestionMode
  return null
}

function parsePrivacy(value: unknown): Privacy {
  if (value === 'public' || value === 'everyone') return 'public'
  if (value === 'private' || value === 'only_me' || value === 'me') return 'private'
  return 'friends'
}

function parseMastery(value: unknown): Mastery | null {
  return typeof value === 'string' && MASTERIES.includes(value as Mastery) ? (value as Mastery) : null
}

function yearOf(row: Record<string, unknown>): string {
  const direct = pickString(row, ['year', 'year_label', 'date'])
  if (direct) return direct
  const start = pickNumber(row, ['year_start', 'yearStart'])
  const end = pickNumber(row, ['year_end', 'yearEnd'])
  if (start !== null && end !== null && start !== end) return `${start}–${end}`
  if (start !== null) return String(start)
  if (end !== null) return String(end)
  return ''
}

function artistOf(row: Record<string, unknown>): { name: string; id: string | null } {
  const nested = asRecord(row.artist)
  const name =
    pickString(row, ['artist_name', 'artist_name_ru', 'artist']) ??
    pickString(nested, ['name_ru', 'name', 'title']) ??
    ''
  const id = pickString(nested, ['id', 'artist_id']) ?? pickString(row, ['artist_id'])
  return { name: name === '[object Object]' ? '' : name, id }
}

function genreOf(row: Record<string, unknown>): { id: string | null; slug: string | null; name: string | null } {
  const nested = asRecord(row.genre)
  return {
    id: pickString(nested, ['id']) ?? pickString(row, ['genre_id']),
    slug: pickString(nested, ['slug']) ?? pickString(row, ['genre_slug', 'genre']),
    name: pickString(nested, ['name_ru', 'name']) ?? pickString(row, ['genre_name']),
  }
}

export function parseArtwork(value: unknown): Artwork | null {
  const row = asRecord(value)
  if (!row) return null
  const nested = asRecord(row.artwork)
  const source = nested ?? row
  const id =
    pickString(source, ['artwork_id']) ??
    pickString(row, ['artwork_id']) ??
    pickString(source, ['id']) ??
    pickString(row, ['id'])
  const title = pickString(source, ['title_ru', 'title', 'name']) ?? ''
  if (!id && !title) return null
  const artist = artistOf(source)
  const genre = genreOf(source)
  const museum = asRecord(source.museum)
  const artworkId = id ?? title
  return {
    id: artworkId,
    title,
    artist: artist.name,
    artistId: artist.id,
    year: yearOf(source),
    imageUrl: imageFrom(source) || imageFrom(row) || thumbPath(artworkId),
    alt: pickString(source, ['alt', 'alt_ru', 'image_alt']) ?? '',
    rarity: parseRarity(source.rarity ?? row.rarity),
    genreId: genre.id,
    genreSlug: genre.slug,
    genreName: genre.name,
    museum:
      pickString(source, ['museum_name', 'museum']) ??
      pickString(museum, ['name', 'museum_name']) ??
      pickString(asRecord(source.source), ['museum_name', 'name']),
    license: pickString(source, ['license', 'licence']),
    sourceUrl: pickString(source, ['source_url', 'sourceUrl', 'homepage']),
    owned: pickBool(row, ['owned', 'in_collection']) ?? pickBool(source, ['owned', 'in_collection']),
    unlocked: pickBool(row, ['unlocked']) ?? pickBool(source, ['unlocked']),
    description: pickString(source, ['description_ru', 'description', 'summary']),
    fame: pickNumber(source, ['fame_score', 'fame']) ?? pickNumber(row, ['fame_score', 'fame']),
  }
}

function artworksFrom(row: Record<string, unknown>, keys: string[]): Artwork[] {
  const found = new Map<string, Artwork>()
  for (const key of keys) {
    const value = row[key]
    const list = Array.isArray(value) ? value : value ? [value] : []
    for (const item of list) {
      const artwork = parseArtwork(item)
      if (artwork) found.set(artwork.id, artwork)
    }
  }
  return [...found.values()]
}

function tagsFrom(value: unknown): { slug: string; kind: string; name: string }[] {
  if (!Array.isArray(value)) return []
  const found = new Map<string, { slug: string; kind: string; name: string }>()
  for (const item of value) {
    const row = asRecord(item)
    if (!row) continue
    const name = pickString(row, ['name_ru', 'name']) ?? ''
    if (!name) continue
    const slug = pickString(row, ['slug']) ?? name
    found.set(slug, { slug, kind: pickString(row, ['kind']) ?? '', name })
  }
  return [...found.values()]
}

function stringsFrom(value: unknown): string[] {
  if (!Array.isArray(value)) {
    const text = typeof value === 'string' ? value.trim() : ''
    return text ? [text] : []
  }
  return value
    .map((item) => {
      if (typeof item === 'string') return item.trim()
      const row = asRecord(item)
      return pickString(row, ['text', 'title', 'name', 'trait', 'label']) ?? ''
    })
    .filter((item) => item.length > 0)
}

export function parseProfile(payload: unknown): Profile {
  const root = asRecord(payload) ?? {}
  const profile = asRecord(root.profile) ?? root
  const user = asRecord(root.user) ?? profile
  const energy = asRecord(root.energy) ?? asRecord(profile.energy)
  const balances = asRecord(root.balances) ?? asRecord(root.wallet) ?? root
  return {
    userId: pickString(user, ['user_id', 'id']) ?? pickString(profile, ['user_id', 'id']) ?? '',
    nickname: pickString(profile, ['nickname', 'nick']) ?? pickString(user, ['nickname']) ?? '',
    isGuest: pickBool(profile, ['is_guest', 'isGuest']) ?? pickBool(user, ['is_guest']) ?? true,
    role: pickString(user, ['role']) ?? pickString(profile, ['role']) ?? 'player',
    privacy: parsePrivacy(profile.privacy ?? user.privacy),
    locale: pickString(profile, ['locale']) ?? 'ru',
    reduceMotion: pickBool(profile, ['reduce_motion', 'reduceMotion']) ?? false,
    notifyDaily: pickBool(profile, ['notify_daily', 'notifyDaily']) ?? true,
    notifyReview: pickBool(profile, ['notify_review', 'notifyReview']) ?? true,
    analyticsConsent: pickBool(profile, ['analytics_consent', 'analyticsConsent']) ?? false,
    streak: pickNumber(profile, ['streak_count', 'streak']) ?? pickNumber(root, ['streak']) ?? 0,
    avatarCardId: pickString(profile, ['avatar_card_id', 'avatarCardId']),
    energy: pickNumber(energy, ['amount', 'energy']) ?? pickNumber(root, ['energy']) ?? 0,
    energyMax: pickNumber(energy, ['max']) ?? pickNumber(root, ['energy_max']) ?? 20,
    nextEnergySeconds:
      pickNumber(energy, ['next_in_seconds', 'next_regen_seconds', 'next_seconds']) ??
      pickNumber(root, ['next_energy_seconds']),
    coins: pickNumber(balances, ['coins']) ?? pickNumber(root, ['coins']) ?? 0,
    shards: pickNumber(balances, ['shards']) ?? pickNumber(root, ['shards']) ?? 0,
  }
}

function parseDaily(value: unknown): HomeView['daily'] {
  let row = asRecord(value)
  if (!row) return null
  const wrapped = asRecord(row.daily_challenge) ?? asRecord(row.daily) ?? asRecord(row.picture_of_the_day)
  if (wrapped && !pickString(row, ['title_ru', 'title', 'artwork_id']) && !asRecord(row.artwork)) {
    row = wrapped
  }
  const artwork = parseArtwork(row.artwork ?? row.picture ?? row)
  const hasSignal =
    artwork !== null ||
    pickBool(row, ['answered', 'completed', 'claimed']) !== null ||
    pickString(row, ['day', 'date']) !== null
  if (!hasSignal) return null
  return {
    artwork,
    answered: pickBool(row, ['answered', 'completed', 'picture_answered']) ?? false,
    claimed: pickBool(row, ['claimed']) ?? false,
    streak: pickNumber(row, ['streak', 'streak_count']) ?? 0,
  }
}

function parseTaskKind(value: unknown, mode: QuestionMode | null): TaskKind | null {
  if (mode) return mode
  if (value === 'review' || value === 'claim') return value
  return null
}

function parseTasks(root: Record<string, unknown>): HomeView['tasks'] {
  return listFrom(root, ['tasks', 'today', 'task_list']).flatMap((item, index) => {
    const row = asRecord(item)
    if (!row) return []
    const mode = parseMode(row.mode)
    const id = pickString(row, ['id']) ?? mode ?? String(index)
    const kind = parseTaskKind(row.mode ?? row.kind ?? id, mode)
    const label = pickString(row, ['label', 'title', 'name']) ?? ''
    if (!label && !kind) return []
    const coinsMin = pickNumber(row, ['coins_min', 'coinsMin']) ?? 0
    const coinsMax = pickNumber(row, ['coins_max', 'coinsMax', 'coins']) ?? coinsMin
    return [
      {
        id,
        label,
        done: pickBool(row, ['done', 'completed']) ?? false,
        mode,
        kind,
        coinsMin,
        coinsMax,
        shards: pickNumber(row, ['shards']) ?? 0,
        count: pickNumber(row, ['count']) ?? 1,
      },
    ]
  })
}

function parseCollectors(root: Record<string, unknown>): CollectorCard[] {
  return listFrom(root, ['collectors', 'collections']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const userId = pickString(row, ['user_id', 'userId', 'id'])
    const nickname = pickString(row, ['nickname', 'name'])
    if (!userId || !nickname) return []
    return [
      {
        userId,
        nickname,
        owned: pickNumber(row, ['owned', 'cards']) ?? 0,
        total: pickNumber(row, ['total', 'catalog']) ?? 0,
        legendary: pickNumber(row, ['legendary', 'legends']) ?? 0,
        imageUrl: imageFrom(row),
        genreName: pickString(row, ['genre_name', 'genreName', 'genre']) ?? '',
      },
    ]
  })
}

export function parseHome(payload: unknown): HomeView {
  const root = asRecord(payload) ?? {}
  const energy = asRecord(root.energy)
  const balances = asRecord(root.balances) ?? root
  const reviews = asRecord(root.reviews) ?? asRecord(root.reviews_due)
  const daily = parseDaily(root.daily ?? root.daily_challenge ?? root.picture_of_the_day ?? root.picture)
  const rootStreak = pickNumber(root, ['streak_count', 'streak'])
  if (daily && daily.streak === 0 && rootStreak) daily.streak = rootStreak
  return {
    energy: pickNumber(energy, ['amount']) ?? pickNumber(root, ['energy']) ?? 0,
    energyMax: pickNumber(energy, ['max']) ?? 20,
    nextEnergySeconds: pickNumber(energy, ['next_in_seconds', 'next_regen_seconds']),
    coins: pickNumber(balances, ['coins']) ?? 0,
    shards: pickNumber(balances, ['shards']) ?? 0,
    daily,
    reviewsDue: pickNumber(reviews, ['count', 'due']) ?? pickNumber(root, ['reviews_due', 'reviews']) ?? 0,
    tasks: parseTasks(root),
    collectors: parseCollectors(root),
  }
}

export function parseDailyView(payload: unknown): NonNullable<HomeView['daily']> {
  return (
    parseDaily(payload) ?? {
      artwork: parseArtwork(payload),
      answered: false,
      claimed: false,
      streak: 0,
    }
  )
}

function optionsFrom(row: Record<string, unknown>): Question['options'] {
  const raw = row.options ?? row.choices ?? row.variants
  if (!Array.isArray(raw)) return []
  return raw.flatMap((item, index) => {
    if (typeof item === 'string' && item.trim()) return [{ id: String(index), label: item.trim() }]
    const record = asRecord(item)
    if (!record) return []
    const id = pickString(record, ['id', 'value', 'artwork_id']) ?? String(index)
    const label = pickString(record, ['label', 'text', 'title_ru', 'title', 'name']) ?? id
    return [{ id, label }]
  })
}

export function parseQuestion(payload: unknown): Question {
  const row = asRecord(payload)
  if (!row) throw new ApiError(200, 'invalid')
  const nested = asRecord(row.question) ?? row
  const id = pickString(nested, ['question_id', 'id'])
  if (!id) throw new ApiError(200, 'invalid')
  const mode = parseMode(nested.mode) ?? 'style'
  let options = optionsFrom(nested)
  const artworks = artworksFrom(nested, ['artworks', 'images', 'artwork', 'works'])
  if (options.length === 0 && (mode === 'older_younger' || mode === 'odd_one_out') && artworks.length >= 2) {
    options = artworks.slice(0, 4).map((artwork, index) => ({ id: artwork.id, label: String(index + 1) }))
  }
  const inputRaw = pickString(nested, ['input', 'answer_type', 'field'])
  const input =
    inputRaw === 'author' || inputRaw === 'title'
      ? inputRaw
      : mode === 'bonus_author'
        ? 'author'
        : mode === 'bonus_title'
          ? 'title'
          : null
  return {
    id,
    mode,
    prompt: pickString(nested, ['prompt', 'text', 'question', 'title']) ?? '',
    review: pickBool(nested, ['review', 'repetition', 'is_review']) ?? false,
    practice: pickBool(nested, ['practice', 'free_practice']) ?? false,
    artworks,
    options,
    input: options.length > 0 ? null : input,
  }
}

export function parseAnswer(payload: unknown): AnswerResult {
  const row = asRecord(payload)
  if (!row) throw new ApiError(200, 'invalid')
  const correct = pickBool(row, ['correct', 'ok', 'accepted'])
  if (correct === null) throw new ApiError(200, 'invalid')
  const reward = asRecord(row.reward)
  return {
    correct,
    correctOptionId: pickString(row, ['correct_option_id', 'correct_choice_id', 'correct_id']),
    explanation: pickString(row, ['explanation', 'explanation_ru', 'review', 'body']) ?? '',
    artworkId: pickString(row, ['artwork_id', 'encyclopedia_artwork_id']) ?? parseArtwork(row.artwork)?.id ?? null,
    coins: pickNumber(reward, ['coins']) ?? pickNumber(row, ['coins_awarded', 'reward_coins']),
    shards: pickNumber(reward, ['shards']) ?? pickNumber(row, ['shards_awarded', 'reward_shards']),
    practice: pickBool(row, ['practice', 'free_practice']) ?? false,
    nextMode: parseMode(row.next_mode ?? row.nextMode),
  }
}

function parseGenreRef(value: unknown): GenreRef | null {
  const row = asRecord(value)
  if (!row) return null
  const name = pickString(row, ['name_ru', 'name', 'title']) ?? ''
  const slug = pickString(row, ['slug']) ?? pickString(row, ['id']) ?? name
  if (!slug && !name) return null
  return {
    id: pickString(row, ['id']) ?? '',
    slug,
    name: name || slug,
    owned: pickNumber(row, ['owned', 'owned_count', 'have']) ?? 0,
    opened: pickNumber(row, ['opened', 'opened_count']) ?? 0,
    total: pickNumber(row, ['total', 'total_count', 'n']) ?? 0,
  }
}

function percent(value: number): number {
  if (value > 0 && value <= 1) return Math.round(value * 1000) / 10
  return value
}

function rarityPoints(value: unknown): PackOdds['points'] {
  const row = asRecord(value)
  return {
    common: pickNumber(row, ['common']),
    rare: pickNumber(row, ['rare']),
    epic: pickNumber(row, ['epic']),
    legendary: pickNumber(row, ['legendary']),
  }
}

export function parsePackOdds(payload: unknown): PackOdds {
  const root = asRecord(payload) ?? {}
  const odds = asRecord(root.odds) ?? root
  const pity = asRecord(root.pity) ?? {}
  const player = asRecord(root.player) ?? {}
  const packs = asRecord(root.packs) ?? {}
  return {
    common: percent(pickNumber(odds, ['common']) ?? 0),
    rare: percent(pickNumber(odds, ['rare']) ?? 0),
    epic: percent(pickNumber(odds, ['epic']) ?? 0),
    legendary: percent(pickNumber(odds, ['legendary']) ?? 0),
    epicEvery: pickNumber(pity, ['epic_every', 'epicEvery']),
    legendEvery: pickNumber(pity, ['legend_every', 'legendEvery']),
    packsSinceEpic: pickNumber(player, ['packs_since_epic', 'since_epic']) ?? pickNumber(pity, ['packs_since_epic']) ?? 0,
    packsSinceLegend:
      pickNumber(player, ['packs_since_legend', 'since_legend']) ?? pickNumber(pity, ['packs_since_legend']) ?? 0,
    genreCost: pickNumber(packs, ['genre_cost', 'cost']),
    genreSize: pickNumber(packs, ['genre_size', 'size']),
    points: rarityPoints(root.points),
    genres: listFrom(root, ['genres']).flatMap((item) => {
      const genre = parseGenreRef(item)
      return genre ? [genre] : []
    }),
  }
}

function parseOpenedCard(value: unknown, index: number): OpenedCard | null {
  const row = asRecord(value)
  if (!row) return null
  const artwork = parseArtwork(row.artwork ?? row)
  if (!artwork) return null
  const shards = pickNumber(row, ['shards', 'shard_reward', 'duplicate_shards']) ?? 0
  const flagged = pickBool(row, ['is_new', 'new', 'isNew'])
  const duplicate = pickBool(row, ['duplicate', 'is_duplicate'])
  const isNew = flagged ?? (duplicate === null ? shards <= 0 : !duplicate)
  return {
    id: pickString(row, ['card_id', 'id']) ?? `${artwork.id}-${index}`,
    isNew,
    early: pickBool(row, ['early']) ?? false,
    shards,
    count: pickNumber(row, ['count', 'copies']),
    dismantleValue: pickNumber(row, ['dismantle_value', 'dismantleValue']),
    artwork,
  }
}

export function parseShopOffers(payload: unknown): ShopOffers {
  const root = asRecord(payload) ?? {}
  return {
    endsAt: pickString(root, ['ends_at', 'endsAt']) ?? '',
    items: listFrom(root, ['items', 'offers']).flatMap((item) => {
      const row = asRecord(item)
      const artwork = parseArtwork(item)
      const price = pickNumber(row, ['price', 'cost'])
      if (!artwork || price === null) return []
      return [{ artwork, price }]
    }),
  }
}

export function parsePackOpen(payload: unknown): PackOpenResult {
  const root = asRecord(payload) ?? {}
  const pity = asRecord(root.pity)
  return {
    cards: listFrom(root, ['cards', 'results', 'artworks']).flatMap((item, index) => {
      const card = parseOpenedCard(item, index)
      return card ? [card] : []
    }),
    coins: pickNumber(root, ['coins', 'balance_coins']),
    shards: pickNumber(root, ['shards', 'balance_shards']),
    pity: pity
      ? {
          packsSinceEpic: pickNumber(pity, ['packs_since_epic']) ?? 0,
          packsSinceLegend: pickNumber(pity, ['packs_since_legend']) ?? 0,
          epicEvery: pickNumber(pity, ['epic_every']),
          legendEvery: pickNumber(pity, ['legend_every']),
        }
      : null,
  }
}

export function parseClaim(payload: unknown): ClaimResult {
  const root = asRecord(payload) ?? {}
  const gift = asRecord(root.gift)
  const opened = parsePackOpen(gift ?? payload)
  const reward = asRecord(root.reward)
  return {
    coins: pickNumber(reward, ['coins']) ?? pickNumber(root, ['coins_awarded']) ?? opened.coins,
    shards: pickNumber(reward, ['shards']) ?? pickNumber(root, ['shards_awarded']) ?? opened.shards,
    cards: opened.cards,
    streak: pickNumber(root, ['streak', 'streak_count']),
  }
}

function parseCollectionCard(value: unknown): CollectionCard | null {
  const row = asRecord(value)
  if (!row) return null
  const artwork = parseArtwork(row.artwork ?? row)
  if (!artwork) return null
  const paintingId = pickString(row, ['artwork_id']) ?? pickString(asRecord(row.artwork), ['artwork_id', 'id'])
  if (paintingId) artwork.id = paintingId
  if (!artwork.imageUrl) artwork.imageUrl = thumbPath(artwork.id)
  const cardId = pickString(row, ['card_id']) ?? (paintingId ? pickString(row, ['id']) : null)
  const owned = pickBool(row, ['owned', 'in_collection']) ?? artwork.owned ?? cardId !== null
  return {
    cardId,
    count: pickNumber(row, ['count', 'copies']) ?? (owned ? 1 : 0),
    extras: pickNumber(row, ['extras']),
    dismantleValue: pickNumber(row, ['dismantle_value', 'dismantleValue']),
    mastery: parseMastery(row.mastery ?? row.mastery_level),
    owned,
    craftCost: pickNumber(row, ['craft_cost', 'cost']),
    access: parseAccess(row.access),
    artwork,
  }
}

function parseGalleryStyle(value: unknown): GalleryStyle | null {
  const row = asRecord(value)
  if (!row) return null
  const slug = pickString(row, ['slug']) ?? ''
  const name = pickString(row, ['name_ru', 'name']) ?? ''
  const id = pickString(row, ['id']) ?? slug
  if (!slug || !name) return null
  return { id, slug, name }
}

function parseGalleryCard(value: unknown): GalleryCard | null {
  const row = asRecord(value)
  if (!row) return null
  const artwork = parseArtwork(row.artwork ?? row)
  if (!artwork) return null
  const paintingId = pickString(row, ['artwork_id']) ?? artwork.id
  artwork.id = paintingId
  if (!artwork.imageUrl) artwork.imageUrl = thumbPath(artwork.id)
  const owned = pickBool(row, ['owned', 'in_collection']) ?? artwork.owned ?? false
  artwork.owned = owned
  const owners = pickNumber(row, ['owners', 'owner_count']) ?? 0
  const ownersPercent = pickNumber(row, ['owners_percent', 'ownersPercent', 'ownership_percent'])
  const hint = pickString(row, ['unlock_hint', 'unlockHint'])
  return {
    artwork,
    titleEn: pickString(row, ['title_en', 'titleEn']) ?? '',
    owned,
    unlocked: pickBool(row, ['unlocked']) ?? true,
    unlockHint: hint,
    count: pickNumber(row, ['count', 'copies']) ?? (owned ? 1 : 0),
    owners,
    ownersPercent:
      ownersPercent ??
      (owners > 0 ? Math.min(100, Math.round(owners)) : 0),
    access: parseAccess(row.access),
  }
}

export function parseWorldGallery(payload: unknown): WorldGallery {
  const root = asRecord(payload) ?? {}
  const styles = listFrom(root, ['styles', 'genres']).flatMap((item) => {
    const style = parseGalleryStyle(item)
    return style ? [style] : []
  })
  const cards = listFrom(root, ['cards', 'artworks', 'items']).flatMap((item) => {
    const card = parseGalleryCard(item)
    return card ? [card] : []
  })
  if (styles.length === 0) {
    const seen = new Set<string>()
    for (const card of cards) {
      const slug = card.artwork.genreSlug
      const name = card.artwork.genreName
      if (!slug || !name || seen.has(slug)) continue
      seen.add(slug)
      styles.push({ id: card.artwork.genreId || slug, slug, name })
    }
  }
  return {
    players: pickNumber(root, ['players', 'users']) ?? 0,
    styles,
    cards,
  }
}

export function parseCollection(payload: unknown): GenreRef[] {
  return listFrom(payload, ['genres', 'collections', 'items']).flatMap((item) => {
    const genre = parseGenreRef(item)
    return genre ? [genre] : []
  })
}

export function parseCollectionGenre(payload: unknown, slug: string): CollectionGenre {
  const root = asRecord(payload) ?? {}
  const genre = parseGenreRef(root.genre ?? root) ?? {
    id: '',
    slug,
    name: slug,
    owned: 0,
    opened: 0,
    total: 0,
  }
  const items = listFrom(root, ['items', 'cards', 'artworks', 'works']).flatMap((item) => {
    const card = parseCollectionCard(item)
    return card ? [card] : []
  })
  const ready = asRecord(root.melt_ready)
  const recipe = asRecord(root.melt_recipe)
  return {
    ...genre,
    slug: genre.slug || slug,
    shards: pickNumber(root, ['shards']),
    knownCount: pickNumber(root, ['known_count', 'known']) ?? 0,
    knownRequired: pickNumber(root, ['known_required', 'legend_known_required']),
    meltReady: {
      common: pickBool(ready, ['common']) ?? false,
      rare: pickBool(ready, ['rare']) ?? false,
    },
    meltRecipe: {
      commonExtras: pickNumber(recipe, ['common_extras', 'commonExtras']),
      rareExtras: pickNumber(recipe, ['rare_extras', 'rareExtras']),
    },
    items,
  }
}

function namedFrom(value: unknown): NamedRef | null {
  const row = asRecord(value)
  if (!row) return null
  const name = pickString(row, ['name_ru', 'name', 'title', 'title_ru']) ?? ''
  const id = pickString(row, ['id', 'slug']) ?? ''
  if (!id && !name) return null
  return { id: id || name, name: name || id, slug: pickString(row, ['slug']) }
}

const ACCESS_TIERS: readonly AccessTier[] = ['teaser', 'basic', 'full']
const ACCESS_HINTS: readonly AccessHint[] = ['style_closed', 'find_in_packs', 'depth_locked']

export function parseAccess(value: unknown): AccessInfo | null {
  const row = asRecord(value)
  if (!row) return null
  const tier = pickString(row, ['tier'])
  if (!tier || !ACCESS_TIERS.includes(tier as AccessTier)) return null
  const hint = pickString(row, ['hint'])
  return {
    tier: tier as AccessTier,
    reason: pickString(row, ['reason']) ?? '',
    style: pickString(row, ['style']),
    requiredLevel: pickNumber(row, ['required_level', 'requiredLevel']) ?? 0,
    currentLevel: pickNumber(row, ['current_level', 'currentLevel']) ?? 0,
    hint: hint && ACCESS_HINTS.includes(hint as AccessHint) ? (hint as AccessHint) : null,
  }
}

export function parseNote(payload: unknown): ArtworkNote {
  const root = asRecord(payload)
  const row = asRecord(root?.note) ?? root
  const id = pickString(row, ['id']) ?? ''
  const body = pickString(row, ['body', 'text']) ?? ''
  const kind = pickString(row, ['kind'])
  if (!id || !body || (kind !== 'marker' && kind !== 'comment')) throw new ApiError(200, 'invalid')
  return {
    id,
    kind,
    x: pickNumber(row, ['x']),
    y: pickNumber(row, ['y']),
    body,
    createdAt: pickString(row, ['created_at', 'createdAt']) ?? '',
    updatedAt: pickString(row, ['updated_at', 'updatedAt']) ?? '',
  }
}

export function parseNotes(payload: unknown): ArtworkNote[] {
  return listFrom(payload, ['notes', 'items']).flatMap((item) => {
    try {
      return [parseNote(item)]
    } catch {
      return []
    }
  })
}

export function parseEncyclopediaArtwork(payload: unknown): EncyclopediaArtwork {
  const root = asRecord(payload) ?? {}
  const artwork = parseArtwork(root.artwork ?? root)
  if (!artwork) throw new ApiError(200, 'invalid')
  const access = parseAccess(root.access)
  const teaser = access?.tier === 'teaser'
  const basic = access?.tier === 'basic'
  return {
    ...artwork,
    year: teaser ? '' : artwork.year,
    fame: teaser || basic ? null : artwork.fame,
    description: teaser ? null : (artwork.description ?? pickString(root, ['description_ru', 'description'])),
    medium: teaser
      ? null
      : (pickString(root, ['medium_ru', 'medium']) ?? pickString(asRecord(root.artwork), ['medium_ru', 'medium'])),
    dimensions: teaser ? null : (pickString(root, ['dimensions']) ?? pickString(asRecord(root.artwork), ['dimensions'])),
    look: teaser ? [] : stringsFrom(root.look ?? root.observations ?? root.watch),
    facts: teaser ? [] : stringsFrom(root.facts),
    similar: teaser ? [] : artworksFrom(root, ['similar', 'related_artworks']),
    artistWorks: teaser ? [] : artworksFrom(root, ['artist_works', 'other_works']),
    tags: teaser || access?.tier === 'basic' ? [] : tagsFrom(root.tags),
    aliases: teaser || access?.tier === 'basic' ? [] : stringsFrom(root.aliases),
    owned: teaser ? null : (pickBool(root, ['owned', 'in_collection']) ?? artwork.owned),
    access,
  }
}

function artistRefFrom(value: unknown): ArtistRef | null {
  const row = asRecord(value)
  if (!row) return null
  const name = pickString(row, ['name_ru', 'name', 'title']) ?? ''
  const id = pickString(row, ['id']) ?? ''
  if (!id && !name) return null
  return {
    id: id || name,
    name: name || id,
    qid: pickString(row, ['wikidata_qid', 'qid']),
    birth: pickString(row, ['birth_year', 'birth']),
    death: pickString(row, ['death_year', 'death']),
  }
}

export function parseArtistRefs(payload: unknown): ArtistRef[] {
  return listFrom(payload, ['artists', 'items']).flatMap((item) => {
    const artist = artistRefFrom(item)
    return artist ? [artist] : []
  })
}

export function parseEncyclopediaArtist(payload: unknown): EncyclopediaArtist {
  const root = asRecord(payload) ?? {}
  const artist = asRecord(root.artist) ?? root
  const id = pickString(artist, ['id']) ?? ''
  const name = pickString(artist, ['name_ru', 'name']) ?? ''
  if (!id && !name) throw new ApiError(200, 'invalid')
  const artworks = artworksFrom(root, ['artworks', 'works'])
  const ownedFlag = artworks.filter((item) => item.owned).length
  return {
    id: id || name,
    name: name || id,
    nameEn: pickString(artist, ['name_en', 'nameEn']),
    bio: pickString(artist, ['bio_ru', 'bio', 'description']),
    birth: pickString(artist, ['birth_year', 'birth']),
    death: pickString(artist, ['death_year', 'death']),
    qid: pickString(artist, ['wikidata_qid', 'qid']),
    favorite: pickBool(root, ['favorite']) ?? pickBool(artist, ['favorite']) ?? false,
    owned: pickNumber(root, ['owned', 'owned_count']) ?? ownedFlag,
    opened: pickNumber(root, ['opened', 'opened_count']) ?? artworks.length,
    genres: listFrom(root, ['genres']).flatMap((item) => {
      const named = namedFrom(item)
      return named ? [named] : []
    }),
    museums: stringsFrom(root.museums),
    artworks,
    similar: listFrom(root, ['similar', 'related', 'related_artists']).flatMap((item) => {
      const person = artistRefFrom(item)
      return person ? [person] : []
    }),
    hidden: pickNumber(root, ['hidden']) ?? 0,
  }
}

export function parseEncyclopediaGenre(payload: unknown): EncyclopediaGenre {
  const root = asRecord(payload) ?? {}
  const genre = asRecord(root.genre) ?? root
  const name = pickString(genre, ['name_ru', 'name']) ?? ''
  const slug = pickString(genre, ['slug']) ?? ''
  const id = pickString(genre, ['id']) ?? ''
  if (!id && !slug && !name) throw new ApiError(200, 'invalid')
  return {
    id: id || slug || name,
    slug: slug || id,
    name: name || slug || id,
    description: pickString(genre, ['description_ru', 'description']),
    era: pickString(genre, ['era_ru', 'era']),
    traits: stringsFrom(genre.visual_traits ?? genre.traits ?? root.traits),
    authors: listFrom(root, ['authors', 'artists']).flatMap((item) => {
      const named = namedFrom(item)
      return named ? [named] : []
    }),
    artworks: artworksFrom(root, ['artworks', 'works']),
    owned: pickNumber(root, ['owned', 'owned_count']),
    opened: pickNumber(root, ['opened']),
    total: pickNumber(root, ['total', 'total_count']),
    hidden: pickNumber(root, ['hidden']),
  }
}

export function parseFriends(payload: unknown): FriendsView {
  const root = asRecord(payload) ?? {}
  const people = listFrom(root, ['friends', 'people', 'items']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const profile = asRecord(row.profile) ?? asRecord(row.user) ?? row
    const userId = pickString(row, ['user_id', 'friend_id', 'id']) ?? pickString(profile, ['user_id', 'id']) ?? ''
    const nickname = pickString(profile, ['nickname', 'nick']) ?? pickString(row, ['nickname']) ?? ''
    if (!userId && !nickname) return []
    const status = pickString(row, ['status']) === 'accepted' ? 'accepted' : 'pending'
    const friend: Friend = {
      userId: userId || nickname,
      nickname: nickname || userId,
      status,
      incoming: pickBool(row, ['incoming', 'inbound']) ?? false,
    }
    return [friend]
  })
  return {
    inviteCode: pickString(root, ['invite_code', 'code', 'invite']),
    people,
  }
}

function emptyMastery(): Record<Mastery, number> {
  return { seen: 0, recognized: 0, known: 0, master: 0 }
}

export function parseMuseum(payload: unknown): MuseumView {
  const root = asRecord(payload) ?? {}
  const profile = asRecord(root.profile) ?? root
  const slotsSource = listFrom(root, ['slots', 'museum_slots'])
  const slots: MuseumView['slots'] = [null, null, null, null, null]
  if (slotsSource.length === 0) {
    for (let index = 0; index < 5; index += 1) slots[index] = null
  }
  for (const item of slotsSource) {
    const row = asRecord(item)
    if (!row) continue
    const slotNumber = pickNumber(row, ['slot', 'index']) ?? 0
    const index = slotNumber >= 1 && slotNumber <= 5 ? slotNumber - 1 : slots.findIndex((slot) => slot === null)
    if (index < 0 || index > 4) continue
    const artwork = parseArtwork(row.artwork ?? row.card ?? row)
    const cardId = pickString(row, ['card_id']) ?? pickString(asRecord(row.card), ['id', 'card_id'])
    slots[index] = artwork && cardId ? { cardId, artwork } : null
  }
  const stats = asRecord(root.stats) ?? root
  const masteryRow = asRecord(stats.mastery) ?? asRecord(root.mastery)
  const mastery = emptyMastery()
  for (const level of MASTERIES) {
    mastery[level] = pickNumber(masteryRow, [level]) ?? 0
  }
  const avatarArt = parseArtwork(root.avatar ?? asRecord(profile.avatar))
  const avatarId = pickString(asRecord(root.avatar), ['card_id', 'id']) ?? pickString(profile, ['avatar_card_id'])
  const ownedCards = listFrom(root, ['owned_cards', 'cards']).flatMap((item) => {
    const card = parseCollectionCard(item)
    if (!card?.cardId || !card.owned) return []
    return [{ cardId: card.cardId, artwork: card.artwork }]
  })
  return {
    userId: pickString(root, ['user_id', 'id']) ?? pickString(profile, ['user_id']) ?? '',
    nickname: pickString(profile, ['nickname']) ?? pickString(root, ['nickname']) ?? '',
    privacy: parsePrivacy(profile.privacy ?? root.privacy),
    streak: pickNumber(profile, ['streak_count', 'streak']) ?? pickNumber(root, ['streak']) ?? 0,
    titles: stringsFrom(root.titles ?? profile.titles),
    packsOpened: pickNumber(stats, ['packs_opened', 'packs']) ?? 0,
    correctAnswers: pickNumber(stats, ['correct_answers', 'correct']) ?? 0,
    mastery,
    avatar: avatarArt && avatarId ? { cardId: avatarId, artwork: avatarArt } : null,
    slots,
    halls: listFrom(root, ['halls', 'genres']).flatMap((item) => {
      const genre = parseGenreRef(item)
      return genre ? [genre] : []
    }),
    hidden: pickBool(root, ['visible']) === false || pickBool(root, ['hidden', 'private']) === true,
    ownedCards,
    styles: Object.prototype.hasOwnProperty.call(root, 'styles') ? parseStyles(root) : null,
  }
}

export function parseAdminArtworks(payload: unknown): AdminArtwork[] {
  return listFrom(payload, ['artworks', 'items']).flatMap((item) => {
    const row = asRecord(item)
    const artwork = parseArtwork(item)
    if (!row || !artwork) return []
    return [
      {
        id: artwork.id,
        title: artwork.title,
        rarity: parseRarity(row.rarity ?? artwork.rarity),
        description: pickString(row, ['description_ru', 'description']) ?? artwork.description ?? '',
        published: pickBool(row, ['published']) ?? true,
        hidden: pickBool(row, ['hidden']) ?? false,
        depthLevel: pickNumber(row, ['depth_level', 'depthLevel']),
      },
    ]
  })
}

export function parseAdminDays(payload: unknown): AdminDay[] {
  return listFrom(payload, ['days', 'calendar', 'items']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const day = pickString(row, ['day', 'date'])
    if (!day) return []
    return [{ day, artworkId: pickString(row, ['artwork_id', 'artworkId']) ?? '' }]
  })
}

export function parseAdminReports(payload: unknown): AdminReport[] {
  return listFrom(payload, ['reports', 'items']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const id = pickString(row, ['id'])
    if (!id) return []
    return [
      {
        id,
        message: pickString(row, ['message', 'text']) ?? '',
        status: pickString(row, ['status']) ?? 'open',
        artworkId: pickString(row, ['artwork_id']),
      },
    ]
  })
}

const PATH_THEMES = ['curve', 'drift', 'grid'] as const
const PATH_KINDS = ['lesson', 'practice', 'exam'] as const
const PATH_STATUSES = ['locked', 'open', 'read', 'credited'] as const
const REWARD_KINDS = ['coins', 'shards', 'frame', 'title', 'trail_pack'] as const

function parseEnergy(value: unknown): PathEnergy {
  const row = asRecord(value)
  return {
    amount: pickNumber(row, ['amount']) ?? 0,
    max: pickNumber(row, ['max']) ?? 20,
    nextSeconds: pickNumber(row, ['next_in_seconds', 'nextSeconds']) ?? 0,
  }
}

function parseTheme(value: unknown): PathMapTheme {
  return typeof value === 'string' && PATH_THEMES.includes(value as PathMapTheme) ? (value as PathMapTheme) : 'curve'
}

function parseNodeKind(value: unknown): PathNodeKind {
  if (value === 'test' || value === 'exam') return 'exam'
  if (value === 'practice') return 'practice'
  if (typeof value === 'string' && PATH_KINDS.includes(value as PathNodeKind)) return value as PathNodeKind
  return 'lesson'
}

function parseNodeStatus(value: unknown): PathNodeStatus {
  return typeof value === 'string' && PATH_STATUSES.includes(value as PathNodeStatus)
    ? (value as PathNodeStatus)
    : 'locked'
}

function parseRewardKind(value: unknown): PathRewardKind {
  return typeof value === 'string' && REWARD_KINDS.includes(value as PathRewardKind)
    ? (value as PathRewardKind)
    : 'coins'
}

export function parsePathList(payload: unknown): PathSummary[] {
  return listFrom(payload, ['paths', 'items']).flatMap((item) => {
    const row = asRecord(item)
    const slug = pickString(row, ['slug'])
    if (!row || !slug) return []
    return [
      {
        slug,
        title: pickString(row, ['title', 'title_ru']) ?? slug,
        blurb: pickString(row, ['blurb', 'blurb_ru']) ?? '',
        mapTheme: parseTheme(row.map_theme ?? row.mapTheme),
        genreSlug: pickString(row, ['genre_slug', 'genreSlug']),
        sectionsDone: pickNumber(row, ['sections_done', 'sectionsDone']) ?? 0,
        sectionsTotal: pickNumber(row, ['sections_total', 'sectionsTotal']) ?? 0,
        xp: pickNumber(row, ['xp']) ?? 0,
        xpMax: pickNumber(row, ['xp_max', 'xpMax']) ?? 0,
        opened: pickBool(row, ['opened']) ?? false,
      },
    ]
  })
}

export function parsePathDetail(payload: unknown, slug: string): PathDetail {
  const root = asRecord(payload) ?? {}
  const sections = listFrom(root, ['sections']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const nodes = listFrom(row, ['nodes']).flatMap((node) => {
      const record = asRecord(node)
      const id = pickString(record, ['id'])
      if (!record || !id) return []
      return [
        {
          id,
          position: pickNumber(record, ['position']) ?? 0,
          kind: parseNodeKind(record.kind),
          title: pickString(record, ['title', 'title_ru']) ?? '',
          status: parseNodeStatus(record.status),
          lockReason: pickString(record, ['lock_reason', 'lockReason']),
          lockLabel: pickString(record, ['lock_label', 'lockLabel']),
          energyCost: pickNumber(record, ['energy_cost', 'energyCost']) ?? 0,
          passPercent: pickNumber(record, ['pass_percent', 'passPercent']) ?? 0,
          bestStars: pickNumber(record, ['best_stars', 'bestStars']) ?? 0,
          unlockCount: pickNumber(record, ['unlock_count', 'unlockCount']) ?? 0,
          summary: pickString(record, ['summary', 'summary_ru']) ?? '',
          outcomes: pickStringList(record, ['outcomes', 'outcomes_ru']),
          durationMin: pickNumber(record, ['duration_min', 'durationMin']) ?? 0,
          xp: pickNumber(record, ['xp']) ?? 0,
          coins: pickNumber(record, ['coins']) ?? 0,
          shards: pickNumber(record, ['shards']) ?? 0,
        },
      ]
    })
    return [
      {
        id: pickString(row, ['id']) ?? String(row.position ?? nodes[0]?.id ?? 'section'),
        position: pickNumber(row, ['position']) ?? 0,
        title: pickString(row, ['title', 'title_ru']) ?? '',
        unlocked: pickBool(row, ['unlocked']) ?? false,
        lockReason: pickString(row, ['lock_reason', 'lockReason']),
        nodes,
      },
    ]
  })
  const rewards = listFrom(root, ['rewards']).flatMap((item) => {
    const row = asRecord(item)
    const id = pickString(row, ['id'])
    if (!row || !id) return []
    return [
      {
        id,
        position: pickNumber(row, ['position']) ?? 0,
        xpRequired: pickNumber(row, ['xp_required', 'xpRequired']) ?? 0,
        kind: parseRewardKind(row.kind),
        coins: pickNumber(row, ['coins']) ?? 0,
        shards: pickNumber(row, ['shards']) ?? 0,
        frame: pickString(row, ['frame']),
        title: pickString(row, ['title', 'title_ru']),
        reached: pickBool(row, ['reached']) ?? false,
        claimed: pickBool(row, ['claimed']) ?? false,
      },
    ]
  })
  return {
    slug: pickString(root, ['slug']) ?? slug,
    title: pickString(root, ['title', 'title_ru']) ?? slug,
    blurb: pickString(root, ['blurb', 'blurb_ru']) ?? '',
    mapTheme: parseTheme(root.map_theme ?? root.mapTheme),
    genreSlug: pickString(root, ['genre_slug', 'genreSlug']),
    xp: pickNumber(root, ['xp']) ?? 0,
    xpMax: pickNumber(root, ['xp_max', 'xpMax']) ?? rewards.at(-1)?.xpRequired ?? 0,
    energy: parseEnergy(root.energy),
    sections,
    rewards,
  }
}

export function parsePathNode(payload: unknown): PathNodeDetail {
  const root = asRecord(payload)
  const id = pickString(root, ['id'])
  if (!root || !id) throw new ApiError(200, 'invalid')
  const questions = listFrom(root, ['questions']).flatMap((item) => {
    const row = asRecord(item)
    if (!row) return []
    const options = listFrom(row, ['options']).flatMap((option, index) => {
      if (typeof option === 'string' && option.trim()) return [{ id: String(index), label: option.trim() }]
      const record = asRecord(option)
      const optionId = pickString(record, ['id'])
      if (!record || !optionId) return []
      return [{ id: optionId, label: pickString(record, ['label', 'label_ru', 'text']) ?? optionId }]
    })
    return [{ prompt: pickString(row, ['prompt', 'prompt_ru']) ?? '', options }]
  })
  const artists = listFrom(root, ['artists']).flatMap((item) => {
    const row = asRecord(item)
    const artistId = pickString(row, ['id'])
    if (!row || !artistId) return []
    return [{ id: artistId, name: pickString(row, ['name', 'name_ru']) ?? '' }]
  })
  return {
    id,
    pathSlug: pickString(root, ['path_slug', 'pathSlug']) ?? '',
    sectionPosition: pickNumber(root, ['section_position', 'sectionPosition']) ?? 0,
    sectionTitle: pickString(root, ['section_title', 'sectionTitle']) ?? '',
    position: pickNumber(root, ['position']) ?? 0,
    kind: parseNodeKind(root.kind),
    title: pickString(root, ['title', 'title_ru']) ?? '',
    body: pickString(root, ['body_md', 'body']) ?? '',
    status: parseNodeStatus(root.status),
    artworks: artworksFrom(root, ['artworks']),
    artists,
    questions,
    nextNodeId: pickString(root, ['next_node_id', 'nextNodeId']),
  }
}

function parseCredit(payload: unknown): PathCredit {
  const root = asRecord(payload) ?? {}
  const unlocked = parseUnlocked(root.unlocked)
  return {
    status: parseNodeStatus(root.status),
    xpGained: pickNumber(root, ['xp_gained', 'xpGained']) ?? 0,
    coinsGained: pickNumber(root, ['coins_gained', 'coinsGained']) ?? 0,
    xp: pickNumber(root, ['xp']) ?? 0,
    energy: parseEnergy(root.energy),
    practice: pickBool(root, ['practice']) ?? false,
    unlocked,
    unlockedTotal: pickNumber(root, ['unlocked_total', 'unlockedTotal']) ?? unlocked.length,
  }
}

function parseUnlocked(value: unknown): UnlockedWork[] {
  if (!Array.isArray(value)) return []
  return value.flatMap((item) => {
    const row = asRecord(item)
    const id = pickString(row, ['id', 'artwork_id'])
    if (!row || !id) return []
    return [
      {
        id,
        title: pickString(row, ['title', 'title_ru']) ?? '',
        imageUrl: pickString(row, ['image_url', 'imageUrl']) ?? '',
        rarity: parseRarity(row.rarity),
      },
    ]
  })
}

function parseChoices(value: unknown): PathTaskChoice[] {
  if (!Array.isArray(value)) return []
  return value.flatMap((item) => {
    const row = asRecord(item)
    const id = pickString(row, ['id'])
    if (!row || !id) return []
    return [
      {
        id,
        label: pickString(row, ['label', 'title', 'name']) ?? id,
        title: pickString(row, ['title', 'title_ru']),
        imageUrl: pickString(row, ['image_url', 'imageUrl']),
      },
    ]
  })
}

function parseTask(value: unknown, index: number): PathTask | null {
  const row = asRecord(value)
  if (!row) return null
  const halls = Array.isArray(row.halls) ? row.halls.filter((item): item is string => typeof item === 'string') : []
  return {
    id: pickString(row, ['id']) ?? String(index + 1),
    type: pickString(row, ['type']) ?? 'true_myth',
    prompt: pickString(row, ['prompt']) ?? '',
    imageUrl: pickString(row, ['image_url', 'imageUrl']),
    title: pickString(row, ['title', 'title_ru']),
    options: parseChoices(row.options),
    items: parseChoices(row.items),
    left: parseChoices(row.left),
    right: parseChoices(row.right),
    halls,
  }
}

export function parsePathPreview(payload: unknown): PathPreview {
  const root = asRecord(payload)
  const id = pickString(root, ['id'])
  if (!root || !id) throw new ApiError(200, 'invalid')
  const tasks = asRecord(root.tasks)
  const outline = listFrom(tasks ?? {}, ['items']).flatMap((item) => {
    const row = asRecord(item)
    const type = pickString(row, ['type'])
    if (!row || !type) return []
    return [{ type, count: pickNumber(row, ['count']) ?? 1 }]
  })
  const mode = pickString(root, ['mode'])
  return {
    id,
    pathSlug: pickString(root, ['path_slug', 'pathSlug']) ?? '',
    pathTitle: pickString(root, ['path_title', 'pathTitle']) ?? '',
    sectionTitle: pickString(root, ['section_title', 'sectionTitle']) ?? '',
    kind: parseNodeKind(root.kind),
    title: pickString(root, ['title', 'title_ru']) ?? '',
    summary: pickString(root, ['summary', 'summary_ru']) ?? '',
    outcomes: stringsFrom(root.outcomes),
    tasks: outline,
    taskCount: pickNumber(tasks, ['count']) ?? outline.reduce((sum, item) => sum + item.count, 0),
    durationMin: pickNumber(root, ['duration_min', 'durationMin']) ?? 0,
    status: parseNodeStatus(root.status),
    lockLabel: pickString(root, ['lock_label', 'lockLabel']),
    energyCost: pickNumber(root, ['energy_cost', 'energyCost']) ?? 0,
    passPercent: pickNumber(root, ['pass_percent', 'passPercent']) ?? 0,
    xp: pickNumber(root, ['xp']) ?? 0,
    coins: pickNumber(root, ['coins']) ?? 0,
    bestStars: pickNumber(root, ['best_stars', 'bestStars']) ?? 0,
    unlockCount: pickNumber(root, ['unlock_count', 'unlockCount']) ?? 0,
    artists: stringsFrom(root.artists),
    rarities: listFrom(root, ['rarities']).flatMap((item) => {
      const row = asRecord(item)
      const rarity = pickString(row, ['rarity'])
      if (!row || !rarity) return []
      return [{ rarity, count: pickNumber(row, ['count', 'n']) ?? 0 }]
    }),
    nextLabel: pickString(root, ['next_label', 'nextLabel']),
    mode: mode === 'ranked' || mode === 'training' || mode === 'lesson' ? mode : 'lesson',
  }
}

export function parsePathAttempt(payload: unknown): PathAttempt {
  const root = asRecord(payload)
  const attemptId = pickString(root, ['attempt_id', 'attemptId', 'id'])
  if (!root || !attemptId) throw new ApiError(200, 'invalid')
  const mode = pickString(root, ['mode']) === 'training' ? 'training' : 'ranked'
  return {
    attemptId,
    mode,
    tasks: listFrom(root, ['tasks']).flatMap((item, index) => {
      const task = parseTask(item, index)
      return task ? [task] : []
    }),
  }
}

export function parsePathAttemptResult(payload: unknown): PathAttemptResult {
  const root = asRecord(payload) ?? {}
  return {
    ...parseCredit(payload),
    attemptId: pickString(root, ['attempt_id', 'attemptId']) ?? '',
    mode: pickString(root, ['mode']) ?? 'ranked',
    percent: pickNumber(root, ['percent']) ?? 0,
    stars: pickNumber(root, ['stars']) ?? 0,
    passed: pickBool(root, ['passed']) ?? false,
    shortageShards: pickNumber(root, ['shortage_shards', 'shortageShards']) ?? 0,
    completion: parseCompletion(root.completion),
    results: listFrom(root, ['results']).flatMap((item) => {
      const row = asRecord(item)
      if (!row) return []
      return [
        {
          id: pickString(row, ['id']) ?? '',
          correct: pickBool(row, ['correct']) ?? false,
          points: pickNumber(row, ['points']) ?? 0,
          explanation: pickString(row, ['explanation']) ?? '',
        },
      ]
    }),
  }
}

export function parsePathCredit(payload: unknown): PathCredit {
  return parseCredit(payload)
}

export function parsePathTest(payload: unknown): PathTestResult {
  const root = asRecord(payload) ?? {}
  return {
    ...parseCredit(payload),
    correct: pickBool(root, ['correct']) ?? false,
    results: listFrom(root, ['results']).flatMap((item) => {
      const row = asRecord(item)
      if (!row) return []
      return [
        {
          correct: pickBool(row, ['correct']) ?? false,
          correctOptionId: pickString(row, ['correct_option_id', 'correctOptionId']),
          explanation: pickString(row, ['explanation']) ?? '',
        },
      ]
    }),
  }
}

export function parsePathClaim(payload: unknown): PathClaim {
  const root = asRecord(payload) ?? {}
  const pack = asRecord(root.pack)
  return {
    replayed: pickBool(root, ['replayed']) ?? false,
    kind: parseRewardKind(root.kind),
    coins: pickNumber(root, ['coins']) ?? 0,
    shards: pickNumber(root, ['shards']) ?? 0,
    title: pickString(root, ['title', 'title_ru']),
    frame: pickString(root, ['frame']),
    pack: pack ? parsePackOpen(root.pack) : null,
  }
}

export function parseDailyQuests(payload: unknown): DailyQuestsView {
  const root = asRecord(payload) ?? {}
  return {
    reviewsDue: pickNumber(root, ['reviews_due', 'reviewsDue']) ?? 0,
    quests: listFrom(root, ['quests', 'items']).flatMap((item) => {
      const row = asRecord(item)
      const id = pickString(row, ['id'])
      if (!row || !id) return []
      return [
        {
          id,
          key: pickString(row, ['key']) ?? id,
          goal: pickNumber(row, ['goal']) ?? 1,
          progress: pickNumber(row, ['progress']) ?? 0,
          coins: pickNumber(row, ['coins']) ?? 0,
          shards: pickNumber(row, ['shards']) ?? 0,
          claimed: pickBool(row, ['claimed']) ?? false,
          claimable: pickBool(row, ['claimable']) ?? false,
          chest: pickBool(row, ['chest']) ?? false,
          artwork: parseArtwork(row.artwork),
        },
      ]
    }),
  }
}

export function parseQuestClaim(payload: unknown): QuestClaim {
  const root = asRecord(payload) ?? {}
  const pack = asRecord(root.pack)
  return {
    replayed: pickBool(root, ['replayed']) ?? false,
    coins: pickNumber(root, ['coins']) ?? 0,
    shards: pickNumber(root, ['shards']) ?? 0,
    pack: pack ? parsePackOpen(root.pack) : null,
  }
}

export function parseCompletion(value: unknown): { coins: number; shards: number } | null {
  const row = asRecord(value)
  if (!row) return null
  const coins = pickNumber(row, ['coins'])
  const shards = pickNumber(row, ['shards'])
  if (coins === null && shards === null) return null
  return { coins: coins ?? 0, shards: shards ?? 0 }
}

function parseStyleExample(value: unknown): StyleSummary['examples'][number] | null {
  const row = asRecord(value)
  if (!row) return null
  const id = pickString(row, ['id']) ?? ''
  const title = pickString(row, ['title']) ?? ''
  const imageUrl = mediaUrl(pickString(row, ['image_url']))
  if (!id || !title || !imageUrl) return null
  return { id, title, imageUrl, artist: null }
}

function parseStyle(value: unknown): StyleSummary | null {
  const row = asRecord(value)
  if (!row) return null
  const slug = pickString(row, ['slug']) ?? ''
  const title = pickString(row, ['title', 'name_ru', 'name']) ?? ''
  if (!slug && !title) return null
  const path = asRecord(row.path)
  const knowledge = asRecord(row.knowledge) ?? {}
  const statusName = pickString(row, ['status'])
  const status = statusName === 'soon' || (!path && statusName !== 'ready') ? 'soon' : 'ready'
  const examples = listFrom(row, ['examples']).flatMap((item) => {
    const example = parseStyleExample(item)
    return example ? [example] : []
  })
  return {
    id: pickString(row, ['id']) ?? slug,
    slug: slug || title,
    title: title || slug,
    status: path ? 'ready' : status,
    path: path
      ? {
          slug: pickString(path, ['slug']) ?? slug,
          title: pickString(path, ['title', 'title_ru']),
          sectionsDone: pickNumber(path, ['sections_done', 'sectionsDone']) ?? 0,
          sectionsTotal: pickNumber(path, ['sections_total', 'sectionsTotal']) ?? 0,
          xp: pickNumber(path, ['xp']) ?? 0,
        }
      : null,
    opened: pickBool(row, ['opened']) ?? false,
    openedVia: pickString(row, ['opened_via', 'openedVia']),
    points: pickNumber(row, ['points']) ?? 0,
    threshold: pickNumber(row, ['threshold']),
    owned: pickNumber(row, ['owned']),
    total: pickNumber(row, ['total']),
    coinPrice: pickNumber(row, ['coin_price', 'coinPrice']),
    passChance: pickNumber(row, ['pass_chance', 'passChance']),
    gambleViable: pickBool(row, ['gamble_viable', 'gambleViable']),
    knowledge: {
      xp: pickNumber(knowledge, ['xp']) ?? 0,
      level: pickNumber(knowledge, ['level']) ?? 0,
      levelStartXp: pickNumber(knowledge, ['level_start_xp']) ?? 0,
      levelEndXp: pickNumber(knowledge, ['level_end_xp']) ?? 0,
    },
    enough: pickBool(row, ['enough']),
    packsAvailable: pickBool(row, ['packs_available', 'packsAvailable', 'can_buy_packs']),
    description: pickString(row, ['description']),
    examples,
  }
}

export function parseStyles(payload: unknown): StyleSummary[] {
  return listFrom(payload, ['styles', 'items']).flatMap((item) => {
    const style = parseStyle(item)
    return style ? [style] : []
  })
}

export function parseStyleOpen(payload: unknown): StyleOpenResult {
  const root = asRecord(payload) ?? {}
  const slug = pickString(root, ['slug']) ?? ''
  if (!slug) throw new ApiError(200, 'invalid')
  return {
    replayed: pickBool(root, ['replayed']) ?? false,
    slug,
    title: pickString(root, ['title', 'name_ru']) ?? slug,
    method: pickString(root, ['method']) ?? '',
    openedVia: pickString(root, ['opened_via', 'openedVia']) ?? '',
    cost: pickNumber(root, ['cost']) ?? 0,
    coins: pickNumber(root, ['coins']) ?? 0,
    points: pickNumber(root, ['points']) ?? 0,
  }
}

function parseRemoved(value: unknown): DismantleResult['removed'] {
  if (!Array.isArray(value)) return []
  return value.flatMap((item) => {
    const row = asRecord(item)
    const artworkId = pickString(row, ['artwork_id', 'artworkId'])
    if (!row || !artworkId) return []
    return [{ artworkId, qty: pickNumber(row, ['qty', 'count']) ?? 0 }]
  })
}

export function parseDismantle(payload: unknown): DismantleResult {
  const root = asRecord(payload) ?? {}
  return {
    replayed: pickBool(root, ['replayed']) ?? false,
    shardsGained: pickNumber(root, ['shards_gained', 'shardsGained']) ?? 0,
    shards: pickNumber(root, ['shards']) ?? 0,
    removed: parseRemoved(root.removed),
  }
}

export function parseMelt(payload: unknown): MeltResult {
  const root = asRecord(payload) ?? {}
  const yielded = root.yielded ? parseOpenedCard(root.yielded, 0) : null
  return {
    replayed: pickBool(root, ['replayed']) ?? false,
    from: pickString(root, ['from']) ?? '',
    yielded,
    removed: parseRemoved(root.removed),
  }
}

export function parseStylePatch(payload: unknown): StylePatchResult {
  const root = asRecord(payload) ?? {}
  return {
    slug: pickString(root, ['slug']) ?? '',
    published: pickBool(root, ['published']) ?? false,
    thresholdOverride: pickNumber(root, ['threshold_override', 'thresholdOverride']),
    coinPriceOverride: pickNumber(root, ['coin_price_override', 'coinPriceOverride']),
  }
}

export function parseCalibrate(payload: unknown): CalibrateResult {
  const root = asRecord(payload) ?? {}
  return { updated: pickNumber(root, ['updated']) ?? 0 }
}

export function chancePercent(fraction: number): number {
  return Math.round(fraction * 100)
}
