import { Button, TextField } from '@heartgallery/ui'
import { useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'

import { api } from '../api/client'
import type { AdminArtwork, AdminDay, AdminReport, Rarity, StyleSummary } from '../api/types'
import { chancePercent } from '../api/parse'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { upcomingDays } from '../lib/present'

const RARITIES: Rarity[] = ['common', 'rare', 'epic', 'legendary']

export function AdminPage() {
  const { t } = useTranslation(['admin', 'common'])
  const [artworks, setArtworks] = useState<AdminArtwork[]>([])
  const [days, setDays] = useState<AdminDay[]>([])
  const [reports, setReports] = useState<AdminReport[]>([])
  const [artworkError, setArtworkError] = useState<unknown>(null)
  const [dayError, setDayError] = useState<unknown>(null)
  const [reportError, setReportError] = useState<unknown>(null)
  const [loading, setLoading] = useState(true)
  const [filter, setFilter] = useState('')
  const [visible, setVisible] = useState(20)
  const [editing, setEditing] = useState<string | null>(null)
  const [draft, setDraft] = useState<AdminArtwork | null>(null)
  const [pending, setPending] = useState(false)
  const [saved, setSaved] = useState(false)
  const [tick, setTick] = useState(0)
  const [depthText, setDepthText] = useState('')
  const [depthError, setDepthError] = useState('')
  const [styles, setStyles] = useState<StyleSummary[]>([])
  const [styleError, setStyleError] = useState<unknown>(null)
  const [styleNote, setStyleNote] = useState<string | null>(null)
  const [overrides, setOverrides] = useState<Record<string, { threshold: string; coin: string }>>({})

  useEffect(() => {
    let live = true
    setLoading(true)
    void (async () => {
      const [artworkResult, dayResult, reportResult, styleResult] = await Promise.allSettled([
        api.getAdminArtworks(),
        api.getAdminDaily(),
        api.getAdminReports(),
        api.listStyles(),
      ])
      if (!live) return
      if (artworkResult.status === 'fulfilled') {
        setArtworks(artworkResult.value)
        setArtworkError(null)
      } else setArtworkError(artworkResult.reason)
      if (dayResult.status === 'fulfilled') {
        const byDay = new Map(dayResult.value.map((day) => [day.day, day.artworkId]))
        setDays(upcomingDays(30).map((day) => ({ day, artworkId: byDay.get(day) ?? '' })))
        setDayError(null)
      } else {
        setDays(upcomingDays(30).map((day) => ({ day, artworkId: '' })))
        setDayError(dayResult.reason)
      }
      if (reportResult.status === 'fulfilled') {
        setReports(reportResult.value)
        setReportError(null)
      } else setReportError(reportResult.reason)
      if (styleResult.status === 'fulfilled') {
        setStyles(styleResult.value)
        setStyleError(null)
      } else setStyleError(styleResult.reason)
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick])

  const filtered = useMemo(() => {
    const needle = filter.trim().toLocaleLowerCase('ru')
    if (!needle) return artworks
    return artworks.filter((item) => item.title.toLocaleLowerCase('ru').includes(needle))
  }, [artworks, filter])

  function positiveOrEmpty(value: string): number | null | undefined {
    const trimmed = value.trim()
    if (!trimmed) return null
    const parsed = Number(trimmed)
    if (!Number.isInteger(parsed) || parsed < 1) return undefined
    return parsed
  }

  async function saveArtwork() {
    if (!draft) return
    const trimmed = depthText.trim()
    let depthLevel: number | null = null
    if (trimmed) {
      const parsed = Number(trimmed)
      if (!Number.isInteger(parsed) || parsed < 1 || parsed > 10) {
        setDepthError(t('admin:depthInvalid'))
        return
      }
      depthLevel = parsed
    }
    setDepthError('')
    setPending(true)
    setSaved(false)
    try {
      await api.updateAdminArtwork(draft.id, {
        rarity: draft.rarity,
        description: draft.description,
        published: draft.published,
        hidden: draft.hidden,
        depthLevel,
      })
      const next = { ...draft, depthLevel }
      setDraft(next)
      setArtworks((items) => items.map((item) => (item.id === draft.id ? next : item)))
      setSaved(true)
    } catch (caught) {
      setArtworkError(caught)
    } finally {
      setPending(false)
    }
  }

  async function publishStyle(style: StyleSummary, published: boolean) {
    setPending(true)
    setStyleNote(null)
    try {
      await api.patchStyle(style.slug, { published })
      setTick((value) => value + 1)
    } catch (caught) {
      setStyleError(caught)
    } finally {
      setPending(false)
    }
  }

  async function saveStyle(style: StyleSummary) {
    const draftOverride = overrides[style.slug] ?? { threshold: '', coin: '' }
    const threshold = positiveOrEmpty(draftOverride.threshold)
    const coin = positiveOrEmpty(draftOverride.coin)
    if (threshold === undefined || coin === undefined) {
      setStyleNote(t('admin:overrideInvalid'))
      return
    }
    const body: { threshold_override?: number; coin_price_override?: number } = {}
    if (threshold !== null) body.threshold_override = threshold
    if (coin !== null) body.coin_price_override = coin
    if (Object.keys(body).length === 0) return
    setPending(true)
    setStyleNote(null)
    try {
      await api.patchStyle(style.slug, body)
      setSaved(true)
      setTick((value) => value + 1)
    } catch (caught) {
      setStyleError(caught)
    } finally {
      setPending(false)
    }
  }

  async function calibrate() {
    setPending(true)
    setStyleNote(null)
    try {
      const result = await api.calibrateStyles()
      setStyleNote(t('admin:calibrated', { count: result.updated }))
      setTick((value) => value + 1)
    } catch (caught) {
      setStyleError(caught)
    } finally {
      setPending(false)
    }
  }

  async function saveDays() {
    setPending(true)
    setSaved(false)
    try {
      await api.putAdminDaily(days)
      setSaved(true)
    } catch (caught) {
      setDayError(caught)
    } finally {
      setPending(false)
    }
  }

  async function resolve(id: string, status: string) {
    setPending(true)
    try {
      await api.resolveAdminReport(id, status)
      setReports((items) => items.map((item) => (item.id === id ? { ...item, status } : item)))
    } catch (caught) {
      setReportError(caught)
    } finally {
      setPending(false)
    }
  }

  return (
    <Page title={t('admin:title')} lead={t('admin:lead')} busy={loading || pending}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {saved ? <Notice kind="pending">{t('common:saved')}</Notice> : null}
      <Section title={t('admin:styles')}>
        {styleError ? <Failure error={styleError} onRetry={() => setTick((value) => value + 1)} /> : null}
        {styleNote ? <Notice kind="pending">{styleNote}</Notice> : null}
        <Button onClick={() => void calibrate()} disabled={pending}>
          {t('admin:calibrate')}
        </Button>
        {!loading && styles.length === 0 ? <Notice kind="empty">{t('admin:stylesEmpty')}</Notice> : null}
        <ul className="plain">
          {styles.map((style) => {
            const draftOverride = overrides[style.slug] ?? { threshold: '', coin: '' }
            return (
              <li key={style.id}>
                <strong>{style.title}</strong>
                {style.threshold !== null ? (
                  <span>
                    {t('admin:threshold')}: {style.threshold}
                  </span>
                ) : null}
                {style.passChance !== null ? (
                  <span>
                    {t('admin:passChance')}: {t('admin:chanceValue', { percent: chancePercent(style.passChance) })}
                  </span>
                ) : null}
                <span>
                  {style.gambleViable === false ? t('admin:gambleNo') : style.gambleViable === true ? t('admin:gambleYes') : t('admin:gamble')}
                </span>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={style.status === 'ready'}
                    onChange={(event) => void publishStyle(style, event.target.checked)}
                  />
                  <span>{t('admin:publish')}</span>
                </label>
                <TextField
                  label={t('admin:thresholdOverride')}
                  value={draftOverride.threshold}
                  name={`${style.slug}-threshold`}
                  onChange={(value) =>
                    setOverrides((current) => ({ ...current, [style.slug]: { ...draftOverride, threshold: value } }))
                  }
                />
                <TextField
                  label={t('admin:coinOverride')}
                  value={draftOverride.coin}
                  name={`${style.slug}-coin`}
                  onChange={(value) =>
                    setOverrides((current) => ({ ...current, [style.slug]: { ...draftOverride, coin: value } }))
                  }
                />
                <Button variant="quiet" disabled={pending} onClick={() => void saveStyle(style)}>
                  {t('admin:saveStyle')}
                </Button>
                <Button
                  variant="quiet"
                  disabled={pending}
                  onClick={() =>
                    void api
                      .patchStyle(style.slug, { threshold_override: null, coin_price_override: null })
                      .then(() => setTick((value) => value + 1))
                      .catch((caught: unknown) => setStyleError(caught))
                  }
                >
                  {t('admin:clearOverride')}
                </Button>
              </li>
            )
          })}
        </ul>
      </Section>
      <Section title={t('admin:artworks')}>
        {artworkError ? <Failure error={artworkError} onRetry={() => setTick((value) => value + 1)} /> : null}
        <TextField label={t('admin:filter')} value={filter} onChange={setFilter} type="search" name="filter" />
        {!loading && filtered.length === 0 ? <Notice kind="empty">{t('admin:emptyArtworks')}</Notice> : null}
        <ul className="plain">
          {filtered.slice(0, visible).map((artwork) => (
            <li key={artwork.id}>
              <span>{artwork.title}</span>
              <span className="mark">{t(`common:rarity.${artwork.rarity}`)}</span>
              <Button
                variant="quiet"
                onClick={() => {
                  setEditing(artwork.id)
                  setDraft(artwork)
                  setDepthText(artwork.depthLevel === null ? '' : String(artwork.depthLevel))
                  setDepthError('')
                }}
              >
                {t('admin:edit')}
              </Button>
              {editing === artwork.id && draft ? (
                <form
                  className="stack"
                  onSubmit={(event) => {
                    event.preventDefault()
                    void saveArtwork()
                  }}
                >
                  <label className="field">
                    <span>{t('admin:rarity')}</span>
                    <select
                      value={draft.rarity}
                      onChange={(event) => setDraft({ ...draft, rarity: event.target.value as Rarity })}
                    >
                      {RARITIES.map((rarity) => (
                        <option key={rarity} value={rarity}>
                          {t(`common:rarity.${rarity}`)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="field">
                    <span>{t('admin:description')}</span>
                    <textarea
                      value={draft.description}
                      onChange={(event) => setDraft({ ...draft, description: event.target.value })}
                    />
                  </label>
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={draft.published}
                      onChange={(event) => setDraft({ ...draft, published: event.target.checked })}
                    />
                    <span>{t('admin:published')}</span>
                  </label>
                  <TextField
                    label={t('admin:depthLevel')}
                    value={depthText}
                    name="depth"
                    onChange={(value) => {
                      setDepthText(value)
                      setDepthError('')
                    }}
                    error={depthError || undefined}
                  />
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={draft.hidden}
                      onChange={(event) => setDraft({ ...draft, hidden: event.target.checked })}
                    />
                    <span>{t('admin:hidden')}</span>
                  </label>
                  <Button type="submit" disabled={pending}>
                    {t('admin:saveArtwork')}
                  </Button>
                </form>
              ) : null}
            </li>
          ))}
        </ul>
        {filtered.length > visible ? (
          <Button variant="quiet" onClick={() => setVisible((value) => value + 20)}>
            {t('admin:more')}
          </Button>
        ) : null}
      </Section>
      <Section title={t('admin:calendar')}>
        <p className="note">{t('admin:calendarLead')}</p>
        {dayError ? <Failure error={dayError} onRetry={() => setTick((value) => value + 1)} /> : null}
        <div className="stack">
          {days.map((day) => (
            <TextField
              key={day.day}
              label={t('admin:dayArtwork', { day: day.day })}
              value={day.artworkId}
              name={day.day}
              onChange={(value) =>
                setDays((items) => items.map((item) => (item.day === day.day ? { ...item, artworkId: value } : item)))
              }
            />
          ))}
        </div>
        <div className="actions">
          <Button onClick={() => void saveDays()} disabled={pending}>
            {t('admin:saveCalendar')}
          </Button>
        </div>
      </Section>
      <Section title={t('admin:reports')}>
        {reportError ? <Failure error={reportError} onRetry={() => setTick((value) => value + 1)} /> : null}
        {!loading && reports.length === 0 ? <Notice kind="empty">{t('admin:reportsEmpty')}</Notice> : null}
        <ul className="plain">
          {reports.map((report) => (
            <li key={report.id}>
              <p className="copy">{report.message}</p>
              <p className="note">{t('admin:status', { status: report.status })}</p>
              <div className="actions">
                <Button variant="quiet" onClick={() => void resolve(report.id, 'resolved')} disabled={pending}>
                  {t('admin:resolve')}
                </Button>
                <Button variant="quiet" onClick={() => void resolve(report.id, 'dismissed')} disabled={pending}>
                  {t('admin:dismiss')}
                </Button>
              </div>
            </li>
          ))}
        </ul>
      </Section>
    </Page>
  )
}
