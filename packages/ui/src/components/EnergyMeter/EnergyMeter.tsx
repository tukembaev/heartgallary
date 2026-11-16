import styles from './EnergyMeter.module.css'

export type EnergyMeterProps = {
  amount: number
  max: number
  label: string
  nextPointLabel?: string
}

export function EnergyMeter({
  amount,
  max,
  label,
  nextPointLabel,
}: EnergyMeterProps) {
  const safeMax = Math.max(0, max)
  const filled = Math.max(0, Math.min(amount, safeMax))
  const showCells = safeMax > 0 && safeMax <= 24
  const cells = showCells ? Array.from({ length: safeMax }, (_, index) => index < filled) : []

  return (
    <div className={styles.root} data-component="energy-meter">
      <div className={styles.head}>
        <p className={styles.label}>{label}</p>
        <p className={styles.count}>
          <span>{amount}</span>
          <span className={styles.slash}> / </span>
          <span>{max}</span>
        </p>
      </div>
      {showCells ? (
        <div
          className={styles.cells}
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={safeMax}
          aria-valuenow={filled}
        >
          {cells.map((on, index) => (
            <span
              key={index}
              className={on ? `${styles.cell} ${styles.cellOn}` : styles.cell}
            />
          ))}
        </div>
      ) : (
        <div
          className={styles.track}
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={safeMax}
          aria-valuenow={filled}
        >
          <span
            className={styles.fill}
            style={{ width: safeMax === 0 ? '0%' : `${(filled / safeMax) * 100}%` }}
          />
        </div>
      )}
      {nextPointLabel ? <p className={styles.next}>{nextPointLabel}</p> : null}
    </div>
  )
}
