import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import control from '../../styles/control.module.css'
import type { PackCard } from '../../types'
import styles from './PackOpener.module.css'

export type { PackCard } from '../../types'

export type PackOpenerProps = {
  cards: readonly PackCard[]
  emptyMessage: string
  nextLabel: string
  doneLabel: string
  skipLabel: string
  backLabel: string
  learnMoreLabel: string
  summaryTitle: string
  onLearnMore: (card: PackCard) => void
  onDone?: () => void
  formatProgress: (current: number, total: number) => string
  /** Replaces the stepped card and the skip / next bar with a custom reveal. */
  children?: ReactNode
}

type Phase = 'card' | 'summary'

const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

function focusableWithin(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (element) => element.getAttribute('aria-hidden') !== 'true',
  )
}

function kickerOf(card: PackCard): string {
  if (card.badge === 'new') return card.newLabel
  if (card.badge === 'duplicate') return card.duplicateText
  return card.rarityLabel
}

function Brand() {
  return (
    <div className={styles.brand} aria-hidden="true">
      <svg className={styles.logo} viewBox="0 0 32 32">
        <circle cx="16" cy="16" r="14.25" fill="none" stroke="currentColor" strokeWidth="1.5" />
        <path
          fill="currentColor"
          d="M16 22.6s-5.15-3.1-5.15-6.45a2.8 2.8 0 0 1 5.15-1.55 2.8 2.8 0 0 1 5.15 1.55c0 3.35-5.15 6.45-5.15 6.45Z"
        />
      </svg>
      <span>heart gallery</span>
    </div>
  )
}

function Ornaments() {
  return (
    <svg className={styles.ornament} viewBox="0 0 390 720" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <g fill="none" stroke="#e7c98a" strokeWidth="1.15" strokeLinecap="round" opacity="0.5">
        <path d="M-6 78c24-26 58-28 80-4 16-22 52-24 70 2 18-16 46-8 54 12" />
        <path d="M22 112c24 6 34 24 18 36-8 16 6 30 26 26" />
        <path d="M286 36c32 12 42 40 20 58 24 8 28 36 6 48" />
        <path d="M12 612c34-22 72-8 90 18 22-26 64-18 82 14" />
        <path d="M236 668c28-24 68-18 86 10 26-14 56 2 60 26" />
        <path d="M318 118c18 14 16 36-2 46" />
      </g>
      <g fill="#e7c98a" opacity="0.55">
        <path d="m58 48 1.3 3.6 3.6 1.3-3.6 1.3L58 58.1l-1.3-3.6-3.6-1.3 3.6-1.3L58 48Z" />
        <path d="m332 92 1 2.8 2.8 1-2.8 1-1 2.8-1-2.8-2.8-1 2.8-1 1-2.8Z" />
        <path d="m304 640 1.2 3.2 3.2 1.2-3.2 1.2-1.2 3.2-1.2-3.2-3.2-1.2 3.2-1.2 1.2-3.2Z" />
        <path d="m78 586 0.9 2.4 2.4 0.9-2.4 0.9-0.9 2.4-0.9-2.4-2.4-0.9 2.4-0.9 0.9-2.4Z" />
      </g>
    </svg>
  )
}

function Collectible({
  card,
  compact = false,
  learnMoreLabel,
  onLearnMore,
}: {
  card: PackCard
  compact?: boolean
  learnMoreLabel?: string
  onLearnMore?: () => void
}) {
  const className = compact ? styles.miniCard : styles.heroCard
  return (
    <article className={className} data-rarity={card.rarity}>
      <div className={styles.art}>
        <img src={card.imageUrl} alt={compact ? '' : card.alt} />
        {compact ? null : <span className={styles.rarity}>{card.rarityLabel}</span>}
      </div>
      <div className={styles.plate}>
        <h3 className={styles.cardTitle}>{card.title}</h3>
        <p className={styles.byline}>
          <span>{card.artist}</span>
          <span aria-hidden="true"> · </span>
          <span>{card.year}</span>
        </p>
        {compact ? (
          <p className={styles.status}>
            <span>{card.rarityLabel}</span>
            {card.badge === 'new' ? <span className={styles.statusNew}>{card.newLabel}</span> : null}
            {card.badge === 'duplicate' ? <span>{card.duplicateText}</span> : null}
          </p>
        ) : null}
        {compact && learnMoreLabel && onLearnMore ? (
          <button
            type="button"
            className={styles.more}
            onClick={onLearnMore}
            aria-label={`${learnMoreLabel} — ${card.title}`}
          >
            {learnMoreLabel}
          </button>
        ) : null}
      </div>
    </article>
  )
}

export function PackOpener({
  cards,
  emptyMessage,
  nextLabel,
  doneLabel,
  skipLabel,
  backLabel,
  learnMoreLabel,
  summaryTitle,
  onLearnMore,
  onDone,
  formatProgress,
  children,
}: PackOpenerProps) {
  const titleId = useId()
  const [phase, setPhase] = useState<Phase>('card')
  const [index, setIndex] = useState(0)
  const [closed, setClosed] = useState(false)
  const dialogRef = useRef<HTMLDivElement>(null)
  const summaryRef = useRef<HTMLHeadingElement>(null)
  const phaseRef = useRef(phase)
  const onDoneRef = useRef(onDone)
  const deckModeRef = useRef(false)
  phaseRef.current = phase
  onDoneRef.current = onDone
  deckModeRef.current = children != null
  const signature = cards.map((card) => card.id).join('|')
  const open = cards.length > 0 && !closed

  useEffect(() => {
    setPhase('card')
    setIndex(0)
    setClosed(false)
  }, [signature])

  useEffect(() => {
    if (!open) return
    const dialog = dialogRef.current
    if (!dialog) return

    const previouslyFocused = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const carousel = deckModeRef.current
      ? dialog.querySelector<HTMLElement>("[aria-roledescription='carousel']")
      : null
    ;(carousel ?? dialog).focus()
    const previousOverflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        if (!deckModeRef.current && phaseRef.current === 'card') {
          setPhase('summary')
          return
        }
        setClosed(true)
        onDoneRef.current?.()
        return
      }
      if (event.key !== 'Tab') return
      const nodes = focusableWithin(dialog)
      if (nodes.length === 0) {
        event.preventDefault()
        dialog.focus()
        return
      }
      const first = nodes[0]
      const last = nodes[nodes.length - 1]
      const active = document.activeElement
      if (event.shiftKey) {
        if (active === first || active === dialog || active === summaryRef.current) {
          event.preventDefault()
          last?.focus()
        }
      } else if (active === last) {
        event.preventDefault()
        first?.focus()
      }
    }

    document.addEventListener('keydown', onKeyDown)
    return () => {
      document.removeEventListener('keydown', onKeyDown)
      document.body.style.overflow = previousOverflow
      previouslyFocused?.focus()
    }
  }, [open])

  useEffect(() => {
    if (open && phase === 'summary') summaryRef.current?.focus()
  }, [open, phase])

  if (cards.length === 0) {
    return (
      <div className={styles.root} data-component="pack-opener" role="status">
        <p className={styles.empty}>{emptyMessage}</p>
      </div>
    )
  }

  if (!open || typeof document === 'undefined') return null

  const current = cards[Math.min(index, cards.length - 1)]
  const last = index >= cards.length - 1

  function next() {
    if (last) {
      setPhase('summary')
      return
    }
    setIndex((value) => value + 1)
  }

  function finish() {
    setClosed(true)
    onDone?.()
  }

  const heading = phase === 'summary' || !current ? summaryTitle : formatProgress(index + 1, cards.length)

  return createPortal(
    <div className={styles.overlay} data-component="pack-opener">
      <div
        className={styles.dialog}
        data-reveal={children != null ? 'true' : undefined}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        ref={dialogRef}
      >
        <Ornaments />
        {children != null ? (
          <div className={styles.reveal}>
            <h2 id={titleId} className={control.srOnly}>
              {summaryTitle}
            </h2>
            <Brand />
            <div className={styles.revealBody}>{children}</div>
          </div>
        ) : (
          <>
        <div className={styles.scroll}>
          <Brand />
          <h2
            id={titleId}
            className={phase === 'summary' ? styles.summaryTitle : styles.progress}
            tabIndex={phase === 'summary' ? -1 : undefined}
            ref={phase === 'summary' ? summaryRef : undefined}
          >
            {heading}
          </h2>
          <p className={control.srOnly} aria-live="polite">
            {phase === 'card' && current
              ? `${formatProgress(index + 1, cards.length)}. ${kickerOf(current)}. ${current.rarityLabel}. ${current.title}. ${current.artist}`
              : ''}
          </p>

          {phase === 'card' && current ? (
            <div className={styles.stage} key={current.id}>
              <p className={styles.kicker}>{kickerOf(current)}</p>
              <Collectible card={current} />
              <div className={styles.meter} aria-hidden="true">
                <span className={styles.dots}>
                  {cards.map((card, dot) => (
                    <span
                      key={card.id}
                      className={dot === index ? styles.dotOn : dot < index ? styles.dotSeen : styles.dot}
                    />
                  ))}
                </span>
                <span className={styles.badge}>{index + 1}</span>
                {current.badge === 'new' ? (
                  <svg className={styles.star} viewBox="0 0 24 24">
                    <path
                      fill="currentColor"
                      d="m12 3.1 2.15 6.35h6.7l-5.4 4.05 2.05 6.4L12 16.2 6.5 19.9l2.05-6.4-5.4-4.05h6.7L12 3.1Z"
                    />
                  </svg>
                ) : null}
              </div>
              <button
                type="button"
                className={styles.more}
                onClick={() => onLearnMore(current)}
                aria-label={`${learnMoreLabel} — ${current.title}`}
              >
                {learnMoreLabel}
              </button>
            </div>
          ) : (
            <ol className={styles.grid}>
              {cards.map((card) => (
                <li key={card.id} className={styles.item}>
                  <Collectible
                    card={card}
                    compact
                    learnMoreLabel={learnMoreLabel}
                    onLearnMore={() => onLearnMore(card)}
                  />
                </li>
              ))}
            </ol>
          )}
        </div>

        <div className={styles.actions}>
          {phase === 'card' ? (
            <>
              <button type="button" className={`${styles.action} ${styles.ghost}`} onClick={() => setPhase('summary')}>
                {skipLabel}
              </button>
              <button type="button" className={`${styles.action} ${styles.solid}`} onClick={next}>
                {nextLabel}
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className={`${styles.action} ${styles.ghost}`}
                onClick={() => {
                  setIndex(0)
                  setPhase('card')
                }}
              >
                {backLabel}
              </button>
              <button type="button" className={`${styles.action} ${styles.continue}`} onClick={finish}>
                {doneLabel}
              </button>
            </>
          )}
        </div>
          </>
        )}
      </div>
    </div>,
    document.body,
  )
}
