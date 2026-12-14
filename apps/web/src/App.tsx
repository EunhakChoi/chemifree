import { useEffect, useState, useSyncExternalStore } from 'react'
import {
  ArrowUpRightIcon,
  CircleCheckIcon,
  CircleDashedIcon,
  FlaskConicalIcon,
  CodeIcon,
  HexagonIcon,
  LayoutDashboardIcon,
  ListChecksIcon,
  MoonIcon,
  RadioIcon,
  RefreshCwIcon,
  ServerIcon,
  SunIcon,
  TerminalIcon,
  UnplugIcon,
} from 'lucide-react'

import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button, buttonVariants } from '@/components/ui/button'
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'
import { DocumentWorkspace } from '@/components/document-workspace'
import { OperationCatalogSection } from '@/components/operation-catalog'
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from '@/components/ui/empty'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { effectiveTheme, uiChange } from '@/editor/settings'
import { usePreferences, type PreferencesEditor } from '@/hooks/use-preferences'
import { useRuntime, type RuntimeState } from '@/hooks/use-runtime'
import type { ApiError, PreferencesChange, PreferencesResponse } from '@/lib/document-contract'
import { I18nContext, useT, useUiLanguage } from '@/lib/i18n/context'
import { LANGUAGE_NAMES, UI_LANGUAGES, resolveLanguage } from '@/lib/i18n/translate'
import { runtimeFailureSentence } from '@/lib/runtime-failure'

const repositoryUrl = 'https://github.com/EunhakChoi/chemifree'
const darkScheme = window.matchMedia('(prefers-color-scheme: dark)')

function subscribeScheme(change: () => void) {
  darkScheme.addEventListener('change', change)
  return () => darkScheme.removeEventListener('change', change)
}

function systemDark() {
  return darkScheme.matches
}

interface HeaderPreferencesProps {
  preferences: PreferencesEditor
  /** Reports the outcome of each write: the error it failed with, or null when it saved or sent nothing. */
  onFailure: (failure: ApiError | null) => void
}

/** The language select and theme toggle in the header; each writes the service preferences at once. */
function HeaderPreferences({ preferences, onFailure }: HeaderPreferencesProps) {
  const t = useT()
  const language = useUiLanguage()
  const dark = useSyncExternalStore(subscribeScheme, systemDark)
  const ready = preferences.state.kind === 'ready' ? preferences.state.preferences : null
  // Before the preferences load, the page follows the operating system (lib/theme.ts), so the toggle shows that.
  const shownDark = effectiveTheme(ready?.ui.theme ?? 'system', dark) === 'dark'

  const write = (change: (latest: PreferencesResponse) => PreferencesChange | null) => {
    onFailure(null)
    // setWithRetry resolves with the failure instead of rejecting, so nothing is left unhandled.
    void preferences.setWithRetry(change).then(onFailure)
  }

  return (
    <>
      <Select
        value={language}
        items={LANGUAGE_NAMES}
        disabled={!ready}
        onValueChange={(next) => {
          const chosen = UI_LANGUAGES.find((item) => item === next)
          if (chosen !== undefined) write((latest) => uiChange(latest, { language: chosen }))
        }}
      >
        <SelectTrigger size="sm" aria-label={t('header.language')} data-testid="language-select">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {UI_LANGUAGES.map((item) => (
              <SelectItem key={item} value={item} lang={item}>
                {LANGUAGE_NAMES[item]}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      <Button
        size="icon-sm"
        variant="outline"
        data-testid="theme-toggle"
        disabled={!ready}
        aria-label={shownDark ? t('header.themeToLight') : t('header.themeToDark')}
        onClick={() => {
          // Fixed now, so a retry after a revision conflict writes this theme, not the opposite of the reloaded one.
          const target = shownDark ? 'light' : 'dark'
          write((latest) => uiChange(latest, { theme: target }))
        }}
      >
        {shownDark ? <MoonIcon aria-hidden="true" /> : <SunIcon aria-hidden="true" />}
      </Button>
    </>
  )
}

function RuntimeCard({ state, refresh }: { state: RuntimeState; refresh: () => void }) {
  const t = useT()
  const language = useUiLanguage()
  const [before, after] = t('runtime.startHint').split('{command}')
  return (
    <Card id="runtime" className="scroll-mt-6">
      <CardHeader>
        <CardTitle><h2>{t('runtime.title')}</h2></CardTitle>
        <CardDescription>{t('runtime.description')}</CardDescription>
        <CardAction><ServerIcon aria-hidden="true" className="size-4" /></CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-5" aria-live="polite" aria-busy={state.kind === 'loading'}>
        {state.kind === 'loading' && (
          <div className="flex flex-col gap-3" role="status">
            <span className="text-sm text-muted-foreground">{t('runtime.connecting')}</span>
            <Skeleton className="h-6 w-32" />
            <Skeleton className="h-4 w-48 max-w-full" />
          </div>
        )}
        {state.kind === 'ready' && (
          <>
            <div className="flex items-center gap-2">
              <CircleCheckIcon aria-hidden="true" className="size-5 text-primary" />
              <p className="font-medium">{t('runtime.connected')}</p>
              <Badge variant="secondary">{state.snapshot.health.status}</Badge>
            </div>
            <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
              <dt className="text-muted-foreground">{t('runtime.version')}</dt>
              <dd className="text-right">{state.snapshot.health.version}</dd>
              <dt className="text-muted-foreground">{t('runtime.api')}</dt>
              <dd className="text-right">{state.snapshot.health.api_version}</dd>
              <dt className="text-muted-foreground">{t('runtime.stage')}</dt>
              <dd className="text-right">{state.snapshot.health.stage}</dd>
              <dt className="text-muted-foreground">{t('runtime.checked')}</dt>
              <dd className="text-right">{state.snapshot.checkedAt.toLocaleTimeString(language)}</dd>
            </dl>
            <p className="text-xs leading-relaxed text-muted-foreground">
              {t('runtime.note')}
            </p>
          </>
        )}
        {state.kind === 'error' && (
          <>
            <Alert variant="destructive">
              <UnplugIcon aria-hidden="true" />
              <AlertTitle>{t('runtime.unavailable')}</AlertTitle>
              <AlertDescription>{runtimeFailureSentence(state.failure, language)}</AlertDescription>
            </Alert>
            <p className="text-sm leading-relaxed text-muted-foreground">
              {before}<code className="font-mono text-xs">npm run dev</code>{after}
            </p>
          </>
        )}
      </CardContent>
      <CardFooter>
        <Button variant="outline" onClick={refresh} disabled={state.kind === 'loading'} className="w-full">
          <RefreshCwIcon data-icon="inline-start" aria-hidden="true" />
          {state.kind === 'error' ? t('runtime.retry') : t('runtime.refresh')}
        </Button>
      </CardFooter>
    </Card>
  )
}

function CapabilitiesCard({ state }: { state: RuntimeState }) {
  const t = useT()
  return (
    <Card id="capabilities" className="scroll-mt-6">
      <CardHeader>
        <CardTitle><h2>{t('capabilities.title')}</h2></CardTitle>
        <CardDescription>{t('capabilities.description')}</CardDescription>
        <CardAction><Badge variant="outline">API v1</Badge></CardAction>
      </CardHeader>
      <CardContent aria-live="polite" aria-busy={state.kind === 'loading'}>
        {state.kind === 'loading' && (
          <div className="flex flex-col gap-5" role="status">
            <p className="sr-only">{t('capabilities.loading')}</p>
            {[0, 1, 2].map((item) => (
              <div key={item} className="flex items-center justify-between gap-4">
                <div className="flex flex-col gap-2">
                  <Skeleton className="h-4 w-36" />
                  <Skeleton className="h-3 w-64 max-w-full" />
                </div>
                <Skeleton className="hidden h-5 w-24 sm:block" />
              </div>
            ))}
          </div>
        )}
        {state.kind === 'error' && (
          <Empty>
            <EmptyHeader>
              <EmptyMedia variant="icon"><RadioIcon aria-hidden="true" /></EmptyMedia>
              <EmptyTitle>{t('capabilities.waitingTitle')}</EmptyTitle>
              <EmptyDescription>{t('capabilities.waitingBody')}</EmptyDescription>
            </EmptyHeader>
          </Empty>
        )}
        {state.kind === 'ready' && (
          <div className="flex flex-col gap-6">
            <ul className="grid gap-x-8 gap-y-6 md:grid-cols-2">
              {state.snapshot.capabilities.map((capability) => (
                <li key={capability.id} className="flex items-start gap-3">
                  {capability.status === 'available'
                    ? <CircleCheckIcon aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-primary" />
                    : <CircleDashedIcon aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-muted-foreground" />}
                  <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <h3 className="text-sm font-medium">{capability.label}</h3>
                      <Badge variant={capability.status === 'available' ? 'secondary' : 'outline'}>
                        {capability.status === 'available' ? t('capabilities.available') : t('capabilities.notImplemented')}
                      </Badge>
                    </div>
                    <p className="text-xs leading-relaxed text-muted-foreground">{capability.description}</p>
                  </div>
                </li>
              ))}
            </ul>
            <Separator />
            <section aria-label={t('capabilities.dataStatusLabel')} className="flex flex-col gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="text-sm font-medium">{t('capabilities.dataTitle')}</h3>
                <Badge variant="outline">{t('capabilities.engineNotImplemented')}</Badge>
              </div>
              <p className="text-xs leading-relaxed text-muted-foreground">
                {state.snapshot.dataStatus === null && t('capabilities.dataUnavailable')}
                {state.snapshot.dataStatus?.state === 'not_configured' && t('capabilities.dataNotConfigured')}
                {state.snapshot.dataStatus?.state === 'refused' && t('capabilities.dataRefused')}
                {state.snapshot.dataStatus?.state === 'checked' &&
                  t('capabilities.dataChecked', {
                    loaded: state.snapshot.dataStatus.registrations.filter((entry) => entry.state === 'loaded').length,
                    unavailable: state.snapshot.dataStatus.registrations.filter((entry) => entry.state === 'unavailable').length,
                  })}
              </p>
              {state.snapshot.dataStatus?.state === 'checked' && state.snapshot.dataStatus.registrations.some((entry) => entry.state === 'unavailable') && (
                <ul className="flex flex-col gap-1 text-xs text-muted-foreground">
                  {state.snapshot.dataStatus.registrations.filter((entry) => entry.state === 'unavailable').map((entry) => (
                    <li key={entry.registration_id}>{entry.registration_id}: {entry.reason ?? t('capabilities.registrationUnavailable')}</li>
                  ))}
                </ul>
              )}
              {state.snapshot.dataStatus?.state === 'checked' && state.snapshot.dataStatus.registrations.some((entry) => (entry.retained_extra_columns ?? 0) > 0) && (
                <ul className="flex flex-col gap-1 text-xs text-muted-foreground">
                  {state.snapshot.dataStatus.registrations.filter((entry) => (entry.retained_extra_columns ?? 0) > 0).map((entry) => (
                    <li key={entry.registration_id}>
                      {t(entry.retained_extra_columns === 1 ? 'capabilities.extraColumnsOne' : 'capabilities.extraColumnsMany', {
                        id: entry.registration_id,
                        count: entry.retained_extra_columns ?? 0,
                      })}
                    </li>
                  ))}
                </ul>
              )}
            </section>
            <Separator />
            <OperationCatalogSection catalog={state.snapshot.operationCatalog} />
          </div>
        )}
      </CardContent>
      <CardFooter>
        <p className="text-xs leading-relaxed text-muted-foreground">
          {t('capabilities.footer')}
        </p>
      </CardFooter>
    </Card>
  )
}

interface ShellProps {
  state: RuntimeState
  refresh: () => void
  preferences: PreferencesEditor
}

/** The page below the language provider: the header, the navigation and the sections. */
function Shell({ state, refresh, preferences }: ShellProps) {
  const t = useT()
  const [failure, setFailure] = useState<ApiError | null>(null)

  return (
    <div className="min-h-svh">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:rounded-lg focus:bg-background focus:p-3 focus:text-foreground">
        {t('shell.skipToContent')}
      </a>
      <header className="border-b bg-card" data-testid="app-header">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-x-4 gap-y-3 px-5 py-5 sm:px-8">
          <a href="#workspace" className="flex items-center gap-3" aria-label={t('shell.brandLabel')}>
            <span className="flex size-9 items-center justify-center rounded-xl bg-primary text-primary-foreground">
              <HexagonIcon aria-hidden="true" className="size-5" />
            </span>
            <span className="text-lg font-semibold tracking-tight">Chemifree</span>
            <Badge variant="secondary" className="hidden sm:inline-flex">{t('shell.earlyPreview')}</Badge>
          </a>
          <div className="flex items-center gap-2">
            <HeaderPreferences preferences={preferences} onFailure={setFailure} />
            <a className={buttonVariants({ variant: 'outline', size: 'sm' })} href={repositoryUrl} target="_blank" rel="noreferrer">
              <CodeIcon data-icon="inline-start" aria-hidden="true" />
              <span className="sr-only sm:not-sr-only">GitHub</span>
              <ArrowUpRightIcon data-icon="inline-end" aria-hidden="true" />
            </a>
          </div>
        </div>
        {failure && (
          <div className="mx-auto max-w-7xl px-5 pb-4 sm:px-8">
            <Alert variant={failure.code === 'revision_conflict' ? 'default' : 'destructive'} data-testid="header-preferences-error">
              <AlertTitle>{failure.code === 'revision_conflict' ? t('preferences.conflictTitle') : t('preferences.notSaved')}</AlertTitle>
              <AlertDescription>
                {failure.code === 'revision_conflict' ? t('preferences.conflictBody') : failure.message}
              </AlertDescription>
              <AlertAction>
                <Button size="sm" variant="ghost" onClick={() => setFailure(null)}>{t('preferences.dismiss')}</Button>
              </AlertAction>
            </Alert>
          </div>
        )}
      </header>

      <div className="mx-auto grid max-w-7xl gap-8 px-5 py-8 sm:px-8 lg:grid-cols-[160px_minmax(0,1fr)] lg:gap-10 lg:py-10">
        <aside>
          <nav aria-label={t('nav.label')} className="flex flex-wrap gap-2 lg:sticky lg:top-8 lg:flex-col lg:gap-1">
            <a className={buttonVariants({ variant: 'secondary', className: 'justify-start' })} href="#workspace">
              <LayoutDashboardIcon data-icon="inline-start" aria-hidden="true" />{t('nav.workspace')}
            </a>
            <a className={buttonVariants({ variant: 'ghost', className: 'justify-start' })} href="#runtime">
              <ServerIcon data-icon="inline-start" aria-hidden="true" />{t('nav.runtime')}
            </a>
            <a className={buttonVariants({ variant: 'ghost', className: 'justify-start' })} href="#capabilities">
              <ListChecksIcon data-icon="inline-start" aria-hidden="true" />{t('nav.capabilities')}
            </a>
          </nav>
        </aside>

        <main id="main" className="flex min-w-0 flex-col gap-7">
          <section id="workspace" aria-labelledby="workspace-title" className="flex scroll-mt-6 flex-col gap-3">
            <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-widest text-primary">
              <FlaskConicalIcon aria-hidden="true" className="size-3.5" />{t('hero.eyebrow')}
            </div>
            <h1 id="workspace-title" className="text-3xl font-semibold tracking-tight sm:text-4xl">{t('hero.title')}</h1>
            <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground sm:text-base">
              {t('hero.intro')}
            </p>
          </section>

          <DocumentWorkspace preferences={preferences} />

          <div className="grid items-start gap-5 md:grid-cols-2">
            <RuntimeCard state={state} refresh={refresh} />
            <Card size="sm">
              <CardHeader>
                <CardTitle><h2>{t('terminal.title')}</h2></CardTitle>
                <CardDescription>{t('terminal.description')}</CardDescription>
                <CardAction><TerminalIcon aria-hidden="true" className="size-4" /></CardAction>
              </CardHeader>
              <CardContent>
                <code className="block break-words rounded-md bg-muted p-3 font-mono text-xs leading-relaxed">cargo run -p chemifree-cli -- documents list</code>
              </CardContent>
              <CardFooter><p className="text-xs text-muted-foreground">{t('terminal.note')}</p></CardFooter>
            </Card>
          </div>

          <CapabilitiesCard state={state} />

          <footer className="flex flex-wrap items-center justify-between gap-3 pb-2 text-xs text-muted-foreground">
            <p>{t('footer.authored')}</p>
            <p>{t('footer.version')}</p>
          </footer>
        </main>
      </div>
    </div>
  )
}

/** The page. Its preferences and language are read once here, so the header, the workspace and the sections share them. */
function App() {
  const runtime = useRuntime()
  const preferences = usePreferences()
  // Before the preferences are read, or when they cannot be read, the page follows the browser.
  const stored = preferences.state.kind === 'ready' ? (preferences.state.preferences.ui.language ?? 'system') : 'system'
  const language = resolveLanguage(stored, navigator.languages)

  useEffect(() => {
    document.documentElement.lang = language
  }, [language])

  return (
      <I18nContext value={language}>
        <Shell state={runtime.state} refresh={runtime.refresh} preferences={preferences} />
      </I18nContext>
  )
}

export default App
