import { useId } from 'react'
import styles from './HuntScale.module.css'

export type HuntScaleProps = {
  progress: number
  goal: number
  caption: string
}

export function HuntScale({ progress, goal, caption }: HuntScaleProps) {
  const captionId = useId()
  const safeGoal = Math.max(0, goal)
  const shown = Math.max(0, Math.min(progress, safeGoal))
  const width = safeGoal === 0 ? 0 : (shown / safeGoal) * 100
  const ticks = safeGoal > 0 && safeGoal <= 40 ? safeGoal : 0

  return (
    <div className={styles.root} data-component="hunt-scale">
      <div
        className={styles.track}
        role="meter"
        aria-labelledby={captionId}
        aria-valuemin={0}
        aria-valuemax={safeGoal}
        aria-valuenow={shown}
      >
        <span className={styles.fill} style={{ width: `${width}%` }} />
        {ticks > 0 ? (
          <span className={styles.ticks} aria-hidden="true">
            {Array.from({ length: ticks + 1 }, (_, index) => (
              <span key={index} className={styles.tick} />
            ))}
          </span>
        ) : null}
      </div>
      <p className={styles.meta}>
        <span className={styles.numbers}>
          {progress}
          <span> / </span>
          {goal}
        </span>
        <span id={captionId} className={styles.caption}>
          {caption}
        </span>
      </p>
    </div>
  )
}
