import { Button, Modal } from '@heartgallery/ui'
import { useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import { isConflict, isNotImplemented } from '../api/errors'
import { parseHunts } from '../api/parse'
import type { Artwork, Hunt, SwipeDirection, TrailSummary } from '../api/types'
import { Failure, usePageTitle } from '../components/Chrome'
import { artworkAlt, MISSING_IMAGE } from '../lib/present'
import styles from './explore/ExplorePage.module.css'
import {
  cardFromArtwork,
  cardFromGallery,
  genreKey,
  isMode,
  isMood,
  isPeriod,
  matches,
  mergeOrder,
  MOODS,
  motionMs,
  PERIODS,
  shuffle,
  toggleValue,
  type ExploreCard,
  type Mark,
  type Mode,
  type MoodId,
  type PeriodId,
} from './explore/model'

const RETURN_KEY = 'hg-explore-return'
const HAND = 5
const THRESHOLD = 72

const flyBy: Record<SwipeDirection, { x: number; y: number }> = {
  like: { x: 680, y: 36 },
  dislike: { x: -680, y: 36 },
  hunt: { x: 0, y: -620 },
  skip: { x: 0, y: 640 },
}

type Job = { id: string; direction: SwipeDirection }

type Memory = {
  mode: Mode | null
  genres: string[]
  periods: PeriodId[]
  moods: MoodId[]
  gone: string[]
  order: string[] | null
  rampAt: number
  marks: Record<string, Mark>
}

type ReplaceState = {
  options: Hunt[]
  artworkId: string
  rest: Job[]
}

const modeOrder: Mode[] = ['gesture', 'flop', 'ramp']

function stringList(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : []
}

function readReturn(): Memory | null {
  try {
    const raw = sessionStorage.getItem(RETURN_KEY)
    if (!raw) return null
    sessionStorage.removeItem(RETURN_KEY)
    const row = JSON.parse(raw) as Record<string, unknown>
    const marks: Record<string, Mark> = {}
    if (row.marks && typeof row.marks === 'object') {
      for (const [id, value] of Object.entries(row.marks)) {
        if (value === 'like' || value === 'hunt') marks[id] = value
      }
    }
    return {
      mode: isMode(row.mode) ? row.mode : null,
      genres: stringList(row.genres),
      periods: Array.isArray(row.periods) ? row.periods.filter(isPeriod) : [],
      moods: Array.isArray(row.moods) ? row.moods.filter(isMood) : [],
      gone: stringList(row.gone),
      order: Array.isArray(row.order) ? stringList(row.order) : null,
      rampAt: typeof row.rampAt === 'number' && row.rampAt >= 0 ? Math.floor(row.rampAt) : 0,
      marks,
    }
  } catch {
    return null
  }
}

function directionOf(x: number, y: number, threshold = THRESHOLD): SwipeDirection | null {
  if (Math.max(Math.abs(x), Math.abs(y)) < threshold) return null
  if (Math.abs(x) >= Math.abs(y)) return x > 0 ? 'like' : 'dislike'
  return y < 0 ? 'hunt' : 'skip'
}

function jobsFor(hand: ExploreCard[], marks: Record<string, Mark>): Job[] {
  const hunts: Job[] = []
  const likes: Job[] = []
  const skips: Job[] = []
  for (const card of hand) {
    const mark = marks[card.id]
    if (mark === 'hunt') hunts.push({ id: card.id, direction: 'hunt' })
    else if (mark === 'like') likes.push({ id: card.id, direction: 'like' })
    else skips.push({ id: card.id, direction: 'skip' })
  }
  return [...hunts, ...likes, ...skips]
}

function wait(ms: number) {
  return new Promise<void>((resolve) => {
    window.setTimeout(resolve, ms)
  })
}

export function ExplorePage() {
  const { t } = useTranslation(['explore', 'common'])
  const navigate = useNavigate()
  usePageTitle(t('explore:title'))
  const [restored] = useState(readReturn)
  const [mode, setMode] = useState<Mode | null>(restored?.mode ?? null)
  const [cards, setCards] = useState<ExploreCard[]>([])
  const [order, setOrder] = useState<string[]>(restored?.order ?? [])
  const [gone, setGone] = useState<string[]>(restored?.gone ?? [])
  const [genres, setGenres] = useState<string[]>(restored?.genres ?? [])
  const [periods, setPeriods] = useState<PeriodId[]>(restored?.periods ?? [])
  const [moods, setMoods] = useState<MoodId[]>(restored?.moods ?? [])
  const [rampAt, setRampAt] = useState(restored?.rampAt ?? 0)
  const [marks, setMarks] = useState<Record<string, Mark>>(restored?.marks ?? {})
  const [hunts, setHunts] = useState<Hunt[]>([])
  const [trails, setTrails] = useState<TrailSummary[]>([])
  const [trailsOpen, setTrailsOpen] = useState(false)
  const [replace, setReplace] = useState<ReplaceState | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [sweeping, setSweeping] = useState(false)
  const [gestureNonce, setGestureNonce] = useState(0)
  const [tick, setTick] = useState(0)
  const lock = useRef(false)
  const mounted = useRef(true)
  const huntsRef = useRef(hunts)
  const snapshot = useRef<Memory>({
    mode,
    genres,
    periods,
    moods,
    gone,
    order,
    rampAt,
    marks,
  })
  huntsRef.current = hunts
  snapshot.current = { mode, genres, periods, moods, gone, order, rampAt, marks }

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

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
        const feed = feedResult.value
        setCards(feed)
        setOrder((current) => mergeOrder(current.length > 0 ? current : null, feed.map((card) => card.id)))
      }
      if (huntResult.status === 'fulfilled') setHunts(huntResult.value)
      if (trailResult.status === 'fulfilled') setTrails(trailResult.value)
      if (feedResult.status === 'rejected') setError(feedResult.reason)
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick])

  const filterKey = `${genres.join('\u0001')}|${periods.join('\u0001')}|${moods.join('\u0001')}`
  const filterKeyRef = useRef<string | null>(null)
  useEffect(() => {
    if (filterKeyRef.current === null || filterKeyRef.current === filterKey) {
      filterKeyRef.current = filterKey
      return
    }
    filterKeyRef.current = filterKey
    setRampAt(0)
    setMarks({})
  }, [filterKey])

  const goneSet = useMemo(() => new Set(gone), [gone])
  const visible = useMemo(() => {
    const byId = new Map(cards.map((card) => [card.id, card]))
    return order.flatMap((id) => {
      const card = byId.get(id)
      if (!card || goneSet.has(id) || !matches(card, genres, periods, moods)) return []
      return [card]
    })
  }, [cards, order, goneSet, genres, periods, moods])

  const genreOptions = useMemo(() => {
    const seen = new Map<string, string>()
    for (const card of cards) {
      const key = genreKey(card.artwork)
      const name = card.artwork.genreName
      if (!key || !name || seen.has(key)) continue
      seen.set(key, name)
    }
    return [...seen].map(([key, name]) => ({ key, name }))
  }, [cards])
  const periodOptions = PERIODS.filter((period) => cards.some((card) => card.period === period))
  const moodOptions = MOODS.filter((mood) => cards.some((card) => card.mood === mood))
  const filtersOn = genres.length + periods.length + moods.length > 0
  const hand = visible.slice(0, HAND)
  const rampIndex = visible.length === 0 ? 0 : Math.min(rampAt, visible.length - 1)
  const rampCard = visible[rampIndex] ?? null
  const marked = hand.filter((card) => marks[card.id]).length

  function rememberAndOpen(id: string) {
    sessionStorage.setItem(RETURN_KEY, JSON.stringify(snapshot.current))
    navigate(`/encyclopedia/artwork/${id}`)
  }

  async function refreshHunts() {
    try {
      const listed = await api.getHunts()
      if (mounted.current) setHunts(listed)
    } catch {
      // The previous hunt list stays on screen.
    }
  }

  async function runJobs(jobs: Job[]): Promise<'done' | 'paused'> {
    const done: string[] = []
    for (let index = 0; index < jobs.length; index += 1) {
      const job = jobs[index]
      if (!job) continue
      try {
        await api.swipe({ artwork_id: job.id, direction: job.direction })
        done.push(job.id)
      } catch (caught) {
        if (done.length > 0) setGone((items) => [...items, ...done])
        if (isConflict(caught) && job.direction === 'hunt') {
          const offered = parseHunts(caught.payload)
          setReplace({
            options: offered.length > 0 ? offered : huntsRef.current,
            artworkId: job.id,
            rest: jobs.slice(index + 1),
          })
          return 'paused'
        }
        throw caught
      }
    }
    return 'done'
  }

  async function playSweep() {
    setSweeping(true)
    await wait(motionMs(480))
    if (mounted.current) setSweeping(false)
  }

  async function act(artworkId: string, direction: SwipeDirection) {
    if (lock.current) {
      setGestureNonce((value) => value + 1)
      return
    }
    lock.current = true
    setPending(true)
    setError(null)
    try {
      await api.swipe({ artwork_id: artworkId, direction })
      if (!mounted.current) return
      await refreshHunts()
      if (!mounted.current) return
      setGone((items) => (items.includes(artworkId) ? items : [...items, artworkId]))
      setReplace(null)
    } catch (caught) {
      if (!mounted.current) return
      setGestureNonce((value) => value + 1)
      if (isConflict(caught) && direction === 'hunt') {
        const offered = parseHunts(caught.payload)
        setReplace({
          options: offered.length > 0 ? offered : huntsRef.current,
          artworkId,
          rest: [],
        })
      } else {
        setError(caught)
      }
    } finally {
      lock.current = false
      if (mounted.current) setPending(false)
    }
  }

  async function commitHand() {
    if (lock.current || hand.length === 0) return
    const jobs = jobsFor(hand, marks)
    lock.current = true
    setPending(true)
    setError(null)
    try {
      const status = await runJobs(jobs)
      if (!mounted.current) return
      await refreshHunts()
      if (!mounted.current || status === 'paused') return
      await playSweep()
      if (!mounted.current) return
      setGone((items) => [...items, ...jobs.map((job) => job.id)])
      setMarks({})
    } catch (caught) {
      if (mounted.current) setError(caught)
    } finally {
      lock.current = false
      if (mounted.current) setPending(false)
    }
  }

  async function confirmReplace(huntId: string) {
    if (!replace || lock.current) return
    const { artworkId, rest } = replace
    lock.current = true
    setPending(true)
    setError(null)
    try {
      await api.swipe({ artwork_id: artworkId, direction: 'hunt', replace_id: huntId })
      if (!mounted.current) return
      setReplace(null)
      const status = await runJobs(rest)
      if (!mounted.current) return
      await refreshHunts()
      if (!mounted.current) return
      if (status === 'done') {
        if (mode === 'flop') await playSweep()
        if (!mounted.current) return
        const ids = [artworkId, ...rest.map((job) => job.id)]
        setGone((items) => [...items, ...ids.filter((id) => !items.includes(id))])
        setMarks({})
      } else {
        setGone((items) => (items.includes(artworkId) ? items : [...items, artworkId]))
      }
    } catch (caught) {
      if (!mounted.current) return
      setGestureNonce((value) => value + 1)
      setError(caught)
    } finally {
      lock.current = false
      if (mounted.current) setPending(false)
    }
  }

  async function undo() {
    const last = gone[gone.length - 1]
    if (!last || lock.current) return
    lock.current = true
    setPending(true)
    setError(null)
    try {
      await api.undoSwipe()
      if (!mounted.current) return
      setGone((items) => items.slice(0, -1))
      await refreshHunts()
    } catch (caught) {
      if (mounted.current) setError(caught)
    } finally {
      lock.current = false
      if (mounted.current) setPending(false)
    }
  }

  async function release(id: string) {
    setError(null)
    try {
      await api.deleteHunt(id)
      if (mounted.current) setHunts((items) => items.filter((item) => item.id !== id))
    } catch (caught) {
      if (mounted.current) setError(caught)
    }
  }

  function restart() {
    setGone([])
    setOrder((current) => shuffle(current))
    setRampAt(0)
    setMarks({})
  }

  function clearFilters() {
    setGenres([])
    setPeriods([])
    setMoods([])
  }

  const emptyFilters = visible.length === 0 && filtersOn
  const emptySeen = visible.length === 0 && !filtersOn && cards.length > 0

  return (
    <div className={styles.page}>
      <div className={styles.filters}>
        {genreOptions.length > 0 ? (
          <div className={styles.filterRow}>
            <p className={styles.filterLabel}>{t('explore:filtersGenre')}</p>
            <div className={styles.chips}>
              {genreOptions.map((genre) => (
                <button
                  key={genre.key}
                  type="button"
                  className={styles.chip}
                  aria-pressed={genres.includes(genre.key)}
                  onClick={() => setGenres((current) => toggleValue(current, genre.key))}
                >
                  {genre.name}
                </button>
              ))}
            </div>
          </div>
        ) : null}
        {periodOptions.length > 0 ? (
          <div className={styles.filterRow}>
            <p className={styles.filterLabel}>{t('explore:filtersTime')}</p>
            <div className={styles.chips}>
              {periodOptions.map((period) => (
                <button
                  key={period}
                  type="button"
                  className={styles.chip}
                  aria-pressed={periods.includes(period)}
                  onClick={() => setPeriods((current) => toggleValue(current, period))}
                >
                  {t(`explore:periods.${period}`)}
                </button>
              ))}
            </div>
          </div>
        ) : null}
        {moodOptions.length > 0 ? (
          <div className={styles.filterRow}>
            <p className={styles.filterLabel}>{t('explore:filtersMood')}</p>
            <div className={styles.chips}>
              {moodOptions.map((mood) => (
                <button
                  key={mood}
                  type="button"
                  className={styles.chip}
                  aria-pressed={moods.includes(mood)}
                  onClick={() => setMoods((current) => toggleValue(current, mood))}
                >
                  {t(`explore:moods.${mood}`)}
                </button>
              ))}
            </div>
          </div>
        ) : null}
      </div>

      <p className={styles.meta}>
        <span>{t('explore:inFeed', { count: visible.length })}</span>
        {filtersOn ? (
          <button type="button" className={styles.quiet} onClick={clearFilters}>
            {t('explore:clearFilters')}
          </button>
        ) : null}
        <button type="button" className={styles.quiet} onClick={() => void undo()} disabled={gone.length === 0 || pending}>
          {t('explore:undo')}
        </button>
        {trails.length > 0 ? (
          <button type="button" className={styles.quiet} aria-expanded={trailsOpen} onClick={() => setTrailsOpen((open) => !open)}>
            {t('explore:trailsTitle')}
          </button>
        ) : null}
      </p>

      <ul className={styles.slots} aria-label={t('explore:slots')}>
        {[0, 1, 2].map((index) => {
          const hunt = hunts[index]
          if (!hunt) {
            return (
              <li key={`empty-${index}`} className={styles.slotEmpty} aria-label={t('explore:slotOpen')} />
            )
          }
          const art = hunt.artwork
          return (
            <li key={hunt.id} className={styles.slot}>
              {art?.imageUrl ? <img src={art.imageUrl} alt="" /> : null}
              <strong>{art?.title || t('explore:hunt')}</strong>
              <button type="button" onClick={() => void release(hunt.id)}>
                {t('explore:release')}
              </button>
            </li>
          )
        })}
      </ul>

      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}

      {mode ? (
        <div className={styles.modes} role="radiogroup" aria-label={t('explore:modesLabel')}>
          {modeOrder.map((id) => (
            <button
              key={id}
              type="button"
              className={styles.modeTab}
              role="radio"
              aria-checked={mode === id}
              onClick={() => setMode(id)}
            >
              {t(`explore:${id}Name`)}
            </button>
          ))}
        </div>
      ) : (
        <section className={styles.intro} aria-label={t('explore:modesLabel')}>
          <p className={styles.note}>{t('explore:chooseLead')}</p>
          <div className={styles.chooser}>
            {modeOrder.map((id) => (
              <button key={id} type="button" className={styles.modeCard} onClick={() => setMode(id)}>
                <span className={styles.figure} aria-hidden="true">
                  {id === 'gesture' ? (
                    <span className={styles.figureGesture}>
                      <i />
                      <i />
                      <i />
                      <i />
                      <i />
                    </span>
                  ) : null}
                  {id === 'flop' ? (
                    <span className={styles.figureFlop}>
                      <i />
                      <i />
                      <i />
                      <i />
                      <i />
                    </span>
                  ) : null}
                  {id === 'ramp' ? (
                    <span className={styles.figureRamp}>
                      <i />
                      <i />
                      <i />
                    </span>
                  ) : null}
                </span>
                <strong>{t(`explore:${id}Name`)}</strong>
                <p>{t(`explore:${id}Lead`)}</p>
              </button>
            ))}
          </div>
          <p className={styles.note}>{t('explore:noEnergy')}</p>
        </section>
      )}

      {mode ? (
        <div className={styles.canvas}>
          {loading ? <p className={styles.status}>{t('common:loading')}</p> : null}
          {!loading && cards.length === 0 && !error ? <p className={styles.status}>{t('explore:empty')}</p> : null}
          {!loading && emptyFilters ? (
            <div className={styles.empty}>
              <p>{t('explore:emptyFiltered')}</p>
              <button type="button" className={styles.action} onClick={clearFilters}>
                {t('explore:clearFilters')}
              </button>
            </div>
          ) : null}
          {!loading && emptySeen ? (
            <div className={styles.empty}>
              <p>{t('explore:seenAll')}</p>
              <button type="button" className={styles.action} onClick={restart}>
                {t('explore:restart')}
              </button>
            </div>
          ) : null}
          {!loading && mode === 'gesture' && visible[0] ? (
            <GestureStage
              card={visible[0]}
              resetSignal={gestureNonce}
              disabled={pending}
              deckLabel={t('explore:deckLabel')}
              hint={t('explore:hint')}
              likeLabel={t('explore:like')}
              huntLabel={t('explore:hunt')}
              dislikeLabel={t('explore:dislike')}
              skipLabel={t('explore:skip')}
              detailLabel={t('explore:detail')}
              alt={artworkAlt(visible[0].artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
              artistFallback={t('common:artistUnknown')}
              yearFallback={t('common:yearUnknown')}
              yoursLabel={visible[0].artwork.owned ? t('explore:yours') : ''}
              ownersLabel={ownersText(visible[0], t('explore:ownersUnknown'), (percent) => t('explore:owners', { percent }))}
              freshLabel={visible[0].fresh ? t('explore:fresh') : ''}
              onAction={(direction) => void act(visible[0].id, direction)}
              onOpen={() => rememberAndOpen(visible[0].id)}
            />
          ) : null}
          {!loading && mode === 'flop' && hand.length > 0 ? (
            <section className={styles.flop} aria-label={t('explore:flopName')}>
              <div className={styles.flopRow} data-sweep={sweeping ? 'true' : 'false'}>
                {hand.map((card, index) => {
                  const artist = card.artwork.artist || t('common:artistUnknown')
                  return (
                    <article
                      key={card.id}
                      className={styles.flopCard}
                      data-mark={marks[card.id] ?? 'none'}
                      style={{ '--i': index } as CSSProperties}
                    >
                      <button
                        type="button"
                        className={styles.flopOpen}
                        aria-label={`${t('explore:openWork')}: ${card.artwork.title}. ${artist}`}
                        onClick={() => rememberAndOpen(card.id)}
                      >
                        <img src={card.artwork.imageUrl || MISSING_IMAGE} alt="" />
                      </button>
                      <span className={styles.flopShade} aria-hidden="true" />
                      <span className={styles.flopTop}>
                        {card.fresh ? <span className={styles.kicker}>{t('explore:fresh')}</span> : null}
                        <strong>{card.artwork.title}</strong>
                        <span>{artist}</span>
                      </span>
                      <p className={styles.flopPercent}>
                        {ownersText(card, t('explore:ownersUnknown'), (percent) => t('explore:owners', { percent }))}
                      </p>
                      <div className={styles.flopActions}>
                        <button
                          type="button"
                          aria-pressed={marks[card.id] === 'like'}
                          onClick={() => toggleMark(card.id, 'like', setMarks)}
                        >
                          {t('explore:like')}
                        </button>
                        <button
                          type="button"
                          aria-pressed={marks[card.id] === 'hunt'}
                          onClick={() => toggleMark(card.id, 'hunt', setMarks)}
                        >
                          {t('explore:hunt')}
                        </button>
                      </div>
                    </article>
                  )
                })}
              </div>
              <div className={styles.nextRow}>
                <button type="button" className={styles.nextButton} disabled={pending} onClick={() => void commitHand()}>
                  {pending ? t('explore:dealing') : t('explore:nextHand')}
                </button>
                {marked > 0 ? <span className={styles.note}>{t('explore:markedCount', { count: marked })}</span> : null}
              </div>
            </section>
          ) : null}
          {!loading && mode === 'ramp' && rampCard ? (
            <RampStage
              card={rampCard}
              previous={rampIndex > 0 ? visible[rampIndex - 1] ?? null : null}
              next={visible[rampIndex + 1] ?? null}
              disabled={pending}
              artistFallback={t('common:artistUnknown')}
              yearFallback={t('common:yearUnknown')}
              yoursLabel={rampCard.artwork.owned ? t('explore:yours') : ''}
              ownersLabel={ownersText(rampCard, t('explore:ownersUnknown'), (percent) => t('explore:owners', { percent }))}
              periodLabel={rampCard.period ? t(`explore:periods.${rampCard.period}`) : ''}
              moodLabel={rampCard.mood ? t(`explore:moods.${rampCard.mood}`) : ''}
              freshLabel={rampCard.fresh ? t('explore:fresh') : ''}
              likeLabel={t('explore:like')}
              huntLabel={t('explore:hunt')}
              dislikeLabel={t('explore:dislike')}
              skipLabel={t('explore:skip')}
              openLabel={t('explore:openWork')}
              prevLabel={t('explore:rampPrev')}
              nextLabel={t('explore:rampNext')}
              onShift={(step) =>
                setRampAt((value) => {
                  const current = Math.min(value, Math.max(0, visible.length - 1))
                  return Math.max(0, Math.min(visible.length - 1, current + step))
                })
              }
              onAction={(direction) => void act(rampCard.id, direction)}
              onOpen={() => rememberAndOpen(rampCard.id)}
            />
          ) : null}
        </div>
      ) : null}

      {trailsOpen && trails.length > 0 ? (
        <section className={styles.trails} aria-label={t('explore:trailsTitle')}>
          <ul className={styles.trailRow}>
            {trails.map((trail) => (
              <li key={trail.slug}>
                <Link className={styles.trailLink} to={`/trails/${encodeURIComponent(trail.slug)}`}>
                  <span>{t('explore:openTrail')}</span>
                  <strong>{trail.title}</strong>
                </Link>
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      <Modal
        open={replace !== null}
        title={t('explore:replaceTitle')}
        closeLabel={t('common:close')}
        onClose={() => setReplace(null)}
      >
        <p>{t('explore:replaceLead')}</p>
        <div className="stack">
          {(replace?.options ?? []).map((hunt) => (
            <Button key={hunt.id} variant="quiet" onClick={() => void confirmReplace(hunt.id)}>
              {t('explore:replace')} — {hunt.artwork?.title || hunt.id}
            </Button>
          ))}
        </div>
      </Modal>
    </div>
  )
}

function toggleMark(id: string, mark: Mark, setMarks: (update: (current: Record<string, Mark>) => Record<string, Mark>) => void) {
  setMarks((current) => {
    if (current[id] === mark) {
      const next = { ...current }
      delete next[id]
      return next
    }
    return { ...current, [id]: mark }
  })
}

function ownersText(card: ExploreCard, unknown: string, known: (percent: number) => string): string {
  if (card.ownersPercent === null) return unknown
  return known(Math.round(card.ownersPercent))
}

function GestureStage({
  card,
  resetSignal,
  disabled,
  deckLabel,
  hint,
  likeLabel,
  huntLabel,
  dislikeLabel,
  skipLabel,
  detailLabel,
  alt,
  artistFallback,
  yearFallback,
  yoursLabel,
  ownersLabel,
  freshLabel,
  onAction,
  onOpen,
}: {
  card: ExploreCard
  resetSignal: number
  disabled: boolean
  deckLabel: string
  hint: string
  likeLabel: string
  huntLabel: string
  dislikeLabel: string
  skipLabel: string
  detailLabel: string
  alt: string
  artistFallback: string
  yearFallback: string
  yoursLabel: string
  ownersLabel: string
  freshLabel: string
  onAction: (direction: SwipeDirection) => void
  onOpen: () => void
}) {
  const [offset, setOffset] = useState({ x: 0, y: 0 })
  const [dragging, setDragging] = useState(false)
  const [leaving, setLeaving] = useState<SwipeDirection | null>(null)
  const origin = useRef<{ x: number; y: number } | null>(null)
  const timer = useRef<number | null>(null)
  const lock = useRef(false)
  const onActionRef = useRef(onAction)
  onActionRef.current = onAction

  useEffect(() => {
    return () => {
      if (timer.current !== null) window.clearTimeout(timer.current)
    }
  }, [])

  useEffect(() => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current)
      timer.current = null
    }
    lock.current = false
    origin.current = null
    setDragging(false)
    setLeaving(null)
    setOffset({ x: 0, y: 0 })
  }, [card.id, resetSignal])

  function finish(action: SwipeDirection) {
    if (lock.current || disabled) return
    lock.current = true
    origin.current = null
    setDragging(false)
    setLeaving(action)
    if (timer.current !== null) window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => {
      timer.current = null
      onActionRef.current(action)
    }, motionMs(260))
  }

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    if (lock.current || disabled || event.button !== 0) return
    origin.current = { x: event.clientX, y: event.clientY }
    setDragging(true)
    event.currentTarget.setPointerCapture(event.pointerId)
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (!origin.current || lock.current) return
    setOffset({ x: event.clientX - origin.current.x, y: event.clientY - origin.current.y })
  }

  function release(x: number, y: number) {
    origin.current = null
    setDragging(false)
    const action = directionOf(x, y)
    if (!action) {
      setOffset({ x: 0, y: 0 })
      return
    }
    finish(action)
  }

  function onPointerUp(event: PointerEvent<HTMLDivElement>) {
    if (!origin.current || lock.current) return
    release(event.clientX - origin.current.x, event.clientY - origin.current.y)
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const keyMap: Record<string, SwipeDirection | undefined> = {
      ArrowRight: 'like',
      ArrowLeft: 'dislike',
      ArrowUp: 'hunt',
      ArrowDown: 'skip',
    }
    const action = keyMap[event.key]
    if (!action) return
    event.preventDefault()
    finish(action)
  }

  const point = leaving ? flyBy[leaving] : offset
  const rotate = motionMs(1) === 0 ? 0 : Math.max(-8, Math.min(8, point.x / 28))
  const stamp = leaving ?? (dragging ? directionOf(offset.x, offset.y, 36) : null)
  const stampLabel: Record<SwipeDirection, string> = {
    like: likeLabel,
    hunt: huntLabel,
    dislike: dislikeLabel,
    skip: skipLabel,
  }
  const artwork = card.artwork

  return (
    <section className={styles.gesture} onKeyDown={onKeyDown}>
      <div
        className={styles.stage}
        tabIndex={0}
        role="group"
        aria-label={deckLabel}
        aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => release(0, 0)}
      >
        <p className={`${styles.edge} ${styles.edgeHunt}`} data-hot={stamp === 'hunt' ? 'true' : 'false'}>
          {huntLabel}
        </p>
        <p className={`${styles.edge} ${styles.edgeHide}`} data-hot={stamp === 'dislike' ? 'true' : 'false'}>
          {dislikeLabel}
        </p>
        <p className={`${styles.edge} ${styles.edgeLike}`} data-hot={stamp === 'like' ? 'true' : 'false'}>
          {likeLabel}
        </p>
        <p className={`${styles.edge} ${styles.edgeSkip}`} data-hot={stamp === 'skip' ? 'true' : 'false'}>
          {skipLabel}
        </p>
        <div className={styles.pedestal}>
          <div
            className={styles.print}
            data-dragging={dragging ? 'true' : 'false'}
            style={{ transform: `translate(${point.x}px, ${point.y}px) rotate(${rotate}deg)` }}
          >
            <img src={artwork.imageUrl || MISSING_IMAGE} alt={alt} draggable={false} />
            {stamp ? <p className={styles.stamp}>{stampLabel[stamp]}</p> : null}
          </div>
          <div className={styles.floor} aria-hidden="true" />
        </div>
      </div>
      <div className={styles.plaque}>
        {freshLabel ? <p className={styles.kicker}>{freshLabel}</p> : null}
        <h2>{artwork.title}</h2>
        <p>
          {artwork.artist || artistFallback}
          {' · '}
          {artwork.year || yearFallback}
          {artwork.genreName ? ` · ${artwork.genreName}` : ''}
        </p>
        <p>
          {ownersLabel}
          {yoursLabel ? ` · ${yoursLabel}` : ''}
        </p>
      </div>
      <div className={styles.cross}>
        <button type="button" className={styles.action} disabled={disabled} onClick={() => finish('hunt')}>
          {huntLabel}
        </button>
        <div className={styles.crossMid}>
          <button type="button" className={styles.action} disabled={disabled} onClick={() => finish('dislike')}>
            {dislikeLabel}
          </button>
          <button type="button" className={styles.action} disabled={disabled} onClick={() => finish('like')}>
            {likeLabel}
          </button>
        </div>
        <button type="button" className={styles.action} disabled={disabled} onClick={() => finish('skip')}>
          {skipLabel}
        </button>
      </div>
      <p className={styles.hint}>{hint}</p>
      <button type="button" className={styles.quiet} onClick={onOpen}>
        {detailLabel}
      </button>
    </section>
  )
}

function RampStage({
  card,
  previous,
  next,
  disabled,
  artistFallback,
  yearFallback,
  yoursLabel,
  ownersLabel,
  periodLabel,
  moodLabel,
  freshLabel,
  likeLabel,
  huntLabel,
  dislikeLabel,
  skipLabel,
  openLabel,
  prevLabel,
  nextLabel,
  onShift,
  onAction,
  onOpen,
}: {
  card: ExploreCard
  previous: ExploreCard | null
  next: ExploreCard | null
  disabled: boolean
  artistFallback: string
  yearFallback: string
  yoursLabel: string
  ownersLabel: string
  periodLabel: string
  moodLabel: string
  freshLabel: string
  likeLabel: string
  huntLabel: string
  dislikeLabel: string
  skipLabel: string
  openLabel: string
  prevLabel: string
  nextLabel: string
  onShift: (step: number) => void
  onAction: (direction: SwipeDirection) => void
  onOpen: () => void
}) {
  function onKeyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.key === 'ArrowLeft') {
      event.preventDefault()
      onShift(-1)
    }
    if (event.key === 'ArrowRight') {
      event.preventDefault()
      onShift(1)
    }
  }

  const artwork = card.artwork
  const kicker = [artwork.genreName, periodLabel, moodLabel].filter((part) => part !== null && part.length > 0).join(' · ')

  return (
    <section className={styles.ramp} aria-label={artwork.title} onKeyDown={onKeyDown}>
      <button type="button" className={styles.wing} disabled={!previous} aria-label={prevLabel} onClick={() => onShift(-1)}>
        {previous ? <img src={previous.artwork.imageUrl || MISSING_IMAGE} alt="" /> : null}
      </button>
      <div className={styles.focus} key={card.id}>
        <button type="button" className={styles.picture} aria-label={`${openLabel}: ${artwork.title}`} onClick={onOpen}>
          <img src={artwork.imageUrl || MISSING_IMAGE} alt="" />
        </button>
        <div className={styles.dossier}>
          {kicker ? <p className={styles.kicker}>{kicker}</p> : null}
          {card.fresh ? <p className={styles.kicker}>{freshLabel}</p> : null}
          <h2>{artwork.title}</h2>
          <p>
            {artwork.artist || artistFallback}
            {' · '}
            {artwork.year || yearFallback}
          </p>
          <p>
            {ownersLabel}
            {yoursLabel ? ` · ${yoursLabel}` : ''}
          </p>
          <div className={styles.actions}>
            <button type="button" className={styles.action} disabled={disabled} onClick={() => onAction('dislike')}>
              {dislikeLabel}
            </button>
            <button type="button" className={styles.action} disabled={disabled} onClick={() => onAction('like')}>
              {likeLabel}
            </button>
            <button type="button" className={styles.action} disabled={disabled} onClick={() => onAction('hunt')}>
              {huntLabel}
            </button>
            <button type="button" className={styles.action} disabled={disabled} onClick={() => onAction('skip')}>
              {skipLabel}
            </button>
          </div>
        </div>
      </div>
      <button type="button" className={styles.wing} disabled={!next} aria-label={nextLabel} onClick={() => onShift(1)}>
        {next ? <img src={next.artwork.imageUrl || MISSING_IMAGE} alt="" /> : null}
      </button>
    </section>
  )
}

async function loadFeed(): Promise<ExploreCard[]> {
  let primary: unknown = null
  try {
    const feed = await api.exploreFeed()
    if (feed.length > 0) {
      return feed.map((item) => cardFromArtwork(item.artwork, null, item.fresh))
    }
  } catch (error) {
    if (!isNotImplemented(error)) primary = error
  }
  try {
    const gallery = await api.getWorldGallery()
    if (gallery.cards.length > 0) return gallery.cards.map(cardFromGallery)
  } catch (error) {
    if (!isNotImplemented(error)) primary = error
  }
  try {
    const legacy = await loadLegacy()
    if (legacy.length > 0) return legacy
  } catch (error) {
    if (!isNotImplemented(error)) throw error
  }
  if (primary) throw primary
  return []
}

async function loadLegacy(): Promise<ExploreCard[]> {
  const found = new Map<string, ExploreCard>()
  let sawReady = false
  try {
    const searched = await api.search('а')
    sawReady = true
    for (const artwork of searched.artworks) found.set(artwork.id, cardFromArtwork(artwork, null))
  } catch (error) {
    if (!isNotImplemented(error)) throw error
  }
  if (found.size > 0) return [...found.values()]
  const genres = await api.getCollection()
  sawReady = true
  const details = await Promise.all(
    genres.map(async (genre) => {
      if (!genre.id) return [] as Artwork[]
      try {
        const page = await api.getGenre(genre.id)
        return page.artworks
      } catch (error) {
        if (isNotImplemented(error)) return [] as Artwork[]
        return [] as Artwork[]
      }
    }),
  )
  for (const list of details) {
    for (const artwork of list) found.set(artwork.id, cardFromArtwork(artwork, null))
  }
  if (!sawReady && found.size === 0) throw new Error('feed')
  return [...found.values()]
}
