import { useId } from 'react'
import styles from './CollectionMeter.module.css'

export type CollectionMeterProps = {
  label: string
  value: number
  total: number
}

export function CollectionMeter({ label, value, total }: CollectionMeterProps) {
  const labelId = useId()
  const safeTotal = Math.max(0, total)
  const shown = Math.max(0, Math.min(value, safeTotal))
  const width = safeTotal === 0 ? 0 : (shown / safeTotal) * 100

  return (
    <div className={styles.root} data-component="collection-meter">
      <p id={labelId} className={styles.label}>
        {label}
      </p>
      <p className={styles.count}>
        <span>{value}</span>
        <span className={styles.slash}> / </span>
        <span>{total}</span>
      </p>
      <div
        className={styles.track}
        role="meter"
        aria-labelledby={labelId}
        aria-valuemin={0}
        aria-valuemax={safeTotal}
        aria-valuenow={shown}
      >
        <span className={styles.fill} style={{ width: `${width}%` }} />
      </div>
    </div>
  )
}
