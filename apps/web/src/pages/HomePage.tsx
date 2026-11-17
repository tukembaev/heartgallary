import { EnergyMeter, Modal, NodeModal, PackOpener } from '@heartgallery/ui'
import { useEffect, useState, type CSSProperties } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import type { DailyQuestsView, OpenedCard, PathDetail, PathNodeSummary, PathPreview, PathReward, PathSummary } from '../api/types'
import { Failure, Notice, Page } from '../components/Chrome'
import { genreFace } from '../lib/genreFaces'
import { artworkAlt, toPackCard, waitParts } from '../lib/present'
import { useSession } from '../session'
import { DailyPaintingModal } from '../home/DailyPaintingModal'
import { DailyQuests } from '../home/DailyQuests'
import styles from '../home/Home.module.css'
import { InlineQuiz } from '../home/InlineQuiz'
import { Gains } from '../home/Gains'
import { PathMap } from '../home/PathMap'
import { RewardTrack } from '../home/RewardTrack'
import { StyleRail } from '../home/StyleRail'

export function HomePage() {
  const { t } = useTranslation(['home', 'paths', 'common', 'packs'])
  const navigate = useNavigate()
  const session = useSession()
  const [params, setParams] = useSearchParams()
  const [paths, setPaths] = useState<PathSummary[]>([])
  const [detail, setDetail] = useState<PathDetail | null>(null)
  const [quests, setQuests] = useState<DailyQuestsView>({ reviewsDue: 0, quests: [] })
  const [sectionIndex, setSectionIndex] = useState(0)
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

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      try {
        const [listed, daily] = await Promise.all([api.listPaths(), api.getDailyQuests()])
        if (!live) return
        setPaths(listed)
        setQuests(daily)
        const slug = listed.some((path) => path.slug === requested) ? requested : (listed[0]?.slug ?? '')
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
        setError(caught)
      } finally {
        if (live) setLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [tick, requested, setParams])

  const selected = paths.some((path) => path.slug === requested) ? requested : (detail?.slug ?? paths[0]?.slug ?? '')
  const face = genreFace(detail?.genreSlug || selected, detail?.title ?? '')
  const visible = detail && detail.slug === selected ? detail : null
  const section = visible?.sections[sectionIndex] ?? visible?.sections[0] ?? null
  const energy = visible?.energy
  const wait = energy && energy.nextSeconds > 0 && energy.amount < energy.max ? waitParts(energy.nextSeconds) : null
  const painting = quests.quests.find((quest) => quest.key === 'daily_painting')?.artwork ?? null

  useEffect(() => {
    setSectionIndex(0)
  }, [selected])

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
      reason: t(`paths:reason.${reasonKey}`),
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

  function rewardAmount(kind: PathNodeSummary['kind'], value: number, field: 'xp' | 'coins') {
    if (value > 0) return value
    if (field === 'xp') return kind === 'exam' ? 150 : kind === 'practice' ? 40 : 20
    return kind === 'exam' ? 30 : kind === 'practice' ? 12 : 0
  }

  function gainsFor(xp: number, coins: number, works: number, tone: 'path' | 'stage' = 'path') {
    return (
      <Gains
        xp={xp}
        coins={coins}
        works={works}
        tone={tone}
        xpLabel={t('paths:chipXp', { count: xp })}
        coinsLabel={t('paths:chipCoins', { count: coins })}
        worksLabel={t('paths:chipWorks', { count: works })}
      />
    )
  }

  function hover(node: PathNodeSummary) {
    return (
      <>
        <p>{t(`paths:kind.${node.kind}`)}</p>
        {gainsFor(rewardAmount(node.kind, node.xp, 'xp'), rewardAmount(node.kind, node.coins, 'coins'), node.unlockCount)}
        {node.energyCost > 0 ? <p>{t('paths:hoverEnergy', { count: node.energyCost })}</p> : null}
        {node.bestStars > 0 ? <p>{t('paths:stars', { count: node.bestStars })}</p> : null}
        {node.lockLabel ? <p>{node.lockLabel}</p> : null}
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

  const picked = section?.nodes.find((node) => node.id === pickedId) ?? null
  const shownKind = preview?.kind ?? picked?.kind ?? 'lesson'
  const shownXp = rewardAmount(shownKind, preview?.xp ?? picked?.xp ?? 0, 'xp')
  const shownCoins = rewardAmount(shownKind, preview?.coins ?? picked?.coins ?? 0, 'coins')
  const shownWorks = preview?.unlockCount ?? picked?.unlockCount ?? 0

  const giftCards = gift.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      earlyLabel: t('packs:earlyCard'),
      duplicateText: t('packs:duplicateShards', { count: card.shards }),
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
      {!loading && paths.length === 0 ? <Notice kind="empty">{t('paths:emptyPaths')}</Notice> : null}
      <div className={styles.board} style={tone}>
        <StyleRail
          paths={paths}
          selected={selected}
          label={t('paths:stylesLabel')}
          sectionsLabel={(done, total) => t('paths:sections', { done, total })}
          xpLabel={t('paths:xpLabel')}
          onSelect={(slug) => {
            const next = new URLSearchParams(params)
            next.set('style', slug)
            setParams(next)
          }}
        />
        <section className={styles.mapCard} aria-label={visible?.title || t('home:title')}>
          <div className={styles.mapHead}>
            <div>
              <p className={styles.kicker}>{visible?.blurb}</p>
              <h2>{visible?.title || t('paths:materialPending')}</h2>
              {section && visible ? (
                <p className={styles.meta}>
                  {t('paths:sectionHeading', {
                    current: section.position,
                    total: visible.sections.length,
                    title: section.title,
                  })}
                </p>
              ) : null}
            </div>
            {energy ? (
              <div className={styles.mapEnergy}>
                <EnergyMeter
                  amount={energy.amount}
                  max={energy.max}
                  label={t('paths:energy')}
                  nextPointLabel={
                    wait ? t('common:energyNext', { time: t(`common:${wait.key}`, wait.values) }) : undefined
                  }
                />
              </div>
            ) : null}
          </div>
          {visible && visible.sections.length > 0 ? (
            <ul className={styles.tabs} aria-label={t('paths:sectionsLabel')}>
              {visible.sections.map((item, index) => (
                <li key={item.id}>
                  <button
                    type="button"
                    className={styles.tab}
                    aria-selected={index === sectionIndex}
                    aria-disabled={!item.unlocked || undefined}
                    title={item.unlocked ? undefined : t('paths:lockedSection')}
                    onClick={() => {
                      if (item.unlocked) setSectionIndex(index)
                    }}
                  >
                    {item.position}
                    {item.unlocked ? '' : ' · '}
                    {item.unlocked ? '' : t('paths:state.locked')}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
          {visible ? (
            <PathMap
              theme={visible.mapTheme}
              nodes={section?.nodes ?? []}
              labelFor={nodeLabel}
              hoverFor={hover}
              emptyLabel={t('paths:emptyMap')}
              starsLabel={(node) => t('paths:stars', { count: node.bestStars })}
              onOpen={setPickedId}
            />
          ) : null}
        </section>
        <aside className={styles.side}>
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
        </aside>
      </div>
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
        <PackOpener
          cards={giftCards}
          emptyMessage={t('packs:emptyPack', { cost: 100 })}
          nextLabel={t('packs:next')}
          doneLabel={t('packs:done')}
          skipLabel={t('packs:skip')}
          backLabel={t('packs:back')}
          learnMoreLabel={t('packs:learnMore')}
          summaryTitle={t('packs:summary')}
          formatProgress={(current, total) => t('packs:progress', { current, total })}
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
