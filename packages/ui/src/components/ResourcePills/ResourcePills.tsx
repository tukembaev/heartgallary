import type { ReactNode } from 'react'
import { CoinIcon, ShardIcon } from '../../icons'
import styles from './ResourcePills.module.css'

export type ResourcePillsProps = {
  coins: number
  shards: number
  coinsLabel: string
  shardsLabel: string
}

function Pill({
  icon,
  amount,
  label,
}: {
  icon: ReactNode
  amount: number
  label: string
}) {
  return (
    <li className={styles.pill}>
      <span className={styles.icon}>{icon}</span>
      <span className={styles.amount}>{amount}</span>
      <span className={styles.name}>{label}</span>
    </li>
  )
}

export function ResourcePills({
  coins,
  shards,
  coinsLabel,
  shardsLabel,
}: ResourcePillsProps) {
  return (
    <ul className={styles.root} data-component="resource-pills">
      <Pill icon={<CoinIcon />} amount={coins} label={coinsLabel} />
      <Pill icon={<ShardIcon />} amount={shards} label={shardsLabel} />
    </ul>
  )
}
