import { MISSING_IMAGE } from '../lib/present'
import type { DailyQuest } from '../api/types'
import styles from './Home.module.css'

export function DailyQuests({
  quests,
  reviewsDue,
  title,
  emptyLabel,
  claimLabel,
  doneLabel,
  progressLabel,
  nameFor,
  reviewsTitle,
  reviewsDueLabel,
  reviewsStart,
  reviewsEmpty,
  openPaintingLabel,
  onOpenPainting,
  onOpenReviews,
  onClaim,
}: {
  quests: DailyQuest[]
  reviewsDue: number
  title: string
  emptyLabel: string
  claimLabel: string
  doneLabel: string
  progressLabel: (progress: number, goal: number) => string
  nameFor: (quest: DailyQuest) => string
  reviewsTitle: string
  reviewsDueLabel: string
  reviewsStart: string
  reviewsEmpty: string
  openPaintingLabel: string
  onOpenPainting: () => void
  onOpenReviews: () => void
  onClaim: (id: string) => void
}) {
  return (
    <section className={styles.panel} aria-label={title}>
      <header className={styles.panelHead}>
        <h2>{title}</h2>
      </header>
      {quests.length === 0 ? <p className={styles.meta}>{emptyLabel}</p> : null}
      <div className={styles.questList}>
        <ul className={styles.quests}>
          {quests.map((quest) => (
            <li key={quest.id} className={styles.quest}>
              {quest.key === 'daily_painting' ? (
                <button type="button" className={styles.thumb} onClick={onOpenPainting} aria-label={openPaintingLabel}>
                  {quest.artwork?.imageUrl ? <img src={quest.artwork.imageUrl || MISSING_IMAGE} alt="" /> : null}
                </button>
              ) : (
                <span className={styles.questMark} aria-hidden="true" />
              )}
              <div>
                <strong>{nameFor(quest)}</strong>
                <span className={styles.meta}>{progressLabel(quest.progress, quest.goal)}</span>
              </div>
              <button type="button" disabled={!quest.claimable} onClick={() => onClaim(quest.id)}>
                {quest.claimed ? doneLabel : claimLabel}
              </button>
            </li>
          ))}
        </ul>
        <div className={styles.quest}>
          <span className={styles.questMark} aria-hidden="true" />
          <div>
            <strong>{reviewsTitle}</strong>
            <span className={styles.meta}>{reviewsDue > 0 ? reviewsDueLabel : reviewsEmpty}</span>
          </div>
          <button type="button" disabled={reviewsDue <= 0} onClick={onOpenReviews}>
            {reviewsStart}
          </button>
        </div>
      </div>
    </section>
  )
}
