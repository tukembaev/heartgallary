import styles from './StarRating.module.css'

export type StarRatingProps = {
  value: number
  max?: number
  label: string
}

export function StarRating({ value, max = 3, label }: StarRatingProps) {
  const filled = Math.max(0, Math.min(max, Math.round(value)))
  return (
    <span className={styles.row} role="img" aria-label={label}>
      {Array.from({ length: max }, (_, index) => (
        <span key={index} className={index < filled ? undefined : styles.empty} aria-hidden="true">
          ★
        </span>
      ))}
    </span>
  )
}
