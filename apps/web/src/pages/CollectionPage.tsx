import { Button, Modal, TextField } from '@heartgallery/ui'
import { useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useParams } from 'react-router-dom'

import { api } from '../api/client'
import type { CollectionCard, CollectionGenre, GalleryCard, Rarity, StyleSummary, WorldGallery } from '../api/types'
import { ArtworkPlate } from '../components/ArtworkPlate'
import HoloCard, { TONE_FINISH, TONE_FOIL } from '../components/ui/holo-card'
import { Failure, Notice, Page } from '../components/Chrome'
import { cardStyle } from '../lib/cardStyle'
import { artworkAlt, CRAFT_COST, MISSING_IMAGE } from '../lib/present'
import { useSession } from '../session'

function fold(value: string) {
  return value.toLocaleLowerCase('ru-RU').replaceAll('ё', 'е')
}

function cardHaystack(card: GalleryCard) {
  return fold(
    [card.artwork.title, card.titleEn, card.artwork.artist, card.artwork.genreName, card.artwork.year]
      .filter((part): part is string => Boolean(part))
      .join(' '),
  )
}

export function CollectionPage() {
  const { t } = useTranslation(['collection', 'common'])
  const [gallery, setGallery] = useState<WorldGallery | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [query, setQuery] = useState('')
  const [styleSlugs, setStyleSlugs] = useState<string[]>([])
  const [viewFilter, setViewFilter] = useState<'all' | 'mine' | 'opened' | 'closed'>('all')
  const [styleRows, setStyleRows] = useState<StyleSummary[]>([])

  useEffect(() => {
    let live = true
    setLoading(true)
    void Promise.all([api.getWorldGallery(), api.listStyles().catch(() => [] as StyleSummary[])]).then(
      ([next, styles]) => {
        if (!live) return
        setGallery(next)
        setStyleRows(styles)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [tick])

  const cards = gallery?.cards ?? []
  const styles = gallery?.styles ?? []
  const foldedQuery = fold(query.trim())
  const selected = useMemo(() => new Set(styleSlugs), [styleSlugs])
  const openedSlugs = useMemo(
    () => new Set(styleRows.filter((style) => style.opened).map((style) => style.slug)),
    [styleRows],
  )
  const styleBySlug = useMemo(() => new Map(styleRows.map((style) => [style.slug, style])), [styleRows])

  const prepared = useMemo(
    () => cards.map((card) => ({ card, haystack: cardHaystack(card) })),
    [cards],
  )

  const matched = useMemo(() => {
    const tokens = foldedQuery.split(/\s+/).filter((token) => token.length > 0)
    return prepared.filter(({ card, haystack }) => {
      const slug = card.artwork.genreSlug
      if (viewFilter === 'mine' && !card.owned) return false
      if (viewFilter === 'opened' && (slug === null || !openedSlugs.has(slug))) return false
      if (viewFilter === 'closed' && (slug === null || openedSlugs.has(slug))) return false
      if (tokens.length > 0 && !tokens.every((token) => haystack.includes(token))) return false
      return true
    })
  }, [prepared, viewFilter, openedSlugs, foldedQuery])

  const visible = useMemo(() => {
    if (selected.size === 0) return matched
    return matched.filter(({ card }) => card.artwork.genreSlug !== null && selected.has(card.artwork.genreSlug))
  }, [matched, selected])

  const styleCounts = useMemo(() => {
    const counts = new Map<string, number>()
    for (const { card } of matched) {
      const slug = card.artwork.genreSlug
      if (!slug) continue
      counts.set(slug, (counts.get(slug) ?? 0) + 1)
    }
    return counts
  }, [matched])

  const ownedCount = useMemo(() => {
    const tokens = foldedQuery.split(/\s+/).filter((token) => token.length > 0)
    return prepared.filter(({ card, haystack }) => {
      if (!card.owned) return false
      if (tokens.length > 0 && !tokens.every((token) => haystack.includes(token))) return false
      if (selected.size > 0 && (card.artwork.genreSlug === null || !selected.has(card.artwork.genreSlug))) return false
      return true
    }).length
  }, [prepared, foldedQuery, selected])
  const filtersOn = query.trim().length > 0 || styleSlugs.length > 0 || viewFilter !== 'all'

  function toggleStyle(slug: string) {
    setStyleSlugs((current) => (current.includes(slug) ? current.filter((item) => item !== slug) : [...current, slug]))
  }

  function resetFilters() {
    setQuery('')
    setStyleSlugs([])
    setViewFilter('all')
  }

  return (
    <Page title={t('collection:title')} lead={t('collection:lead')} busy={loading}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && cards.length === 0 ? <Notice kind="empty">{t('collection:empty')}</Notice> : null}
      {cards.length > 0 ? (
        <>
          <form
            className="worldBar"
            role="search"
            onSubmit={(event) => {
              event.preventDefault()
            }}
          >
            <div className="worldSearchRow">
              <TextField
                label={t('collection:searchLabel')}
                value={query}
                onChange={setQuery}
                name="q"
                type="search"
                autoComplete="off"
                placeholder={t('collection:searchPlaceholder')}
              />
              <p className="worldCount">
                {t('collection:shown', { shown: visible.length, total: cards.length })}
              </p>
            </div>
            <div className="profileFilters" role="group" aria-label={t('collection:stylesLabel')}>
              <button
                type="button"
                className="profileFilter"
                aria-pressed={styleSlugs.length === 0}
                onClick={() => setStyleSlugs([])}
              >
                {t('collection:allStyles')}
              </button>
              {styles.map((style) => {
                const count = styleCounts.get(style.slug) ?? 0
                const pressed = selected.has(style.slug)
                return (
                  <button
                    key={style.slug}
                    type="button"
                    className="profileFilter"
                    aria-pressed={pressed}
                    disabled={count === 0 && !pressed}
                    onClick={() => toggleStyle(style.slug)}
                  >
                    {style.name}
                    {styleBySlug.get(style.slug)?.status === 'soon' ? ` · ${t('collection:soon')}` : ''}
                    <span className="worldFilterCount">{count}</span>
                  </button>
                )
              })}
            </div>
            <div className="worldToggles" role="group" aria-label={t('collection:stylesLabel')}>
              {(['all', 'mine', 'opened', 'closed'] as const).map((id) => (
                <button
                  key={id}
                  type="button"
                  className="profileFilter"
                  aria-pressed={viewFilter === id}
                  onClick={() => setViewFilter(id)}
                >
                  {t(
                    id === 'all'
                      ? 'collection:filterAll'
                      : id === 'mine'
                        ? 'collection:mine'
                        : id === 'opened'
                          ? 'collection:filterOpened'
                          : 'collection:filterClosed',
                  )}
                  {id === 'mine' ? <span className="worldFilterCount">{ownedCount}</span> : null}
                </button>
              ))}
              {filtersOn ? (
                <button type="button" className="textButton" onClick={resetFilters}>
                  {t('collection:reset')}
                </button>
              ) : null}
            </div>
          </form>
          {visible.length === 0 ? <Notice kind="empty">{t('collection:noMatches')}</Notice> : null}
          <div className="worldGrid">
            {visible.map(({ card }) => (
              <GalleryTile key={card.artwork.id} card={card} />
            ))}
          </div>
        </>
      ) : null}
    </Page>
  )
}

function GalleryTile({ card }: { card: GalleryCard }) {
  const { t } = useTranslation(['collection', 'common'])
  const { artwork } = card
  const title = artwork.title || t('common:missingImage')
  const artist = artwork.artist || t('common:artistUnknown')
  const percentLabel = t('collection:owners', { percent: card.ownersPercent })

  return (
    <Link
      className="worldCard platePeek"
      data-owned={card.owned ? 'true' : 'false'}
      data-unlocked={card.unlocked ? 'true' : 'false'}
      to={`/encyclopedia/artwork/${artwork.id}`}
      aria-label={t('collection:cardLabel', {
        title,
        artist,
        percent: card.ownersPercent,
        owned: card.owned ? t('common:owned') : t('common:unowned'),
      })}
    >
      {card.access && card.access.tier !== 'full' ? (
        <>
          {card.access.tier === 'teaser' ? <span className="accessLock">{t('collection:locked')}</span> : null}
          <span className="levelBadge">
            {t('collection:levelBadge', {
              level: card.access.tier === 'basic' ? card.access.currentLevel : card.access.requiredLevel,
            })}
          </span>
        </>
      ) : null}
      <HoloCard
        name={title}
        subtitle={artist}
        number={artwork.year || undefined}
        tone={artwork.rarity}
        styleSlug={artwork.genreSlug}
        art={artwork.imageUrl || undefined}
        background={artwork.imageUrl || undefined}
        finish={TONE_FINISH[artwork.rarity]}
        foil={TONE_FOIL[artwork.rarity]}
        pattern={artwork.rarity === 'legendary' ? 0.34 : 0.22}
        width="100%"
        tilt={0}
        idle={false}
        flippable={false}
        playback="hover"
      />
      <span className="plateMeta">
        <span className="plateNote">
          <span>{percentLabel}</span>
          {card.owned ? (
            <span>{card.count > 1 ? t('collection:count', { count: card.count }) : t('collection:yours')}</span>
          ) : null}
        </span>
      </span>
    </Link>
  )
}

export function CollectionGenrePage() {
  const { genre = '' } = useParams()
  const { t } = useTranslation(['collection', 'common'])
  const session = useSession()
  const [data, setData] = useState<CollectionGenre | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [chosen, setChosen] = useState<CollectionCard | null>(null)
  const [pending, setPending] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [view, setView] = useState<'owned' | 'craft'>('owned')
  const [style, setStyle] = useState<StyleSummary | null>(null)
  const [confirm, setConfirm] = useState<'dismantle' | 'common' | 'rare' | null>(null)

  useEffect(() => {
    let live = true
    setLoading(true)
    setNotice(null)
    void Promise.all([api.getCollectionGenre(genre), api.listStyles().catch(() => [] as StyleSummary[])]).then(
      ([next, styles]) => {
        if (!live) return
        setData(next)
        setStyle(styles.find((item) => item.slug === next.slug || item.slug === genre || item.id === genre) ?? null)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [genre, tick])

  async function runDismantle() {
    if (!data) return
    setPending(true)
    setError(null)
    try {
      const result = await api.dismantleCards({ genre_slug: data.slug, all_extras: true })
      setConfirm(null)
      setNotice(t('collection:dismantled', { count: result.shardsGained }))
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setConfirm(null)
      setError(caught)
      setPending(false)
    }
  }

  async function runMelt(from: 'common' | 'rare') {
    if (!data) return
    setPending(true)
    setError(null)
    try {
      await api.meltCards({ genre_slug: data.slug, from })
      setConfirm(null)
      setNotice(t('collection:melted'))
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setConfirm(null)
      setError(caught)
      setPending(false)
    }
  }

  async function craft() {
    if (!chosen) return
    setPending(true)
    setError(null)
    try {
      await api.craftCard(chosen.artwork.id)
      setChosen(null)
      setNotice(t('collection:crafted'))
      setView('owned')
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setError(caught)
      setPending(false)
    }
  }

  const name = data?.name || genre
  const owned = data?.items.filter((item) => item.owned) ?? []
  const craftable = data?.items.filter((item) => !item.owned) ?? []
  const shards = data?.shards ?? session.profile?.shards ?? 0
  const yieldShards = previewYield(owned)
  const commonExtras = extrasOf(owned, 'common')
  const rareExtras = extrasOf(owned, 'rare')

  return (
    <Page title={t('collection:genreTitle', { name })} lead={t('collection:genreLead')} busy={loading || pending}>
      <Link className="textLink" to="/collection">
        {t('collection:back')}
      </Link>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {notice ? <Notice kind="pending">{notice}</Notice> : null}
      {data ? (
        <dl className="statRow">
          <div>
            <dt>{t('collection:summaryOwned')}</dt>
            <dd>{data.owned}</dd>
          </div>
          <div>
            <dt>{t('collection:summaryOpened')}</dt>
            <dd>{data.opened}</dd>
          </div>
          <div>
            <dt>{t('collection:summaryTotal')}</dt>
            <dd>{data.total}</dd>
          </div>
          <div>
            <dt>{t('collection:shardsLabel')}</dt>
            <dd>{shards}</dd>
          </div>
          {style && style.threshold !== null ? (
            <div>
              <dt>{t('collection:pointsOf', { points: style.points, threshold: style.threshold })}</dt>
              <dd>
                {style.points}/{style.threshold}
              </dd>
            </div>
          ) : null}
        </dl>
      ) : null}
      {style ? (
        <p className="note">
          {style.threshold !== null
            ? t('collection:pointsOf', { points: style.points, threshold: style.threshold })
            : t('collection:pointsOnly', { points: style.points })}
          {' · '}
          {t('collection:knowledgeLine', { level: style.knowledge.level, xp: style.knowledge.xp })}
        </p>
      ) : null}
      {data ? (
        <div className="actions">
          <Button variant="quiet" disabled={pending} onClick={() => setConfirm('dismantle')}>
            {t('collection:dismantle')}
          </Button>
          {data.meltReady.common ? (
            <Button variant="quiet" disabled={pending} onClick={() => setConfirm('common')}>
              {t('collection:melt')} · {t('collection:meltFrom.common')}
            </Button>
          ) : null}
          {data.meltReady.rare ? (
            <Button variant="quiet" disabled={pending} onClick={() => setConfirm('rare')}>
              {t('collection:melt')} · {t('collection:meltFrom.rare')}
            </Button>
          ) : null}
        </div>
      ) : null}
      <div className="profileFilters" role="group" aria-label={name}>
        <button type="button" className="profileFilter" aria-pressed={view === 'owned'} onClick={() => setView('owned')}>
          {t('collection:cardsTitle')}
          {data ? ` · ${owned.length}` : ''}
        </button>
        <button type="button" className="profileFilter" aria-pressed={view === 'craft'} onClick={() => setView('craft')}>
          {t('collection:craftTitle')}
          {data ? ` · ${craftable.length}` : ''}
        </button>
      </div>
      {view === 'owned' ? (
        <section className="profileSection">
          {!loading && owned.length === 0 ? <Notice kind="empty">{t('collection:cardsEmpty')}</Notice> : null}
          <div className="profileGrid">
            {owned.map((item) => {
              const title = item.artwork.title
              const artist = item.artwork.artist || t('common:artistUnknown')
              return (
                <Link
                  key={item.cardId ?? item.artwork.id}
                  className="profileCard platePeek"
                  data-rarity={item.artwork.rarity}
                  to={`/encyclopedia/artwork/${item.artwork.id}`}
                >
                  <ArtworkPlate
                    rarity={item.artwork.rarity}
                    imageUrl={item.artwork.imageUrl}
                    title={title}
                    artist={artist}
                    styleSlug={item.artwork.genreSlug || genre}
                    note={item.count > 1 ? t('collection:count', { count: item.count }) : null}
                  />
                </Link>
              )
            })}
          </div>
        </section>
      ) : (
        <section className="profileSection">
          <p className="note">{t('collection:craftLead')}</p>
          {craftable.length === 0 ? <Notice kind="empty">{t('collection:craftEmpty')}</Notice> : null}
          <div className="profileGrid">
            {craftable.map((item) => {
              const title = item.artwork.title
              const artist = item.artwork.artist || t('common:artistUnknown')
              return (
                <button
                  key={item.artwork.id}
                  type="button"
                  className="profileCard platePeek"
                  data-rarity={item.artwork.rarity}
                  onClick={() => setChosen(item)}
                >
                  <ArtworkPlate
                    rarity={item.artwork.rarity}
                    imageUrl={item.artwork.imageUrl}
                    title={title}
                    artist={artist}
                    styleSlug={item.artwork.genreSlug || genre}
                  />
                </button>
              )
            })}
          </div>
        </section>
      )}
      <Modal
        open={confirm !== null}
        title={confirm === 'dismantle' ? t('collection:dismantleTitle') : t('collection:meltTitle')}
        closeLabel={t('common:close')}
        onClose={() => setConfirm(null)}
      >
        {confirm === 'dismantle' ? (
          <div className="stack">
            <p>
              {yieldShards !== null
                ? t('collection:dismantleConfirm', { shards: yieldShards })
                : t('collection:dismantle')}
            </p>
            <Button disabled={pending} onClick={() => void runDismantle()}>
              {t('collection:dismantleYes')}
            </Button>
          </div>
        ) : null}
        {confirm === 'common' || confirm === 'rare' ? (
          <div className="stack">
            <p>
              {(confirm === 'common' ? data?.meltRecipe.commonExtras : data?.meltRecipe.rareExtras) !== null
                ? t('collection:meltConfirm', {
                    need: confirm === 'common' ? data?.meltRecipe.commonExtras : data?.meltRecipe.rareExtras,
                    have: confirm === 'common' ? commonExtras : rareExtras,
                    from: t(`collection:meltFrom.${confirm}`),
                  })
                : t('collection:meltConfirmPlain', { from: t(`collection:meltFrom.${confirm}`) })}
            </p>
            <Button disabled={pending} onClick={() => void runMelt(confirm)}>
              {t('collection:meltYes')}
            </Button>
          </div>
        ) : null}
      </Modal>
      <Modal
        open={chosen !== null}
        title={t('collection:craftTitle')}
        closeLabel={t('common:close')}
        onClose={() => setChosen(null)}
      >
        {chosen ? (
          <div className="stack">
            <div className="craftPreview">
              <CardPlate rarity={chosen.artwork.rarity}>
                <img
                  className="profileCardImage"
                  src={chosen.artwork.imageUrl || MISSING_IMAGE}
                  alt={artworkAlt(chosen.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
                />
              </CardPlate>
            </div>
            <p className="craftChosenTitle" data-style={cardStyle(chosen.artwork.genreSlug || genre)}>
              {chosen.artwork.title}
            </p>
            <p className="note">{chosen.artwork.artist || t('common:artistUnknown')}</p>
            <p>{t('collection:craftCost', { cost: chosen.craftCost ?? CRAFT_COST[chosen.artwork.rarity] })}</p>
            {chosen.artwork.rarity === 'legendary' && data?.knownRequired != null ? (
              <p>
                {t('collection:legendCraft', {
                  count: data.knownRequired,
                  known: data.knownCount,
                })}
              </p>
            ) : null}
            <Button onClick={() => void craft()} disabled={pending}>
              {t('collection:craftConfirm', { title: chosen.artwork.title })}
            </Button>
          </div>
        ) : null}
      </Modal>
    </Page>
  )
}

function extrasOf(items: CollectionCard[], rarity: Rarity): number {
  return items.reduce((sum, item) => {
    if (item.artwork.rarity !== rarity) return sum
    const extras = item.extras ?? Math.max(0, item.count - 1)
    return sum + extras
  }, 0)
}

function previewYield(items: CollectionCard[]): number | null {
  let total = 0
  for (const item of items) {
    const extras = item.extras ?? Math.max(0, item.count - 1)
    if (extras <= 0) continue
    if (item.dismantleValue === null) return null
    total += extras * item.dismantleValue
  }
  return total
}

function CardPlate({ rarity, children }: { rarity: Rarity; children?: ReactNode }) {
  return (
    <span className="profilePlate" data-rarity={rarity}>
      <span className="profilePlateCut">
        {children}
        {rarity === 'legendary' ? <span className="profileSeal" aria-hidden="true" /> : null}
      </span>
    </span>
  )
}
