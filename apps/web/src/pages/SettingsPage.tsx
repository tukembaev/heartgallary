import { Button, Modal } from '@heartgallery/ui'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import type { ProfilePatch } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { useSession } from '../session'

export function SettingsPage() {
  const { t } = useTranslation(['settings', 'common'])
  const session = useSession()
  const navigate = useNavigate()
  const profile = session.profile
  const [error, setError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [confirm, setConfirm] = useState(false)
  const [deleted, setDeleted] = useState(false)

  async function patch(body: ProfilePatch, motion?: boolean) {
    if (motion !== undefined) {
      if (motion) document.documentElement.dataset.reduceMotion = 'true'
      else delete document.documentElement.dataset.reduceMotion
    }
    setPending(true)
    setError(null)
    try {
      const next = await api.updateMe(body)
      session.setProfile({
        ...(profile ?? next),
        ...next,
        reduceMotion: body.reduce_motion ?? next.reduceMotion,
        notifyDaily: body.notify_daily ?? next.notifyDaily,
        notifyReview: body.notify_review ?? next.notifyReview,
        analyticsConsent: body.analytics_consent ?? next.analyticsConsent,
      })
    } catch (caught) {
      setError(caught)
      if (motion !== undefined) {
        const restore = profile?.reduceMotion ?? false
        if (restore) document.documentElement.dataset.reduceMotion = 'true'
        else delete document.documentElement.dataset.reduceMotion
      }
    } finally {
      setPending(false)
    }
  }

  async function download() {
    setPending(true)
    setError(null)
    try {
      const data = await api.exportMe()
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
      const url = URL.createObjectURL(blob)
      const link = document.createElement('a')
      link.href = url
      link.download = 'heart-gallery.json'
      link.click()
      URL.revokeObjectURL(url)
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function remove() {
    setPending(true)
    setError(null)
    try {
      await api.deleteMe()
      session.setProfile(null)
      setDeleted(true)
      setConfirm(false)
      navigate('/')
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  return (
    <Page title={t('settings:title')} lead={t('settings:lead')} busy={pending || session.status === 'loading'}>
      {session.status === 'loading' ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} /> : null}
      {deleted ? <Notice kind="pending">{t('settings:deleted')}</Notice> : null}
      <Section title={t('settings:notifyTitle')}>
        <p className="note">{t('settings:notifyLimit')}</p>
        <Toggle
          label={t('settings:notifyDaily')}
          checked={profile?.notifyDaily ?? true}
          onLabel={t('settings:on')}
          offLabel={t('settings:off')}
          disabled={pending}
          onChange={(value) => void patch({ notify_daily: value })}
        />
        <Toggle
          label={t('settings:notifyReview')}
          checked={profile?.notifyReview ?? true}
          onLabel={t('settings:on')}
          offLabel={t('settings:off')}
          disabled={pending}
          onChange={(value) => void patch({ notify_review: value })}
        />
      </Section>
      <Section title={t('settings:motion')}>
        <p className="note">{t('settings:motionHint')}</p>
        <Toggle
          label={t('settings:motion')}
          checked={profile?.reduceMotion ?? document.documentElement.dataset.reduceMotion === 'true'}
          onLabel={t('settings:on')}
          offLabel={t('settings:off')}
          disabled={pending}
          onChange={(value) => void patch({ reduce_motion: value }, value)}
        />
      </Section>
      <Section title={t('settings:analytics')}>
        <p className="note">{t('settings:analyticsHint')}</p>
        <Toggle
          label={t('settings:analytics')}
          checked={profile?.analyticsConsent ?? false}
          onLabel={t('settings:on')}
          offLabel={t('settings:off')}
          disabled={pending}
          onChange={(value) => void patch({ analytics_consent: value })}
        />
      </Section>
      <Section title={t('settings:export')}>
        <p className="note">{t('settings:exportHint')}</p>
        <div className="actions">
          <Button onClick={() => void download()} disabled={pending}>
            {t('settings:export')}
          </Button>
        </div>
      </Section>
      <Section title={t('settings:delete')}>
        <div className="actions">
          <Button variant="oxide" onClick={() => setConfirm(true)}>
            {t('settings:delete')}
          </Button>
        </div>
      </Section>
      <Modal open={confirm} title={t('settings:deleteTitle')} closeLabel={t('common:close')} onClose={() => setConfirm(false)}>
        <p>{t('settings:deleteLead')}</p>
        <div className="actions">
          <Button variant="oxide" onClick={() => void remove()} disabled={pending}>
            {t('settings:deleteConfirm')}
          </Button>
          <Button variant="quiet" onClick={() => setConfirm(false)}>
            {t('common:cancel')}
          </Button>
        </div>
      </Modal>
    </Page>
  )
}

function Toggle({
  label,
  checked,
  onLabel,
  offLabel,
  disabled,
  onChange,
}: {
  label: string
  checked: boolean
  onLabel: string
  offLabel: string
  disabled: boolean
  onChange: (value: boolean) => void
}) {
  return (
    <div className="toggle">
      <p className="toggleLabel">{label}</p>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
      >
        {checked ? onLabel : offLabel}
      </button>
    </div>
  )
}
