import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'

import { api } from './api/client'
import { ApiError, isNotImplemented } from './api/errors'
import type { Profile } from './api/types'

export type SessionStatus = 'loading' | 'anonymous' | 'ready' | 'unavailable' | 'error'
export type LinkState = 'idle' | 'ok' | 'error'

type SessionValue = {
  status: SessionStatus
  profile: Profile | null
  linkState: LinkState
  refresh: () => Promise<Profile | null>
  setProfile: (profile: Profile | null) => void
}

const SessionContext = createContext<SessionValue | null>(null)

function applyMotion(reduce: boolean) {
  if (reduce) document.documentElement.dataset.reduceMotion = 'true'
  else delete document.documentElement.dataset.reduceMotion
}

export function SessionProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<SessionStatus>('loading')
  const [profile, setProfileState] = useState<Profile | null>(null)
  const [linkState, setLinkState] = useState<LinkState>('idle')

  const setProfile = useCallback((next: Profile | null) => {
    setProfileState(next)
    setStatus(next ? 'ready' : 'anonymous')
    applyMotion(next?.reduceMotion ?? false)
  }, [])

  const refresh = useCallback(async () => {
    try {
      const next = await api.getMe()
      setProfile(next)
      return next
    } catch (error) {
      if (isNotImplemented(error)) setStatus('unavailable')
      else if (error instanceof ApiError && (error.status === 401 || error.status === 403)) {
        setProfileState(null)
        setStatus('anonymous')
      }
      return null
    }
  }, [setProfile])

  useEffect(() => {
    let live = true
    const token = new URLSearchParams(window.location.search).get('token')
    void (async () => {
      if (token) {
        try {
          const next = await api.verifyMagicLink(token)
          if (!live) return
          setProfile(next)
          setLinkState('ok')
          const url = new URL(window.location.href)
          url.searchParams.delete('token')
          window.history.replaceState({}, '', `${url.pathname}${url.search}${url.hash}`)
          return
        } catch {
          if (!live) return
          setLinkState('error')
        }
      }
      try {
        const next = await api.getMe()
        if (!live) return
        setProfile(next)
      } catch (error) {
        if (!live) return
        if (isNotImplemented(error)) setStatus('unavailable')
        else if (error instanceof ApiError && (error.status === 401 || error.status === 403)) setStatus('anonymous')
        else setStatus('error')
      }
    })()
    return () => {
      live = false
    }
  }, [setProfile])

  const value = useMemo(
    () => ({ status, profile, linkState, refresh, setProfile }),
    [status, profile, linkState, refresh, setProfile],
  )

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>
}

export function useSession(): SessionValue {
  const value = useContext(SessionContext)
  if (!value) throw new Error('Session missing')
  return value
}
