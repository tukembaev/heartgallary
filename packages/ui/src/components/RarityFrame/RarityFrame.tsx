import type { ReactNode } from 'react'
import type { Rarity } from '../../types'
import styles from './RarityFrame.module.css'

export type RarityFrameProps = {
  rarity: Rarity
  rarityLabel: string
  children: ReactNode
}

const captionClass: Record<Rarity, string> = {
  common: styles.caption_common,
  rare: styles.caption_rare,
  epic: styles.caption_epic,
  legendary: styles.caption_legendary,
}

export function RarityFrame({ rarity, rarityLabel, children }: RarityFrameProps) {
  return (
    <figure className={styles.figure} data-component="rarity-frame" data-rarity={rarity}>
      <div className={`${styles.frame} ${styles[rarity]}`}>
        <div className={styles.mat}>{children}</div>
        {rarity === 'legendary' ? <span className={styles.seal} aria-hidden="true" /> : null}
      </div>
      <figcaption className={`${styles.caption} ${captionClass[rarity]}`}>{rarityLabel}</figcaption>
    </figure>
  )
}
