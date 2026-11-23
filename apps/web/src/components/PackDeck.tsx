import type { PackCard, Rarity } from '@heartgallery/ui'
import { useState } from 'react'

import CardDeckCarousel, { type Slide } from './ui/card-deck-carousel'
import HoloCard, { type Finish } from './ui/holo-card'

const FINISH: Record<Rarity, Finish> = {
  common: 'silver',
  rare: 'pearl',
  epic: 'pearl',
  legendary: 'gold',
}

const FOIL: Record<Rarity, number> = {
  common: 0.45,
  rare: 0.82,
  epic: 1,
  legendary: 1,
}

export function PackDeck({
  cards,
  learnMoreLabel,
  doneLabel,
  previousLabel,
  nextLabel,
  ariaLabel,
  formatProgress,
  onLearnMore,
  onDone,
}: {
  cards: readonly PackCard[]
  learnMoreLabel: string
  doneLabel: string
  previousLabel: string
  nextLabel: string
  ariaLabel: string
  formatProgress: (current: number, total: number) => string
  onLearnMore: (card: PackCard) => void
  onDone: () => void
}) {
  const [index, setIndex] = useState(0)
  const signature = cards.map((card) => card.id).join('|')
  const [seen, setSeen] = useState(signature)
  if (seen !== signature) {
    setSeen(signature)
    setIndex(0)
  }

  const slides: Slide[] = cards.map((card) => ({
    title: card.title,
    caption: card.artist,
    alt: card.alt,
    image: card.imageUrl,
  }))
  const current = cards[Math.min(index, cards.length - 1)]

  return (
    <CardDeckCarousel
      key={signature}
      slides={slides}
      height="100%"
      cardWidth="min(70%, 15.5rem)"
      aspect="5 / 7"
      scatter={7}
      autoplay={0}
      background="transparent"
      ink="#f6efe4"
      tone="gallery"
      details={false}
      ariaLabel={ariaLabel}
      previousLabel={previousLabel}
      nextLabel={nextLabel}
      announce={(currentIndex, total, slide) =>
        `${formatProgress(currentIndex + 1, total)}${slide.title ? `. ${slide.title}` : ''}`
      }
      onChange={setIndex}
      renderSlide={(_slide, slideIndex, state) => {
        if (state.depth > 3) return null
        const card = cards[slideIndex]
        if (!card) return null
        return (
          <HoloCard
            name={card.title}
            subtitle={card.artist}
            number={card.year}
            rarity={card.rarityLabel}
            art={card.imageUrl || undefined}
            background={card.imageUrl || undefined}
            finish={FINISH[card.rarity]}
            foil={FOIL[card.rarity]}
            pattern={card.rarity === 'legendary' ? 0.34 : 0.22}
            width="100%"
            tilt={8}
            idle={state.active}
            flippable={false}
            interactive={false}
            className="h-full"
          />
        )
      }}
      accessory={
        current ? (
          <div className="cd-links">
            <button type="button" onClick={() => onLearnMore(current)} aria-label={`${learnMoreLabel} — ${current.title}`}>
              {learnMoreLabel}
            </button>
            <button type="button" onClick={onDone}>
              {doneLabel}
            </button>
          </div>
        ) : null
      }
    />
  )
}
