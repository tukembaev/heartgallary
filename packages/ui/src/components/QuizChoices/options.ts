export type QuizOption = {
  id: string
  label: string
}

export type QuizPair = readonly [QuizOption, QuizOption]
export type QuizTriple = readonly [QuizOption, QuizOption, QuizOption]
export type QuizQuad = readonly [QuizOption, QuizOption, QuizOption, QuizOption]
export type QuizOptions = QuizPair | QuizTriple | QuizQuad
