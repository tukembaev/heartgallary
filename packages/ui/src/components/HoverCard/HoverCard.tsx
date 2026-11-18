import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { usePrefersReducedMotion } from '../../lib/usePrefersReducedMotion'
import styles from './HoverCard.module.css'

export type HoverCardProps = {
  title: string
  kicker?: string
  children: ReactNode
  content: ReactNode
  placement?: 'vertical' | 'side'
  size?: 'regular' | 'wide'
}

type Spot = {
  top: number
  left: number
  place: 'above' | 'below' | 'left' | 'right'
  arrow: number
  tone: CSSProperties
}

const TONE = ['--path-hi', '--path-mid', '--path-ink', '--hg-paper', '--hg-ink', '--hg-ink-soft', '--hg-serif', '--hg-font', '--hg-gold']

function coarsePointer(): boolean {
  return typeof window !== 'undefined' && window.matchMedia('(pointer: coarse)').matches
}

function clips(value: string): boolean {
  return value === 'hidden' || value === 'clip' || value === 'auto' || value === 'scroll'
}

function clippingBounds(node: HTMLElement): DOMRect {
  let current: HTMLElement | null = node.parentElement
  while (current && current !== document.documentElement) {
    const style = getComputedStyle(current)
    if (clips(style.overflowX) || clips(style.overflowY)) return current.getBoundingClientRect()
    current = current.parentElement
  }
  return new DOMRect(0, 0, window.innerWidth, window.innerHeight)
}

function toneOf(node: HTMLElement): CSSProperties {
  const style = getComputedStyle(node)
  const vars: Record<string, string> = {}
  for (const name of TONE) {
    const value = style.getPropertyValue(name).trim()
    if (value) vars[name] = value
  }
  return vars
}

export function HoverCard({ title, kicker, children, content, placement = 'vertical', size = 'regular' }: HoverCardProps) {
  const [open, setOpen] = useState(false)
  const [spot, setSpot] = useState<Spot | null>(null)
  const reduced = usePrefersReducedMotion()
  const wrapRef = useRef<HTMLSpanElement>(null)
  const cardRef = useRef<HTMLSpanElement>(null)
  const closeTimer = useRef<number | null>(null)
  const titleId = useId()

  function show() {
    if (coarsePointer()) return
    if (closeTimer.current !== null) window.clearTimeout(closeTimer.current)
    setOpen(true)
  }

  function hide() {
    if (closeTimer.current !== null) window.clearTimeout(closeTimer.current)
    closeTimer.current = window.setTimeout(() => setOpen(false), 140)
  }

  useEffect(() => {
    if (!open) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false)
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [open])

  useEffect(() => {
    return () => {
      if (closeTimer.current !== null) window.clearTimeout(closeTimer.current)
    }
  }, [])

  useLayoutEffect(() => {
    if (!open) {
      setSpot(null)
      return
    }
    const wrap = wrapRef.current
    const card = cardRef.current
    if (!wrap || !card) return

    const place = () => {
      const rect = wrap.getBoundingClientRect()
      const bounds = clippingBounds(wrap)
      const width = card.offsetWidth
      const height = card.offsetHeight
      const gap = 12
      const tone = toneOf(wrap)
      if (placement === 'side') {
        const spaceRight = bounds.right - rect.right
        const spaceLeft = rect.left - bounds.left
        const room = (side: 'left' | 'right') => (side === 'right' ? spaceRight : spaceLeft)
        const origin = (side: 'left' | 'right') => (side === 'right' ? rect.right + gap : rect.left - width - gap)
        let side: 'left' | 'right' = spaceRight >= spaceLeft ? 'right' : 'left'
        if (room(side) < width + gap && room(side === 'right' ? 'left' : 'right') > room(side)) {
          side = side === 'right' ? 'left' : 'right'
        }
        const minLeft = Math.max(8, bounds.left + 8)
        const maxLeft = Math.max(minLeft, Math.min(window.innerWidth, bounds.right) - width - 8)
        let left = origin(side)
        if (left < minLeft || left > maxLeft) {
          const other = side === 'right' ? 'left' : 'right'
          const otherLeft = origin(other)
          if (otherLeft >= minLeft && otherLeft <= maxLeft) {
            side = other
            left = otherLeft
          }
        }
        left = Math.min(Math.max(minLeft, left), maxLeft)
        let top = rect.top + rect.height / 2 - height / 2
        top = Math.min(Math.max(8, top), Math.max(8, window.innerHeight - height - 8))
        const arrow = Math.min(Math.max(18, rect.top + rect.height / 2 - top), Math.max(18, height - 18))
        setSpot({ top, left, place: side, arrow, tone })
        return
      }
      const spaceAbove = rect.top - bounds.top
      const spaceBelow = bounds.bottom - rect.bottom
      let side: 'above' | 'below' = spaceAbove < height + gap && spaceBelow > spaceAbove ? 'below' : 'above'
      let top = side === 'below' ? rect.bottom + gap : rect.top - height - gap
      if (top < 8) {
        top = rect.bottom + gap
        side = 'below'
      }
      if (top + height > window.innerHeight - 8) {
        top = Math.max(8, rect.top - height - gap)
        side = 'above'
      }
      let left = rect.left + rect.width / 2 - width / 2
      left = Math.min(Math.max(8, left), Math.max(8, window.innerWidth - width - 8))
      setSpot({
        top,
        left,
        place: side,
        arrow: rect.left + rect.width / 2 - left,
        tone,
      })
    }

    place()
    const observer = new ResizeObserver(place)
    observer.observe(card)
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', place)
      window.removeEventListener('scroll', place, true)
    }
  }, [open, title, content, placement, size])

  const card =
    open && typeof document !== 'undefined'
      ? createPortal(
          <span
            ref={cardRef}
            className={styles.card}
            role="tooltip"
            id={titleId}
            data-place={spot?.place ?? (placement === 'side' ? 'right' : 'above')}
            data-size={size}
            data-ready={spot ? 'true' : 'false'}
            data-motion={reduced ? 'reduce' : 'ok'}
            aria-label={title}
            style={{
              top: spot?.top ?? 0,
              left: spot?.left ?? 0,
              ['--tip-arrow' as string]: `${spot?.arrow ?? 24}px`,
              ...spot?.tone,
            }}
            onMouseEnter={show}
            onMouseLeave={hide}
          >
            {kicker ? <p className={styles.kicker}>{kicker}</p> : null}
            <p className={styles.title}>{title}</p>
            <div className={styles.line}>{content}</div>
          </span>,
          document.body,
        )
      : null

  return (
    <span
      ref={wrapRef}
      className={styles.wrap}
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOpen(false)
      }}
    >
      {children}
      {card}
    </span>
  )
}
