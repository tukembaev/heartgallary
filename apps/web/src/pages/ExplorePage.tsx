import { Button, Modal, SwipeDeck } from '@heartgallery/ui'
import type { SwipeDirection } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'

import { api } from '../api/client'
import { isConflict, isNotImplemented } from '../api/errors'
import { parseHunts } from '../api/parse'
import type { Artwork, Hunt, TrailSummary } from '../api/types'
import { Failure, Notice, Page } from '../components/Chrome'
import { artworkAlt, MISSING_IMAGE } from '../lib/present'

export function ExplorePage() {
  const { t } = useTranslation(['explore', 'common'])
  const [current, setCurrent] = useState<Artwork | null>(null)
  const [upcoming, setUpcoming] = useState<Artwork[]>([])
  const [history, setHistory] = useState<Artwork[]>([])
  const [hunts, setHunts] = useState<Hunt[]>([])
  const [replace, setReplace] = useState<Hunt[] | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [trails, setTrails] = useState<TrailSummary[]>([])
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      const [feedResult, huntResult, trailResult] = await Promise.allSettled([
        loadFeed(),
        api.getHunts(),
        api.getTrails(),
      ])
      if (!live) return
      if (feedResult.status === 'fulfilled') {
        const [head, ...rest] = feedResult.value
        setCurrent(head ?? null)
        setUpcoming(rest)
      }
      if (huntResult.status === 'fulfilled') setHunts(huntResult.value)
      if (trailResult.status === 'fulfilled') setTrails(trailResult.value)
      if (feedResult.status === 'rejected') setError(feedResult.reason)
      else setError(null)
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick])

  function takeNext(preferred: Artwork | null) {
    const pool = preferred ? upcoming.filter((item) => item.id !== preferred.id) : upcoming
    const next = preferred && preferred.id !== current?.id ? preferred : pool[0] ?? null
    const rest = preferred && preferred.id !== current?.id ? pool : pool.slice(next ? 1 : 0)
    if (current) setHistory((items) => [...items, current])
    setCurrent(next)
    setUpcoming(rest)
  }

  async function act(direction: SwipeDirection, replaceId?: string) {
    if (!current || pending) return
    setPending(true)
    setError(null)
    try {
      const result = await api.swipe({
        artwork_id: current.id,
        direction,
        replace_id: replaceId,
      })
      if (result.hunts.length > 0) setHunts(result.hunts)
      else if (direction === 'hunt') {
        const listed = await api.getHunts().catch(() => hunts)
        setHunts(listed)
      }
      setReplace(null)
      takeNext(result.next)
    } catch (caught) {
      if (isConflict(caught) && direction === 'hunt') {
        const offered = parseHunts(caught.payload)
        setReplace(offered.length > 0 ? offered : hunts)
      } else {
        setError(caught)
      }
    } finally {
      setPending(false)
    }
  }

  async function undo() {
    const previous = history[history.length - 1]
    if (!previous || pending) return
    setPending(true)
    setError(null)
    try {
      const result = await api.undoSwipe()
      setHistory((items) => items.slice(0, -1))
      if (current) setUpcoming((items) => [current, ...items])
      setCurrent(result.next ?? previous)
      if (result.hunts.length > 0) setHunts(result.hunts)
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function release(id: string) {
    setError(null)
    try {
      await api.deleteHunt(id)
      setHunts((items) => items.filter((item) => item.id !== id))
    } catch (caught) {
      setError(caught)
    }
  }

  const slotsUsed = Math.min(hunts.length, 3)

  return (
    <Page title={t('explore:title')} lead={t('explore:lead')} busy={loading || pending}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      <div className="exploreStage">
        <section className="exploreDeck" aria-label={t('explore:deckLabel')}>
          {current ? (
            <>
              <SwipeDeck
                imageUrl={current.imageUrl || MISSING_IMAGE}
                alt={artworkAlt(current, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
                title={current.title}
                artist={current.artist || t('common:artistUnknown')}
                deckLabel={t('explore:deckLabel')}
                hint={t('explore:hint')}
                likeLabel={t('explore:like')}
                huntLabel={t('explore:hunt')}
                dislikeLabel={t('explore:dislike')}
                skipLabel={t('explore:skip')}
                undoLabel={t('explore:undo')}
                undoDisabled={history.length === 0 || pending}
                onAction={(direction) => void act(direction)}
                onUndo={() => void undo()}
              />
              <Link className="textLink exploreMore" to={`/encyclopedia/artwork/${current.id}`}>
                {t('common:openEncyclopedia')}
              </Link>
            </>
          ) : loading ? null : (
            <Notice kind="empty">{t('explore:empty')}</Notice>
          )}
          <p className="note">{t('explore:noEnergy')}</p>
        </section>

        <aside className="exploreRail" aria-label={t('explore:slots')}>
          <div className="exploreRailHead">
            <div>
              <h2>{t('explore:slots')}</h2>
              <p>{t('explore:slotsCaption')}</p>
            </div>
            <strong>
              {slotsUsed}
              <small> / 3</small>
            </strong>
          </div>
          {hunts.length === 0 && !loading ? <p className="note">{t('explore:huntsEmpty')}</p> : null}
          <ul className="huntList">
            {hunts.map((hunt) => {
              const goal = hunt.goal || 1
              const fill = Math.min(100, Math.round((Math.max(0, hunt.progress) / goal) * 100))
              const art = hunt.artwork
              return (
                <li key={hunt.id} className="huntCard">
                  {art?.imageUrl ? <img src={art.imageUrl} alt="" /> : <span className="huntLetter" aria-hidden="true" />}
                  <div className="huntCopy">
                    <strong>{art?.title || t('explore:hunt')}</strong>
                    {art?.artist ? <span>{art.artist}</span> : null}
                    <span className="profileTraitBar" aria-hidden="true">
                      <span style={{ width: `${fill}%` }} />
                    </span>
                    <span className="huntMeta">
                      {t('explore:huntProgress', { progress: hunt.progress, goal })}
                      {hunt.chanceText ? ` · ${hunt.chanceText}` : ''}
                    </span>
                  </div>
                  <Button variant="quiet" onClick={() => void release(hunt.id)}>
                    {t('explore:release')}
                  </Button>
                </li>
              )
            })}
          </ul>
        </aside>
      </div>

      <section className="taskBoard" aria-label={t('explore:trailsTitle')}>
        <div className="taskHead">
          <h2>{t('explore:trailsTitle')}</h2>
        </div>
        {trails.length === 0 ? <Notice kind="empty">{t('explore:trailsEmpty')}</Notice> : null}
        {trails.length > 0 ? (
          <ul className="taskRow">
            {trails.map((trail) => (
              <li key={trail.slug}>
                <Link className="taskCard trailCard" to={`/trails/${encodeURIComponent(trail.slug)}`}>
                  <span className="taskKicker">{t('explore:openTrail')}</span>
                  <strong>{trail.title}</strong>
                  {trail.summary ? <span className="trailSummary">{trail.summary}</span> : null}
                </Link>
              </li>
            ))}
          </ul>
        ) : null}
      </section>

      <Modal
        open={replace !== null}
        title={t('explore:replaceTitle')}
        closeLabel={t('common:close')}
        onClose={() => setReplace(null)}
      >
        <p>{t('explore:replaceLead')}</p>
        <div className="stack">
          {(replace ?? []).map((hunt) => (
            <Button key={hunt.id} variant="quiet" onClick={() => void act('hunt', hunt.id)}>
              {t('explore:replace')} — {hunt.artwork?.title || hunt.id}
            </Button>
          ))}
        </div>
      </Modal>
    </Page>
  )
}

async function loadFeed(): Promise<Artwork[]> {
  const found = new Map<string, Artwork>()
  let sawReady = false
  try {
    const searched = await api.search('а')
    sawReady = true
    for (const artwork of searched.artworks) found.set(artwork.id, artwork)
  } catch (error) {
    if (!isNotImplemented(error)) throw error
  }
  if (found.size > 0) return [...found.values()]
  const genres = await api.getCollection()
  sawReady = true
  const details = await Promise.all(
    genres.map(async (genre) => {
      if (!genre.id) return []
      try {
        const page = await api.getGenre(genre.id)
        return page.artworks
      } catch (error) {
        if (isNotImplemented(error)) return []
        return []
      }
    }),
  )
  for (const list of details) {
    for (const artwork of list) found.set(artwork.id, artwork)
  }
  if (!sawReady && found.size === 0) {
    throw new Error('feed')
  }
  return [...found.values()]
}
