import type { PathReward } from '../api/types'
import styles from './Home.module.css'

export function RewardTrack({
  rewards,
  xp,
  title,
  claimLabel,
  claimedLabel,
  needLabel,
  describe,
  onClaim,
}: {
  rewards: PathReward[]
  xp: number
  title: string
  claimLabel: string
  claimedLabel: string
  needLabel: (left: number) => string
  describe: (reward: PathReward) => string
  onClaim: (id: string) => void
}) {
  const openId =
    rewards.find((reward) => reward.reached && !reward.claimed)?.id ??
    rewards.find((reward) => !reward.claimed)?.id ??
    null
  const max = Math.max(rewards.at(-1)?.xpRequired ?? 0, 1)
  return (
    <section className={styles.panel} aria-label={title}>
      <header className={styles.panelHead}>
        <h2>{title}</h2>
        <span className={styles.panelStat}>{xp}</span>
      </header>
      <span
        className={styles.rewardMeter}
        role="meter"
        aria-label={title}
        aria-valuemin={0}
        aria-valuemax={max}
        aria-valuenow={Math.max(0, Math.min(xp, max))}
      >
        <span style={{ width: `${Math.max(0, Math.min(100, Math.round((xp / max) * 100)))}%` }} />
      </span>
      <ol className={styles.rewards}>
        {rewards.map((reward) => {
          const open = reward.id === openId
          const left = Math.max(0, reward.xpRequired - xp)
          return (
            <li key={reward.id} className={styles.reward} data-open={open ? 'true' : 'false'}>
              <strong>{reward.xpRequired}</strong>
              <div>
                <span>{describe(reward)}</span>
                {open && !reward.reached ? <p className={styles.meta}>{needLabel(left)}</p> : null}
                {reward.reached ? (
                  <button type="button" disabled={reward.claimed} onClick={() => onClaim(reward.id)}>
                    {reward.claimed ? claimedLabel : claimLabel}
                  </button>
                ) : null}
              </div>
            </li>
          )
        })}
      </ol>
    </section>
  )
}
