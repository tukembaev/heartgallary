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
  unlocked?: boolean | null
  description: string | null
  fame: number | null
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
  opened: number
  total: number
}

export type PackOdds = {
  common: number
  rare: number
  epic: number
  legendary: number
  epicEvery: number | null
  legendEvery: number | null
  packsSinceEpic: number
  packsSinceLegend: number
  genreCost: number | null
  genreSize: number | null
  points: Record<Rarity, number | null>
  genres: GenreRef[]
}

export type OpenedCard = {
  id: string
  isNew: boolean
  early: boolean
  shards: number
  count: number | null
  dismantleValue: number | null
  artwork: Artwork
}

export type PackOpenResult = {
  cards: OpenedCard[]
  coins: number | null
  shards: number | null
  pity: { packsSinceEpic: number; packsSinceLegend: number; epicEvery: number | null; legendEvery: number | null } | null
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

export type AccessTier = 'teaser' | 'basic' | 'full'

export type AccessHint = 'style_closed' | 'find_in_packs' | 'depth_locked'

export type AccessInfo = {
  tier: AccessTier
  reason: string
  style: string | null
  requiredLevel: number
  currentLevel: number
  hint: AccessHint | null
}

export type GalleryCard = {
  artwork: Artwork
  titleEn: string
  owned: boolean
  unlocked: boolean
  unlockHint: string | null
  count: number
  owners: number
  ownersPercent: number
  access: AccessInfo | null
}

export type WorldGallery = {
  players: number
  styles: GalleryStyle[]
  cards: GalleryCard[]
}

export type CollectionCard = {
  cardId: string | null
  count: number
  extras: number | null
  dismantleValue: number | null
  mastery: Mastery | null
  owned: boolean
  craftCost: number | null
  access: AccessInfo | null
  artwork: Artwork
}

export type MeltReady = {
  common: boolean
  rare: boolean
}

export type MeltRecipe = {
  commonExtras: number | null
  rareExtras: number | null
}

export type CollectionGenre = {
  id: string
  slug: string
  name: string
  owned: number
  opened: number
  total: number
  shards: number | null
  knownCount: number
  knownRequired: number | null
  meltReady: MeltReady
  meltRecipe: MeltRecipe
  items: CollectionCard[]
}

export type NamedRef = {
  id: string
  name: string
  slug: string | null
}

export type ArtworkNote = {
  id: string
  kind: 'marker' | 'comment'
  x: number | null
  y: number | null
  body: string
  createdAt: string
  updatedAt: string
}

export type CatalogTag = {
  slug: string
  kind: string
  name: string
}

export type EncyclopediaArtwork = Artwork & {
  medium: string | null
  dimensions: string | null
  look: string[]
  facts: string[]
  similar: Artwork[]
  artistWorks: Artwork[]
  tags: CatalogTag[]
  aliases: string[]
  access: AccessInfo | null
}

export type ArtistRef = {
  id: string
  name: string
  qid: string | null
  birth: string | null
  death: string | null
}

export type EncyclopediaArtist = {
  id: string
  name: string
  nameEn: string | null
  bio: string | null
  birth: string | null
  death: string | null
  qid: string | null
  favorite: boolean
  owned: number
  opened: number
  genres: NamedRef[]
  museums: string[]
  artworks: Artwork[]
  similar: ArtistRef[]
  hidden: number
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
  opened: number | null
  total: number | null
  hidden: number | null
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
  styles: StyleSummary[] | null
}

export type AdminArtwork = {
  id: string
  title: string
  rarity: Rarity
  description: string
  published: boolean
  hidden: boolean
  depthLevel: number | null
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
  artist_id?: string
  pack_type?: PackType
}

export type ShopOffer = {
  artwork: Artwork
  price: number
}

export type ShopOffers = {
  endsAt: string
  items: ShopOffer[]
}

export type PathMapTheme = 'curve' | 'drift' | 'grid'

export type PathNodeKind = 'lesson' | 'practice' | 'exam'

export type PathNodeStatus = 'locked' | 'open' | 'read' | 'credited'

export type PathRewardKind = 'coins' | 'shards' | 'frame' | 'title' | 'trail_pack'

export type PathEnergy = {
  amount: number
  max: number
  nextSeconds: number
}

export type PathSummary = {
  slug: string
  title: string
  blurb: string
  mapTheme: PathMapTheme
  genreSlug: string | null
  sectionsDone: number
  sectionsTotal: number
  xp: number
  xpMax: number
  opened: boolean
}

export type PathCompletion = {
  coins: number
  shards: number
}

export type PathNodeSummary = {
  id: string
  position: number
  kind: PathNodeKind
  title: string
  status: PathNodeStatus
  lockReason: string | null
  lockLabel: string | null
  energyCost: number
  passPercent: number
  bestStars: number
  unlockCount: number
  summary: string
  outcomes: string[]
  durationMin: number
  xp: number
  coins: number
  shards: number
}

export type PathSection = {
  id: string
  position: number
  title: string
  unlocked: boolean
  lockReason: string | null
  nodes: PathNodeSummary[]
}

export type PathReward = {
  id: string
  position: number
  xpRequired: number
  kind: PathRewardKind
  coins: number
  shards: number
  frame: string | null
  title: string | null
  reached: boolean
  claimed: boolean
}

export type PathDetail = {
  slug: string
  title: string
  blurb: string
  mapTheme: PathMapTheme
  genreSlug: string | null
  xp: number
  xpMax: number
  energy: PathEnergy
  sections: PathSection[]
  rewards: PathReward[]
}

export type PathQuestion = {
  prompt: string
  options: { id: string; label: string }[]
}

export type PathArtist = {
  id: string
  name: string
}

export type PathNodeDetail = {
  id: string
  pathSlug: string
  sectionPosition: number
  sectionTitle: string
  position: number
  kind: PathNodeKind
  title: string
  body: string
  status: PathNodeStatus
  artworks: Artwork[]
  artists: PathArtist[]
  questions: PathQuestion[]
  nextNodeId: string | null
}

export type PathCredit = {
  status: PathNodeStatus
  xpGained: number
  coinsGained: number
  xp: number
  energy: PathEnergy
  practice: boolean
  unlocked: UnlockedWork[]
  unlockedTotal: number
}

export type PathTaskOutline = {
  type: string
  count: number
}

export type PathTaskChoice = {
  id: string
  label: string
  title: string | null
  imageUrl: string | null
}

export type PathTask = {
  id: string
  type: string
  prompt: string
  imageUrl: string | null
  title: string | null
  options: PathTaskChoice[]
  items: PathTaskChoice[]
  left: PathTaskChoice[]
  right: PathTaskChoice[]
  halls: string[]
}

export type PathPreview = {
  id: string
  pathSlug: string
  pathTitle: string
  sectionTitle: string
  kind: PathNodeKind
  title: string
  summary: string
  outcomes: string[]
  tasks: PathTaskOutline[]
  taskCount: number
  durationMin: number
  status: PathNodeStatus
  lockLabel: string | null
  energyCost: number
  passPercent: number
  xp: number
  coins: number
  bestStars: number
  unlockCount: number
  artists: string[]
  rarities: { rarity: string; count: number }[]
  nextLabel: string | null
  mode: 'lesson' | 'ranked' | 'training'
}

export type PathAttempt = {
  attemptId: string
  mode: 'ranked' | 'training'
  tasks: PathTask[]
}

export type UnlockedWork = {
  id: string
  title: string
  imageUrl: string
  rarity: Rarity
}

export type PathAttemptResult = PathCredit & {
  attemptId: string
  mode: string
  percent: number
  stars: number
  passed: boolean
  shortageShards: number
  completion: PathCompletion | null
  results: { id: string; correct: boolean; points: number; explanation: string }[]
}

export type PathTestResult = PathCredit & {
  correct: boolean
  results: { correct: boolean; correctOptionId: string | null; explanation: string }[]
}

export type PathClaim = {
  replayed: boolean
  kind: PathRewardKind
  coins: number
  shards: number
  title: string | null
  frame: string | null
  pack: PackOpenResult | null
}

export type DailyQuest = {
  id: string
  key: string
  goal: number
  progress: number
  coins: number
  shards: number
  claimed: boolean
  claimable: boolean
  chest: boolean
  artwork: Artwork | null
}

export type DailyQuestsView = {
  reviewsDue: number
  quests: DailyQuest[]
}

export type QuestClaim = {
  replayed: boolean
  coins: number
  shards: number
  pack: PackOpenResult | null
}

export type StyleOpenMethod = 'starter' | 'coins' | 'points'

export type StyleStatus = 'ready' | 'soon'

export type StyleExample = {
  id: string
  title: string
  imageUrl: string
  artist: string | null
}

export type StylePathProgress = {
  slug: string
  title: string | null
  sectionsDone: number
  sectionsTotal: number
  xp: number
}

export type StyleKnowledge = {
  xp: number
  level: number
  levelStartXp: number
  levelEndXp: number
}

export type StyleSummary = {
  id: string
  slug: string
  title: string
  status: StyleStatus
  path: StylePathProgress | null
  opened: boolean
  openedVia: string | null
  points: number
  threshold: number | null
  owned: number | null
  total: number | null
  coinPrice: number | null
  passChance: number | null
  gambleViable: boolean | null
  knowledge: StyleKnowledge
  enough: boolean | null
  packsAvailable: boolean | null
  description: string | null
  examples: StyleExample[]
}

export type StyleOpenResult = {
  replayed: boolean
  slug: string
  title: string
  method: string
  openedVia: string
  cost: number
  coins: number
  points: number
}

export type DismantleBody = {
  artwork_id?: string
  genre_slug?: string
  all?: boolean
  qty?: number
  all_extras?: boolean
}

export type StackRemoval = {
  artworkId: string
  qty: number
}

export type DismantleResult = {
  replayed: boolean
  shardsGained: number
  shards: number
  removed: StackRemoval[]
}

export type MeltBody = {
  genre_slug: string
  from: 'common' | 'rare'
  selection?: { artwork_id: string; qty: number }[]
}

export type MeltResult = {
  replayed: boolean
  from: string
  yielded: OpenedCard | null
  removed: StackRemoval[]
}

export type NoteBody = {
  kind: 'marker' | 'comment'
  body: string
  x?: number
  y?: number
}

export type NotePatch = {
  body?: string
  x?: number | null
  y?: number | null
}

export type StylePatchBody = {
  threshold_override?: number | null
  coin_price_override?: number | null
  published?: boolean
}

export type StylePatchResult = {
  slug: string
  published: boolean
  thresholdOverride: number | null
  coinPriceOverride: number | null
}

export type CalibrateResult = {
  updated: number
}

export function pointsEnough(style: Pick<StyleSummary, 'enough' | 'points' | 'threshold'>): boolean {
  if (style.enough !== null) return style.enough
  if (style.threshold === null) return false
  return style.points >= style.threshold
}

export function packsCanBeBought(style: Pick<StyleSummary, 'packsAvailable' | 'status'>): boolean {
  if (style.packsAvailable !== null) return style.packsAvailable
  return style.status === 'ready'
}
