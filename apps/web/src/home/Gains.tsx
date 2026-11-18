import type { ReactNode } from 'react'
import styles from './Home.module.css'

function CoinMark() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <circle cx="12" cy="12" r="7.25" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="12" cy="12" r="3.25" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  )
}

function CardMark() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <rect x="5" y="4.5" width="11" height="14" rx="1.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M9 4.5h7.2a1.2 1.2 0 0 1 1.2 1.2V16" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  )
}

function ShardMark() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <path d="M12 3.2 19.2 9.4 15.6 20.6 7.2 18.2 4.8 8.4 12 3.2Z" fill="currentColor" />
    </svg>
  )
}

function XpMark() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <path
        fill="currentColor"
        d="M12 3.2 13.7 8l5 .4-3.9 3.2 1.2 4.9L12 13.8 8 16.5l1.2-4.9L5.3 8.4 10.3 8 12 3.2Z"
      />
    </svg>
  )
}

export function Gains({
  xp,
  coins,
  works,
  shards = 0,
  xpLabel,
  coinsLabel,
  worksLabel,
  shardsLabel = '',
  tone = 'path',
}: {
  xp: number
  coins: number
  works: number
  shards?: number
  xpLabel: string
  coinsLabel: string
  worksLabel: string
  shardsLabel?: string
  tone?: 'path' | 'stage'
}) {
  const items: { kind: string; label: string; value: number; icon: ReactNode }[] = []
  if (xp > 0) items.push({ kind: 'xp', label: xpLabel, value: xp, icon: <XpMark /> })
  if (coins > 0) items.push({ kind: 'coins', label: coinsLabel, value: coins, icon: <CoinMark /> })
  if (shards > 0) items.push({ kind: 'shards', label: shardsLabel, value: shards, icon: <ShardMark /> })
  if (works > 0) items.push({ kind: 'works', label: worksLabel, value: works, icon: <CardMark /> })
  if (items.length === 0) return null
  return (
    <ul className={styles.gains} data-tone={tone}>
      {items.map((item) => (
        <li key={item.kind} data-kind={item.kind} title={item.label}>
          {item.icon}
          <span>+{item.value}</span>
          {item.kind === 'xp' ? <span className={styles.gainsUnit}>XP</span> : null}
        </li>
      ))}
    </ul>
  )
}
