import control from '../../styles/control.module.css'
import styles from './MuseumSlots.module.css'

export type MuseumSlotArtwork = {
  id: string
  imageUrl: string
  alt: string
  title: string
}

export type MuseumSlotsProps = {
  slots: readonly [
    MuseumSlotArtwork | null,
    MuseumSlotArtwork | null,
    MuseumSlotArtwork | null,
    MuseumSlotArtwork | null,
    MuseumSlotArtwork | null,
  ]
  label: string
  emptyLabel: string
  onSelect: (index: number) => void
}

export function MuseumSlots({ slots, label, emptyLabel, onSelect }: MuseumSlotsProps) {
  return (
    <ol className={styles.wall} aria-label={label} data-component="museum-slots">
      {slots.map((slot, index) => (
        <li key={slot?.id ?? `empty-${index}`} className={styles.item}>
          <button
            type="button"
            className={
              slot
                ? `${control.button} ${styles.slot} ${styles.filled}`
                : `${control.button} ${styles.slot}`
            }
            onClick={() => onSelect(index)}
            aria-label={slot ? undefined : `${emptyLabel} ${index + 1}`}
          >
            {slot ? (
              <>
                <img className={styles.image} src={slot.imageUrl} alt={slot.alt} />
                <span className={styles.title}>{slot.title}</span>
              </>
            ) : (
              <span className={styles.empty}>
                <span className={styles.index} aria-hidden="true">
                  {index + 1}
                </span>
                {emptyLabel}
              </span>
            )}
          </button>
        </li>
      ))}
    </ol>
  )
}
