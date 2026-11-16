import type { QuizOptions } from './options'
import styles from './QuizChoices.module.css'

export type { QuizOption, QuizOptions } from './options'

export type QuizChoicesProps = {
  legend: string
  name: string
  options: QuizOptions
  selectedId: string | null
  onSelect: (id: string) => void
  correctLabel: string
  wrongLabel: string
} & (
  | { phase: 'idle'; correctId?: string }
  | { phase: 'revealed'; correctId: string }
)

export function QuizChoices({
  legend,
  name,
  options,
  selectedId,
  onSelect,
  correctLabel,
  wrongLabel,
  phase,
  correctId,
}: QuizChoicesProps) {
  const choices = options.slice(0, 4)
  const revealed = phase === 'revealed'

  return (
    <fieldset className={styles.group} data-component="quiz-choices" data-phase={phase}>
      <legend className={styles.legend}>{legend}</legend>
      <div className={styles.list}>
        {choices.map((option) => {
          const selected = option.id === selectedId
          const isCorrect = revealed && option.id === correctId
          const isWrong = revealed && selected && option.id !== correctId
          const state = isCorrect ? 'correct' : isWrong ? 'wrong' : 'idle'
          return (
            <label
              key={option.id}
              className={styles.choice}
              data-state={state}
              data-selected={selected ? 'true' : 'false'}
            >
              <input
                type="radio"
                name={name}
                value={option.id}
                checked={selected}
                onChange={() => {
                  if (!revealed) onSelect(option.id)
                }}
              />
              <span className={styles.text}>{option.label}</span>
              {isCorrect ? <span className={styles.status}>{correctLabel}</span> : null}
              {isWrong ? <span className={styles.status}>{wrongLabel}</span> : null}
            </label>
          )
        })}
      </div>
    </fieldset>
  )
}
