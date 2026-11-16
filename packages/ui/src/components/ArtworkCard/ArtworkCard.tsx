import type { ArtworkCardProps } from '../../types'
import { RarityFrame } from '../RarityFrame/RarityFrame'
import styles from './ArtworkCard.module.css'

export type { ArtworkCardProps } from '../../types'

export function ArtworkCard(props: ArtworkCardProps) {
  const { imageUrl, alt, title, artist, year, rarity, rarityLabel } = props

  return (
    <article className={styles.card} data-component="artwork-card" data-rarity={rarity}>
      <RarityFrame rarity={rarity} rarityLabel={rarityLabel}>
        <img className={styles.image} src={imageUrl} alt={alt} />
      </RarityFrame>
      {props.badge === 'new' ? <p className={styles.badge}>{props.newLabel}</p> : null}
      {props.badge === 'duplicate' ? (
        <p className={styles.badgeDuplicate}>{props.duplicateText}</p>
      ) : null}
      <h3 className={styles.title}>{title}</h3>
      <p className={styles.byline}>
        <span>{artist}</span>
        <span aria-hidden="true"> · </span>
        <span>{year}</span>
      </p>
    </article>
  )
}
