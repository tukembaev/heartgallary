import { useEffect, useMemo, useRef, useState } from 'react'
import type { CSSProperties, KeyboardEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import { ApiError, NotImplementedError } from '../api/errors'
import type { ArtistRef, Artwork, CollectionGenre, GenreRef, Mastery, MuseumView, Rarity, StyleSummary } from '../api/types'
import { ArtworkPlate } from '../components/ArtworkPlate'
import HoloCard, { TONE_FINISH, TONE_FOIL } from '../components/ui/holo-card'
import { Failure, Notice, usePageTitle } from '../components/Chrome'
import { artworkAlt } from '../lib/present'
import { useSession } from '../session'
import styles from './MuseumPage.module.css'

const TABS = ['gallery', 'collection', 'styles'] as const
const SORTS = ['rarity', 'title', 'artist'] as const
const SLOT_COUNT = 20
const RARITY_RANK: Record<Rarity, number> = { legendary: 0, epic: 1, rare: 2, common: 3 }

const ACCENT: Record<string, string> = {
  renaissance: '#e0b15a',
  baroque: '#d4924a',
  'dutch-golden-age': '#9eb0c4',
  rococo: '#e7b08a',
  romanticism: '#c46a3a',
  realism: '#c4a06a',
  impressionism: '#e6c85a',
  'post-impressionism': '#d47848',
}

type Tab = (typeof TABS)[number]
type SortKey = (typeof SORTS)[number]
type ShelfCard = { cardId: string; artwork: Artwork; count: number; mastery: Mastery | null }
type Shelf = {
  id: string
  slug: string
  name: string
  owned: number
  total: number
  copies: number
  cards: ShelfCard[]
}

function accentFor(slug: string) {
  return ACCENT[slug] ?? '#e2b34a'
}

function byRarity(left: ShelfCard, right: ShelfCard) {
  const rank = RARITY_RANK[left.artwork.rarity] - RARITY_RANK[right.artwork.rarity]
  if (rank !== 0) return rank
  return left.artwork.title.localeCompare(right.artwork.title, 'ru')
}

function bySort(sort: SortKey) {
  return (left: ShelfCard, right: ShelfCard) => {
    if (sort === 'title') return left.artwork.title.localeCompare(right.artwork.title, 'ru')
    if (sort === 'artist') {
      const artist = left.artwork.artist.localeCompare(right.artwork.artist, 'ru')
      if (artist !== 0) return artist
      return left.artwork.title.localeCompare(right.artwork.title, 'ru')
    }
    return byRarity(left, right)
  }
}

function cardsOf(genre: GenreRef, page: CollectionGenre | null): ShelfCard[] {
  return (page?.items ?? []).flatMap((item) => {
    if (!item.owned || !item.cardId) return []
    return [
      {
        cardId: item.cardId,
        artwork: {
          ...item.artwork,
          genreId: item.artwork.genreId || genre.id || null,
          genreSlug: item.artwork.genreSlug || page?.slug || genre.slug,
          genreName: item.artwork.genreName || page?.name || genre.name,
        },
        count: Math.max(1, item.count),
        mastery: item.mastery,
      },
    ]
  })
}

function readTab(value: string | null, stylesVisible: boolean): Tab {
  if (value === 'styles' && stylesVisible) return 'styles'
  if (value === 'collection') return 'collection'
  return 'gallery'
}

export function MuseumPage() {
  const { t } = useTranslation(['museum', 'common'])
  const session = useSession()
  const [params, setParams] = useSearchParams()
  const requested = params.get('user')
  const mine = !requested || requested === session.profile?.userId
  const userId = requested || session.profile?.userId || ''
  const [museum, setMuseum] = useState<MuseumView | null>(null)
  const [shelves, setShelves] = useState<Shelf[] | null>(null)
  const [museumLoading, setMuseumLoading] = useState(true)
  const [cardsLoading, setCardsLoading] = useState(true)
  const [museumError, setMuseumError] = useState<unknown>(null)
  const [cardsError, setCardsError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [sort, setSort] = useState<SortKey>('rarity')
  const [sortOpen, setSortOpen] = useState(false)
  const [favorites, setFavorites] = useState<ArtistRef[]>([])
  const [styleRows, setStyleRows] = useState<StyleSummary[] | null>(null)
  const sortRef = useRef<HTMLDivElement>(null)
  const profileOpen = Boolean(museum) && !museum?.hidden
  const stylesVisible = mine || profileOpen
  const tab = readTab(params.get('tab'), stylesVisible)
  const tabs: Tab[] = stylesVisible ? [...TABS] : ['gallery', 'collection']
  const boardRows = mine ? styleRows : museum ? (museum.styles ?? []) : null

  useEffect(() => {
    let live = true
    if (!userId) {
      setMuseumLoading(session.status === 'loading')
      setMuseum(null)
      if (session.status === 'loading') setMuseumError(null)
      else if (session.status === 'unavailable') setMuseumError(new NotImplementedError('GET /v1/me'))
      else setMuseumError(new ApiError(401, 'unauthorized'))
      return () => {
        live = false
      }
    }
    setMuseumLoading(true)
    void api.getMuseum(userId).then(
      (next) => {
        if (!live) return
        setMuseum(next)
        setMuseumError(null)
        setMuseumLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setMuseumError(caught)
        setMuseumLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [userId, tick, session.status])

  useEffect(() => {
    if (!mine) {
      setStyleRows(null)
      return
    }
    let live = true
    void api.listStyles().then(
      (rows) => {
        if (live) setStyleRows(rows)
      },
      () => {
        if (live) setStyleRows([])
      },
    )
    return () => {
      live = false
    }
  }, [mine, tick])

  useEffect(() => {
    let live = true
    if (!mine || !userId) {
      if (session.status !== 'loading') setCardsLoading(false)
      return () => {
        live = false
      }
    }
    setCardsLoading(true)
    void (async () => {
      try {
        const genres = await api.getCollection()
        const pages = await Promise.all(genres.map((genre) => api.getCollectionGenre(genre.slug).catch(() => null)))
        if (!live) return
        setShelves(
          genres.map((genre, index) => {
            const cards = cardsOf(genre, pages[index])
            return {
              id: genre.id || genre.slug,
              slug: genre.slug,
              name: genre.name,
              owned: genre.owned,
              total: genre.total,
              copies: cards.reduce((sum, card) => sum + card.count, 0),
              cards,
            }
          }),
        )
        setCardsError(null)
      } catch (caught) {
        if (!live) return
        setCardsError(caught)
        setShelves(null)
      } finally {
        if (live) setCardsLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [mine, userId, tick, session.status])

  useEffect(() => {
    if (!mine || !userId) {
      setFavorites([])
      return
    }
    let live = true
    void api.favoriteArtists().then(
      (next) => {
        if (live) setFavorites(next)
      },
      () => {
        if (live) setFavorites([])
      },
    )
    return () => {
      live = false
    }
  }, [mine, userId, tick])

  useEffect(() => {
    if (!sortOpen) return
    function onPointer(event: PointerEvent) {
      if (!sortRef.current?.contains(event.target as Node)) setSortOpen(false)
    }
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key === 'Escape') setSortOpen(false)
    }
    document.addEventListener('pointerdown', onPointer)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onPointer)
      document.removeEventListener('keydown', onKey)
    }
  }, [sortOpen])

  const slotCards = useMemo<ShelfCard[]>(
    () =>
      (museum?.slots ?? []).flatMap((slot) =>
        slot ? [{ cardId: slot.cardId, artwork: slot.artwork, count: 1, mastery: null }] : [],
      ),
    [museum],
  )
  const ownedCards = mine ? (shelves ?? []).flatMap((shelf) => shelf.cards) : slotCards
  const name = museum?.nickname || session.profile?.nickname || ''
  const heading = mine ? t('museum:title') : t('museum:friendTitle', { name: name || t('museum:title') })
  usePageTitle(heading)

  const galleryCards = useMemo(() => [...ownedCards].sort(bySort(sort)), [ownedCards, sort])
  const coverUrl = useMemo(
    () => [...ownedCards].sort(byRarity).find((card) => card.artwork.imageUrl)?.artwork.imageUrl ?? '',
    [ownedCards],
  )
  const ready = mine ? shelves !== null : Boolean(museum)
  const waiting = session.status === 'loading' || (mine ? cardsLoading : museumLoading)
  const altFor = (artwork: Artwork) =>
    artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')

  function selectTab(next: Tab) {
    const nextParams = new URLSearchParams(params)
    if (next === 'gallery') nextParams.delete('tab')
    else nextParams.set('tab', next)
    setParams(nextParams, { replace: true })
  }

  function onTabKey(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return
    event.preventDefault()
    const index = tabs.indexOf(tab)
    const shift = event.key === 'ArrowRight' ? 1 : -1
    const next = tabs[(index + shift + tabs.length) % tabs.length]
    selectTab(next)
    window.requestAnimationFrame(() => {
      document.getElementById(`museum-tab-${next}`)?.focus()
    })
  }

  return (
    <article className={styles.page} aria-busy={waiting || undefined}>
      <ProfileBanner name={name} userId={userId} coverUrl={coverUrl} />

      {!ready ? (
        waiting ? (
          <Notice kind="loading">{t('common:loading')}</Notice>
        ) : (
          <Failure error={cardsError ?? museumError} onRetry={() => setTick((value) => value + 1)} />
        )
      ) : museum?.hidden ? (
        <Notice kind="empty">{t('museum:privateMuseum')}</Notice>
      ) : (
        <>
          {mine && favorites.length > 0 ? (
            <section className={styles.favorites} aria-label={t('museum:favorites')}>
              <h2>{t('museum:favorites')}</h2>
              <ul>
                {favorites.map((artist) => (
                  <li key={artist.id}>
                    <Link to={`/encyclopedia/artist/${artist.id}`}>{artist.name}</Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
          <div className={styles.tabs} role="tablist" aria-label={t('museum:tabsLabel')} onKeyDown={onTabKey}>
            {tabs.map((id) => (
              <button
                key={id}
                type="button"
                className={styles.tab}
                role="tab"
                id={`museum-tab-${id}`}
                aria-selected={tab === id}
                aria-controls="museum-panel"
                tabIndex={tab === id ? 0 : -1}
                onClick={() => selectTab(id)}
              >
                {t(`museum:tab.${id}`)}
              </button>
            ))}
          </div>
          <div className={styles.panel} role="tabpanel" id="museum-panel" aria-labelledby={`museum-tab-${tab}`}>
            {museumError && !museum ? (
              <Failure error={museumError} onRetry={() => setTick((value) => value + 1)} />
            ) : null}
            {tab === 'styles' ? (
              <StylesBoard rows={boardRows} shelves={shelves} own={mine} />
            ) : tab === 'gallery' ? (
              <div className={styles.main}>
                  <div className={styles.toolbar}>
                    <div className={styles.sort} ref={sortRef}>
                      <button
                        type="button"
                        className={styles.sortButton}
                        aria-expanded={sortOpen}
                        aria-haspopup="listbox"
                        aria-label={t('museum:sortLabel')}
                        onClick={() => setSortOpen((open) => !open)}
                      >
                        {t(`museum:sort.${sort}`)}
                        <Chevron open={sortOpen} />
                      </button>
                      {sortOpen ? (
                        <ul className={styles.sortMenu} role="listbox" aria-label={t('museum:sortLabel')}>
                          {SORTS.map((key) => (
                            <li key={key} role="presentation">
                              <button
                                type="button"
                                role="option"
                                aria-selected={sort === key}
                                aria-current={sort === key ? 'true' : undefined}
                                onClick={() => {
                                  setSort(key)
                                  setSortOpen(false)
                                }}
                              >
                                {t(`museum:sort.${key}`)}
                              </button>
                            </li>
                          ))}
                        </ul>
                      ) : null}
                    </div>
                  </div>
                  {galleryCards.length === 0 ? (
                    <Notice kind="empty">{t('museum:cardsEmpty')}</Notice>
                  ) : (
                    <ul className={styles.grid}>
                      {galleryCards.map((card) => {
                        const label = cardLabel(card, altFor(card.artwork), t(`common:rarity.${card.artwork.rarity}`))
                        return (
                          <li key={card.cardId}>
                            <Link className={`${styles.galleryCard} platePeek`} to={`/encyclopedia/artwork/${card.artwork.id}`} aria-label={label}>
                              <HoloCard
                                name={card.artwork.title}
                                subtitle={card.artwork.artist || t('common:artistUnknown')}
                                number={card.artwork.year || undefined}
                                tone={card.artwork.rarity}
                                styleSlug={card.artwork.genreSlug}
                                art={card.artwork.imageUrl || undefined}
                                background={card.artwork.imageUrl || undefined}
                                finish={TONE_FINISH[card.artwork.rarity]}
                                foil={TONE_FOIL[card.artwork.rarity]}
                                pattern={card.artwork.rarity === 'legendary' ? 0.34 : 0.22}
                                width="100%"
                                tilt={0}
                                idle={false}
                                flippable={false}
                                playback="hover"
                              />
                              {card.count > 1 ? (
                                <span className="plateMeta">
                                  <span className="plateNote">{t('museum:count', { count: card.count })}</span>
                                </span>
                              ) : null}
                            </Link>
                          </li>
                        )
                      })}
                    </ul>
                  )}
              </div>
            ) : !mine ? (
              <Notice kind="empty">{t('museum:collectionHidden')}</Notice>
            ) : (
              <CollectionBoard shelves={shelves ?? []} altFor={altFor} />
            )}
          </div>
        </>
      )}
    </article>
  )
}

function StylesBoard({
  rows,
  shelves,
  own,
}: {
  rows: StyleSummary[] | null
  shelves: Shelf[] | null
  own: boolean
}) {
  const { t } = useTranslation(['museum', 'common'])
  if (!rows) return <Notice kind="loading">{t('common:loading')}</Notice>
  if (rows.length === 0) return <Notice kind="empty">{t('museum:stylesEmpty')}</Notice>
  return (
    <section>
      {own ? (
        <p>
          <Link to="/">{t('museum:stylesLink')}</Link>
        </p>
      ) : null}
      <ul className="plain">
        {rows.map((style) => {
          const shelf = shelves?.find((item) => item.slug === style.slug)
          const owned = shelf?.owned ?? style.owned
          const total = shelf?.total ?? style.total
          const knowledgeLabel = t('museum:styleKnowledge', { level: style.knowledge.level, xp: style.knowledge.xp })
          return (
            <li key={style.id}>
              <strong>{style.title}</strong>
              {style.status === 'soon' ? <span className="mark">{t('museum:styleSoon')}</span> : null}
              <p>
                {style.threshold !== null
                  ? t('museum:stylePointsOf', { points: style.points, threshold: style.threshold })
                  : t('museum:stylePoints', { points: style.points })}
              </p>
              {owned !== null && total !== null ? <p>{t('museum:styleUnique', { owned, total })}</p> : null}
              <p>{knowledgeLabel}</p>
              <KnowledgeMeter
                label={knowledgeLabel}
                xp={style.knowledge.xp}
                start={style.knowledge.levelStartXp}
                end={style.knowledge.levelEndXp}
              />
              {style.path ? (
                <p>{t('museum:stylePath', { done: style.path.sectionsDone, total: style.path.sectionsTotal })}</p>
              ) : null}
            </li>
          )
        })}
      </ul>
    </section>
  )
}

function KnowledgeMeter({ label, xp, start, end }: { label: string; xp: number; start: number; end: number }) {
  const span = end - start
  const width = xp < start ? 0 : span <= 0 ? (xp >= end ? 100 : 0) : Math.max(0, Math.min(100, Math.round(((xp - start) / span) * 100)))
  const ceiling = Math.max(end, start)
  const now = Math.max(start, Math.min(ceiling, xp))
  return (
    <span className="pointsMeter" role="meter" aria-label={label} aria-valuemin={start} aria-valuemax={ceiling} aria-valuenow={now}>
      <span style={{ width: `${width}%` }} />
    </span>
  )
}

function cardLabel(card: ShelfCard, alt: string, rarity: string) {
  return [alt || card.artwork.title, rarity].filter((part) => part.length > 0).join(', ')
}

function ProfileBanner({ name, userId, coverUrl }: { name: string; userId: string; coverUrl: string }) {
  const { t } = useTranslation('museum')
  const label = name || t('title')
  return (
    <section className={styles.profile} aria-label={t('profileLabel')}>
      <div className={styles.cover}>
        <div className={styles.banner}>
          {coverUrl ? <img className={styles.bannerArt} src={coverUrl} alt="" /> : null}
        </div>
        <MockAvatar />
      </div>
      <div className={styles.identity}>
        <h1 className={styles.profileName}>{label}</h1>
        {userId ? (
          <div className={styles.profileActions}>
            <Link className={styles.action} to={`/exhibition/${encodeURIComponent(userId)}`}>
              {t('openExhibition')}
            </Link>
            <Link className={`${styles.action} ${styles.actionAlt}`} to={`/diary/${encodeURIComponent(userId)}`}>
              {t('openDiary')}
            </Link>
          </div>
        ) : null}
      </div>
    </section>
  )
}

function MockAvatar() {
  return (
    <svg className={styles.profileAvatar} viewBox="0 0 120 120" aria-hidden="true">
      <circle cx="60" cy="60" r="60" fill="#f4efe6" />
      <circle cx="60" cy="62" r="46" fill="#f3c2a0" />
      <path d="M20 58c4-26 76-28 82-2 1 6-2 10-8 10H28c-6 0-9-4-8-8Z" fill="#2c2c2c" />
      <rect x="24" y="42" width="72" height="14" rx="6" fill="#1f1f1f" />
      <path d="M24 86c6 22 66 24 74 2 2-6-2-14-10-16H34c-8 2-12 10-10 14Z" fill="#7b5ea7" />
      <ellipse cx="45" cy="68" rx="7" ry="8" fill="#fff" />
      <ellipse cx="75" cy="68" rx="7" ry="8" fill="#fff" />
      <circle cx="47" cy="69" r="3.2" fill="#2a2a2a" />
      <circle cx="77" cy="69" r="3.2" fill="#2a2a2a" />
      <path d="M34 56l16 7" fill="none" stroke="#2a2a2a" strokeWidth="3" strokeLinecap="round" />
      <path d="M86 56 70 63" fill="none" stroke="#2a2a2a" strokeWidth="3" strokeLinecap="round" />
      <path d="M50 86c5 6 15 6 20 0" fill="none" stroke="#c47862" strokeWidth="2.4" strokeLinecap="round" />
    </svg>
  )
}

function CollectionBoard({ shelves, altFor }: { shelves: Shelf[]; altFor: (artwork: Artwork) => string }) {
  const { t } = useTranslation('museum')
  if (shelves.length === 0) return <Notice kind="empty">{t('cardsEmpty')}</Notice>
  return (
    <div className={styles.boards}>
      {shelves.map((shelf) => (
        <GenreBoard
          key={shelf.id}
          shelf={shelf}
          cards={[...shelf.cards].sort(byRarity).slice(0, SLOT_COUNT)}
          altFor={altFor}
        />
      ))}
    </div>
  )
}

function GenreBoard({
  shelf,
  cards,
  altFor,
}: {
  shelf: Shelf
  cards: ShelfCard[]
  altFor: (artwork: Artwork) => string
}) {
  const { t } = useTranslation(['museum', 'common'])
  const slots: Array<ShelfCard | null> = Array.from({ length: SLOT_COUNT }, (_, index) => cards[index] ?? null)
  const accent = accentFor(shelf.slug)
  return (
    <section className={styles.board} style={{ '--accent': accent } as CSSProperties} aria-label={t('museum:boardLabel', { name: shelf.name })}>
      <header className={styles.boardHead}>
        <span className={styles.crest} aria-hidden="true">
          {shelf.name.trim().slice(0, 1).toUpperCase() || '·'}
        </span>
        <div>
          <h2 className={styles.boardName}>
            <Link className={styles.boardName} to={`/collection/${encodeURIComponent(shelf.slug)}`}>
              {shelf.name}
            </Link>
          </h2>
          <p className={styles.edition}>{t('museum:edition')}</p>
        </div>
        <div className={styles.stats}>
          <span className={styles.stat}>
            <span className={styles.srOnly}>{t('museum:uniqueStat', { owned: shelf.owned, total: shelf.total })}</span>
            <span aria-hidden="true">
              {shelf.owned}/{shelf.total}
            </span>
            <FrameIcon />
          </span>
          <span className={styles.stat}>
            <span className={styles.srOnly}>{t('museum:copyStat', { count: shelf.copies })}</span>
            <span aria-hidden="true">{shelf.copies}</span>
            <StackIcon />
          </span>
        </div>
      </header>
      <ul className={styles.slots}>
        {slots.map((card, index) => (
          <li
            key={card?.cardId ?? `${shelf.id}-empty-${index}`}
            className={styles.slot}
            data-owned={card ? 'true' : 'false'}
            data-rarity={card?.artwork.rarity}
          >
            {card ? (
              <Link
                className={`${styles.owned} platePeek platePeekFloat`}
                data-rarity={card.artwork.rarity}
                to={`/encyclopedia/artwork/${card.artwork.id}`}
                aria-label={cardLabel(card, altFor(card.artwork), t(`common:rarity.${card.artwork.rarity}`))}
              >
                <ArtworkPlate
                  rarity={card.artwork.rarity}
                  imageUrl={card.artwork.imageUrl}
                  title={card.artwork.title}
                  artist={card.artwork.artist || t('common:artistUnknown')}
                  styleSlug={shelf.slug}
                />
              </Link>
            ) : (
              <span className={styles.blank} aria-hidden="true">
                <FrameIcon />
              </span>
            )}
          </li>
        ))}
      </ul>
    </section>
  )
}

function Chevron({ open }: { open: boolean }) {
  return (
    <svg className={open ? `${styles.chevron} ${styles.chevronOpen}` : styles.chevron} viewBox="0 0 12 12" aria-hidden="true">
      <path d="M2.2 4.2 6 8l3.8-3.8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  )
}

function FrameIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="4" width="16" height="16" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d="M4.5 16.2 8.8 12l2.7 2.6L15.2 10l4.3 4.6" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
    </svg>
  )
}

function StackIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="6" y="8" width="12" height="9" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d="M8 6.2h9.2M9.5 4h7" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  )
}

