import { Button } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'

import { api } from '../api/client'
import { chancePercent } from '../api/parse'
import type { StyleOpenMethod, StyleSummary } from '../api/types'
import { packsCanBeBought, pointsEnough } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { useSession } from '../session'

export function StylesPage() {
  const { t } = useTranslation(['styles', 'common'])
  const session = useSession()
  const [styles, setStyles] = useState<StyleSummary[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [pendingSlug, setPendingSlug] = useState<string | null>(null)
  const [actionSlug, setActionSlug] = useState<string | null>(null)
  const [actionError, setActionError] = useState<unknown>(null)

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.listStyles().then(
      (next) => {
        if (!live) return
        setStyles(next)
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

  async function open(style: StyleSummary, method: StyleOpenMethod) {
    setPendingSlug(style.slug)
    setActionSlug(style.slug)
    setActionError(null)
    try {
      await api.openStyle(style.slug, method)
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setActionError(caught)
    } finally {
      setPendingSlug(null)
    }
  }

  return (
    <Page title={t('styles:title')} lead={t('styles:lead')} busy={loading || pendingSlug !== null}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && styles.length === 0 ? <Notice kind="empty">{t('styles:empty')}</Notice> : null}
      <div className="styleGrid">
        {styles.map((style) => (
          <StyleCard
            key={style.slug}
            style={style}
            pending={pendingSlug === style.slug}
            error={actionSlug === style.slug ? actionError : null}
            onOpen={(method) => void open(style, method)}
            onRetry={() => setTick((value) => value + 1)}
          />
        ))}
      </div>
    </Page>
  )
}

function StyleCard({
  style,
  pending,
  error,
  onOpen,
  onRetry,
}: {
  style: StyleSummary
  pending: boolean
  error: unknown
  onOpen: (method: StyleOpenMethod) => void
  onRetry: () => void
}) {
  const { t } = useTranslation(['styles', 'common'])
  const ready = style.status === 'ready'
  const enough = pointsEnough(style)
  const home = `/home?style=${encodeURIComponent(style.path?.slug || style.slug)}`
  const pack = `/packs?style=${encodeURIComponent(style.slug)}`
  const showPack = packsCanBeBought(style)
  const chance =
    style.passChance === null ? null : t('styles:chance', { percent: chancePercent(style.passChance) })

  return (
    <Section title={style.title}>
      {style.description ? <p className="note">{style.description}</p> : null}
      {style.examples.length > 0 ? (
        <ul className="styleExamples" aria-label={t('styles:examples')}>
          {style.examples.map((example) => (
            <li key={example.id}>
              <img src={example.imageUrl} alt={example.title} />
              <span>{example.title}</span>
            </li>
          ))}
        </ul>
      ) : null}
      {style.opened ? (
        <>
          <p>{t('styles:knowledge', { level: style.knowledge.level })}</p>
          <p className="note">{t('styles:knowledgeXp', { xp: style.knowledge.xp })}</p>
          <Meter
            label={t('styles:knowledgeXp', { xp: style.knowledge.xp })}
            value={style.knowledge.xp}
            min={style.knowledge.levelStartXp}
            max={style.knowledge.levelEndXp}
          />
          {style.threshold !== null ? (
            <>
              <p>{t('styles:pointsOf', { points: style.points, threshold: style.threshold })}</p>
              <Meter
                label={t('styles:pointsOf', { points: style.points, threshold: style.threshold })}
                value={style.points}
                max={style.threshold}
              />
            </>
          ) : (
            <p>{t('styles:pointsOnly', { points: style.points })}</p>
          )}
          {style.path ? (
            <>
              <p>{t('styles:pathProgress', { done: style.path.sectionsDone, total: style.path.sectionsTotal })}</p>
              <Meter
                label={t('styles:pathProgress', { done: style.path.sectionsDone, total: style.path.sectionsTotal })}
                value={style.path.sectionsDone}
                max={Math.max(style.path.sectionsTotal, 1)}
              />
            </>
          ) : null}
          <div className="actions">
            <Link className="textLink" to={home}>
              {t('styles:continue')}
            </Link>
          </div>
        </>
      ) : ready ? (
        <>
          {style.threshold !== null ? (
            <>
              <p>{t('styles:pointsOf', { points: style.points, threshold: style.threshold })}</p>
              <Meter
                label={t('styles:pointsOf', { points: style.points, threshold: style.threshold })}
                value={style.points}
                max={style.threshold}
              />
            </>
          ) : (
            <p>{t('styles:pointsOnly', { points: style.points })}</p>
          )}
          {chance ? <p className="note">{chance}</p> : null}
          {style.gambleViable === false ? <p className="note">{t('styles:gambleWarning')}</p> : null}
          {error ? <Failure error={error} onRetry={onRetry} /> : null}
          <div className="actions">
            {style.coinPrice !== null ? (
              <Button disabled={pending} onClick={() => onOpen('coins')}>
                {t('styles:openCoins', { price: style.coinPrice })}
              </Button>
            ) : null}
            {enough ? (
              <Button variant="quiet" disabled={pending} onClick={() => onOpen('points')}>
                {t('styles:openPoints')}
              </Button>
            ) : null}
            {showPack ? (
              <Link className="textLink" to={pack}>
                {t('styles:buyPack')}
              </Link>
            ) : null}
          </div>
        </>
      ) : (
        <>
          <p>{t('styles:soon')}</p>
          <p className="note">{t('styles:noPath')}</p>
          {showPack ? (
            <div className="actions">
              <Link className="textLink" to={pack}>
                {t('styles:buyPack')}
              </Link>
            </div>
          ) : null}
        </>
      )}
    </Section>
  )
}

function Meter({ label, value, max, min = 0 }: { label: string; value: number; max: number; min?: number }) {
  const span = max - min
  const width =
    value < min ? 0 : span <= 0 ? (value >= max ? 100 : 0) : Math.max(0, Math.min(100, Math.round(((value - min) / span) * 100)))
  const ceiling = Math.max(max, min)
  const now = Math.max(min, Math.min(ceiling, value))
  return (
    <span
      className="pointsMeter"
      role="meter"
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={ceiling}
      aria-valuenow={now}
    >
      <span style={{ width: `${width}%` }} />
    </span>
  )
}
