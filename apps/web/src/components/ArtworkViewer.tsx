import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react'
import { useTranslation } from 'react-i18next'

const SWING = 40
const CYCLE = 14000
const MIN_LOUPE = 1.5
const MAX_LOUPE = 4

export type StageBeacon = {
  id: string
  x: number
  y: number
  text: string
}

function prefersStill(): boolean {
  return (
    document.documentElement.dataset.reduceMotion === 'true' ||
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  )
}

function fraction(clientX: number, clientY: number, image: HTMLImageElement): { x: number; y: number } | null {
  const rect = image.getBoundingClientRect()
  if (rect.width < 1 || rect.height < 1) return null
  const x = (clientX - rect.left) / rect.width
  const y = (clientY - rect.top) / rect.height
  if (x < 0 || y < 0 || x > 1 || y > 1) return null
  return { x, y }
}

function clampLoupe(value: number): number {
  return Math.min(MAX_LOUPE, Math.max(MIN_LOUPE, Math.round(value * 100) / 100))
}

function sharpSrc(src: string): string {
  return src.includes('/medium.jpg') ? src.replace('/medium.jpg', '/large.jpg') : src
}

export function ArtworkViewer({
  src,
  alt,
  beacons,
  onCreate,
  onRemove,
}: {
  src: string
  alt: string
  beacons: StageBeacon[]
  onCreate: (beacon: { x: number; y: number; text: string }) => void
  onRemove: (id: string) => void
}) {
  const { t } = useTranslation('encyclopedia')
  const printRef = useRef<HTMLDivElement>(null)
  const imageRef = useRef<HTMLImageElement>(null)
  const lensRef = useRef<HTMLDivElement>(null)
  const lensImgRef = useRef<HTMLImageElement>(null)
  const angleRef = useRef(0)
  const facingRef = useRef(false)
  const overRef = useRef(false)
  const touchHoldRef = useRef(false)
  const draftOpenRef = useRef(false)
  const cardHoldRef = useRef(false)
  const placingRef = useRef(false)
  const settledRef = useRef(false)
  const pointerRef = useRef('')
  const hideCardRef = useRef(0)
  const loupeOnRef = useRef(false)
  const loupePowerRef = useRef(2)
  const lensPointRef = useRef<{ x: number; y: number } | null>(null)
  const [placing, setPlacing] = useState(false)
  const [settled, setSettled] = useState(false)
  const [marksOn, setMarksOn] = useState(true)
  const [loupeOn, setLoupeOn] = useState(false)
  const [loupePower, setLoupePower] = useState(2)
  const [lensUrl, setLensUrl] = useState(() => sharpSrc(src))
  const [draft, setDraft] = useState<{ x: number; y: number; left: number; top: number; text: string } | null>(null)
  const [card, setCard] = useState<{ id: string; left: number; top: number; text: string; place: 'above' | 'side' } | null>(
    null,
  )

  function syncHold() {
    facingRef.current =
      overRef.current || touchHoldRef.current || draftOpenRef.current || cardHoldRef.current || placingRef.current
  }

  function placeLens(clientX: number, clientY: number) {
    const lens = lensRef.current
    const glass = lensImgRef.current
    const image = imageRef.current
    if (!lens || !glass || !image) return
    if (!loupeOnRef.current) {
      lens.dataset.show = 'false'
      return
    }
    const rect = image.getBoundingClientRect()
    const x = clientX - rect.left
    const y = clientY - rect.top
    const inside = x >= 0 && y >= 0 && x <= rect.width && y <= rect.height
    lens.dataset.show = inside ? 'true' : 'false'
    if (!inside) return
    lensPointRef.current = { x: clientX, y: clientY }
    const power = loupePowerRef.current
    const size = Math.round(Math.min(360, Math.max(220, Math.min(rect.width, rect.height) * 0.62)))
    lens.style.width = `${size}px`
    lens.style.height = `${size}px`
    lens.style.left = `${clientX - size / 2}px`
    lens.style.top = `${clientY - size / 2}px`
    glass.style.width = `${rect.width * power}px`
    glass.style.height = `${rect.height * power}px`
    glass.style.left = `${size / 2 - x * power}px`
    glass.style.top = `${size / 2 - y * power}px`
  }

  function setPower(next: number) {
    const power = clampLoupe(next)
    loupePowerRef.current = power
    setLoupePower(power)
    const point = lensPointRef.current
    if (point) placeLens(point.x, point.y)
  }

  useEffect(() => {
    angleRef.current = 0
    setLensUrl(sharpSrc(src))
    lensPointRef.current = null
    const lens = lensRef.current
    if (lens) lens.dataset.show = 'false'
  }, [src])

  useEffect(() => {
    draftOpenRef.current = draft !== null
    syncHold()
  }, [draft])

  useEffect(() => {
    placingRef.current = placing
    syncHold()
  }, [placing])

  useEffect(() => {
    loupeOnRef.current = loupeOn
    if (!loupeOn) {
      const lens = lensRef.current
      if (lens) lens.dataset.show = 'false'
    }
  }, [loupeOn])

  useEffect(() => {
    const print = printRef.current
    if (!print) return
    const onWheel = (event: WheelEvent) => {
      if (!loupeOnRef.current) return
      event.preventDefault()
      const direction = event.deltaY > 0 ? -0.25 : 0.25
      const power = clampLoupe(loupePowerRef.current + direction)
      loupePowerRef.current = power
      setLoupePower(power)
      const point = lensPointRef.current
      if (point) {
        const lens = lensRef.current
        const glass = lensImgRef.current
        const image = imageRef.current
        if (!lens || !glass || !image || lens.dataset.show !== 'true') return
        const rect = image.getBoundingClientRect()
        const x = point.x - rect.left
        const y = point.y - rect.top
        const size = lens.offsetWidth
        glass.style.width = `${rect.width * power}px`
        glass.style.height = `${rect.height * power}px`
        glass.style.left = `${size / 2 - x * power}px`
        glass.style.top = `${size / 2 - y * power}px`
      }
    }
    print.addEventListener('wheel', onWheel, { passive: false })
    return () => print.removeEventListener('wheel', onWheel)
  }, [])

  useEffect(() => {
    let frame = 0
    let last = performance.now()
    let phase = 0
    const tick = (now: number) => {
      const dt = Math.min(34, now - last)
      last = now
      phase += (dt / CYCLE) * Math.PI * 2
      const hold = facingRef.current || prefersStill()
      const target = hold ? 0 : Math.sin(phase) * SWING
      const follow = hold ? 160 : 320
      let angle = angleRef.current + (target - angleRef.current) * (1 - Math.exp(-dt / follow))
      if (hold && Math.abs(angle) < 0.35) angle = 0
      angleRef.current = angle
      const settledNow = hold && angle === 0
      if (settledNow !== settledRef.current) {
        settledRef.current = settledNow
        setSettled(settledNow)
      }
      const node = printRef.current
      if (node) node.style.transform = `rotateX(${angle}deg)`
      frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [])

  useEffect(() => {
    return () => window.clearTimeout(hideCardRef.current)
  }, [])

  function showCard(beacon: StageBeacon, target: HTMLElement) {
    window.clearTimeout(hideCardRef.current)
    const rect = target.getBoundingClientRect()
    const width = 256
    const copyLeft = document.querySelector('.galleryCopy')?.getBoundingClientRect().left ?? window.innerWidth
    const limit = Math.min(window.innerWidth - 12, copyLeft - 12)
    let left = rect.left
    let top = rect.top - 10
    let place: 'above' | 'side' = 'above'
    if (left + width > limit) left = limit - width
    if (left < 12) left = 12
    if (top < 56) {
      place = 'side'
      left = Math.max(12, Math.min(rect.left - width - 12, limit - width))
      top = rect.top + rect.height / 2
    }
    setCard({ id: beacon.id, text: beacon.text, left, top, place })
  }

  function scheduleHideCard(id: string) {
    window.clearTimeout(hideCardRef.current)
    hideCardRef.current = window.setTimeout(() => {
      if (cardHoldRef.current) return
      setCard((current) => (current?.id === id ? null : current))
    }, 140)
  }

  function onPrintClick(event: ReactMouseEvent<HTMLDivElement>) {
    const target = event.target
    if (target instanceof Element && target.closest('.galleryBeacon')) return
    if (pointerRef.current === 'touch' && !placing) {
      touchHoldRef.current = !touchHoldRef.current
      syncHold()
      return
    }
    if (!placing || !settledRef.current) return
    const image = imageRef.current
    if (!image) return
    const point = fraction(event.clientX, event.clientY, image)
    if (!point) return
    setDraft({ ...point, text: '', left: event.clientX + 16, top: event.clientY })
  }

  function saveDraft(event: FormEvent) {
    event.preventDefault()
    if (!draft) return
    const text = draft.text.trim()
    if (!text) return
    onCreate({ x: draft.x, y: draft.y, text })
    setDraft(null)
  }

  const showMarks = marksOn || placing

  return (
    <div className="galleryStage">
      <div className="galleryPedestal" data-placing={placing ? 'true' : 'false'}>
        <div className="galleryTurn">
          <div
            ref={printRef}
            className="galleryPrint"
            data-loupe={loupeOn ? 'true' : 'false'}
            onPointerEnter={(event) => {
              if (event.pointerType === 'touch') return
              overRef.current = true
              syncHold()
            }}
            onPointerLeave={(event) => {
              if (event.pointerType === 'touch') return
              overRef.current = false
              syncHold()
              const lens = lensRef.current
              if (lens) lens.dataset.show = 'false'
            }}
            onPointerDown={(event) => {
              pointerRef.current = event.pointerType
            }}
            onPointerMove={(event: ReactPointerEvent<HTMLDivElement>) => placeLens(event.clientX, event.clientY)}
            onClick={onPrintClick}
          >
            <img ref={imageRef} src={src} alt={alt} draggable={false} />
            <div className="galleryBack" aria-hidden="true" />
            {showMarks
              ? beacons.map((beacon) => (
                  <button
                    key={beacon.id}
                    type="button"
                    className="galleryBeacon"
                    style={{ left: `${beacon.x * 100}%`, top: `${beacon.y * 100}%` }}
                    aria-label={beacon.text}
                    onPointerDown={(event) => event.stopPropagation()}
                    onClick={(event) => event.stopPropagation()}
                    onPointerEnter={(event) => showCard(beacon, event.currentTarget)}
                    onPointerLeave={() => scheduleHideCard(beacon.id)}
                  />
                ))
              : null}
          </div>
        </div>
        <div className="galleryFloor" aria-hidden="true" />
      </div>
      <div
        ref={lensRef}
        className="galleryLens"
        data-show="false"
        aria-hidden="true"
      >
        <img
          ref={lensImgRef}
          src={lensUrl}
          alt=""
          draggable={false}
          onError={() => {
            if (lensUrl !== src) setLensUrl(src)
          }}
        />
      </div>
      <div className="galleryTools" role="group" aria-label={t('viewerLabel')}>
        <button type="button" aria-pressed={marksOn} onClick={() => setMarksOn((value) => !value)}>
          {t('marksToggle')}
        </button>
        <button
          type="button"
          aria-pressed={loupeOn}
          onClick={() => {
            setLoupeOn((value) => {
              const next = !value
              loupeOnRef.current = next
              if (!next) {
                const lens = lensRef.current
                if (lens) lens.dataset.show = 'false'
              }
              return next
            })
          }}
        >
          {t('loupeToggle')}
        </button>
        {loupeOn ? (
          <span className="galleryLoupeScale">
            <button
              type="button"
              onClick={() => setPower(loupePower - 0.5)}
              disabled={loupePower <= MIN_LOUPE}
              aria-label={t('loupeOut')}
            >
              −
            </button>
            <span role="status">{t('loupeLevel', { power: loupePower.toLocaleString('ru-RU') })}</span>
            <button
              type="button"
              onClick={() => setPower(loupePower + 0.5)}
              disabled={loupePower >= MAX_LOUPE}
              aria-label={t('loupeIn')}
            >
              +
            </button>
          </span>
        ) : null}
      </div>
      <button
        type="button"
        className="galleryPlace"
        data-on={placing ? 'true' : 'false'}
        aria-pressed={placing}
        onClick={() => {
          setPlacing((value) => !value)
          setDraft(null)
        }}
      >
        {placing ? t('beaconDone') : t('beaconPlace')}
      </button>
      {placing ? <p className="galleryPlaceHint">{t('beaconHint')}</p> : null}
      {card && settled && showMarks ? (
        <div
          className="galleryCard"
          role="tooltip"
          data-place={card.place}
          style={{ left: card.left, top: card.top }}
          data-live={placing ? 'true' : 'false'}
          onPointerEnter={() => {
            cardHoldRef.current = true
            syncHold()
            window.clearTimeout(hideCardRef.current)
          }}
          onPointerLeave={() => {
            cardHoldRef.current = false
            syncHold()
            setCard(null)
          }}
        >
          <p>{card.text}</p>
          {placing ? (
            <button
              type="button"
              onClick={() => {
                onRemove(card.id)
                setCard(null)
              }}
            >
              {t('beaconRemove')}
            </button>
          ) : null}
        </div>
      ) : null}
      {draft ? (
        <form className="galleryDraft" style={{ left: draft.left, top: draft.top }} onSubmit={saveDraft}>
          <input
            autoFocus
            value={draft.text}
            maxLength={240}
            placeholder={t('beaconPlaceholder')}
            aria-label={t('beaconPlaceholder')}
            onChange={(event) => setDraft({ ...draft, text: event.target.value })}
            onKeyDown={(event) => {
              if (event.key !== 'Escape') return
              event.preventDefault()
              event.stopPropagation()
              setDraft(null)
            }}
          />
        </form>
      ) : null}
    </div>
  )
}
