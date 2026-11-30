import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom'

import { ErrorBoundary } from './components/ErrorBoundary'
import {
  AdminPage,
  ArtistPage,
  ArtworkPage,
  CollectionGenrePage,
  CollectionPage,
  FriendsPage,
  GenrePage,
  HomePage,
  ExhibitionPage,
  MuseumPage,
  PathNodePage,
  BetaMatchPage,
  BetaTestPage,
  BetaWhosePage,
  NotFoundPage,
  OnboardingPage,
  PacksPage,
  SettingsPage,
} from './pages'
import { SessionProvider } from './session'
import { AppShell } from './shell/AppShell'

export function App() {
  return (
    <BrowserRouter>
      <SessionProvider>
        <ErrorBoundary>
          <Routes>
            <Route path="/exhibition/:userId" element={<ExhibitionPage />} />
            <Route path="/" element={<OnboardingPage />} />
            <Route path="/styles" element={<Navigate to="/" replace />} />
            <Route element={<AppShell />}>
              <Route path="/home" element={<HomePage />} />
              <Route path="/paths/:slug/:nodeId" element={<PathNodePage />} />
              <Route path="/packs" element={<PacksPage />} />
              <Route path="/collection" element={<CollectionPage />} />
              <Route path="/collection/:genre" element={<CollectionGenrePage />} />
              <Route path="/museum" element={<MuseumPage />} />
              <Route path="/profile" element={<MuseumPage />} />
              <Route path="/encyclopedia/artwork/:id" element={<ArtworkPage />} />
              <Route path="/encyclopedia/artist/:id" element={<ArtistPage />} />
              <Route path="/encyclopedia/genre/:id" element={<GenrePage />} />
              <Route path="/settings" element={<SettingsPage />} />
              <Route path="/friends" element={<FriendsPage />} />
              <Route path="/admin" element={<AdminPage />} />
              <Route path="/beta-test" element={<BetaTestPage />} />
              <Route path="/beta-test/match" element={<BetaMatchPage />} />
              <Route path="/beta-test/whose" element={<BetaWhosePage />} />
              <Route path="*" element={<NotFoundPage />} />
            </Route>
          </Routes>
        </ErrorBoundary>
      </SessionProvider>
    </BrowserRouter>
  )
}
