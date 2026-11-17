import { useEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { usePrefersReducedMotion } from '../../lib/usePrefersReducedMotion'
import { Button } from '../Button/Button'
import styles from './UnlockReveal.module.css'

export type UnlockCard = {
  id: string
  imageUrl: string
  title: string
  rarityLabel: string
}

export type UnlockRevealProps = {
  open: boolean
  title: string
  cards: readonly UnlockCard[]
  mode: 'one' | 'hall'
  nextLabel: string
  closeLabel: string
  onClose: () => void
}

export function UnlockReveal({ open, title, cards, mode, nextLabel, closeLabel, onClose }: UnlockRevealProps) {
  const [index, setIndex] = useState(0)
  const reduced = usePrefersReducedMotion()
  const shown = mode === 'one' ? cards.slice(0, 12) : cards

  useEffect(() => {
    if (open) setIndex(0)
  }, [open])

  useEffect(() => {
    if (!open) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [open, onClose])

  if (!open || typeof document === 'undefined') return null
  const card = shown[index]

  return createPortal(
    <div className={styles.overlay} data-component="unlock-reveal">
      <div className={styles.panel} role="dialog" aria-modal="true" aria-label={title} data-motion={reduced ? 'reduce' : 'ok'}>
        <h2>{title}</h2>
        {mode === 'hall' ? (
          <div className={styles.grid}>
            {shown.map((item, itemIndex) => (
              <figure key={item.id} className={itemIndex < 5 ? styles.spotlight : undefined}>
                <img src={item.imageUrl} alt="" />
                <figcaption>
                  {item.title}
                  <br />
                  {item.rarityLabel}
                </figcaption>
              </figure>
            ))}
          </div>
        ) : card ? (
          <div className={styles.one}>
            <img src={card.imageUrl} alt="" />
            <p>
              {card.title}
              <br />
              {card.rarityLabel}
            </p>
            <p>
              {index + 1} / {shown.length}
            </p>
          </div>
        ) : null}
        <div className={styles.actions}>
          {mode === 'one' && index < shown.length - 1 ? (
            <Button onClick={() => setIndex((value) => value + 1)}>{nextLabel}</Button>
          ) : (
            <Button onClick={onClose}>{closeLabel}</Button>
          )}
        </div>
      </div>
    </div>,
    document.body,
  )
}
