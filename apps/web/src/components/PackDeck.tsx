import type { PackCard } from '@heartgallery/ui'
import { Layers, Sparkles } from 'lucide-react'
import { useEffect, useRef, useState, type MouseEvent } from 'react'
import { createPortal } from 'react-dom'
import { useTranslation } from 'react-i18next'

import HoloCard, { type Finish } from './ui/holo-card'
import styles from './PackDeck.module.css'

const FINISH: Record<PackCard['rarity'], Finish> = {
  common: 'silver',
  rare: 'pearl',
  epic: 'pearl',
  legendary: 'gold',
}

const FOIL: Record<PackCard['rarity'], number> = {
  common: 0.45,
  rare: 0.82,
  epic: 1,
  legendary: 1,
}

type PackState = 'sealed' | 'tearing' | 'opened'

export function PackDeck({
  cards,
  onLearnMore,
  onDone,
}: {
  cards: readonly PackCard[]
  onLearnMore: (card: PackCard) => void
  onDone: () => void
}) {
  const { t } = useTranslation('packs')
  const signature = cards.map((card) => card.id).join('|')
  const [seenSignature, setSeenSignature] = useState(signature)
  const [packState, setPackState] = useState<PackState>('sealed')
  const [tilt, setTilt] = useState({ x: 0, y: 0, glare: 50 })
  const [seen, setSeen] = useState<string[]>([])
  const [nonce, setNonce] = useState(0)
  const timer = useRef(0)
  const onDoneRef = useRef(onDone)
  onDoneRef.current = onDone

  if (seenSignature !== signature) {
    setSeenSignature(signature)
    setPackState('sealed')
    setTilt({ x: 0, y: 0, glare: 50 })
    setSeen([])
    setNonce(0)
  }

  useEffect(() => {
    const previous = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onDoneRef.current()
    }
    window.addEventListener('keydown', onKey)
    return () => {
      window.clearTimeout(timer.current)
      document.body.style.overflow = previous
      window.removeEventListener('keydown', onKey)
    }
  }, [])

  const allSeen = cards.length > 0 && seen.length === cards.length
  const lead =
    packState === 'sealed'
      ? t('sealedLead')
      : packState === 'tearing'
        ? t('tearingLead')
        : seen.length > 0
          ? t('inspectLead')
          : t('flipLead')

  function openPack() {
    if (packState !== 'sealed') return
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    if (reduced) {
      setPackState('opened')
      return
    }
    setPackState('tearing')
    timer.current = window.setTimeout(() => setPackState('opened'), 1280)
  }

  function noteFlip(card: PackCard, showingBack: boolean) {
    if (showingBack) return
    setSeen((current) => (current.includes(card.id) ? current : [...current, card.id]))
  }

  function revealAll() {
    setSeen(cards.map((card) => card.id))
    setNonce((value) => value + 1)
  }

  function tiltPack(event: MouseEvent<HTMLButtonElement>) {
    if (packState !== 'sealed') return
    const rect = event.currentTarget.getBoundingClientRect()
    const x = event.clientX - rect.left
    const y = event.clientY - rect.top
    setTilt({
      x: ((y - rect.height / 2) / (rect.height / 2)) * -5,
      y: ((x - rect.width / 2) / (rect.width / 2)) * 5,
      glare: (x / Math.max(rect.width, 1)) * 100,
    })
  }

  if (typeof document === 'undefined') return null

  return createPortal(
    <div className={styles.screen} role="dialog" aria-modal="true" aria-label={t('summary')}>
      <p className={styles.live} aria-live="polite">
        {lead}
      </p>
      <header className={styles.header}>
        <p className={styles.series}>
          <Layers size={14} />
          heart gallery
        </p>
        <h2 className={styles.title}>{packState === 'opened' ? t('summary') : t('sealedTitle')}</h2>
        <p className={styles.lead}>{lead}</p>
      </header>

      <div className={styles.stage}>
        {packState !== 'opened' ? (
          <>
            <button
              type="button"
              className={styles.pack}
              data-state={packState}
              aria-label={t('openSet')}
              onClick={openPack}
              onMouseMove={tiltPack}
              onMouseLeave={() => setTilt({ x: 0, y: 0, glare: 50 })}
              style={
                packState === 'sealed'
                  ? { transform: `perspective(1000px) rotateX(${tilt.x}deg) rotateY(${tilt.y}deg)` }
                  : undefined
              }
            >
              <span className={styles.glow} aria-hidden="true" />
              <span className={styles.shell}>
                <span className={styles.leaf} data-side="left" />
                <span className={styles.leaf} data-side="right" />
                <span className={styles.light} aria-hidden="true" />
                <span className={styles.face}>
                  <span className={styles.mark} aria-hidden="true" />
                  <span className={styles.wordmark}>
                    Heart
                    <br />
                    Gallery
                  </span>
                  <span className={styles.count}>{t('packCount', { count: cards.length })}</span>
                  <span className={styles.cta}>{t('openSet')}</span>
                </span>
              </span>
            </button>
          </>
        ) : (
          <div className={styles.cards} data-count={cards.length}>
            {cards.map((card, index) => {
              const open = seen.includes(card.id)
              return (
                <div
                  key={card.id}
                  className={styles.slot}
                  data-open={open ? 'true' : 'false'}
                  data-rarity={card.rarity}
                  style={{ animationDelay: `${index * 110}ms` }}
                  onClick={() => {
                    if (open) onLearnMore(card)
                  }}
                  onKeyDown={(event) => {
                    if (!open) return
                    if (event.key !== 'Enter' && event.key !== ' ') return
                    event.preventDefault()
                    onLearnMore(card)
                  }}
                  role={open ? 'link' : undefined}
                  tabIndex={open ? 0 : undefined}
                  aria-label={open ? `${card.title}, ${card.rarityLabel}` : undefined}
                >
                  <HoloCard
                    name={card.title}
                    subtitle={card.artist}
                    number={card.year}
                    tone={card.rarity}
                    styleSlug={(card as PackCard & { genreSlug?: string | null }).genreSlug}
                    art={card.imageUrl || undefined}
                    background={card.imageUrl || undefined}
                    finish={FINISH[card.rarity]}
                    foil={FOIL[card.rarity]}
                    pattern={card.rarity === 'legendary' ? 0.34 : 0.22}
                    width="100%"
                    tilt={14}
                    idle={open}
                    flippable={!open}
                    initialFlipped
                    sealOpen
                    revealNonce={nonce}
                    onFlippedChange={(showingBack) => noteFlip(card, showingBack)}
                  />
                  {open ? (
                    <p className={styles.caption} data-rarity={card.rarity}>
                      {card.rarityLabel}
                    </p>
                  ) : null}
                </div>
              )
            })}
          </div>
        )}
      </div>

      <footer className={styles.footer}>
        {packState === 'opened' && !allSeen ? (
          <button type="button" className={styles.solid} onClick={revealAll}>
            <Sparkles size={16} /> {t('openAll')}
          </button>
        ) : null}
        <button type="button" className={styles.ghost} onClick={onDone}>
          {t('done')}
        </button>
      </footer>
    </div>,
    document.body,
  )
}
