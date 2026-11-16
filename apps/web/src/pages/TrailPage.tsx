import { Button } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useParams } from 'react-router-dom'

import { api } from '../api/client'
import type { TrailDetail } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'

export function TrailPage() {
  const { slug = '' } = useParams()
  const { t } = useTranslation(['explore', 'common'])
  const [trail, setTrail] = useState<TrailDetail | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getTrail(slug).then(
      (next) => {
        if (!live) return
        setTrail(next)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setTrail(null)
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [slug, tick])

  async function mark() {
    if (!trail) return
    const day = trail.days.find((item) => item.index > trail.progressDay) ?? trail.days[0]
    if (!day) return
    setPending(true)
    try {
      setTrail(await api.progressTrail(slug, day.index))
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  const title = trail?.title || t('explore:trailFallback')

  return (
    <Page title={t('explore:trailTitle', { title })} lead={trail?.summary || t('explore:trailLead')} busy={loading || pending}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && !trail ? <Notice kind="empty">{t('explore:trailMissing')}</Notice> : null}
      {trail ? (
        <div className="stack">
          <p className="note">{t('explore:trailProgress', { day: trail.progressDay })}</p>
          {trail.days.length === 0 ? <Notice kind="empty">{t('explore:trailsEmpty')}</Notice> : null}
          {trail.days.map((day) => (
            <Section key={day.index} title={t('explore:day', { day: day.index })}>
              {day.lesson ? (
                <div className="stack">
                  <h3 className="subhead">{t('explore:lesson')}</h3>
                  {day.lesson.split(/\n{2,}/).map((part) => (
                    <p key={part} className="copy">
                      {part.trim()}
                    </p>
                  ))}
                </div>
              ) : null}
              {day.artworks.length > 0 ? (
                <>
                  <h3 className="subhead">{t('explore:works')}</h3>
                  <ul className="plain">
                    {day.artworks.map((artwork) => (
                      <li key={artwork.id}>
                        <Link className="textLink" to={`/encyclopedia/artwork/${artwork.id}`}>
                          {artwork.title}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </>
              ) : null}
            </Section>
          ))}
          <div className="actions">
            <Button onClick={() => void mark()} disabled={pending || trail.days.length === 0}>
              {t('explore:markDay')}
            </Button>
          </div>
        </div>
      ) : null}
    </Page>
  )
}
