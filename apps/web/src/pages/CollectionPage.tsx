import { Button, Modal, TextField } from '@heartgallery/ui'
import { useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useParams } from 'react-router-dom'

import { api } from '../api/client'
import type { CollectionCard, CollectionGenre, GalleryCard, Rarity, WorldGallery } from '../api/types'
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
  const [mineOnly, setMineOnly] = useState(false)

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getWorldGallery().then(
      (next) => {
        if (!live) return
        setGallery(next)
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

  const prepared = useMemo(
    () => cards.map((card) => ({ card, haystack: cardHaystack(card) })),
    [cards],
  )

  const matched = useMemo(() => {
    const tokens = foldedQuery.split(/\s+/).filter((token) => token.length > 0)
    return prepared.filter(({ card, haystack }) => {
      if (mineOnly && !card.owned) return false
      if (tokens.length > 0 && !tokens.every((token) => haystack.includes(token))) return false
      return true
    })
  }, [prepared, mineOnly, foldedQuery])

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
  const filtersOn = query.trim().length > 0 || styleSlugs.length > 0 || mineOnly

  function toggleStyle(slug: string) {
    setStyleSlugs((current) => (current.includes(slug) ? current.filter((item) => item !== slug) : [...current, slug]))
  }

  function resetFilters() {
    setQuery('')
    setStyleSlugs([])
    setMineOnly(false)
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
                    <span className="worldFilterCount">{count}</span>
                  </button>
                )
              })}
            </div>
            <div className="worldToggles">
              <button
                type="button"
                className="profileFilter"
                aria-pressed={mineOnly}
                onClick={() => setMineOnly((value) => !value)}
              >
                {t('collection:mine')}
                <span className="worldFilterCount">{ownedCount}</span>
              </button>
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
  const style = cardStyle(artwork.genreSlug)
  const title = artwork.title || t('common:missingImage')
  const artist = artwork.artist || t('common:artistUnknown')
  const percentLabel = t('collection:owners', { percent: card.ownersPercent })

  return (
    <Link
      className="worldCard"
      data-owned={card.owned ? 'true' : 'false'}
      to={`/encyclopedia/artwork/${artwork.id}`}
      aria-label={t('collection:cardLabel', {
        title,
        artist,
        percent: card.ownersPercent,
        owned: card.owned ? t('common:owned') : t('common:unowned'),
      })}
    >
      <CardPlate rarity={artwork.rarity}>
        <img
          className="profileCardImage"
          src={artwork.imageUrl || MISSING_IMAGE}
          alt=""
          loading="lazy"
          decoding="async"
        />
        <span className="worldPercent">{card.ownersPercent}%</span>
        {card.owned ? (
          <span className="worldYours">{card.count > 1 ? t('collection:count', { count: card.count }) : t('collection:yours')}</span>
        ) : null}
      </CardPlate>
      <span className="worldTitle" data-style={style}>
        {title}
      </span>
      <span className="worldMeta">{artist}</span>
      <span className="worldOwners">{percentLabel}</span>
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

  useEffect(() => {
    let live = true
    setLoading(true)
    setNotice(null)
    void api.getCollectionGenre(genre).then(
      (next) => {
        if (!live) return
        setData(next)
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
            <dd>
              {data.owned}
              <small> / {data.total}</small>
            </dd>
          </div>
          <div>
            <dt>{t('collection:summaryWanted')}</dt>
            <dd>
              {data.wanted}
              <small> / {data.wantedTotal}</small>
            </dd>
          </div>
          <div>
            <dt>{t('collection:shardsLabel')}</dt>
            <dd>{shards}</dd>
          </div>
        </dl>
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
            {owned.map((item) => (
              <Link
                key={item.cardId ?? item.artwork.id}
                className="profileCard"
                data-rarity={item.artwork.rarity}
                to={`/encyclopedia/artwork/${item.artwork.id}`}
              >
                <CardPlate rarity={item.artwork.rarity}>
                  <img
                    className="profileCardImage"
                    src={item.artwork.imageUrl || MISSING_IMAGE}
                    alt={artworkAlt(item.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
                  />
                  {item.count > 1 ? <span className="profileCount">{t('collection:count', { count: item.count })}</span> : null}
                </CardPlate>
                <span className="profileCardTitle">{item.artwork.title}</span>
                <span className="profileCardMeta">{item.artwork.artist || t('common:artistUnknown')}</span>
                <span className="profileCardRarity" data-rarity={item.artwork.rarity}>
                  {item.mastery ? t(`common:mastery.${item.mastery}`) : t(`common:rarity.${item.artwork.rarity}`)}
                </span>
              </Link>
            ))}
          </div>
        </section>
      ) : (
        <section className="profileSection">
          <p className="note">{t('collection:craftLead')}</p>
          {craftable.length === 0 ? <Notice kind="empty">{t('collection:craftEmpty')}</Notice> : null}
          <div className="profileGrid">
            {craftable.map((item) => {
              const cost = item.craftCost ?? CRAFT_COST[item.artwork.rarity]
              return (
                <button
                  key={item.artwork.id}
                  type="button"
                  className="profileCard"
                  data-rarity={item.artwork.rarity}
                  onClick={() => setChosen(item)}
                >
                  <CardPlate rarity={item.artwork.rarity}>
                    <img
                      className="profileCardImage"
                      src={item.artwork.imageUrl || MISSING_IMAGE}
                      alt={artworkAlt(item.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
                    />
                  </CardPlate>
                  <span className="profileCardTitle">{item.artwork.title}</span>
                  <span className="profileCardMeta">{item.artwork.artist || t('common:artistUnknown')}</span>
                  <span className="profileCardRarity" data-rarity={item.artwork.rarity}>
                    {t('collection:craftCost', { cost })}
                  </span>
                </button>
              )
            })}
          </div>
        </section>
      )}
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
            <p className="profileCardTitle">{chosen.artwork.title}</p>
            <p className="note">{chosen.artwork.artist || t('common:artistUnknown')}</p>
            <p>{t('collection:craftCost', { cost: chosen.craftCost ?? CRAFT_COST[chosen.artwork.rarity] })}</p>
            {chosen.artwork.rarity === 'legendary' ? (
              <p>
                {t('collection:legendCraft', {
                  count: data?.knownRequired ?? 10,
                  known: data?.knownCount ?? 0,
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
