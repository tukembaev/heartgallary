import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'

import admin from './locales/ru/admin.json'
import collection from './locales/ru/collection.json'
import common from './locales/ru/common.json'
import encyclopedia from './locales/ru/encyclopedia.json'
import explore from './locales/ru/explore.json'
import friends from './locales/ru/friends.json'
import home from './locales/ru/home.json'
import museum from './locales/ru/museum.json'
import nav from './locales/ru/nav.json'
import onboarding from './locales/ru/onboarding.json'
import packs from './locales/ru/packs.json'
import paths from './locales/ru/paths.json'
import quiz from './locales/ru/quiz.json'
import settings from './locales/ru/settings.json'

export const namespaces = [
  'common',
  'nav',
  'onboarding',
  'home',
  'quiz',
  'packs',
  'paths',
  'collection',
  'explore',
  'museum',
  'encyclopedia',
  'friends',
  'settings',
  'admin',
] as const

void i18n.use(initReactI18next).init({
  resources: {
    ru: {
      common,
      nav,
      onboarding,
      home,
      quiz,
      packs,
      paths,
      collection,
      explore,
      museum,
      encyclopedia,
      friends,
      settings,
      admin,
    },
  },
  lng: 'ru',
  fallbackLng: 'ru',
  supportedLngs: ['ru', 'en'],
  ns: [...namespaces],
  defaultNS: 'common',
  interpolation: { escapeValue: false },
  returnNull: false,
})

export default i18n
