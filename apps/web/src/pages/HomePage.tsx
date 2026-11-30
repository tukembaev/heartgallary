import { Button, Modal, NodeModal } from '@heartgallery/ui'
import { useEffect, useState, type CSSProperties } from 'react'
import { useTranslation } from 'react-i18next'
import { useLocation, useNavigate, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import { isStyleLocked } from '../api/errors'
import type { DailyQuestsView, OpenedCard, PathCompletion, PathDetail, PathNodeSummary, PathPreview, PathReward, PathSummary, StyleSummary } from '../api/types'
import { Failure, Notice, Page } from '../components/Chrome'
import { PackDeck } from '../components/PackDeck'
import { genreFace } from '../lib/genreFaces'
import { artworkAlt, duplicateCaption, toPackCard } from '../lib/present'
import { useSession } from '../session'
import { DailyPaintingModal } from '../home/DailyPaintingModal'
import { DailyQuests } from '../home/DailyQuests'
import styles from '../home/Home.module.css'
import { InlineQuiz } from '../home/InlineQuiz'
import { Gains } from '../home/Gains'
import { PathMap } from '../home/PathMap'
import { RewardTrack } from '../home/RewardTrack'
import { RightRail } from '../shell/RightRail'

const STYLE_KEY = 'hg.activeStyle'

function readStoredStyle() {
  try {
    return sessionStorage.getItem(STYLE_KEY) ?? ''
  } catch {
    return ''
  }
}

export function HomePage() {
  const { t } = useTranslation(['home', 'paths', 'common', 'packs'])
  const navigate = useNavigate()
  const location = useLocation()
  const session = useSession()
  const [params, setParams] = useSearchParams()
  const [completion, setCompletion] = useState<PathCompletion | null>(null)
  const [paths, setPaths] = useState<PathSummary[]>([])
  const [detail, setDetail] = useState<PathDetail | null>(null)
  const [quests, setQuests] = useState<DailyQuestsView>({ reviewsDue: 0, quests: [] })
  const [pickedId, setPickedId] = useState<string | null>(null)
  const [preview, setPreview] = useState<PathPreview | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [paintingOpen, setPaintingOpen] = useState(false)
  const [reviewOpen, setReviewOpen] = useState(false)
  const [gift, setGift] = useState<OpenedCard[]>([])
  const [note, setNote] = useState<string | null>(null)

  const requested = params.get('style') ?? ''
  const [styleList, setStyleList] = useState<StyleSummary[]>([])

  useEffect(() => {
    const state = location.state as { completion?: PathCompletion } | null
    if (!state?.completion) return
    setCompletion(state.completion)
    navigate({ pathname: location.pathname, search: location.search }, { replace: true, state: null })
  }, [location.pathname, location.search, location.state, navigate])

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      let openedCount = 0
      try {
        const [listed, daily, styles] = await Promise.all([api.listPaths(), api.getDailyQuests(), api.listStyles()])
        if (!live) return
        setStyleList(styles)
        const stored = readStoredStyle()
        const openedStyles = styles.filter((style) => style.opened)
        const chosen =
          openedStyles.find((style) => style.slug === requested || style.path?.slug === requested) ??
          openedStyles.find((style) => style.slug === stored || style.path?.slug === stored) ??
          openedStyles.find((style) => style.path) ??
          openedStyles[0] ??
          null
        const opened = listed.filter((path) => path.opened)
        const chosenSlug = chosen?.path?.slug ?? ''
        const visiblePaths =
          chosenSlug && !opened.some((path) => path.slug === chosenSlug)
            ? listed.filter((path) => path.opened || path.slug === chosenSlug)
            : opened
        openedCount = visiblePaths.length
        setPaths(visiblePaths)
        setQuests(daily)
        if (visiblePaths.length === 0) {
          setDetail(null)
          return
        }
        const match =
          visiblePaths.find((path) => path.slug === requested || path.genreSlug === requested) ??
          visiblePaths.find((path) => path.slug === chosenSlug || path.genreSlug === chosen?.slug) ??
          visiblePaths[0]
        const slug = match?.slug ?? ''
        if (slug && slug !== requested) {
          setParams(
            (current) => {
              const next = new URLSearchParams(current)
              next.set('style', slug)
              return next
            },
            { replace: true },
          )
        }
        setDetail(slug ? await api.getPath(slug) : null)
      } catch (caught) {
        if (!live) return
        if (isStyleLocked(caught)) {
          setDetail(null)
          if (openedCount === 0) setPaths([])
          else setError(caught)
          return
        }
        setError(caught)
      } finally {
        if (live) setLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [tick, requested, setParams])

  const storedStyle = readStoredStyle()
  const openedStyles = styleList.filter((style) => style.opened)
  const selectedStyle =
    openedStyles.find((style) => style.slug === requested || style.path?.slug === requested) ??
    openedStyles.find((style) => style.slug === storedStyle || style.path?.slug === storedStyle) ??
    openedStyles[0] ??
    null
  const selected = paths.some((path) => path.slug === requested) ? requested : (detail?.slug ?? paths[0]?.slug ?? '')
  const face = genreFace(detail?.genreSlug || selected, detail?.title ?? '')
  const visible = detail && detail.slug === selected ? detail : null
  const painting = quests.quests.find((quest) => quest.key === 'daily_painting')?.artwork ?? null

  useEffect(() => {
    if (!pickedId) {
      setPreview(null)
      return
    }
    let live = true
    void api.previewPathNode(pickedId).then(
      (next) => {
        if (live) setPreview(next)
      },
      () => {
        if (live) setPreview(null)
      },
    )
    return () => {
      live = false
    }
  }, [pickedId])

  function nodeLabel(node: PathNodeSummary) {
    const reasonKey = node.lockReason === 'section' || node.lockReason === 'previous' ? node.lockReason : 'none'
    return t('paths:nodeLabel', {
      title: node.title,
      state: t(`paths:state.${node.status}`),
      reason: reasonKey === 'none' ? '' : t(`paths:reason.${reasonKey}`),
    })
  }

  function describe(reward: PathReward) {
    if (reward.kind === 'trail_pack') return t('paths:rewardPack')
    if (reward.kind === 'title') return t('paths:rewardTitle', { name: reward.title ?? '' })
    if (reward.kind === 'frame') return t('paths:rewardFrame', { name: reward.frame ?? '' })
    if (reward.shards > 0 && reward.coins > 0) {
      return `${t('paths:rewardCoins', { count: reward.coins })} · ${t('paths:rewardShards', { count: reward.shards })}`
    }
    if (reward.shards > 0) return t('paths:rewardShards', { count: reward.shards })
    return t('paths:rewardCoins', { count: reward.coins })
  }

  function gainsFor(xp: number, coins: number, works: number, tone: 'path' | 'stage' = 'path', shards = 0) {
    return (
      <Gains
        xp={xp}
        coins={coins}
        works={works}
        tone={tone}
        xpLabel={t('paths:chipXp', { count: xp })}
        coinsLabel={t('paths:chipCoins', { count: coins })}
        worksLabel={t('paths:chipWorks', { count: works })}
        shards={shards}
        shardsLabel={t('paths:rewardShards', { count: shards })}
      />
    )
  }

  function hover(node: PathNodeSummary) {
    const facts = [
      node.durationMin > 0 ? t('paths:duration', { count: node.durationMin }) : '',
      node.energyCost > 0 ? t('paths:hoverEnergy', { count: node.energyCost }) : '',
      node.kind !== 'lesson' && node.passPercent > 0 ? t('paths:passLine', { count: node.passPercent }) : '',
      node.bestStars > 0 ? t('paths:bestStars', { count: node.bestStars }) : '',
      node.lockLabel ?? '',
    ].filter(Boolean)
    return (
      <>
        {node.summary ? <p className={styles.hoverSummary}>{node.summary}</p> : null}
        {gainsFor(node.xp, node.coins, node.unlockCount, 'path', node.shards)}
        {node.outcomes.length > 0 ? (
          <ul>
            {node.outcomes.slice(0, 3).map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        ) : null}
        {facts.length > 0 ? (
          <ul>
            {facts.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        ) : null}
      </>
    )
  }

  async function claimReward(id: string) {
    if (!visible) return
    setError(null)
    setNote(null)
    try {
      const result = await api.claimPathReward(visible.slug, id)
      if (result.pack && result.pack.cards.length > 0) setGift(result.pack.cards)
      else if (result.coins > 0 || result.shards > 0) {
        setNote(t('home:reward', { coins: result.coins, shards: result.shards }))
      } else if (result.title) setNote(result.title)
      else if (result.frame) setNote(result.frame)
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setError(caught)
    }
  }

  async function claimQuest(id: string) {
    setError(null)
    setNote(null)
    try {
      const result = await api.claimDailyQuest(id)
      if (result.pack && result.pack.cards.length > 0) setGift(result.pack.cards)
      else if (result.coins > 0 || result.shards > 0) {
        setNote(t('home:reward', { coins: result.coins, shards: result.shards }))
      }
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setError(caught)
    }
  }

  const picked = visible?.sections.flatMap((item) => item.nodes).find((node) => node.id === pickedId) ?? null
  const shownXp = preview?.xp ?? picked?.xp ?? 0
  const shownCoins = preview?.coins ?? picked?.coins ?? 0
  const shownWorks = preview?.unlockCount ?? picked?.unlockCount ?? 0

  const giftCards = gift.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      earlyLabel: t('packs:earlyCard'),
      duplicateText: card.isNew
        ? ''
        : duplicateCaption(
            card,
            (count, shards) => t('packs:duplicateLine', { count, shards }),
            t('packs:duplicateOnly'),
          ),
    }),
  )

  const tone = {
    '--path-hi': face.hi,
    '--path-mid': face.mid,
    '--path-ink': face.ink,
  } as CSSProperties

  return (
    <Page title={t('home:title')} lead={t('home:lead')} busy={loading}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {note ? <p className="note">{note}</p> : null}
      {completion ? (
        <p className="note">{t('home:completion', { coins: completion.coins, shards: completion.shards })}</p>
      ) : null}
      <div className={styles.board} style={tone}>
        <section className={styles.mapCard} aria-label={visible?.title || selectedStyle?.title || t('home:needStyleTitle')}>
          {!loading && paths.length === 0 ? (
            <div className={styles.needStyle}>
              {selectedStyle ? (
                <>
                  <h2>{selectedStyle.title}</h2>
                  <p>{t('home:pathSoonLead', { title: selectedStyle.title })}</p>
                </>
              ) : (
                <>
                  <h2>{t('home:needStyleTitle')}</h2>
                  <p>{t('home:needStyleLead')}</p>
                  <Button onClick={() => navigate('/')}>{t('home:needStyleAction')}</Button>
                </>
              )}
            </div>
          ) : null}
          {visible ? (
            <PathMap
              sections={visible.sections}
              rewards={visible.rewards}
              pathTitle={visible.title}
              pathBlurb={visible.blurb}
              labelFor={nodeLabel}
              kickerFor={(node) => `${t(`paths:kind.${node.kind}`)} · ${t(`paths:state.${node.status}`)}`}
              hoverFor={hover}
              emptyLabel={t('paths:emptyMap')}
              starsLabel={(node) => t('paths:stars', { count: node.bestStars })}
              startLabel={t('paths:start')}
              unitKicker={(position) => t('paths:unitKicker', { current: position })}
              chestLabel={(reward) => (reward ? describe(reward) : t('paths:chestLocked'))}
              onOpen={setPickedId}
              onClaimChest={(id) => void claimReward(id)}
            />
          ) : null}
        </section>
      </div>
      <RightRail>
        <div className={styles.railStack}>
          <DailyQuests
            quests={quests.quests}
            reviewsDue={quests.reviewsDue}
            title={t('paths:quests')}
            emptyLabel={t('paths:questsEmpty')}
            claimLabel={t('paths:questClaim')}
            doneLabel={t('paths:questDone')}
            progressLabel={(progress, goal) => t('paths:questProgress', { progress, goal })}
            nameFor={(quest) => t(`paths:quest.${quest.key}`, { defaultValue: quest.key })}
            reviewsTitle={t('paths:reviews')}
            reviewsDueLabel={t('paths:reviewsDue', { count: quests.reviewsDue })}
            reviewsStart={t('paths:reviewsStart')}
            reviewsEmpty={t('paths:reviewsEmpty')}
            openPaintingLabel={t('paths:openPainting')}
            onOpenPainting={() => setPaintingOpen(true)}
            onOpenReviews={() => setReviewOpen(true)}
            onClaim={(id) => void claimQuest(id)}
          />
          <RewardTrack
            rewards={visible?.rewards ?? []}
            xp={visible?.xp ?? 0}
            title={t('paths:rewards')}
            claimLabel={t('paths:claim')}
            claimedLabel={t('paths:claimed')}
            needLabel={(left) => t('paths:rewardNeed', { count: left })}
            describe={describe}
            onClaim={(id) => void claimReward(id)}
          />
        </div>
      </RightRail>
      <NodeModal
        open={pickedId !== null}
        title={preview?.title || picked?.title || t('paths:materialPending')}
        closeLabel={t('common:close')}
        onClose={() => setPickedId(null)}
        kicker={preview?.sectionTitle || t(`paths:kind.${picked?.kind ?? 'lesson'}`)}
        summary={preview?.summary || ''}
        insideTitle={t('paths:inside')}
        inside={
          preview ? (
            <ul>
              {preview.outcomes.map((item) => (
                <li key={item}>{item}</li>
              ))}
              {preview.kind !== 'lesson' ? <li>{t('paths:taskCount', { count: preview.taskCount })}</li> : null}
              <li>{t('paths:duration', { count: preview.durationMin })}</li>
            </ul>
          ) : (
            <p>{t('common:loading')}</p>
          )
        }
        rewardTitle={t('paths:rewardHeading')}
        reward={
          shownXp > 0 || shownCoins > 0 || shownWorks > 0 ? (
            gainsFor(shownXp, shownCoins, shownWorks, 'stage')
          ) : preview ? (
            <p>—</p>
          ) : (
            <p>{t('common:loading')}</p>
          )
        }
        requirementTitle={t('paths:requirement')}
        requirement={<p>{preview?.lockLabel || preview?.nextLabel || picked?.lockLabel || t('paths:openNow')}</p>}
        actionLabel={
          (preview?.status ?? picked?.status) === 'locked'
            ? t('paths:state.locked')
            : preview?.mode === 'training'
              ? t('paths:train')
              : (preview?.kind ?? picked?.kind) === 'lesson'
                ? t('paths:read')
                : t('paths:start')
        }
        actionDisabled={(preview?.status ?? picked?.status) === 'locked' || !picked}
        onAction={() => {
          const status = preview?.status ?? picked?.status
          if (!pickedId || status === 'locked') return
          const target = `/paths/${encodeURIComponent(preview?.pathSlug || selected)}/${encodeURIComponent(pickedId)}`
          setPickedId(null)
          navigate(target)
        }}
      />
      <DailyPaintingModal
        open={paintingOpen}
        artwork={painting}
        onClose={() => {
          setPaintingOpen(false)
          setTick((value) => value + 1)
        }}
        onActivity={() => setTick((value) => value + 1)}
      />
      <Modal
        open={reviewOpen}
        title={t('paths:reviews')}
        closeLabel={t('common:close')}
        onClose={() => {
          setReviewOpen(false)
          setTick((value) => value + 1)
        }}
      >
        {reviewOpen ? <InlineQuiz review onActivity={() => setTick((value) => value + 1)} /> : null}
      </Modal>
      {giftCards.length > 0 ? (
        <PackDeck
          cards={giftCards}
          onLearnMore={(card) => {
            const source = gift.find((item) => item.id === card.id)
            if (source) navigate(`/encyclopedia/artwork/${source.artwork.id}`)
          }}
          onDone={() => setGift([])}
        />
      ) : null}
    </Page>
  )
}
