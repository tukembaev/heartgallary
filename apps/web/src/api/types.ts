export type Rarity = 'common' | 'rare' | 'epic' | 'legendary'

export type Mastery = 'seen' | 'recognized' | 'known' | 'master'

export type Privacy = 'public' | 'friends' | 'private'

export type QuestionMode =
  | 'style'
  | 'older_younger'
  | 'odd_one_out'
  | 'daily_genre'
  | 'daily_era'
  | 'daily_region'
  | 'bonus_author'
  | 'bonus_title'
  | 'trail'

export type SwipeDirection = 'like' | 'hunt' | 'dislike' | 'skip'

export type PackType = 'genre' | 'daily_gift' | 'trail' | 'onboarding'

export type Artwork = {
  id: string
  title: string
  artist: string
  artistId: string | null
  year: string
  imageUrl: string
  alt: string
  rarity: Rarity
  genreId: string | null
  genreSlug: string | null
  genreName: string | null
  museum: string | null
  license: string | null
  sourceUrl: string | null
  owned: boolean | null
  description: string | null
}

export type Profile = {
  userId: string
  nickname: string
  isGuest: boolean
  role: string
  privacy: Privacy
  locale: string
  reduceMotion: boolean
  notifyDaily: boolean
  notifyReview: boolean
  analyticsConsent: boolean
  streak: number
  avatarCardId: string | null
  energy: number
  energyMax: number
  nextEnergySeconds: number | null
  coins: number
  shards: number
}

export type ProfilePatch = {
  nickname?: string
  privacy?: Privacy
  locale?: string
  reduce_motion?: boolean
  notify_daily?: boolean
  notify_review?: boolean
  analytics_consent?: boolean
  avatar_card_id?: string | null
}

export type TaskKind = QuestionMode | 'review' | 'claim'

export type TaskItem = {
  id: string
  label: string
  done: boolean
  mode: QuestionMode | null
  kind: TaskKind | null
  coinsMin: number
  coinsMax: number
  shards: number
  count: number
}

export type DailyView = {
  artwork: Artwork | null
  answered: boolean
  claimed: boolean
  streak: number
  liked: boolean
  hunting: boolean
}

export type CollectorCard = {
  userId: string
  nickname: string
  owned: number
  total: number
  legendary: number
  imageUrl: string
  genreName: string
}

export type HomeView = {
  energy: number
  energyMax: number
  nextEnergySeconds: number | null
  coins: number
  shards: number
  daily: DailyView | null
  reviewsDue: number
  tasks: TaskItem[]
  collectors: CollectorCard[]
}

export type QuizOption = {
  id: string
  label: string
}

export type Question = {
  id: string
  mode: QuestionMode
  prompt: string
  review: boolean
  practice: boolean
  artworks: Artwork[]
  options: QuizOption[]
  input: 'author' | 'title' | null
}

export type AnswerResult = {
  correct: boolean
  correctOptionId: string | null
  explanation: string
  artworkId: string | null
  coins: number | null
  shards: number | null
  practice: boolean
  nextMode: QuestionMode | null
}

export type GenreRef = {
  id: string
  slug: string
  name: string
  owned: number
  total: number
  wanted: number
  wantedTotal: number
}

export type Hunt = {
  id: string
  artwork: Artwork | null
  progress: number
  goal: number
  chanceText: string | null
}

export type PackOdds = {
  common: number
  rare: number
  epic: number
  legendary: number
  epicEvery: number
  legendEvery: number
  packsSinceEpic: number
  packsSinceLegend: number
  huntWeight: number | null
  genreCost: number
  genreSize: number
  genres: GenreRef[]
  hunts: Hunt[]
  chanceText: string | null
}

export type OpenedCard = {
  id: string
  isNew: boolean
  shards: number
  artwork: Artwork
}

export type PackOpenResult = {
  cards: OpenedCard[]
  coins: number | null
  shards: number | null
  pity: { packsSinceEpic: number; packsSinceLegend: number; epicEvery: number; legendEvery: number } | null
  chanceText: string | null
}

export type ClaimResult = {
  coins: number | null
  shards: number | null
  cards: OpenedCard[]
  streak: number | null
}

export type GalleryStyle = {
  id: string
  slug: string
  name: string
}

export type GalleryCard = {
  artwork: Artwork
  titleEn: string
  owned: boolean
  count: number
  owners: number
  ownersPercent: number
}

export type WorldGallery = {
  players: number
  styles: GalleryStyle[]
  cards: GalleryCard[]
}

export type CollectionCard = {
  cardId: string | null
  count: number
  mastery: Mastery | null
  owned: boolean
  craftCost: number | null
  artwork: Artwork
}

export type CollectionGenre = {
  id: string
  slug: string
  name: string
  owned: number
  total: number
  wanted: number
  wantedTotal: number
  shards: number | null
  knownCount: number
  knownRequired: number
  items: CollectionCard[]
}

export type SwipeResult = {
  next: Artwork | null
  hunts: Hunt[]
  undoAvailable: boolean
}

export type NamedRef = {
  id: string
  name: string
  slug: string | null
}

export type ArtworkBeacon = {
  id: string
  x: number
  y: number
  text: string
}

export type EncyclopediaArtwork = Artwork & {
  medium: string | null
  dimensions: string | null
  look: string[]
  facts: string[]
  similar: Artwork[]
  artistWorks: Artwork[]
  beacons: ArtworkBeacon[]
  beaconsFromServer: boolean
}

export type EncyclopediaArtist = {
  id: string
  name: string
  bio: string | null
  birth: string | null
  death: string | null
  genres: NamedRef[]
  artworks: Artwork[]
  related: NamedRef[]
}

export type EncyclopediaGenre = {
  id: string
  slug: string
  name: string
  description: string | null
  era: string | null
  traits: string[]
  authors: NamedRef[]
  artworks: Artwork[]
  owned: number | null
  total: number | null
}

export type SearchResults = {
  artworks: Artwork[]
  artists: NamedRef[]
  genres: NamedRef[]
}

export type TrailDay = {
  index: number
  lesson: string
  artworks: Artwork[]
}

export type TrailSummary = {
  slug: string
  title: string
  summary: string
}

export type TrailDetail = TrailSummary & {
  days: TrailDay[]
  progressDay: number
  quizPassed: boolean
}

export type Friend = {
  userId: string
  nickname: string
  status: 'pending' | 'accepted'
  incoming: boolean
}

export type FriendsView = {
  inviteCode: string | null
  people: Friend[]
}

export type MuseumSlot = {
  cardId: string
  artwork: Artwork
} | null

export type MuseumView = {
  userId: string
  nickname: string
  privacy: Privacy
  streak: number
  titles: string[]
  packsOpened: number
  correctAnswers: number
  mastery: Record<Mastery, number>
  avatar: { cardId: string; artwork: Artwork } | null
  slots: [MuseumSlot, MuseumSlot, MuseumSlot, MuseumSlot, MuseumSlot]
  halls: GenreRef[]
  hidden: boolean
  ownedCards: { cardId: string; artwork: Artwork }[]
}

export type AdminArtwork = {
  id: string
  title: string
  rarity: Rarity
  description: string
  published: boolean
  hidden: boolean
}

export type AdminDay = {
  day: string
  artworkId: string
}

export type AdminReport = {
  id: string
  message: string
  status: string
  artworkId: string | null
}

export type NextTaskBody = {
  mode?: QuestionMode
  onboarding?: boolean
  review?: boolean
}

export type AnswerBody = {
  question_id: string
  option_id?: string
  text?: string
}

export type OpenPackBody = {
  genre_slug?: string
  pack_type?: PackType
}
