import { createContext, useContext, useEffect, type ReactNode } from 'react'
import { createPortal } from 'react-dom'

const SlotContext = createContext<HTMLElement | null>(null)
const FilledContext = createContext<(filled: boolean) => void>(() => {})

export function RightRailProvider({
  slot,
  setFilled,
  children,
}: {
  slot: HTMLElement | null
  setFilled: (filled: boolean) => void
  children: ReactNode
}) {
  return (
    <SlotContext.Provider value={slot}>
      <FilledContext.Provider value={setFilled}>{children}</FilledContext.Provider>
    </SlotContext.Provider>
  )
}

export function RightRail({ children }: { children: ReactNode }) {
  const slot = useContext(SlotContext)
  const setFilled = useContext(FilledContext)
  useEffect(() => {
    setFilled(true)
    return () => setFilled(false)
  }, [setFilled])
  if (!slot) return null
  return createPortal(children, slot)
}
