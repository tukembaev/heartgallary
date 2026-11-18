import { useEffect, useId, useMemo, useRef, useState } from 'react'
import type { CSSProperties, KeyboardEvent, ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import { ApiError, NotImplementedError } from '../api/errors'
import type { ArtistRef, Artwork, CollectionGenre, GenreRef, Mastery, MuseumView, Rarity, StyleSummary } from '../api/types'
import { ArtworkPlate } from '../components/ArtworkPlate'
import { Failure, Notice, usePageTitle } from '../components/Chrome'
import { artworkAlt } from '../lib/present'
import { useSession } from '../session'
import styles from './MuseumPage.module.css'

const TABS = ['gallery', 'collection', 'styles'] as const
const MASTERY: Mastery[] = ['seen', 'recognized', 'known', 'master']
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

function toggleValue<T>(list: T[], value: T) {
  return list.includes(value) ? list.filter((item) => item !== value) : [...list, value]
}

function needleOf(query: string) {
  return query.trim().toLocaleLowerCase('ru')
}

function matchesText(card: ShelfCard, needle: string) {
  if (!needle) return true
  const hay = `${card.artwork.title} ${card.artwork.artist} ${card.artwork.genreName ?? ''}`.toLocaleLowerCase('ru')
  return hay.includes(needle)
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
  const [query, setQuery] = useState('')
  const [genreOn, setGenreOn] = useState<string[]>([])
  const [masteryOn, setMasteryOn] = useState<Mastery[]>([])
  const [duplicatesOnly, setDuplicatesOnly] = useState(false)
  const [sort, setSort] = useState<SortKey>('rarity')
  const [genreOpen, setGenreOpen] = useState(false)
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

  const masteryCounts = useMemo(() => {
    const counts: Record<Mastery, number> = { seen: 0, recognized: 0, known: 0, master: 0 }
    for (const card of ownedCards) {
      if (card.mastery) counts[card.mastery] += 1
    }
    return counts
  }, [ownedCards])

  const filteredGallery = useMemo(() => {
    const needle = needleOf(query)
    return ownedCards
      .filter((card) => {
        if (duplicatesOnly && card.count < 2) return false
        if (genreOn.length > 0 && !genreOn.includes(card.artwork.genreSlug ?? '')) return false
        if (masteryOn.length > 0 && (!card.mastery || !masteryOn.includes(card.mastery))) return false
        return matchesText(card, needle)
      })
      .sort(bySort(sort))
  }, [ownedCards, duplicatesOnly, genreOn, masteryOn, query, sort])

  const ownedTotal = (shelves ?? []).reduce((sum, shelf) => sum + shelf.owned, 0)
  const catalogTotal = (shelves ?? []).reduce((sum, shelf) => sum + shelf.total, 0)
  const percent = catalogTotal > 0 ? Math.round((ownedTotal / catalogTotal) * 100) : 0
  const avatarUrl = [...ownedCards].sort(byRarity)[0]?.artwork.imageUrl || ''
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

  const galleryEmptyKey = duplicatesOnly
    ? 'museum:duplicatesEmpty'
    : query.trim() || genreOn.length || masteryOn.length
      ? 'museum:filterEmpty'
      : 'museum:cardsEmpty'

  return (
    <article className={styles.page} aria-busy={waiting || undefined}>
      <header className={styles.head}>
        <h1 className={styles.title}>{heading}</h1>
        {name ? (
          <div className={styles.user}>
            {avatarUrl ? (
              <img className={styles.avatar} src={avatarUrl} alt="" />
            ) : (
              <span className={styles.avatarFallback} aria-hidden="true">
                {name.trim().slice(0, 1).toUpperCase()}
              </span>
            )}
            <span className={styles.userName}>{name}</span>
          </div>
        ) : null}
      </header>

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
              <div className={styles.layout}>
                <GallerySide
                  query={query}
                  onQuery={setQuery}
                  results={filteredGallery.length}
                  duplicatesOnly={duplicatesOnly}
                  onDuplicates={setDuplicatesOnly}
                  shelves={shelves ?? []}
                  genreOn={genreOn}
                  genreOpen={genreOpen}
                  onGenreOpen={() => setGenreOpen((open) => !open)}
                  onGenre={(slug) => setGenreOn((current) => toggleValue(current, slug))}
                  masteryCounts={masteryCounts}
                  masteryOn={masteryOn}
                  onMastery={(level) => setMasteryOn((current) => toggleValue(current, level))}
                />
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
                  {filteredGallery.length === 0 ? (
                    <Notice kind="empty">{t(galleryEmptyKey)}</Notice>
                  ) : (
                    <ul className={styles.grid}>
                      {filteredGallery.map((card) => {
                        const label = cardLabel(card, altFor(card.artwork), t(`common:rarity.${card.artwork.rarity}`))
                        return (
                          <li key={card.cardId}>
                            <Link className={`${styles.galleryCard} platePeek`} to={`/encyclopedia/artwork/${card.artwork.id}`} aria-label={label}>
                              <ArtworkPlate
                                rarity={card.artwork.rarity}
                                imageUrl={card.artwork.imageUrl}
                                title={card.artwork.title}
                                artist={card.artwork.artist || t('common:artistUnknown')}
                                styleSlug={card.artwork.genreSlug}
                                note={card.count > 1 ? t('museum:count', { count: card.count }) : null}
                              />
                            </Link>
                          </li>
                        )
                      })}
                    </ul>
                  )}
                </div>
              </div>
            ) : !mine ? (
              <Notice kind="empty">{t('museum:collectionHidden')}</Notice>
            ) : (
              <CollectionBoard
                shelves={shelves ?? []}
                percent={percent}
                query={query}
                onQuery={setQuery}
                genreOn={genreOn}
                onGenre={(slug) => setGenreOn((current) => toggleValue(current, slug))}
                altFor={altFor}
              />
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
          <Link to="/styles">{t('museum:stylesLink')}</Link>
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

function GallerySide({
  query,
  onQuery,
  results,
  duplicatesOnly,
  onDuplicates,
  shelves,
  genreOn,
  genreOpen,
  onGenreOpen,
  onGenre,
  masteryCounts,
  masteryOn,
  onMastery,
}: {
  query: string
  onQuery: (value: string) => void
  results: number
  duplicatesOnly: boolean
  onDuplicates: (value: boolean) => void
  shelves: Shelf[]
  genreOn: string[]
  genreOpen: boolean
  onGenreOpen: () => void
  onGenre: (slug: string) => void
  masteryCounts: Record<Mastery, number>
  masteryOn: Mastery[]
  onMastery: (level: Mastery) => void
}) {
  const { t } = useTranslation(['museum', 'common'])
  return (
    <aside className={styles.side}>
      <SearchField value={query} onChange={onQuery} />
      <p className={styles.results}>{t('museum:results', { count: results })}</p>
      <div className={styles.switchRow}>
        <DuplicateIcon />
        <span>{t('museum:duplicates')}</span>
        <button
          type="button"
          className={styles.switch}
          role="switch"
          aria-checked={duplicatesOnly}
          aria-label={t('museum:duplicates')}
          onClick={() => onDuplicates(!duplicatesOnly)}
        >
          <span className={styles.knob} />
        </button>
      </div>
      <div>
        <button type="button" className={styles.disclosure} aria-expanded={genreOpen} onClick={onGenreOpen}>
          {t('museum:genre')}
          <Chevron open={genreOpen} />
        </button>
        {genreOpen ? (
          <ul className={`${styles.checks} ${styles.checksAttached}`}>
            {shelves.map((shelf) => (
              <li key={shelf.id}>
                <CheckRow
                  label={shelf.name}
                  count={shelf.cards.length}
                  checked={genreOn.includes(shelf.slug)}
                  onChange={() => onGenre(shelf.slug)}
                  icon={<span className={styles.swatch} style={{ background: accentFor(shelf.slug) }} aria-hidden="true" />}
                />
              </li>
            ))}
          </ul>
        ) : null}
      </div>
      <section className={styles.group}>
        <h2 className={styles.groupTitle}>{t('museum:mastery')}</h2>
        <ul className={styles.checks}>
          {MASTERY.map((level) => (
            <li key={level}>
              <CheckRow
                label={t(`common:mastery.${level}`)}
                count={masteryCounts[level]}
                checked={masteryOn.includes(level)}
                onChange={() => onMastery(level)}
                icon={<MasteryIcon level={level} />}
              />
            </li>
          ))}
        </ul>
      </section>
    </aside>
  )
}

function CollectionBoard({
  shelves,
  percent,
  query,
  onQuery,
  genreOn,
  onGenre,
  altFor,
}: {
  shelves: Shelf[]
  percent: number
  query: string
  onQuery: (value: string) => void
  genreOn: string[]
  onGenre: (slug: string) => void
  altFor: (artwork: Artwork) => string
}) {
  const { t } = useTranslation(['museum', 'common'])
  const needle = needleOf(query)
  const narrowing = needle.length > 0
  const visible = shelves.flatMap((shelf) => {
    if (genreOn.length > 0 && !genreOn.includes(shelf.slug)) return []
    const nameHit = needle.length > 0 && shelf.name.toLocaleLowerCase('ru').includes(needle)
    const cards = shelf.cards
      .filter((card) => nameHit || matchesText(card, needle))
      .sort(byRarity)
    if (narrowing && cards.length === 0) return []
    return [{ shelf, cards: cards.slice(0, SLOT_COUNT) }]
  })

  return (
    <div className={styles.layout}>
      <aside className={styles.side}>
        <p className={styles.percent}>
          <span className={styles.dot} aria-hidden="true" />
          {t('museum:percentAll', { count: percent })}
        </p>
        <div className={styles.catalog}>
          <span>{t('museum:catalog')}</span>
          <StarIcon />
        </div>
        <SearchField value={query} onChange={onQuery} />
        <section className={styles.group}>
          <h2 className={styles.groupTitle}>{t('museum:genre')}</h2>
          <ul className={styles.checks}>
            {shelves.map((shelf) => (
              <li key={shelf.id}>
                <CheckRow
                  label={shelf.name}
                  count={shelf.owned}
                  checked={genreOn.includes(shelf.slug)}
                  onChange={() => onGenre(shelf.slug)}
                  icon={<span className={styles.swatch} style={{ background: accentFor(shelf.slug) }} aria-hidden="true" />}
                />
              </li>
            ))}
          </ul>
        </section>
      </aside>
      <div className={styles.main}>
        {visible.length === 0 ? (
          <Notice kind="empty">{t('museum:filterEmpty')}</Notice>
        ) : (
          <div className={styles.boards}>
            {visible.map(({ shelf, cards }) => (
              <GenreBoard key={shelf.id} shelf={shelf} cards={cards} altFor={altFor} />
            ))}
          </div>
        )}
      </div>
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

function SearchField({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const { t } = useTranslation('museum')
  const id = useId()
  return (
    <div className={styles.search}>
      <SearchIcon />
      <label className={styles.srOnly} htmlFor={id}>
        {t('search')}
      </label>
      <input
        id={id}
        type="search"
        value={value}
        placeholder={t('search')}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  )
}

function CheckRow({
  label,
  count,
  checked,
  onChange,
  icon,
}: {
  label: string
  count: number
  checked: boolean
  onChange: () => void
  icon: ReactNode
}) {
  return (
    <label className={styles.check}>
      {icon}
      <span className={styles.checkLabel}>{label}</span>
      <span className={styles.checkCount}>{count}</span>
      <input type="checkbox" checked={checked} onChange={onChange} />
    </label>
  )
}

function Chevron({ open }: { open: boolean }) {
  return (
    <svg className={open ? `${styles.chevron} ${styles.chevronOpen}` : styles.chevron} viewBox="0 0 12 12" aria-hidden="true">
      <path d="M2.2 4.2 6 8l3.8-3.8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  )
}

function SearchIcon() {
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="11" cy="11" r="6.25" fill="none" stroke="currentColor" strokeWidth="1.7" />
      <path d="M16 16.5 20 20.5" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
    </svg>
  )
}

function DuplicateIcon() {
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      <rect x="7" y="7" width="12" height="12" rx="2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M6 16.5H5.2A2.2 2.2 0 0 1 3 14.3V5.2A2.2 2.2 0 0 1 5.2 3H14.3A2.2 2.2 0 0 1 16.5 5.2V6" fill="none" stroke="currentColor" strokeWidth="1.6" />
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

function StarIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 2.4 14.7 8.6 21.4 9.2 16.4 13.6 17.9 20.2 12 16.8 6.1 20.2 7.6 13.6 2.6 9.2 9.3 8.6Z" fill="currentColor" />
    </svg>
  )
}

function MasteryIcon({ level }: { level: Mastery }) {
  if (level === 'seen') {
    return (
      <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
        <path d="M2.5 12S6.2 6.5 12 6.5 21.5 12 21.5 12 17.8 17.5 12 17.5 2.5 12 2.5 12Z" fill="none" stroke="currentColor" strokeWidth="1.5" />
        <circle cx="12" cy="12" r="2.3" fill="currentColor" />
      </svg>
    )
  }
  if (level === 'recognized') {
    return (
      <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" strokeWidth="1.5" />
        <path d="M8 12.2 10.6 14.8 16.2 9.2" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      </svg>
    )
  }
  if (level === 'known') {
    return (
      <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
        <path d="M5 5.5h10.2A3.8 3.8 0 0 1 19 9.3V19H8.2A3.2 3.2 0 0 0 5 22.2Z" fill="none" stroke="currentColor" strokeWidth="1.5" />
        <path d="M5 5.5v16.7" fill="none" stroke="currentColor" strokeWidth="1.5" />
      </svg>
    )
  }
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      <path d="m12 3.2 2.2 5.2 5.6.5-4.3 3.6 1.3 5.5L12 15.2 7.2 18l1.3-5.5L4.2 8.9l5.6-.5Z" fill="currentColor" />
    </svg>
  )
}
