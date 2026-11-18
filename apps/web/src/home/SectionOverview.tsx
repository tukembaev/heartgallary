import { Modal } from '@heartgallery/ui'
import { useLayoutEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'

import type { PathReward, PathSection } from '../api/types'
import type { RoadAuthor } from './authors'
import styles from './Home.module.css'

function count(section: PathSection, pick: (node: PathSection['nodes'][number]) => number) {
  return section.nodes.reduce((sum, node) => sum + Math.max(0, pick(node)), 0)
}

function sectionLoot(sections: PathSection[], rewards: PathReward[], position: number) {
  const ordered = [...sections].sort((left, right) => left.position - right.position)
  let cursor = 0
  let found: PathSection | null = null
  let start = 0
  let end = 0
  for (const section of ordered) {
    const gain = count(section, (node) => node.xp)
    const next = cursor + gain
    if (!found && section.position === position) {
      found = section
      start = cursor
      end = next
    }
    cursor = next
  }
  if (!found) return null
  const tied = rewards.filter((reward) => reward.xpRequired > start && reward.xpRequired <= end)
  const described = found.nodes.filter((node) => node.kind === 'lesson' && node.summary.trim())
  const summaryFrom = described.length > 0 ? described : found.nodes.filter((node) => node.summary.trim())
  return {
    section: found,
    tied,
    xp: count(found, (node) => node.xp),
    coins: count(found, (node) => node.coins) + tied.reduce((sum, reward) => sum + Math.max(0, reward.coins), 0),
    shards: count(found, (node) => node.shards) + tied.reduce((sum, reward) => sum + Math.max(0, reward.shards), 0),
    works: count(found, (node) => node.unlockCount),
    packs: tied.filter((reward) => reward.kind === 'trail_pack').length,
    minutes: count(found, (node) => node.durationMin),
    energy: count(found, (node) => node.energyCost),
    summary: summaryFrom.map((node) => node.summary.trim()).join(' '),
  }
}

const numberFormat = new Intl.NumberFormat('ru-RU')

const PATH_TONE = ['--path-hi', '--path-mid', '--path-ink']

export function SectionOverview({
  open,
  sections,
  rewards,
  position,
  pathTitle,
  pathBlurb,
  author,
  onClose,
}: {
  open: boolean
  sections: PathSection[]
  rewards: PathReward[]
  position: number
  pathTitle: string
  pathBlurb: string
  author: RoadAuthor | null
  onClose: () => void
}) {
  const { t } = useTranslation(['paths', 'common'])
  const briefRef = useRef<HTMLDivElement>(null)
  const loot = sectionLoot(sections, rewards, position)
  useLayoutEffect(() => {
    const node = briefRef.current
    const source = document.querySelector('[data-roadmap]')
    if (!open || !node || !source) return
    const style = getComputedStyle(source)
    for (const name of PATH_TONE) {
      const value = style.getPropertyValue(name).trim()
      if (value) node.style.setProperty(name, value)
    }
  }, [open, position])
  const title = loot
    ? t('paths:sectionModalTitle', { current: loot.section.position, title: loot.section.title })
    : t('paths:sectionAbout')
  const description = loot?.summary || pathBlurb
  const stats = loot
    ? [
        { key: 'xp', label: t('paths:sectionXp'), value: loot.xp, note: t('paths:sectionKnowledge') },
        { key: 'coins', label: t('paths:sectionCoins'), value: loot.coins, note: '' },
        { key: 'shards', label: t('paths:sectionShards'), value: loot.shards, note: '' },
        { key: 'works', label: t('paths:sectionWorks'), value: loot.works, note: '' },
        { key: 'packs', label: t('paths:sectionPacks'), value: loot.packs, note: '' },
      ]
    : []

  return (
    <Modal open={open} title={title} closeLabel={t('common:close')} onClose={onClose}>
      <div className={styles.brief} ref={briefRef}>
        <p className={styles.briefKicker}>{pathTitle}</p>
        {author ? <p className={styles.briefAuthor}>{t('paths:sectionAuthor', { name: author.name })}</p> : null}
        <p className={styles.briefLead}>{description || t('paths:sectionEmpty')}</p>
        {loot ? (
          <>
            <h3>{t('paths:sectionRewards')}</h3>
            <ul className={styles.briefGrid}>
              {stats.map((stat) => (
                <li key={stat.key} data-kind={stat.key}>
                  <span>{stat.label}</span>
                  <strong>{numberFormat.format(stat.value)}</strong>
                  {stat.note ? <small>{stat.note}</small> : null}
                </li>
              ))}
            </ul>
            {loot.tied.length > 0 ? (
              <ul className={styles.briefChests}>
                {loot.tied.map((reward) => {
                  const rewardLabel =
                    reward.kind === 'trail_pack'
                      ? t('paths:rewardPack')
                      : reward.kind === 'title'
                        ? t('paths:rewardTitle', { name: reward.title ?? '' })
                        : reward.kind === 'frame'
                          ? t('paths:rewardFrame', { name: reward.frame ?? '' })
                          : [reward.coins > 0 ? t('paths:rewardCoins', { count: reward.coins }) : '', reward.shards > 0 ? t('paths:rewardShards', { count: reward.shards }) : '']
                              .filter(Boolean)
                              .join(' · ')
                  return <li key={reward.id}>{t('paths:sectionChest', { xp: reward.xpRequired, reward: rewardLabel })}</li>
                })}
              </ul>
            ) : null}
            {loot.minutes > 0 || loot.energy > 0 ? (
              <p className={styles.briefCost}>
                {loot.minutes > 0 && loot.energy > 0
                  ? t('paths:sectionCost', { minutes: loot.minutes, energy: loot.energy })
                  : loot.minutes > 0
                    ? t('paths:duration', { count: loot.minutes })
                    : t('paths:sectionEnergy', { count: loot.energy })}
              </p>
            ) : null}
            <h3>{t('paths:sectionStops')}</h3>
            <ol className={styles.briefStops}>
              {loot.section.nodes.map((node) => {
                const bits = [
                  node.xp > 0 ? t('paths:chipXp', { count: node.xp }) : '',
                  node.coins > 0 ? t('paths:chipCoins', { count: node.coins }) : '',
                  node.shards > 0 ? t('paths:rewardShards', { count: node.shards }) : '',
                  node.unlockCount > 0 ? t('paths:chipWorks', { count: node.unlockCount }) : '',
                ].filter(Boolean)
                return (
                  <li key={node.id}>
                    <div className={styles.briefStopHead}>
                      <strong>{node.title}</strong>
                      <span>{t(`paths:kind.${node.kind}`)}</span>
                    </div>
                    {bits.length > 0 ? <p>{bits.join(' · ')}</p> : null}
                  </li>
                )
              })}
            </ol>
          </>
        ) : null}
      </div>
    </Modal>
  )
}
