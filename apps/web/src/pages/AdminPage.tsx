import { Button, TextField } from '@heartgallery/ui'
import { useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'

import { api } from '../api/client'
import type { AdminArtwork, AdminDay, AdminReport, Rarity } from '../api/types'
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

  useEffect(() => {
    let live = true
    setLoading(true)
    void (async () => {
      const [artworkResult, dayResult, reportResult] = await Promise.allSettled([
        api.getAdminArtworks(),
        api.getAdminDaily(),
        api.getAdminReports(),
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

  async function saveArtwork() {
    if (!draft) return
    setPending(true)
    setSaved(false)
    try {
      await api.updateAdminArtwork(draft.id, {
        rarity: draft.rarity,
        description: draft.description,
        published: draft.published,
        hidden: draft.hidden,
      })
      setArtworks((items) => items.map((item) => (item.id === draft.id ? draft : item)))
      setSaved(true)
    } catch (caught) {
      setArtworkError(caught)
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
