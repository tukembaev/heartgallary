import { HuntScale, PackOpener } from '@heartgallery/ui'
import { useEffect, useId, useState, type CSSProperties } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import type { GenreRef, Hunt, OpenedCard, PackOdds, Rarity } from '../api/types'
import { Failure, Notice, usePageTitle } from '../components/Chrome'
import { artworkAlt, toPackCard } from '../lib/present'
import { useSession } from '../session'
import styles from './PacksPage.module.css'

const RARITY_ORDER: Rarity[] = ['common', 'rare', 'epic', 'legendary']

const RARITY_COLOR: Record<Rarity, string> = {
  common: '#d9d0c4',
  rare: '#8ed7ad',
  epic: '#b7c7f7',
  legendary: '#f0d48a',
}

const EARLY = ['renaissance', 'baroque', 'dutch-golden-age', 'rococo']
const LATER = ['romanticism', 'realism', 'impressionism', 'post-impressionism']

type Tone = 'warm' | 'wine' | 'ink'

type Shelf = {
  id: string
  titleKey: 'shelfEarly' | 'shelfLater' | 'shelfRest'
  tone: Tone
  items: GenreRef[]
}

type Face = {
  stamp: string
  hi: string
  mid: string
  low: string
  deep: string
  ink: string
}

const FACES: Record<string, Face> = {
  renaissance: { stamp: 'ВОЗРОЖДЕНИЕ', hi: '#fff8d6', mid: '#f0c44a', low: '#c48a12', deep: '#8a5a0b', ink: '#5a3a09' },
  baroque: { stamp: 'БАРОККО', hi: '#ffe7c4', mid: '#e0a04a', low: '#a86420', deep: '#6a3810', ink: '#4a280c' },
  'dutch-golden-age': { stamp: 'ГОЛЛАНДИЯ', hi: '#ffffff', mid: '#d5dee8', low: '#8f9bab', deep: '#556270', ink: '#243040' },
  rococo: { stamp: 'РОКОКО', hi: '#fff1df', mid: '#f2c9a0', low: '#d3926a', deep: '#a86448', ink: '#6a3c2a' },
  romanticism: { stamp: 'РОМАНТИЗМ', hi: '#f8dcc0', mid: '#d48448', low: '#8d4a28', deep: '#5a2c16', ink: '#3d1c10' },
  realism: { stamp: 'РЕАЛИЗМ', hi: '#f3d7b0', mid: '#c48b4c', low: '#7d5230', deep: '#4e311c', ink: '#3a2414' },
  impressionism: { stamp: 'ИМПРЕССИОНИЗМ', hi: '#fff7c8', mid: '#f2d35a', low: '#d4a31a', deep: '#8a6a10', ink: '#4e3c08' },
  'post-impressionism': { stamp: 'ПОСТ', hi: '#ffe0c8', mid: '#e08a48', low: '#b85a28', deep: '#6e3018', ink: '#4a2010' },
  daily: { stamp: 'ДАР', hi: '#f6ecff', mid: '#c9b0ea', low: '#7d5cb8', deep: '#432868', ink: '#2c1a4a' },
}

function cardTitle(genre: GenreRef) {
  if (genre.slug === 'dutch-golden-age') return 'Голландия'
  return genre.name
}

function faceFor(slug: string, fallback: string): Face {
  return (
    FACES[slug] ?? {
      stamp: fallback.slice(0, 12).toUpperCase(),
      hi: '#fff4d0',
      mid: '#e2b34a',
      low: '#a87820',
      deep: '#6a4810',
      ink: '#3e2a08',
    }
  )
}

function groupGenres(genres: GenreRef[]): Shelf[] {
  const bySlug = new Map(genres.map((genre) => [genre.slug, genre]))
  const take = (slugs: string[]) => slugs.flatMap((slug) => {
    const genre = bySlug.get(slug)
    return genre ? [genre] : []
  })
  const early = take(EARLY)
  const later = take(LATER)
  const used = new Set([...early, ...later].map((genre) => genre.slug))
  const rest = genres.filter((genre) => !used.has(genre.slug))
  const shelves: Shelf[] = []
  if (early.length) shelves.push({ id: 'early', titleKey: 'shelfEarly', tone: 'warm', items: early })
  if (later.length) shelves.push({ id: 'later', titleKey: 'shelfLater', tone: 'wine', items: later })
  if (rest.length) shelves.push({ id: 'rest', titleKey: 'shelfRest', tone: 'warm', items: rest })
  return shelves
}

function PackFace({ slug, label }: { slug: string; label: string }) {
  const uid = useId().replace(/:/g, '')
  const face = faceFor(slug, label)
  const stamp = face.stamp
  const stampSize = stamp.length >= 13 ? 10.5 : stamp.length >= 10 ? 13.5 : stamp.length >= 7 ? 16 : 20

  return (
    <svg className={styles.foil} viewBox="0 0 168 224" aria-hidden>
      <defs>
        <linearGradient id={`${uid}-foil`} x1="18" y1="12" x2="150" y2="214" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor={face.hi} />
          <stop offset="34%" stopColor={face.mid} />
          <stop offset="68%" stopColor={face.low} />
          <stop offset="100%" stopColor={face.hi} />
        </linearGradient>
        <linearGradient id={`${uid}-sheen`} x1="20" y1="16" x2="120" y2="180" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#fff" stopOpacity="0.72" />
          <stop offset="36%" stopColor="#fff" stopOpacity="0" />
          <stop offset="100%" stopColor="#fff" stopOpacity="0.18" />
        </linearGradient>
        <linearGradient id={`${uid}-fold`} x1="112" y1="14" x2="150" y2="52" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#fff" stopOpacity="0.9" />
          <stop offset="100%" stopColor={face.deep} />
        </linearGradient>
      </defs>
      <path
        d="M30 14h82l36 36v148a16 16 0 0 1-16 16H30a16 16 0 0 1-16-16V30a16 16 0 0 1 16-16Z"
        fill={`url(#${uid}-foil)`}
        stroke={face.deep}
        strokeWidth="1.25"
      />
      <path d="M112 14.5 147.5 50H126a14 14 0 0 1-14-14V14.5Z" fill={`url(#${uid}-fold)`} />
      <path
        d="M38 32h66l18 18v122a8 8 0 0 1-8 8H38a8 8 0 0 1-8-8V40a8 8 0 0 1 8-8Z"
        fill="none"
        stroke={face.ink}
        strokeOpacity="0.38"
        strokeWidth="1.4"
      />
      <path
        d="M44 40h54l12 12v108a5 5 0 0 1-5 5H44a5 5 0 0 1-5-5V45a5 5 0 0 1 5-5Z"
        fill="none"
        stroke={face.ink}
        strokeOpacity="0.22"
        strokeWidth="0.9"
      />
      <path
        d="M30 14h82l36 36v148a16 16 0 0 1-16 16H30a16 16 0 0 1-16-16V30a16 16 0 0 1 16-16Z"
        fill={`url(#${uid}-sheen)`}
      />
      <path d="M46 58h8M114 78h7M42 150h6" stroke="#fff" strokeWidth="1.2" strokeLinecap="round" opacity="0.8" />
      <path
        fill="#fff"
        fillOpacity="0.9"
        d="m52 46 1.1 3.2 3.2 1.1-3.2 1.1L52 54.6l-1.1-3.2-3.2-1.1 3.2-1.1L52 46Zm68 28 1 2.6 2.6 1-2.6 1-1 2.6-1-2.6-2.6-1 2.6-1 1-2.6Zm-62 78 .8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8.8-2.2Z"
      />
      <text
        x="84"
        y="72"
        textAnchor="middle"
        fill={face.ink}
        fillOpacity="0.78"
        fontFamily="Unbounded, Manrope, sans-serif"
        fontSize="10"
        letterSpacing="3.2"
      >
        HEART
      </text>
      <path
        d="M77 96c0-3.3 2.5-5.4 5.1-5.4 1.8 0 3.1 1 3.9 2.4.8-1.4 2.1-2.4 3.9-2.4 2.6 0 5.1 2.1 5.1 5.4 0 5.5-6 9.4-9 11.9-3-2.5-9-6.4-9-11.9Z"
        fill={face.ink}
        fillOpacity="0.88"
      />
      <text
        x="84"
        y="138"
        textAnchor="middle"
        fill={face.ink}
        fontFamily="Unbounded, Manrope, sans-serif"
        fontSize={stampSize}
        fontWeight="700"
        letterSpacing={stamp.length > 12 ? '0' : stamp.length > 9 ? '0.5' : '1.1'}
      >
        {stamp}
      </text>
      <text
        x="84"
        y="176"
        textAnchor="middle"
        fill={face.ink}
        fillOpacity="0.62"
        fontFamily="Georgia, 'Times New Roman', serif"
        fontSize="9"
        letterSpacing="2.6"
      >
        GALLERY
      </text>
    </svg>
  )
}

function CoinMark() {
  return (
    <svg className={styles.coin} viewBox="0 0 16 16" aria-hidden>
      <circle cx="8" cy="8" r="7" fill="#f3c64e" />
      <circle cx="8" cy="8" r="5.15" fill="none" stroke="#8a6416" strokeWidth="1" />
      <path d="M8 4.7v6.6M6.15 6.35h2.7a1.45 1.45 0 0 1 0 2.9H6.15" fill="none" stroke="#8a6416" strokeWidth="1.05" strokeLinecap="round" />
    </svg>
  )
}

export function PacksPage() {
  const { t } = useTranslation(['packs', 'common', 'onboarding'])
  const navigate = useNavigate()
  const session = useSession()
  const title = t('packs:title')
  usePageTitle(title)
  const [odds, setOdds] = useState<PackOdds | null>(null)
  const [genres, setGenres] = useState<GenreRef[]>([])
  const [hunts, setHunts] = useState<Hunt[]>([])
  const [slug, setSlug] = useState('')
  const [cards, setCards] = useState<OpenedCard[]>([])
  const [chance, setChance] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [actionError, setActionError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [busySlug, setBusySlug] = useState<string | null>(null)
  const [lastKind, setLastKind] = useState<'genre' | 'daily_gift'>('genre')
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      const [oddsResult, collectionResult, huntsResult] = await Promise.allSettled([
        api.getPackOdds(),
        api.getCollection(),
        api.getHunts(),
      ])
      if (!live) return
      const failures = [oddsResult, collectionResult, huntsResult].filter((item) => item.status === 'rejected')
      if (oddsResult.status === 'fulfilled') {
        setOdds(oddsResult.value)
        setChance(oddsResult.value.chanceText)
        const fromOdds = oddsResult.value.genres
        const fromCollection = collectionResult.status === 'fulfilled' ? collectionResult.value : []
        const list = fromOdds.length > 0 ? fromOdds : fromCollection
        setGenres(list)
        setSlug((current) => current || list[0]?.slug || '')
        if (oddsResult.value.hunts.length > 0) setHunts(oddsResult.value.hunts)
      } else if (collectionResult.status === 'fulfilled') {
        setGenres(collectionResult.value)
        setSlug((current) => current || collectionResult.value[0]?.slug || '')
      }
      if (huntsResult.status === 'fulfilled') setHunts(huntsResult.value)
      if (oddsResult.status === 'rejected' && collectionResult.status === 'rejected') {
        setError(oddsResult.reason)
      } else if (failures.length === 3) {
        setError(failures[0]?.status === 'rejected' ? failures[0].reason : null)
      } else {
        setError(null)
      }
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick])

  async function open(kind: 'genre' | 'daily_gift', genreSlug = slug) {
    setPending(true)
    setLastKind(kind)
    setBusySlug(kind === 'daily_gift' ? 'daily' : genreSlug)
    setActionError(null)
    try {
      const opened = await api.openPack(
        kind === 'genre' ? { genre_slug: genreSlug, pack_type: 'genre' } : { pack_type: 'daily_gift' },
      )
      setSlug(genreSlug)
      setCards(opened.cards)
      if (opened.chanceText) setChance(opened.chanceText)
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setActionError(caught)
    } finally {
      setPending(false)
      setBusySlug(null)
    }
  }

  const packCards = cards.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      duplicateText: t('packs:duplicateShards', { count: card.shards }),
    }),
  )
  const liveOdds = odds && RARITY_ORDER.some((rarity) => odds[rarity] > 0)
  const cost = odds?.genreCost ?? 100
  const coins = session.profile?.coins ?? 0
  const short = coins < cost
  const shelves = groupGenres(genres)

  return (
    <article className={styles.shop} aria-busy={loading || pending || undefined}>
      <h1 className={styles.srOnly}>{title}</h1>
      <p className={styles.srOnly}>
        {t('packs:lead')} {t('packs:genrePrice', { size: odds?.genreSize ?? 5, cost })}
      </p>
      <div className={styles.watermark} aria-hidden>
        {Array.from({ length: 7 }, (_, index) => (
          <span key={index}>GALLERY</span>
        ))}
      </div>

      {loading ? (
        <p className={styles.copy} role="status">
          {t('common:loading')}
        </p>
      ) : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {actionError ? (
        <Failure error={actionError} onRetry={() => void open(lastKind, slug)} />
      ) : null}

      {loading ? (
        <>
          <ShelfSkeleton tone="warm" />
          <ShelfSkeleton tone="wine" />
        </>
      ) : null}

      {!loading && genres.length === 0 ? <Notice kind="empty">{t('onboarding:noGenres')}</Notice> : null}

      {shelves.map((shelf) => (
        <section key={shelf.id} className={styles.block} aria-labelledby={`packs-${shelf.id}`}>
          <h2 id={`packs-${shelf.id}`} className={styles.shelfTitle}>
            <span className={styles.bracket} aria-hidden>
              [
            </span>
            {t(`packs:${shelf.titleKey}`)}
            <span className={styles.bracket} aria-hidden>
              ]
            </span>
          </h2>
          <div className={styles.shelf} data-tone={shelf.tone}>
            <div className={styles.grid}>
              {shelf.items.map((genre) => (
                <button
                  key={genre.slug}
                  type="button"
                  className={styles.card}
                  data-opening={busySlug === genre.slug || undefined}
                  aria-disabled={short || undefined}
                  disabled={pending}
                  aria-label={
                    short
                      ? t('packs:shortCoins', { cost, coins })
                      : t('packs:openNamed', {
                          name: genre.name,
                          cost,
                          owned: genre.owned,
                          total: genre.total,
                        })
                  }
                  onClick={() => {
                    if (short || pending) return
                    void open('genre', genre.slug)
                  }}
                >
                  <PackFace slug={genre.slug} label={genre.name} />
                  <span className={styles.name}>{cardTitle(genre)}</span>
                  {genre.total > 0 ? (
                    <span className={styles.count}>{t('packs:inCollection', { owned: genre.owned, total: genre.total })}</span>
                  ) : null}
                  <span className={styles.price}>
                    {cost}
                    <CoinMark />
                  </span>
                </button>
              ))}
            </div>
          </div>
        </section>
      ))}

      {short && !loading ? (
        <p className={styles.hint} role="status">
          {t('packs:shortCoins', { cost, coins })}
        </p>
      ) : null}

      {!loading ? (
      <section className={styles.block} aria-labelledby="packs-gift">
        <h2 id="packs-gift" className={styles.shelfTitle}>
          <span className={styles.bracket} aria-hidden>
            [
          </span>
          {t('packs:shelfGift')}
          <span className={styles.bracket} aria-hidden>
            ]
          </span>
        </h2>
        <div className={styles.shelf} data-tone="ink">
          <div className={styles.grid}>
            <button
              type="button"
              className={styles.card}
              data-opening={busySlug === 'daily' || undefined}
              disabled={pending}
              aria-label={t('packs:openGift')}
              onClick={() => void open('daily_gift')}
            >
              <PackFace slug="daily" label={t('packs:giftName')} />
              <span className={styles.name}>{t('packs:giftName')}</span>
              <span className={`${styles.price} ${styles.priceFree}`}>{t('packs:free')}</span>
            </button>
          </div>
        </div>
      </section>
      ) : null}

      {cards.length > 0 ? (
        <PackOpener
          cards={packCards}
          emptyMessage={t('packs:emptyPack', { cost })}
          nextLabel={t('packs:next')}
          doneLabel={t('packs:done')}
          skipLabel={t('packs:skip')}
          backLabel={t('packs:back')}
          learnMoreLabel={t('packs:learnMore')}
          summaryTitle={t('packs:summary')}
          formatProgress={(current, total) => t('packs:progress', { current, total })}
          onLearnMore={(card) => {
            const source = cards.find((item) => item.id === card.id)
            if (source) navigate(`/encyclopedia/artwork/${source.artwork.id}`)
          }}
          onDone={() => setCards([])}
        />
      ) : null}

      {!loading ? (
      <section className={styles.dossier} aria-labelledby="packs-dossier">
        <h2 id="packs-dossier" className={styles.shelfTitle}>
          <span className={styles.bracket} aria-hidden>
            [
          </span>
          {t('packs:dossierTitle')}
          <span className={styles.bracket} aria-hidden>
            ]
          </span>
        </h2>
        {liveOdds && odds ? (
          <ul className={styles.odds}>
            {RARITY_ORDER.map((rarity) => (
              <li key={rarity}>
                <strong style={{ '--swatch': RARITY_COLOR[rarity] } as CSSProperties}>{odds[rarity]}%</strong>
                <span>{t(`common:rarity.${rarity}`)}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className={styles.copy}>{t('packs:startingOdds')}</p>
        )}
        {odds ? (
          <>
            <p className={styles.copy}>{t('packs:pityEpic', { since: odds.packsSinceEpic, every: odds.epicEvery })}</p>
            <p className={styles.copy}>{t('packs:pityLegend', { since: odds.packsSinceLegend, every: odds.legendEvery })}</p>
          </>
        ) : (
          <p className={styles.copy}>{t('packs:pityEmpty')}</p>
        )}
        {odds?.huntWeight ? <p className={styles.note}>{t('packs:huntWeight', { weight: odds.huntWeight })}</p> : null}
        <p className={styles.note}>{chance ? t('packs:huntChance', { chance }) : t('packs:huntChanceEmpty')}</p>
        {hunts.length > 0 ? (
          <div className={styles.huntPaper}>
            {hunts.map((hunt) => (
              <HuntScale
                key={hunt.id}
                progress={hunt.progress}
                goal={hunt.goal || 1}
                caption={hunt.chanceText || hunt.artwork?.title || t('packs:huntTitle')}
              />
            ))}
          </div>
        ) : null}
        <p className={styles.note}>{t('packs:rarityNote')}</p>
      </section>
      ) : null}
    </article>
  )
}

function ShelfSkeleton({ tone }: { tone: Tone }) {
  return (
    <div className={styles.block} aria-hidden>
      <div className={styles.shelf} data-tone={tone}>
        <div className={styles.grid}>
          {Array.from({ length: 4 }, (_, index) => (
            <div key={index} className={styles.ghost} />
          ))}
        </div>
      </div>
    </div>
  )
}
