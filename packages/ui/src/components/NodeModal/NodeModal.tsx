import type { ReactNode } from 'react'
import { Button } from '../Button/Button'
import { Modal } from '../Modal/Modal'
import styles from './NodeModal.module.css'

export type NodeModalProps = {
  open: boolean
  title: string
  closeLabel: string
  onClose: () => void
  kicker: string
  summary: string
  insideTitle: string
  inside: ReactNode
  rewardTitle: string
  reward: ReactNode
  requirementTitle: string
  requirement: ReactNode
  actionLabel: string
  actionDisabled?: boolean
  onAction: () => void
}

export function NodeModal({
  open,
  title,
  closeLabel,
  onClose,
  kicker,
  summary,
  insideTitle,
  inside,
  rewardTitle,
  reward,
  requirementTitle,
  requirement,
  actionLabel,
  actionDisabled,
  onAction,
}: NodeModalProps) {
  return (
    <Modal open={open} title={title} closeLabel={closeLabel} onClose={onClose} tone="stage">
      {kicker ? <p className={styles.kicker}>{kicker}</p> : null}
      {summary ? <p className={styles.summary}>{summary}</p> : null}
      <section className={styles.block}>
        <h3>{insideTitle}</h3>
        <div className={styles.copy}>{inside}</div>
      </section>
      <section className={styles.block}>
        <h3>{rewardTitle}</h3>
        <div className={styles.copy}>{reward}</div>
      </section>
      <section className={styles.block}>
        <h3>{requirementTitle}</h3>
        <div className={styles.copy}>{requirement}</div>
      </section>
      <div className={styles.actions}>
        <Button disabled={actionDisabled} onClick={onAction}>
          {actionLabel}
        </Button>
      </div>
    </Modal>
  )
}
