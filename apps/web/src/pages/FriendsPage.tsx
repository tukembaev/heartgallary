import { Button, TextField } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import type { FriendsView } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { ShareCard } from '../components/ShareCard'
import { readSquares } from '../lib/present'

export function FriendsPage() {
  const { t } = useTranslation(['friends', 'home', 'common'])
  const [params] = useSearchParams()
  const [nick, setNick] = useState('')
  const [code, setCode] = useState(params.get('code') ?? '')
  const [formError, setFormError] = useState('')
  const [copied, setCopied] = useState(false)
  const [view, setView] = useState<FriendsView | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [tick, setTick] = useState(0)
  const squares = readSquares()

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getFriends().then(
      (next) => {
        if (!live) return
        setView(next)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [tick])

  async function add() {
    const nickname = nick.trim()
    const invite = code.trim()
    if (!nickname && !invite) {
      setFormError(t('friends:needOne'))
      return
    }
    setFormError('')
    setPending(true)
    try {
      setView(await api.addFriend({ nickname: nickname || undefined, code: invite || undefined }))
      setNick('')
      setError(null)
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function accept(userId: string) {
    setPending(true)
    try {
      setView(await api.acceptFriend(userId))
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function copy() {
    if (!view?.inviteCode) return
    const link = `${window.location.origin}/friends?code=${encodeURIComponent(view.inviteCode)}`
    try {
      await navigator.clipboard.writeText(link)
      setCopied(true)
    } catch {
      setCopied(false)
    }
  }

  const inviteLink = view?.inviteCode
    ? `${window.location.origin}/friends?code=${encodeURIComponent(view.inviteCode)}`
    : ''

  return (
    <Page title={t('friends:title')} lead={t('friends:lead')} busy={loading || pending}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault()
          void add()
        }}
      >
        <TextField label={t('friends:nick')} value={nick} onChange={setNick} name="nickname" autoComplete="off" />
        <TextField
          label={t('friends:code')}
          value={code}
          onChange={setCode}
          name="code"
          autoComplete="off"
          error={formError || undefined}
        />
        <div className="actions">
          <Button type="submit" disabled={pending}>
            {t('friends:add')}
          </Button>
        </div>
      </form>
      <Section title={t('friends:invite')}>
        {inviteLink ? <p className="copy">{inviteLink}</p> : <Notice kind="empty">{t('friends:inviteEmpty')}</Notice>}
        {inviteLink ? (
          <div className="actions">
            <Button variant="quiet" onClick={() => void copy()}>
              {t('friends:copy')}
            </Button>
          </div>
        ) : null}
        {copied ? <Notice kind="pending">{t('friends:copied')}</Notice> : null}
      </Section>
      <Section title={t('friends:list')}>
        {view && view.people.length === 0 ? <Notice kind="empty">{t('friends:empty')}</Notice> : null}
        <ul className="plain">
          {(view?.people ?? []).map((person) => (
            <li key={person.userId}>
              <span>{person.nickname}</span>
              <span className="note">
                {person.status === 'accepted'
                  ? t('friends:accepted')
                  : person.incoming
                    ? t('friends:incoming')
                    : t('friends:pending')}
              </span>
              {person.incoming && person.status === 'pending' ? (
                <Button variant="quiet" onClick={() => void accept(person.userId)} disabled={pending}>
                  {t('friends:accept')}
                </Button>
              ) : null}
              {person.status === 'accepted' ? (
                <Link className="textLink" to={`/museum?user=${encodeURIComponent(person.userId)}`}>
                  {t('friends:openMuseum')}
                </Link>
              ) : null}
            </li>
          ))}
        </ul>
      </Section>
      <Section title={t('friends:shareSection')}>
        <p className="note">{t('friends:shareNote')}</p>
        {squares.length === 0 ? <Notice kind="empty">{t('home:shareEmpty')}</Notice> : null}
        <ShareCard
          results={squares}
          label={t('home:shareLabel', {
            correct: squares.filter(Boolean).length,
            wrong: squares.filter((item) => !item).length,
          })}
          shareLabel={t('home:shareAction')}
          downloadLabel={t('home:shareDownload')}
          title={t('home:shareTitle')}
          text={t('home:shareText')}
          correctWord={t('home:correctStatus')}
          wrongWord={t('home:wrongStatus')}
        />
      </Section>
    </Page>
  )
}
