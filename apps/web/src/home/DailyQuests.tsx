import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'

import type { DailyQuest } from '../api/types'
import { MISSING_IMAGE } from '../lib/present'
import styles from './Home.module.css'

function Glyph({ children }: { children: ReactNode }) {
  return (
    <span className={styles.questIcon} aria-hidden="true">
      {children}
    </span>
  )
}

function QuestIcon({ questKey }: { questKey: string }) {
  if (questKey === 'answer_five') {
    return (
      <Glyph>
        <svg viewBox="0 0 24 24">
          <path
            fill="currentColor"
            d="M12 3.2a8.8 8.8 0 0 0-8.8 8.8c0 2.3.9 4.4 2.4 6l-.6 3.2 3.3-1.4a8.8 8.8 0 1 0 3.7-16.6Zm-.2 12.2a1.05 1.05 0 1 1 0 2.1 1.05 1.05 0 0 1 0-2.1Zm1.55-6.15c0 1.15-.55 1.85-1.55 2.45-.35.2-.5.4-.5.7v.55h-1.7v-.7c0-1.05.55-1.8 1.6-2.4.4-.25.6-.5.6-.85 0-.55-.4-.95-1.1-.95-.7 0-1.15.4-1.25 1.05l-1.65-.4c.25-1.45 1.4-2.4 3-2.4 1.85 0 3.15 1.1 3.15 2.95Z"
          />
        </svg>
      </Glyph>
    )
  }
  if (questKey === 'review_cards') {
    return (
      <Glyph>
        <svg viewBox="0 0 24 24">
          <rect x="6" y="5" width="12" height="15" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.7" />
          <path d="M9 5.2h8.2A1.4 1.4 0 0 1 18.6 6.6V17" fill="none" stroke="currentColor" strokeWidth="1.7" />
        </svg>
      </Glyph>
    )
  }
  if (questKey === 'credit_node') {
    return (
      <Glyph>
        <svg viewBox="0 0 24 24">
          <path fill="currentColor" d="M5 12.2 9.2 16.4 19 6.6l1.4 1.4L9.2 19.2 3.6 13.6 5 12.2Z" />
        </svg>
      </Glyph>
    )
  }
  if (questKey === 'pass_test') {
    return (
      <Glyph>
        <svg viewBox="0 0 24 24">
          <path fill="currentColor" d="M12 2.6 14.7 8.2l6 .6-4.5 4 1.4 5.9L12 16 6.4 18.7 7.8 12.8 3.3 8.8l6-.6L12 2.6Z" />
        </svg>
      </Glyph>
    )
  }
  return (
    <Glyph>
      <svg viewBox="0 0 24 24">
        <path
          fill="currentColor"
          d="M4.2 8.2 6 4.8h12l1.8 3.4v2.1H4.2V8.2Zm0 3.4h15.6V19a1.4 1.4 0 0 1-1.4 1.4H5.6A1.4 1.4 0 0 1 4.2 19v-7.4Zm6.2 1.6h3.2v2.3h-3.2v-2.3Z"
        />
      </svg>
    </Glyph>
  )
}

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
  const { t } = useTranslation('paths')
  const finished = quests.filter((quest) => quest.claimed || quest.progress >= quest.goal).length
  const coinPool = quests.reduce((sum, quest) => sum + (quest.claimed ? 0 : quest.coins), 0)
  const width = quests.length === 0 ? 0 : Math.round((finished / quests.length) * 100)

  return (
    <section className={`${styles.panel} ${styles.panelCompact}`} aria-label={title}>
      <header className={styles.panelHead}>
        <div>
          <h2>{title}</h2>
          {coinPool > 0 ? <p className={styles.questPool}>{t('questPool', { count: coinPool })}</p> : null}
        </div>
        {quests.length > 0 ? <span className={styles.questBadge}>{progressLabel(finished, quests.length)}</span> : null}
      </header>
      {quests.length > 0 ? (
        <span
          className={styles.questMeter}
          role="meter"
          aria-label={title}
          aria-valuemin={0}
          aria-valuemax={quests.length}
          aria-valuenow={finished}
        >
          <span style={{ width: `${width}%` }} />
        </span>
      ) : (
        <p className={styles.meta}>{emptyLabel}</p>
      )}
      <ul className={styles.questBoard}>
        {quests.map((quest) => {
          const name = nameFor(quest)
          const ready = quest.claimable && !quest.claimed
          return (
            <li
              key={quest.id}
              className={styles.questRow}
              data-ready={ready ? 'true' : 'false'}
              data-done={quest.claimed ? 'true' : 'false'}
              data-chest={quest.chest ? 'true' : 'false'}
            >
              {quest.key === 'daily_painting' ? (
                <button type="button" className={styles.questThumb} onClick={onOpenPainting} aria-label={openPaintingLabel}>
                  {quest.artwork?.imageUrl ? <img src={quest.artwork.imageUrl || MISSING_IMAGE} alt="" /> : <QuestIcon questKey={quest.key} />}
                </button>
              ) : (
                <QuestIcon questKey={quest.key} />
              )}
              <strong>{name}</strong>
              <span className={styles.questRatio} aria-label={progressLabel(quest.progress, quest.goal)}>
                {quest.progress}/{quest.goal}
              </span>
              {ready ? (
                <button type="button" className={styles.questClaim} onClick={() => onClaim(quest.id)}>
                  {claimLabel}
                </button>
              ) : quest.claimed ? (
                <span className={styles.questDone}>{doneLabel}</span>
              ) : quest.chest ? (
                <span className={styles.questPack}>{t('questPack')}</span>
              ) : (
                <span className={styles.questPay}>
                  {quest.coins > 0 ? <span data-kind="coins">+{quest.coins}</span> : null}
                  {quest.shards > 0 ? <span data-kind="shards">+{quest.shards}</span> : null}
                </span>
              )}
            </li>
          )
        })}
      </ul>
      <div className={styles.reviewRow}>
        <div>
          <strong>{reviewsTitle}</strong>
          <span>{reviewsDue > 0 ? reviewsDueLabel : reviewsEmpty}</span>
        </div>
        {reviewsDue > 0 ? (
          <button type="button" className={styles.questClaim} onClick={onOpenReviews}>
            {reviewsStart}
          </button>
        ) : null}
      </div>
    </section>
  )
}
