import { ApiError, ConflictError, NotImplementedError } from './errors'
import {
  parseAdminArtworks,
  parseAdminDays,
  parseAdminReports,
  parseAnswer,
  parseBeacon,
  parseClaim,
  parseCollection,
  parseCollectionGenre,
  parseDailyView,
  parseArtistRefs,
  parseEncyclopediaArtist,
  parseEncyclopediaArtwork,
  parseEncyclopediaGenre,
  parseFriends,
  parseHome,
  parseHunts,
  parseMuseum,
  parsePackOdds,
  parsePackOpen,
  parseShopOffers,
  parseProfile,
  parseQuestion,
  parseSearch,
  parseSwipe,
  parseTrail,
  parseTrails,
  parseExploreFeed,
  parsePathAttempt,
  parsePathAttemptResult,
  parsePathClaim,
  parsePathCredit,
  parsePathDetail,
  parsePathList,
  parsePathNode,
  parsePathPreview,
  parsePathTest,
  parseDailyQuests,
  parseQuestClaim,
  parseWorldGallery,
  asRecord,
} from './parse'
import type {
  AdminArtwork,
  AdminDay,
  AdminReport,
  AnswerBody,
  AnswerResult,
  ArtistRef,
  Artwork,
  ArtworkBeacon,
  ClaimResult,
  CollectionGenre,
  EncyclopediaArtist,
  EncyclopediaArtwork,
  EncyclopediaGenre,
  FriendsView,
  GenreRef,
  HomeView,
  Hunt,
  MuseumView,
  NextTaskBody,
  OpenPackBody,
  PackOdds,
  PackOpenResult,
  ShopOffers,
  Profile,
  ProfilePatch,
  Question,
  SearchResults,
  SwipeDirection,
  SwipeResult,
  TrailDetail,
  TrailSummary,
  WorldGallery,
  PathAttempt,
  PathAttemptResult,
  PathClaim,
  PathCredit,
  PathDetail,
  PathNodeDetail,
  PathPreview,
  PathSummary,
  PathTestResult,
  DailyQuestsView,
  QuestClaim,
} from './types'

async function request(path: string, method: string, body?: unknown): Promise<unknown> {
  const headers = new Headers({ Accept: 'application/json' })
  if (body !== undefined) headers.set('Content-Type', 'application/json')
  if (method === 'POST') headers.set('Idempotency-Key', crypto.randomUUID())

  let response: Response
  try {
    response = await fetch(path, {
      method,
      credentials: 'include',
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    })
  } catch {
    throw new ApiError(0, 'network')
  }

  const text = await response.text()
  let payload: unknown = null
  if (text) {
    try {
      payload = JSON.parse(text) as unknown
    } catch {
      payload = null
    }
  }
  const record = asRecord(payload)
  const op = record && typeof record.op === 'string' ? record.op : `${method} ${path}`
  if (response.status === 501 || record?.error === 'not_implemented') {
    throw new NotImplementedError(op)
  }
  if (response.status === 409) throw new ConflictError(payload)
  if (!response.ok) {
    const code = record && typeof record.error === 'string' ? record.error : 'http'
    throw new ApiError(response.status, code, op, payload)
  }
  return payload
}

function answerBody(body: AnswerBody): Record<string, string> {
  const payload: Record<string, string> = { question_id: body.question_id }
  if (body.option_id) {
    payload.option_id = body.option_id
    payload.choice_id = body.option_id
  }
  if (body.text) {
    payload.text = body.text
    payload.answer = body.text
  }
  return payload
}

export const api = {
  createGuest(): Promise<Profile> {
    return request('/v1/session/guest', 'POST', {}).then(parseProfile)
  },
  requestMagicLink(email: string): Promise<void> {
    return request('/v1/auth/magic-link', 'POST', { email }).then(() => undefined)
  },
  verifyMagicLink(token: string): Promise<Profile> {
    return request('/v1/auth/verify', 'POST', { token }).then(parseProfile)
  },
  mergeAccount(token: string): Promise<Profile> {
    return request('/v1/auth/merge', 'POST', { token }).then(parseProfile)
  },
  getMe(): Promise<Profile> {
    return request('/v1/me', 'GET').then(parseProfile)
  },
  updateMe(patch: ProfilePatch): Promise<Profile> {
    return request('/v1/me', 'PATCH', patch).then(parseProfile)
  },
  deleteMe(): Promise<void> {
    return request('/v1/me', 'DELETE').then(() => undefined)
  },
  exportMe(): Promise<unknown> {
    return request('/v1/me/export', 'GET')
  },
  getHome(): Promise<HomeView> {
    return request('/v1/home', 'GET').then(parseHome)
  },
  nextTask(body: NextTaskBody): Promise<Question> {
    return request('/v1/tasks/next', 'POST', body).then(parseQuestion)
  },
  answerTask(body: AnswerBody): Promise<AnswerResult> {
    return request('/v1/tasks/answer', 'POST', answerBody(body)).then(parseAnswer)
  },
  getDaily(): Promise<HomeView['daily']> {
    return request('/v1/daily', 'GET').then(parseDailyView)
  },
  claimDaily(): Promise<ClaimResult> {
    return request('/v1/daily/claim', 'POST', {}).then(parseClaim)
  },
  getPackOdds(): Promise<PackOdds> {
    return request('/v1/packs/odds', 'GET').then(parsePackOdds)
  },
  openPack(body: OpenPackBody): Promise<PackOpenResult> {
    return request('/v1/packs/open', 'POST', body).then(parsePackOpen)
  },
  getOffers(): Promise<ShopOffers> {
    return request('/v1/packs/offers', 'GET').then(parseShopOffers)
  },
  buyOffer(artworkId: string): Promise<PackOpenResult> {
    return request('/v1/packs/offers', 'POST', { artwork_id: artworkId }).then(parsePackOpen)
  },
  craftCard(artworkId: string): Promise<PackOpenResult> {
    return request('/v1/cards/craft', 'POST', { artwork_id: artworkId }).then(parsePackOpen)
  },
  getCollection(): Promise<GenreRef[]> {
    return request('/v1/collection', 'GET').then(parseCollection)
  },
  getWorldGallery(): Promise<WorldGallery> {
    return request('/v1/collection/catalog', 'GET').then(parseWorldGallery)
  },
  exploreFeed(): Promise<{ artwork: Artwork; fresh: boolean }[]> {
    return request('/v1/explore/feed', 'GET').then(parseExploreFeed)
  },
  getCollectionGenre(genre: string): Promise<CollectionGenre> {
    return request(`/v1/collection/${encodeURIComponent(genre)}`, 'GET').then((payload) =>
      parseCollectionGenre(payload, genre),
    )
  },
  swipe(body: { artwork_id: string; direction: SwipeDirection; replace_id?: string }): Promise<SwipeResult> {
    return request('/v1/swipes', 'POST', body).then(parseSwipe)
  },
  undoSwipe(): Promise<SwipeResult> {
    return request('/v1/swipes/undo', 'POST', {}).then(parseSwipe)
  },
  getHunts(): Promise<Hunt[]> {
    return request('/v1/hunts', 'GET').then(parseHunts)
  },
  createHunt(body: { artwork_id: string; replace_id?: string }): Promise<Hunt[]> {
    return request('/v1/hunts', 'POST', body).then(parseHunts)
  },
  deleteHunt(id: string): Promise<void> {
    return request(`/v1/hunts/${encodeURIComponent(id)}`, 'DELETE').then(() => undefined)
  },
  equipMuseum(body: { slot: number; card_id: string | null }): Promise<MuseumView> {
    return request('/v1/museum/equip', 'POST', body).then(parseMuseum)
  },
  getMuseum(userId: string): Promise<MuseumView> {
    return request(`/v1/museum/${encodeURIComponent(userId)}`, 'GET').then(parseMuseum)
  },
  getArtwork(id: string): Promise<EncyclopediaArtwork> {
    return request(`/v1/encyclopedia/artworks/${encodeURIComponent(id)}`, 'GET').then(parseEncyclopediaArtwork)
  },
  createBeacon(id: string, body: { x: number; y: number; text: string }): Promise<ArtworkBeacon> {
    return request(`/v1/encyclopedia/artworks/${encodeURIComponent(id)}/beacons`, 'POST', body).then(parseBeacon)
  },
  deleteBeacon(id: string, beaconId: string): Promise<void> {
    return request(
      `/v1/encyclopedia/artworks/${encodeURIComponent(id)}/beacons/${encodeURIComponent(beaconId)}`,
      'DELETE',
    ).then(() => undefined)
  },
  getArtist(id: string): Promise<EncyclopediaArtist> {
    return request(`/v1/encyclopedia/artists/${encodeURIComponent(id)}`, 'GET').then(parseEncyclopediaArtist)
  },
  artistsByQid(qids: string[]): Promise<ArtistRef[]> {
    const unique = [...new Set(qids.filter((qid) => /^Q\d+$/.test(qid)))].slice(0, 50)
    if (unique.length === 0) return Promise.resolve([])
    const params = new URLSearchParams({ qids: unique.join(',') })
    return request(`/v1/encyclopedia/artists/by-qid?${params.toString()}`, 'GET').then(parseArtistRefs)
  },
  setFavoriteArtist(id: string, favorite: boolean): Promise<void> {
    const path = `/v1/encyclopedia/artists/${encodeURIComponent(id)}/favorite`
    return request(path, favorite ? 'POST' : 'DELETE').then(() => undefined)
  },
  favoriteArtists(): Promise<ArtistRef[]> {
    return request('/v1/me/favorite-artists', 'GET').then(parseArtistRefs)
  },
  getGenre(id: string): Promise<EncyclopediaGenre> {
    return request(`/v1/encyclopedia/genres/${encodeURIComponent(id)}`, 'GET').then(parseEncyclopediaGenre)
  },
  search(query: string): Promise<SearchResults> {
    const params = new URLSearchParams({ q: query })
    return request(`/v1/search?${params.toString()}`, 'GET').then(parseSearch)
  },
  getTrails(): Promise<TrailSummary[]> {
    return request('/v1/trails', 'GET').then(parseTrails)
  },
  getTrail(slug: string): Promise<TrailDetail> {
    return request(`/v1/trails/${encodeURIComponent(slug)}`, 'GET').then((payload) => parseTrail(payload, slug))
  },
  progressTrail(slug: string, dayIndex: number, answers: string[] = []): Promise<TrailDetail> {
    return request(`/v1/trails/${encodeURIComponent(slug)}/progress`, 'POST', {
      day_index: dayIndex,
      answers,
    }).then((payload) => parseTrail(payload, slug))
  },
  listPaths(): Promise<PathSummary[]> {
    return request('/v1/paths', 'GET').then(parsePathList)
  },
  getPath(slug: string): Promise<PathDetail> {
    return request(`/v1/paths/${encodeURIComponent(slug)}`, 'GET').then((payload) => parsePathDetail(payload, slug))
  },
  getPathNode(id: string): Promise<PathNodeDetail> {
    return request(`/v1/paths/nodes/${encodeURIComponent(id)}`, 'GET').then(parsePathNode)
  },
  completePathNode(id: string): Promise<PathCredit> {
    return request(`/v1/paths/nodes/${encodeURIComponent(id)}/complete`, 'POST', {}).then(parsePathCredit)
  },
  previewPathNode(id: string): Promise<PathPreview> {
    return request(`/v1/paths/nodes/${encodeURIComponent(id)}/preview`, 'GET').then(parsePathPreview)
  },
  startPathAttempt(id: string): Promise<PathAttempt> {
    return request(`/v1/paths/nodes/${encodeURIComponent(id)}/attempts`, 'POST', {}).then(parsePathAttempt)
  },
  submitPathAttempt(
    id: string,
    answers: { id: string; value: string; stage?: number }[],
  ): Promise<PathAttemptResult> {
    return request(`/v1/paths/attempts/${encodeURIComponent(id)}/submit`, 'POST', { answers }).then(parsePathAttemptResult)
  },
  submitPathTest(id: string, answers: string[]): Promise<PathTestResult> {
    return request(`/v1/paths/nodes/${encodeURIComponent(id)}/test`, 'POST', { answers }).then(parsePathTest)
  },
  claimPathReward(slug: string, tierId: string): Promise<PathClaim> {
    return request(
      `/v1/paths/${encodeURIComponent(slug)}/rewards/${encodeURIComponent(tierId)}/claim`,
      'POST',
      {},
    ).then(parsePathClaim)
  },
  getDailyQuests(): Promise<DailyQuestsView> {
    return request('/v1/quests/daily', 'GET').then(parseDailyQuests)
  },
  claimDailyQuest(id: string): Promise<QuestClaim> {
    return request(`/v1/quests/daily/${encodeURIComponent(id)}/claim`, 'POST', {}).then(parseQuestClaim)
  },
  getFriends(): Promise<FriendsView> {
    return request('/v1/friends', 'GET').then(parseFriends)
  },
  addFriend(body: { nickname?: string; code?: string }): Promise<FriendsView> {
    const payload: Record<string, string> = {}
    if (body.nickname) payload.nickname = body.nickname
    if (body.code) {
      payload.code = body.code
      payload.invite_code = body.code
    }
    return request('/v1/friends', 'POST', payload).then(parseFriends)
  },
  acceptFriend(userId: string): Promise<FriendsView> {
    return request('/v1/friends/accept', 'POST', { user_id: userId }).then(parseFriends)
  },
  createReport(body: { artwork_id?: string; message: string }): Promise<void> {
    return request('/v1/reports', 'POST', body).then(() => undefined)
  },
  getAdminArtworks(): Promise<AdminArtwork[]> {
    return request('/v1/admin/artworks', 'GET').then(parseAdminArtworks)
  },
  updateAdminArtwork(
    id: string,
    body: { rarity: string; description: string; published: boolean; hidden: boolean },
  ): Promise<void> {
    return request(`/v1/admin/artworks/${encodeURIComponent(id)}`, 'PATCH', {
      rarity: body.rarity,
      description: body.description,
      description_ru: body.description,
      published: body.published,
      hidden: body.hidden,
    }).then(() => undefined)
  },
  getAdminDaily(): Promise<AdminDay[]> {
    return request('/v1/admin/daily', 'GET').then(parseAdminDays)
  },
  putAdminDaily(days: AdminDay[]): Promise<void> {
    return request('/v1/admin/daily', 'PUT', {
      days: days.map((day) => ({ day: day.day, artwork_id: day.artworkId })),
    }).then(() => undefined)
  },
  getAdminReports(): Promise<AdminReport[]> {
    return request('/v1/admin/reports', 'GET').then(parseAdminReports)
  },
  resolveAdminReport(id: string, status: string): Promise<void> {
    return request(`/v1/admin/reports/${encodeURIComponent(id)}`, 'POST', { status }).then(() => undefined)
  },
}
