import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react'
import { useTranslation } from 'react-i18next'

const SWING = 16
const CYCLE = 24000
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

function measureCallout(target: HTMLElement): {
  left: number
  top: number
  side: 'left' | 'right'
  rise: 'up' | 'down'
} {
  const rect = target.getBoundingClientRect()
  const left = rect.left + rect.width / 2
  const top = rect.top + rect.height / 2
  const copyLeft = document.querySelector('.galleryCopy')?.getBoundingClientRect().left ?? window.innerWidth
  const limit = Math.min(window.innerWidth - 20, copyLeft - 20)
  const elbow = 42
  const roomRight = limit - left - elbow
  const roomLeft = left - elbow - 16
  const side: 'left' | 'right' = roomRight >= 150 || roomRight >= roomLeft ? 'right' : 'left'
  const rise: 'up' | 'down' = top < 168 ? 'down' : 'up'
  return { left, top, side, rise }
}

export function ArtworkViewer({
  src,
  alt,
  beacons,
  tools = true,
  onCreate,
  onRemove,
}: {
  src: string
  alt: string
  beacons: StageBeacon[]
  tools?: boolean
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
  const stillRef = useRef(false)
  const loupePowerRef = useRef(2)
  const lensPointRef = useRef<{ x: number; y: number } | null>(null)
  const [placing, setPlacing] = useState(false)
  const [settled, setSettled] = useState(false)
  const [marksOn, setMarksOn] = useState(true)
  const [loupeOn, setLoupeOn] = useState(false)
  const [loupePower, setLoupePower] = useState(2)
  const [gridOn, setGridOn] = useState(false)
  const [still, setStill] = useState(false)
  const [light, setLight] = useState(1)
  const [lensUrl, setLensUrl] = useState(() => sharpSrc(src))
  const [draft, setDraft] = useState<{ x: number; y: number; left: number; top: number; text: string } | null>(null)
  const [card, setCard] = useState<{
    id: string
    left: number
    top: number
    text: string
    side: 'left' | 'right'
    rise: 'up' | 'down'
    phase: 'in' | 'out'
  } | null>(null)
  const anchorRef = useRef<HTMLElement | null>(null)
  const dropCardRef = useRef(0)

  function syncHold() {
    facingRef.current =
      stillRef.current ||
      overRef.current ||
      touchHoldRef.current ||
      draftOpenRef.current ||
      cardHoldRef.current ||
      placingRef.current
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
      const follow = hold ? 160 : 420
      let angle = angleRef.current + (target - angleRef.current) * (1 - Math.exp(-dt / follow))
      if (hold && Math.abs(angle) < 0.35) angle = 0
      angleRef.current = angle
      const settledNow = hold && angle === 0
      if (settledNow !== settledRef.current) {
        settledRef.current = settledNow
        setSettled(settledNow)
      }
      const node = printRef.current
      if (node) node.style.transform = `rotateY(${angle}deg)`
      frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [])

  useEffect(() => {
    return () => {
      window.clearTimeout(hideCardRef.current)
      window.clearTimeout(dropCardRef.current)
    }
  }, [])

  useEffect(() => {
    if (card?.phase !== 'out') return
    dropCardRef.current = window.setTimeout(() => {
      setCard((current) => (current?.phase === 'out' ? null : current))
    }, 560)
    return () => window.clearTimeout(dropCardRef.current)
  }, [card?.phase, card?.id])

  useEffect(() => {
    if (!settled) return
    const anchor = anchorRef.current
    if (!anchor) return
    const place = measureCallout(anchor)
    setCard((current) => {
      if (!current || current.phase !== 'in') return current
      if (
        current.left === place.left &&
        current.top === place.top &&
        current.side === place.side &&
        current.rise === place.rise
      ) {
        return current
      }
      return { ...current, ...place }
    })
  }, [settled])

  function showCard(beacon: StageBeacon, target: HTMLElement) {
    window.clearTimeout(hideCardRef.current)
    window.clearTimeout(dropCardRef.current)
    anchorRef.current = target
    setCard({ id: beacon.id, text: beacon.text, phase: 'in', ...measureCallout(target) })
  }

  function scheduleHideCard(id: string) {
    window.clearTimeout(hideCardRef.current)
    hideCardRef.current = window.setTimeout(() => {
      if (cardHoldRef.current) return
      setCard((current) => (current?.id === id ? { ...current, phase: 'out' } : current))
    }, 90)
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
            <img
              ref={imageRef}
              src={src}
              alt={alt}
              draggable={false}
              style={light === 1 ? undefined : { filter: `brightness(${light})` }}
            />
            {gridOn ? <div className="galleryGrid" aria-hidden="true" /> : null}
            <div className="galleryBack" aria-hidden="true" />
            {showMarks
              ? beacons.map((beacon) => (
                  <button
                    key={beacon.id}
                    type="button"
                    className="galleryBeacon"
                    style={{ left: `${beacon.x * 100}%`, top: `${beacon.y * 100}%` }}
                    aria-label={beacon.text}
                    data-open={card?.id === beacon.id && card.phase === 'in' ? 'true' : 'false'}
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
      {tools ? (
      <div
        className="galleryDock"
        onPointerLeave={(event) => {
          if (event.pointerType === 'touch') return
          const active = document.activeElement
          if (active instanceof HTMLElement && event.currentTarget.contains(active)) active.blur()
        }}
      >
      <button type="button" className="galleryToolsToggle">
        {t('toolsTitle')}
      </button>
      <div className="galleryTools" role="group" aria-label={t('toolsTitle')}>
        <p className="galleryToolsTitle">{t('toolsTitle')}</p>
        <button type="button" aria-pressed={marksOn} onClick={() => setMarksOn((value) => !value)}>
          {t('marksToggle')}
        </button>
        <button
          type="button"
          aria-pressed={placing}
          onClick={() => {
            setPlacing((value) => !value)
            setDraft(null)
          }}
        >
          {placing ? t('beaconDone') : t('beaconPlace')}
        </button>
        {placing ? <p className="galleryToolHint">{t('beaconHint')}</p> : null}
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
          <label className="galleryToolField">
            <span>
              {t('loupeToggle')}
              <b>{t('loupeLevel', { power: loupePower.toLocaleString('ru-RU') })}</b>
            </span>
            <input
              type="range"
              min={MIN_LOUPE}
              max={MAX_LOUPE}
              step={0.25}
              value={loupePower}
              aria-label={t('loupeToggle')}
              onChange={(event) => setPower(Number(event.target.value))}
            />
          </label>
        ) : null}
        <button type="button" aria-pressed={gridOn} onClick={() => setGridOn((value) => !value)}>
          {t('gridToggle')}
        </button>
        <button
          type="button"
          aria-pressed={still}
          onClick={() => {
            setStill((value) => {
              const next = !value
              stillRef.current = next
              syncHold()
              return next
            })
          }}
        >
          {t('stillToggle')}
        </button>
        <label className="galleryToolField">
          <span>
            {t('lightLabel')}
            <b>{Math.round(light * 100)}%</b>
          </span>
          <input
            type="range"
            min={0.7}
            max={1.6}
            step={0.05}
            value={light}
            aria-label={t('lightLabel')}
            onChange={(event) => setLight(Number(event.target.value))}
          />
        </label>
      </div>
      </div>
      ) : null}
      {card && showMarks && (settled || card.phase === 'out') ? (
        <div
          className="galleryCallout"
          role="tooltip"
          data-side={card.side}
          data-rise={card.rise}
          data-phase={card.phase}
          style={{ left: card.left, top: card.top }}
          data-live={placing ? 'true' : 'false'}
          onPointerEnter={() => {
            cardHoldRef.current = true
            syncHold()
            window.clearTimeout(hideCardRef.current)
            window.clearTimeout(dropCardRef.current)
            setCard((current) => (current ? { ...current, phase: 'in' } : current))
          }}
          onPointerLeave={() => {
            cardHoldRef.current = false
            syncHold()
            setCard((current) => (current ? { ...current, phase: 'out' } : current))
          }}
        >
          <svg className="galleryCalloutElbow" viewBox="0 0 34 46" aria-hidden="true">
            <path d="M0 46 L34 0" />
          </svg>
          <div className="galleryCalloutRail">
            <p>{card.text}</p>
            <span className="galleryCalloutLine">
              <span className="galleryCalloutShaft" />
              <svg className="galleryCalloutHead" viewBox="0 0 10 10" aria-hidden="true">
                <path d="M1 1.4 L8.2 5 L1 8.6" />
              </svg>
            </span>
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
