import { Button } from '@heartgallery/ui'
import { useEffect, useRef } from 'react'

export function ShareCard({
  results,
  label,
  shareLabel,
  downloadLabel,
  title,
  text,
  correctWord,
  wrongWord,
}: {
  results: boolean[]
  label: string
  shareLabel: string
  downloadLabel: string
  title: string
  text: string
  correctWord: string
  wrongWord: string
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null)

  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas || results.length === 0) return
    const size = 48
    const gap = 10
    canvas.width = results.length * (size + gap) + gap
    canvas.height = size + gap * 2
    const context = canvas.getContext('2d')
    if (!context) return
    context.fillStyle = '#f4efe6'
    context.fillRect(0, 0, canvas.width, canvas.height)
    results.forEach((ok, index) => {
      context.fillStyle = ok ? '#1f6b4a' : '#8c3a2f'
      context.fillRect(gap + index * (size + gap), gap, size, size)
    })
  }, [results])

  async function share(allowSystemShare: boolean) {
    const canvas = canvasRef.current
    if (!canvas) return
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
    if (!blob) return
    const file = new File([blob], 'heart-gallery-day.png', { type: 'image/png' })
    const payload = { files: [file], title, text }
    if (allowSystemShare && navigator.canShare?.(payload)) {
      try {
        await navigator.share(payload)
        return
      } catch (error) {
        if (error instanceof DOMException && error.name === 'AbortError') return
      }
    }
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = file.name
    link.click()
    URL.revokeObjectURL(url)
  }

  if (results.length === 0) return null

  return (
    <div className="stack">
      <ol className="squares" aria-label={label}>
        {results.map((ok, index) => (
          <li key={`${index}-${ok ? 'y' : 'n'}`} data-ok={ok ? 'true' : 'false'}>
            <span className="srOnly">{ok ? correctWord : wrongWord}</span>
          </li>
        ))}
      </ol>
      <canvas ref={canvasRef} className="shareCanvas" aria-hidden="true" />
      <div className="actions">
        <Button onClick={() => void share(true)}>{shareLabel}</Button>
        <Button variant="quiet" onClick={() => void share(false)}>
          {downloadLabel}
        </Button>
      </div>
    </div>
  )
}
