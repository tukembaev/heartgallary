import { useEffect, useId, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { usePrefersReducedMotion } from '../../lib/usePrefersReducedMotion'
import { DislikeIcon, HeartIcon, HuntIcon, SkipIcon, UndoIcon } from '../../icons'
import { Button } from '../Button/Button'
import styles from './SwipeDeck.module.css'

export type SwipeDirection = 'like' | 'hunt' | 'dislike' | 'skip'

export type SwipeDeckProps = {
  imageUrl: string
  alt: string
  title: string
  artist: string
  deckLabel: string
  hint: string
  likeLabel: string
  huntLabel: string
  dislikeLabel: string
  skipLabel: string
  undoLabel: string
  undoDisabled?: boolean
  onAction: (action: SwipeDirection) => void
  onUndo: () => void
}

const THRESHOLD = 88

const flyBy: Record<SwipeDirection, { x: number; y: number }> = {
  like: { x: 460, y: 24 },
  dislike: { x: -460, y: 24 },
  hunt: { x: 0, y: -460 },
  skip: { x: 0, y: 480 },
}

function directionOf(x: number, y: number, threshold = THRESHOLD): SwipeDirection | null {
  if (Math.max(Math.abs(x), Math.abs(y)) < threshold) return null
  if (Math.abs(x) >= Math.abs(y)) return x > 0 ? 'like' : 'dislike'
  return y < 0 ? 'hunt' : 'skip'
}

export function SwipeDeck({
  imageUrl,
  alt,
  title,
  artist,
  deckLabel,
  hint,
  likeLabel,
  huntLabel,
  dislikeLabel,
  skipLabel,
  undoLabel,
  undoDisabled = false,
  onAction,
  onUndo,
}: SwipeDeckProps) {
  const reduced = usePrefersReducedMotion()
  const hintId = useId()
  const [offset, setOffset] = useState({ x: 0, y: 0 })
  const [dragging, setDragging] = useState(false)
  const [leaving, setLeaving] = useState<SwipeDirection | null>(null)
  const origin = useRef<{ x: number; y: number } | null>(null)
  const timer = useRef<number | null>(null)
  const lock = useRef(false)
  const onActionRef = useRef(onAction)
  const seenUrl = useRef(imageUrl)
  onActionRef.current = onAction

  useEffect(() => {
    return () => {
      if (timer.current !== null) window.clearTimeout(timer.current)
    }
  }, [])

  useEffect(() => {
    if (seenUrl.current === imageUrl) return
    seenUrl.current = imageUrl
    if (timer.current !== null) {
      window.clearTimeout(timer.current)
      timer.current = null
    }
    lock.current = false
    origin.current = null
    setDragging(false)
    setLeaving(null)
    setOffset({ x: 0, y: 0 })
  }, [imageUrl])

  function finish(action: SwipeDirection) {
    if (lock.current) return
    lock.current = true
    origin.current = null
    setDragging(false)
    setLeaving(action)
    const ms = reduced ? 70 : 240
    if (timer.current !== null) window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => {
      timer.current = null
      lock.current = false
      setLeaving(null)
      setOffset({ x: 0, y: 0 })
      onActionRef.current(action)
    }, ms)
  }

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    if (lock.current || event.button !== 0) return
    origin.current = { x: event.clientX, y: event.clientY }
    setDragging(true)
    event.currentTarget.setPointerCapture(event.pointerId)
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (!origin.current || lock.current) return
    setOffset({
      x: event.clientX - origin.current.x,
      y: event.clientY - origin.current.y,
    })
  }

  function release(x: number, y: number) {
    origin.current = null
    setDragging(false)
    const action = directionOf(x, y)
    if (!action) {
      setOffset({ x: 0, y: 0 })
      return
    }
    setOffset({ x, y })
    finish(action)
  }

  function onPointerUp(event: PointerEvent<HTMLDivElement>) {
    if (!origin.current || lock.current) return
    release(event.clientX - origin.current.x, event.clientY - origin.current.y)
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget) return
    const keyMap: Record<string, SwipeDirection | undefined> = {
      ArrowRight: 'like',
      ArrowLeft: 'dislike',
      ArrowUp: 'hunt',
      ArrowDown: 'skip',
    }
    const action = keyMap[event.key]
    if (!action) return
    event.preventDefault()
    finish(action)
  }

  const point = leaving ? flyBy[leaving] : offset
  const rotate = reduced ? 0 : Math.max(-8, Math.min(8, point.x / 28))
  const stamp = leaving ?? (dragging ? directionOf(offset.x, offset.y, 36) : null)

  const stampLabel: Record<SwipeDirection, string> = {
    like: likeLabel,
    hunt: huntLabel,
    dislike: dislikeLabel,
    skip: skipLabel,
  }

  return (
    <div className={styles.root} data-component="swipe-deck">
      <div
        className={styles.stage}
        tabIndex={0}
        role="group"
        aria-label={deckLabel}
        aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown"
        aria-describedby={hintId}
        onKeyDown={onKeyDown}
      >
        <div
          className={dragging ? `${styles.card} ${styles.dragging}` : styles.card}
          style={{ transform: `translate(${point.x}px, ${point.y}px) rotate(${rotate}deg)` }}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={() => release(0, 0)}
        >
          <img className={styles.image} src={imageUrl} alt={alt} draggable={false} />
          <div className={styles.caption}>
            <p className={styles.title}>{title}</p>
            <p className={styles.artist}>{artist}</p>
          </div>
          {stamp ? <p className={styles.stamp}>{stampLabel[stamp]}</p> : null}
        </div>
      </div>
      <div className={styles.controls}>
        <div className={styles.cross}>
          <Button variant="gold" onClick={() => finish('hunt')}>
            <span className={styles.buttonLabel}>
              <HuntIcon />
              {huntLabel}
            </span>
          </Button>
          <div className={styles.mid}>
            <Button variant="quiet" onClick={() => finish('dislike')}>
              <span className={styles.buttonLabel}>
                <DislikeIcon />
                {dislikeLabel}
              </span>
            </Button>
            <Button onClick={() => finish('like')}>
              <span className={styles.buttonLabel}>
                <HeartIcon />
                {likeLabel}
              </span>
            </Button>
          </div>
          <Button variant="quiet" onClick={() => finish('skip')}>
            <span className={styles.buttonLabel}>
              <SkipIcon />
              {skipLabel}
            </span>
          </Button>
        </div>
        <Button variant="quiet" onClick={onUndo} disabled={undoDisabled}>
          <span className={styles.buttonLabel}>
            <UndoIcon />
            {undoLabel}
          </span>
        </Button>
        <p className={styles.hint} id={hintId}>
          {hint}
        </p>
      </div>
    </div>
  )
}
