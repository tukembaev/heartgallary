import { EnergyMeter, ResourcePills } from '@heartgallery/ui'
import type { ReactNode } from 'react'
import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'

import { conflictInfo, failureKind, type FailureKind } from '../api/errors'
import { waitParts } from '../lib/present'

export function usePageTitle(title: string) {
  const { t } = useTranslation('common')
  const appName = t('appName')
  useEffect(() => {
    document.title = `${title} · ${appName}`
  }, [title, appName])
}

export function Page({
  title,
  lead,
  busy = false,
  children,
}: {
  title: string
  lead?: string
  busy?: boolean
  children: ReactNode
}) {
  usePageTitle(title)
  return (
    <article className="page" aria-busy={busy || undefined}>
      <header className="pageHead">
        <h1>{title}</h1>
        {lead ? <p className="lead">{lead}</p> : null}
      </header>
      {children}
    </article>
  )
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="section">
      <h2>{title}</h2>
      {children}
    </section>
  )
}

export function Notice({
  kind,
  children,
}: {
  kind: 'loading' | 'empty' | 'error' | 'pending'
  children: ReactNode
}) {
  return (
    <div className="notice" data-kind={kind} role={kind === 'error' ? 'alert' : 'status'}>
      {children}
    </div>
  )
}

const failureKey: Record<FailureKind, 'notReady' | 'unauthorized' | 'forbidden' | 'invalid' | 'error'> = {
  not_ready: 'notReady',
  unauthorized: 'unauthorized',
  forbidden: 'forbidden',
  invalid: 'invalid',
  error: 'error',
}

const CONFLICTS = new Set([
  'style_locked',
  'not_enough_points',
  'nothing_to_gain',
  'not_ready',
  'already_open',
  'starter_not_allowed',
  'not_enough_coins',
])

export function Failure({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  const { t } = useTranslation('common')
  const kind = failureKind(error)
  const conflict = conflictInfo(error)
  let message = t(failureKey[kind])
  if (conflict && CONFLICTS.has(conflict.code)) {
    const withCounts = conflict.need !== null && conflict.have !== null
    const key =
      conflict.code === 'not_enough_coins' || conflict.code === 'not_enough_points'
        ? withCounts
          ? `conflict.${conflict.code}`
          : conflict.have !== null
            ? `conflict.${conflict.code}Have`
            : `conflict.${conflict.code}Short`
        : `conflict.${conflict.code}`
    message = t(key, { need: conflict.need ?? 0, have: conflict.have ?? 0 })
  }
  return (
    <Notice kind={kind === 'not_ready' ? 'pending' : 'error'}>
      <span>{message}</span>
      {onRetry ? (
        <button type="button" className="textButton" onClick={onRetry}>
          {t('retry')}
        </button>
      ) : null}
    </Notice>
  )
}

export function Balances({ coins, shards }: { coins: number; shards: number }) {
  const { t } = useTranslation('common')
  return <ResourcePills coins={coins} shards={shards} coinsLabel={t('coins')} shardsLabel={t('shards')} />
}

export function Energy({
  amount,
  max,
  nextSeconds,
}: {
  amount: number
  max: number
  nextSeconds: number | null
}) {
  const { t } = useTranslation('common')
  const wait = nextSeconds && nextSeconds > 0 ? waitParts(nextSeconds) : null
  return (
    <EnergyMeter
      amount={amount}
      max={max}
      label={t('energy')}
      nextPointLabel={wait ? t('energyNext', { time: t(wait.key, wait.values) }) : undefined}
    />
  )
}
