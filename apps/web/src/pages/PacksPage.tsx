import { Button } from '@heartgallery/ui'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { CSSProperties, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import { isConflict } from '../api/errors'
import { asRecord } from '../api/parse'
import type { GalleryCard, GenreRef, OpenedCard, PackOdds, Rarity, ShopOffers, StyleSummary } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { PackDeck } from '../components/PackDeck'
import HoloCard, { type Finish } from '../components/ui/holo-card'
import { AnimatedFolder } from '../components/ui/3d-folder'
import { cardStyle } from '../lib/cardStyle'
import { genreFace } from '../lib/genreFaces'
import { initials, portraitFor } from '../lib/portrait'
import { artworkAlt, duplicateCaption, toPackCard } from '../lib/present'
import { useSession } from '../session'
import styles from './PacksPage.module.css'

const RARITY_ORDER: Rarity[] = ['common', 'rare', 'epic', 'legendary']
const RARITY_RANK: Record<Rarity, number> = { common: 0, rare: 1, epic: 2, legendary: 3 }
const OFFER_FINISH: Record<Rarity, Finish> = {
  common: 'silver',
  rare: 'pearl',
  epic: 'pearl',
  legendary: 'gold',
}
const OFFER_FOIL: Record<Rarity, number> = {
  common: 0.45,
  rare: 0.82,
  epic: 1,
  legendary: 1,
}
const MIN_AUTHOR_WORKS = 3

type OpenKind = 'genre' | 'author' | 'daily_gift'

type PackMode = { kind: 'genre'; slug: string } | { kind: 'author'; id: string }

type PackChoice = {
  key: string
  name: string
  slug: string
  kindLabel: string
  works: GalleryCard[]
  owned: number
  total: number
  mode: PackMode
}

type AuthorPack = {
  id: string
  name: string
  cards: GalleryCard[]
}

function authorPacks(cards: GalleryCard[]): AuthorPack[] {
  const groups = new Map<string, AuthorPack>()
  for (const card of cards) {
    const id = card.artwork.artistId
    const name = card.artwork.artist.trim()
    if (!id || !name) continue
    const group = groups.get(id) ?? { id, name, cards: [] }
    group.cards.push(card)
    groups.set(id, group)
  }
  return [...groups.values()]
    .filter((group) => group.cards.length >= MIN_AUTHOR_WORKS)
    .sort((left, right) => right.cards.length - left.cards.length || left.name.localeCompare(right.name, 'ru'))
}

function cardsForGenre(cards: GalleryCard[], slug: string): GalleryCard[] {
  return cards.filter((card) => card.artwork.genreSlug === slug)
}

function useAuthorPortraits(ids: string[]): Record<string, string | null> {
  const key = ids.join('\n')
  const [portraits, setPortraits] = useState<Record<string, string | null>>({})

  useEffect(() => {
    const authorIds = key ? key.split('\n') : []
    if (authorIds.length === 0) return
    let live = true
    void Promise.all(
      authorIds.map(async (id) => {
        try {
          const artist = await api.getArtist(id)
          const src = artist.qid && /^Q\d+$/.test(artist.qid) ? await portraitFor(artist.qid) : null
          return [id, src] as const
        } catch {
          return [id, null] as const
        }
      }),
    ).then((pairs) => {
      if (live) setPortraits(Object.fromEntries(pairs))
    })
    return () => {
      live = false
    }
  }, [key])

  return portraits
}

function dominantSlug(cards: GalleryCard[]): string {
  const counts = new Map<string, number>()
  for (const card of cards) {
    const slug = card.artwork.genreSlug
    if (!slug) continue
    counts.set(slug, (counts.get(slug) ?? 0) + 1)
  }
  let best = 'author'
  let count = 0
  for (const [slug, total] of counts) {
    if (total > count) {
      best = slug
      count = total
    }
  }
  return best
}

function formatLeft(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000))
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const seconds = total % 60
  return [hours, minutes, seconds].map((part) => String(part).padStart(2, '0')).join(':')
}

function useNow() {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(id)
  }, [])
  return now
}

function conflictCode(error: unknown): string | null {
  if (!isConflict(error)) return null
  const code = asRecord(error.payload)?.error
  return typeof code === 'string' ? code : null
}

function StyleGlyph({ slug, className }: { slug: string; className?: string }) {
  return (
    <svg className={className ?? styles.glyph} viewBox="0 0 32 32" aria-hidden="true">
      {glyphPath(slug)}
    </svg>
  )
}

function glyphPath(slug: string) {
  const stroke = {
    fill: 'none',
    stroke: 'currentColor',
    strokeWidth: 1.6,
    strokeLinecap: 'round' as const,
    strokeLinejoin: 'round' as const,
  }
  if (slug === 'renaissance') {
    return (
      <>
        <path {...stroke} d="M8 26V12M24 26V12M6 26h20M7 12h18" />
        <path {...stroke} d="M8 12c0-4.4 3.6-8 8-8s8 3.6 8 8" />
      </>
    )
  }
  if (slug === 'baroque' || slug === 'neobaroque') {
    return (
      <>
        <path {...stroke} d="M16 5.5 19.2 12l7.3.6-5.6 4.6 1.7 7.1L16 20.6 9.4 24.3l1.7-7.1L5.5 12.6 12.8 12Z" />
        <circle {...stroke} cx="16" cy="15.2" r="2.1" />
      </>
    )
  }
  if (slug === 'dutch-golden-age') {
    return (
      <>
        <rect {...stroke} x="6" y="5" width="20" height="22" rx="1.2" />
        <path {...stroke} d="M16 5v22M6 16h20" />
      </>
    )
  }
  if (slug === 'rococo') {
    return <path {...stroke} d="M8 20c2-7 4.5-10 8-10s6 3 8 10c-3 2.2-5.2 3.2-8 3.2S11 22.2 8 20Z" />
  }
  if (slug === 'romanticism') {
    return (
      <>
        <path {...stroke} d="M7 21.5c2.2-4.6 5-7 9-7 2.6 0 4.6 1 6.4 2.6" />
        <path {...stroke} d="M18.5 8.2a4.2 4.2 0 1 0 5.2 5.6A5.4 5.4 0 0 1 18.5 8.2Z" />
      </>
    )
  }
  if (slug === 'realism') {
    return (
      <>
        <circle {...stroke} cx="16" cy="10" r="3.2" />
        <path {...stroke} d="M9.5 25c.6-4.4 3.1-6.6 6.5-6.6s5.9 2.2 6.5 6.6" />
      </>
    )
  }
  if (slug === 'impressionism') {
    return (
      <>
        <circle {...stroke} cx="16" cy="16" r="4.2" />
        <path {...stroke} d="M16 5.5v3.2M16 23.3v3.2M5.5 16h3.2M23.3 16h3.2M8.4 8.4l2.2 2.2M21.4 21.4l2.2 2.2M23.6 8.4l-2.2 2.2M10.6 21.4l-2.2 2.2" />
      </>
    )
  }
  if (slug === 'post-impressionism') {
    return <path {...stroke} d="M16 6c4.8 2.4 7 5.6 7 10s-2.2 7.6-7 10c-2.2-3.4-3.2-6.4-3.2-10S13.8 9.4 16 6Z" />
  }
  if (slug === 'cubism') {
    return (
      <>
        <path {...stroke} d="M7 11.5 16 6.5l9 5v9l-9 5-9-5Z" />
        <path {...stroke} d="M7 11.5 16 16.5 25 11.5M16 16.5v9" />
      </>
    )
  }
  if (slug === 'author') {
    return (
      <>
        <circle {...stroke} cx="16" cy="16" r="10" />
        <path {...stroke} d="M12.2 18.4c.8-2.2 2.1-3.3 3.8-3.3s3 1.1 3.8 3.3" />
        <path {...stroke} d="M13.2 13.4h.1M18.8 13.4h.1" />
      </>
    )
  }
  return (
    <>
      <rect {...stroke} x="7" y="6" width="18" height="20" rx="1.5" />
      <path {...stroke} d="M7 18.5 12 14l3 2.8 4.2-4.6L25 16.8" />
    </>
  )
}

function PackPortrait({ src, name }: { src: string | null; name: string }) {
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    setFailed(false)
  }, [src])
  if (!src || failed) return <span className={styles.packInitials}>{initials(name)}</span>
  return <img className={styles.packPortrait} src={src} alt="" onError={() => setFailed(true)} />
}

function FolderTile({
  title,
  slug,
  countLabel,
  mark,
  onOpen,
}: {
  title: string
  slug: string
  countLabel: string
  mark: ReactNode
  onOpen: () => void
}) {
  const face = genreFace(slug, title)
  const tone = {
    '--folder-back': face.low,
    '--folder-front': face.mid,
    '--folder-tab': face.deep,
    '--folder-hi': face.hi,
    '--folder-ink': face.ink,
    '--accent': face.mid,
  } as CSSProperties

  return (
    <div className={styles.folderScope} style={tone}>
      <AnimatedFolder title={title} countLabel={countLabel} mark={mark} className="w-full" onOpen={onOpen} />
    </div>
  )
}

export function PacksPage() {
  const { t } = useTranslation(['packs', 'common', 'onboarding'])
  const navigate = useNavigate()
  const [params] = useSearchParams()
  const requestedStyle = params.get('style') ?? ''
  const honored = useRef('')
  const session = useSession()
  const now = useNow()
  const title = t('packs:title')
  const [odds, setOdds] = useState<PackOdds | null>(null)
  const [offers, setOffers] = useState<ShopOffers | null>(null)
  const [genres, setGenres] = useState<GenreRef[]>([])
  const [styleRows, setStyleRows] = useState<StyleSummary[]>([])
  const [cards, setCards] = useState<GalleryCard[]>([])
  const [opened, setOpened] = useState<OpenedCard[]>([])
  const [selected, setSelected] = useState<PackChoice | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [actionError, setActionError] = useState<unknown>(null)
  const [sheetError, setSheetError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [busyId, setBusyId] = useState<string | null>(null)
  const [tick, setTick] = useState(0)
  const [seenEnd, setSeenEnd] = useState('')

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      const [offersResult, oddsResult, collectionResult, galleryResult, stylesResult] = await Promise.allSettled([
        api.getOffers(),
        api.getPackOdds(),
        api.getCollection(),
        api.getWorldGallery(),
        api.listStyles(),
      ])
      if (!live) return
      if (offersResult.status === 'fulfilled') setOffers(offersResult.value)
      else setOffers(null)
      if (oddsResult.status === 'fulfilled') setOdds(oddsResult.value)
      if (galleryResult.status === 'fulfilled') setCards(galleryResult.value.cards)
      if (stylesResult.status === 'fulfilled') setStyleRows(stylesResult.value)
      const fromOdds = oddsResult.status === 'fulfilled' ? oddsResult.value.genres : []
      const fromCollection = collectionResult.status === 'fulfilled' ? collectionResult.value : []
      setGenres(fromOdds.length > 0 ? fromOdds : fromCollection)
      const catalogFailed = galleryResult.status === 'rejected'
      const genresFailed = oddsResult.status === 'rejected' && collectionResult.status === 'rejected'
      if (catalogFailed && genresFailed) {
        setError(galleryResult.status === 'rejected' ? galleryResult.reason : null)
      } else {
        setError(null)
      }
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick])

  const endsAt = offers?.endsAt ? Date.parse(offers.endsAt) : Number.NaN
  useEffect(() => {
    if (!Number.isFinite(endsAt) || endsAt > now || seenEnd === offers?.endsAt) return
    setSeenEnd(offers?.endsAt ?? '')
    setTick((value) => value + 1)
  }, [endsAt, now, offers?.endsAt, seenEnd])

  const authors = useMemo(() => authorPacks(cards), [cards])
  const authorIds = useMemo(() => authors.map((author) => author.id), [authors])
  const portraits = useAuthorPortraits(authorIds)
  const cost = odds?.genreCost ?? null
  const size = odds?.genreSize ?? null
  const coins = session.profile?.coins ?? 0
  const shards = session.profile?.shards ?? 0
  const liveOdds = odds && RARITY_ORDER.some((rarity) => odds[rarity] > 0)
  const leftLabel = Number.isFinite(endsAt) ? formatLeft(endsAt - now) : ''

  const closeSheet = useCallback(() => {
    setSelected(null)
    setSheetError(null)
  }, [])

  async function openPack(kind: OpenKind, id = '') {
    setPending(true)
    setBusyId(kind === 'daily_gift' ? 'daily' : id)
    setActionError(null)
    setSheetError(null)
    try {
      if (kind === 'daily_gift') {
        const claimed = await api.claimDaily()
        setOpened(claimed.cards)
      } else if (kind === 'author') {
        const result = await api.openPack({ artist_id: id })
        setOpened(result.cards)
        setSelected(null)
      } else {
        const result = await api.openPack({ genre_slug: id, pack_type: 'genre' })
        setOpened(result.cards)
        setSelected(null)
      }
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      if (kind === 'daily_gift') setActionError(caught)
      else setSheetError(caught)
    } finally {
      setPending(false)
      setBusyId(null)
    }
  }

  async function buyOffer(artworkId: string) {
    setPending(true)
    setBusyId(artworkId)
    setActionError(null)
    try {
      const result = await api.buyOffer(artworkId)
      setOpened(result.cards)
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setActionError(caught)
    } finally {
      setPending(false)
      setBusyId(null)
    }
  }

  const packCards = opened.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      earlyLabel: t('packs:earlyCard'),
      duplicateText: card.isNew
        ? ''
        : duplicateCaption(
            card,
            (count, shards) => t('packs:duplicateLine', { count, shards }),
            t('packs:duplicateOnly'),
          ),
    }),
  )

  function chooseGenre(genre: GenreRef) {
    const works = cardsForGenre(cards, genre.slug)
    setSheetError(null)
    setSelected({
      key: genre.slug,
      name: genre.name,
      slug: genre.slug,
      kindLabel: t('packs:genresTitle'),
      works,
      owned: genre.owned,
      total: genre.total || works.length,
      mode: { kind: 'genre', slug: genre.slug },
    })
  }

  const styleBySlug = useMemo(() => new Map(styleRows.map((style) => [style.slug, style])), [styleRows])

  useEffect(() => {
    if (!requestedStyle || honored.current === requestedStyle || genres.length === 0) return
    const genre = genres.find((item) => item.slug === requestedStyle)
    if (!genre) return
    honored.current = requestedStyle
    const works = cardsForGenre(cards, genre.slug)
    setSheetError(null)
    setSelected({
      key: genre.slug,
      name: genre.name,
      slug: genre.slug,
      kindLabel: t('packs:genresTitle'),
      works,
      owned: genre.owned,
      total: genre.total || works.length,
      mode: { kind: 'genre', slug: genre.slug },
    })
  }, [requestedStyle, genres, cards, t])

  function chooseAuthor(author: AuthorPack) {
    const owned = author.cards.filter((card) => card.artwork.owned).length
    setSheetError(null)
    setSelected({
      key: author.id,
      name: author.name,
      slug: 'author',
      kindLabel: t('packs:authorsTitle'),
      works: author.cards,
      owned,
      total: author.cards.length,
      mode: { kind: 'author', id: author.id },
    })
  }

  const friendly = conflictCode(actionError)

  function folderCount(pack: PackChoice): string {
    if (pack.mode.kind === 'author') return t('packs:packWorks', { count: pack.works.length })
    const style = styleBySlug.get(pack.slug)
    const count =
      pack.total > 0
        ? t('packs:inCollection', { owned: pack.owned, total: pack.total })
        : t('packs:packWorks', { count: pack.works.length })
    if (style?.threshold == null) return count
    return `${count} · ${t('packs:stylePoints', { points: style.points ?? 0, threshold: style.threshold })}`
  }

  return (
    <Page title={title} lead={t('packs:lead')} busy={loading || pending}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {actionError && friendly !== 'already_owned' && friendly !== 'not_offered' ? (
        <Failure error={actionError} onRetry={() => setActionError(null)} />
      ) : null}
      {friendly === 'already_owned' ? <Notice kind="pending">{t('packs:offerOwned')}</Notice> : null}
      {friendly === 'not_offered' ? <Notice kind="pending">{t('packs:offersEmpty')}</Notice> : null}

      <Section title={t('packs:offersTitle')}>
        <p className={styles.note}>{t('packs:offersLead')}</p>
        {loading ? (
          <div className={styles.offers} aria-hidden>
            {Array.from({ length: 5 }, (_, index) => (
              <div key={index} className={styles.ghost} />
            ))}
          </div>
        ) : null}
        {!loading && (offers?.items.length ?? 0) === 0 ? <Notice kind="empty">{t('packs:offersEmpty')}</Notice> : null}
        {offers && offers.items.length > 0 ? (
          <div className={styles.offers}>
            {offers.items.map((offer) => {
              const artwork = offer.artwork
              const name = artwork.title || t('common:missingImage')
              const artist = artwork.artist || t('common:artistUnknown')
              const owned = artwork.owned === true
              const pricey = coins < offer.price
              return (
                <article key={artwork.id} className={styles.offer}>
                  <Link className={styles.offerPlate} to={`/encyclopedia/artwork/${artwork.id}`}>
                    <HoloCard
                      name={name}
                      subtitle={artist}
                      number={artwork.year}
                      tone={artwork.rarity}
                      styleSlug={artwork.genreSlug}
                      art={artwork.imageUrl || undefined}
                      background={artwork.imageUrl || undefined}
                      finish={OFFER_FINISH[artwork.rarity]}
                      foil={OFFER_FOIL[artwork.rarity]}
                      pattern={artwork.rarity === 'legendary' ? 0.34 : 0.22}
                      width="100%"
                      tilt={0}
                      idle={false}
                      flippable={false}
                    />
                  </Link>
                  {leftLabel ? <p className={styles.offerTimer}>{t('packs:offerTime', { time: leftLabel })}</p> : null}
                  <button
                    type="button"
                    className={styles.offerBuy}
                    disabled={pending || owned || pricey}
                    aria-label={t('packs:offerLabel', {
                      title: name,
                      artist,
                      time: leftLabel,
                      price: offer.price,
                    })}
                    onClick={() => void buyOffer(artwork.id)}
                  >
                    {owned ? t('packs:offerOwned') : t('packs:offerBuy', { price: offer.price })}
                  </button>
                </article>
              )
            })}
          </div>
        ) : null}
      </Section>

      <Section title={t('packs:genresTitle')}>
        <p className={styles.note}>
          {size !== null ? t('packs:genresLead', { size }) : t('packs:genresLeadPlain')}
        </p>
        <p>
          <Link className="textLink" to="/">
            {t('packs:stylesLink')}
          </Link>
        </p>
        {!loading && genres.length === 0 ? <Notice kind="empty">{t('onboarding:noGenres')}</Notice> : null}
        <div className={styles.folders}>
          {genres.map((genre) => {
            const works = cardsForGenre(cards, genre.slug)
            const total = genre.total || works.length
            const style = styleBySlug.get(genre.slug)
            const count =
              total > 0
                ? t('packs:inCollection', { owned: genre.owned, total })
                : t('packs:packWorks', { count: works.length })
            const points =
              style?.threshold != null
                ? t('packs:stylePoints', { points: style.points ?? 0, threshold: style.threshold })
                : ''
            return (
              <FolderTile
                key={genre.slug}
                title={genre.name}
                slug={genre.slug}
                countLabel={points ? `${count} · ${points}` : count}
                mark={<StyleGlyph slug={genre.slug} className={styles.packGlyph} />}
                onOpen={() => chooseGenre(genre)}
              />
            )
          })}
        </div>
      </Section>

      <Section title={t('packs:authorsTitle')}>
        <p className={styles.note}>
          {size !== null ? t('packs:authorsLead', { size }) : t('packs:authorsLeadPlain')}
        </p>
        {!loading && authors.length === 0 ? <Notice kind="empty">{t('packs:authorsEmpty')}</Notice> : null}
        <div className={styles.folders}>
          {authors.map((author) => (
            <FolderTile
              key={author.id}
              title={author.name}
              slug={dominantSlug(author.cards)}
              countLabel={t('packs:packWorks', { count: author.cards.length })}
              mark={<PackPortrait name={author.name} src={portraits[author.id] ?? null} />}
              onOpen={() => chooseAuthor(author)}
            />
          ))}
        </div>
      </Section>

      <section className={styles.gift}>
        <div>
          <h2>{t('packs:giftName')}</h2>
          <p className={styles.note}>{t('packs:giftLead')}</p>
        </div>
        <Button disabled={pending} onClick={() => void openPack('daily_gift')}>
          {busyId === 'daily' ? t('common:loading') : t('packs:openGift')}
        </Button>
      </section>

      {opened.length > 0 ? (
        <PackDeck
          cards={packCards}
          onLearnMore={(card) => {
            const source = opened.find((item) => item.id === card.id)
            if (source) navigate(`/encyclopedia/artwork/${source.artwork.id}`)
          }}
          onDone={() => setOpened([])}
        />
      ) : null}

      {!loading ? (
        <Section title={t('packs:oddsTitle')}>
          {liveOdds && odds ? (
            <ul className={styles.odds}>
              {RARITY_ORDER.map((rarity) => (
                <li key={rarity} data-rarity={rarity}>
                  <strong>{odds[rarity]}%</strong>
                  <span>{t(`common:rarity.${rarity}`)}</span>
                  {odds.points[rarity] !== null ? (
                    <span>{t('packs:pointsValue', { count: odds.points[rarity] })}</span>
                  ) : null}
                </li>
              ))}
            </ul>
          ) : (
            <p className={styles.copy}>{t('packs:startingOdds')}</p>
          )}
          {odds && odds.epicEvery !== null ? (
            <>
              <p className={styles.copy}>{t('packs:pityEpic', { since: odds.packsSinceEpic, every: odds.epicEvery })}</p>
              <span
                className={styles.meter}
                role="meter"
                aria-label={t('packs:pityTitle')}
                aria-valuemin={0}
                aria-valuemax={odds.epicEvery}
                aria-valuenow={odds.packsSinceEpic}
              >
                <span
                  style={{
                    width: `${odds.epicEvery > 0 ? Math.min(100, Math.round((odds.packsSinceEpic / odds.epicEvery) * 100)) : 0}%`,
                  }}
                />
              </span>
            </>
          ) : null}
          {odds && odds.legendEvery !== null ? (
            <>
              <p className={styles.copy}>{t('packs:pityLegend', { since: odds.packsSinceLegend, every: odds.legendEvery })}</p>
              <span
                className={styles.meter}
                role="meter"
                aria-label={t('packs:pityTitle')}
                aria-valuemin={0}
                aria-valuemax={odds.legendEvery}
                aria-valuenow={odds.packsSinceLegend}
              >
                <span
                  style={{
                    width: `${odds.legendEvery > 0 ? Math.min(100, Math.round((odds.packsSinceLegend / odds.legendEvery) * 100)) : 0}%`,
                  }}
                />
              </span>
            </>
          ) : null}
          {odds ? null : (
            <p className={styles.copy}>{t('packs:pityEmpty')}</p>
          )}
          <p className={styles.note}>{t('packs:rarityNote')}</p>
        </Section>
      ) : null}

      {selected ? (
        <PackSheet
          pack={selected}
          size={size}
          cost={cost}
          coins={coins}
          shards={shards}
          pending={pending}
          error={sheetError}
          mark={
            selected.mode.kind === 'author' ? (
              <PackPortrait name={selected.name} src={portraits[selected.mode.id] ?? null} />
            ) : (
              <StyleGlyph slug={selected.slug} className={styles.packGlyph} />
            )
          }
          countLabel={folderCount(selected)}
          onClose={closeSheet}
          onBuy={() => {
            if (selected.mode.kind === 'genre') void openPack('genre', selected.mode.slug)
            else void openPack('author', selected.mode.id)
          }}
          onRetry={() => {
            if (selected.mode.kind === 'genre') void openPack('genre', selected.mode.slug)
            else void openPack('author', selected.mode.id)
          }}
        />
      ) : null}
    </Page>
  )
}

function PackSheet({
  pack,
  size,
  cost,
  coins,
  shards,
  pending,
  error,
  mark,
  countLabel,
  onClose,
  onBuy,
  onRetry,
}: {
  pack: PackChoice
  size: number | null
  cost: number | null
  coins: number
  shards: number
  pending: boolean
  error: unknown
  mark: ReactNode
  countLabel: string
  onClose: () => void
  onBuy: () => void
  onRetry: () => void
}) {
  const { t } = useTranslation(['packs', 'common'])
  const shortCoins = cost !== null && coins < cost
  const faceSlug = pack.mode.kind === 'author' ? dominantSlug(pack.works) : pack.slug
  const face = genreFace(faceSlug, pack.name)
  const tone = {
    '--folder-back': face.low,
    '--folder-front': face.mid,
    '--folder-tab': face.deep,
    '--folder-hi': face.hi,
    '--folder-ink': face.ink,
    '--accent': face.mid,
  } as CSSProperties
  const ranked = useMemo(() => {
    return [...pack.works].sort(
      (left, right) =>
        RARITY_RANK[left.artwork.rarity] - RARITY_RANK[right.artwork.rarity] ||
        left.artwork.title.localeCompare(right.artwork.title, 'ru'),
    )
  }, [pack.works])

  useEffect(() => {
    const previous = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    const shell = document.querySelector('.shell')
    if (shell instanceof HTMLElement) shell.inert = true
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => {
      document.body.style.overflow = previous
      if (shell instanceof HTMLElement) shell.inert = false
      window.removeEventListener('keydown', onKey)
    }
  }, [onClose])

  const description =
    ranked.length > 0 && size !== null ? t('packs:dropLine', { pool: ranked.length, size }) : t('packs:poolEmpty')

  return createPortal(
    <div className={`galleryVeil ${styles.veil}`} role="dialog" aria-modal="true" aria-label={pack.name}>
      <button type="button" className="galleryClose" onClick={onClose} autoFocus>
        {t('common:close')}
      </button>
      <div className={styles.sheet}>
        <div className={styles.stage}>
          <div className={styles.pedestal}>
            <div className={styles.packHero}>
              <div className={styles.folderScope} style={tone}>
                <AnimatedFolder title={pack.name} countLabel={countLabel} mark={mark} still />
              </div>
            </div>
            <div className={styles.floor} aria-hidden="true" />
          </div>
        </div>
        <div className={`galleryCopy ${styles.dossier}`}>
          <p className="galleryChapter">{pack.kindLabel}</p>
          <h1 data-style={cardStyle(faceSlug)}>{pack.name}</h1>
          <p className="galleryByline">{description}</p>
          {pack.total > 0 ? (
            <p className="galleryOwned" data-owned={pack.owned > 0 ? 'true' : 'false'}>
              {t('packs:inCollection', { owned: pack.owned, total: pack.total })}
            </p>
          ) : null}
          <div className={styles.side}>
            <button type="button" className={styles.open} disabled={pending || shortCoins} onClick={() => onBuy()}>
              {cost !== null ? t('packs:buyPack', { cost }) : t('packs:buyPackPlain')}
            </button>
            <p className={styles.balance}>{t('packs:balances', { coins, shards })}</p>
            {shortCoins && cost !== null ? <p className={styles.short}>{t('packs:shortCoins', { cost, coins })}</p> : null}
          </div>
        </div>
      </div>
      {error ? (
        <div className={styles.alert}>
          <Failure error={error} onRetry={onRetry} />
        </div>
      ) : null}
      {ranked.length > 0 ? (
        <section className={styles.pool} aria-label={t('packs:poolTitle')}>
          <h2 className="galleryChapter">{t('packs:poolTitle')}</h2>
          <div className={styles.rail}>
            {ranked.map((work) => {
              const artwork = work.artwork
              const rarity = artwork.rarity
              return (
                <Link
                  key={artwork.id}
                  className={`${styles.plateLink} platePeek`}
                  data-rarity={rarity}
                  to={`/encyclopedia/artwork/${artwork.id}`}
                >
                  <HoloCard
                    name={artwork.title || t('common:missingImage')}
                    subtitle={artwork.artist || t('common:artistUnknown')}
                    number={artwork.year || undefined}
                    tone={rarity}
                    styleSlug={artwork.genreSlug}
                    art={artwork.imageUrl || undefined}
                    background={artwork.imageUrl || undefined}
                    finish={OFFER_FINISH[rarity]}
                    foil={OFFER_FOIL[rarity]}
                    pattern={rarity === 'legendary' ? 0.34 : 0.22}
                    width="100%"
                    tilt={0}
                    idle={false}
                    flippable={false}
                    playback="hover"
                  />
                  <span className="plateMeta">
                    <span className="plateNote">{t('packs:ownersHover', { percent: Math.round(work.ownersPercent) })}</span>
                  </span>
                  <span className="galleryRarity" data-rarity={rarity}>
                    {t(`common:rarity.${rarity}`)}
                  </span>
                </Link>
              )
            })}
          </div>
        </section>
      ) : (
        <p className={`galleryProse ${styles.emptyPool}`}>{t('packs:poolEmpty')}</p>
      )}
    </div>,
    document.body,
  )
}
