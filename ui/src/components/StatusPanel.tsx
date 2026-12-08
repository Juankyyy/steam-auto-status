import { useEffect, useState } from 'react'
import { useAutoAnimate } from '@formkit/auto-animate/react'
import { CalendarDays, ChevronRight, Moon } from 'lucide-react'
import { Link } from 'react-router'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Countdown } from '@/components/Countdown'
import { StatusOrb } from '@/components/StatusOrb'
import { useAppSuspended } from '@/lib/app-suspended'
import { formatClock, formatClockAt, type Translate } from '@/lib/i18n'
import { useI18n } from '@/lib/i18n-context'
import { DAY_ORDER, formatDayRange, scheduleTargetKey, windowCrossesMidnight } from '@/lib/schedule'
import { steamStatus } from '@/lib/status'
import { cmd, openSteam, type AppState } from '@/lib/tauri'
import { useModeHeightTransition } from '@/lib/use-mode-height-transition'
import { cn } from '@/lib/utils'

/** Maps the core state to the label shown next to the orb. */
function statusText(state: AppState | null, t: Translate): string {
  if (!state) return t('common.loading')
  if (!state.steamRunning) return t('steamClient.closed')
  if (state.steamStarting) return t('steamClient.starting')
  if (state.persona === 'online') return t('common.online')
  if (state.persona === 'invisible') return t('common.invisible')
  if (state.paused) return t('status.pausedTitle')
  return t('status.waiting')
}

function statusSubtitle(state: AppState | null, t: Translate, lang: 'es' | 'en'): string {
  if (!state) return ''
  if (!state.steamRunning) return t('status.steamClosedBody')
  if (state.steamStarting) return t('status.steamStarting')
  if (state.paused && !state.persona) return t('status.pausedBody')
  if (state.lastAppliedAt) {
    return t('status.lastApplied', {
      state: t(state.persona === 'online' ? 'common.online' : 'common.invisible'),
      time: formatClockAt(state.lastAppliedAt, lang),
    })
  }
  return t('status.waiting')
}

export function StatusPanel({ state }: { state: AppState | null }) {
  const { t, lang } = useI18n()
  const suspended = useAppSuspended()
  const [now, setNow] = useState(() => Date.now())
  const [badgesRef] = useAutoAnimate<HTMLDivElement>({ duration: 220, easing: 'ease-out' })
  const [alertsRef] = useAutoAnimate<HTMLDivElement>({ duration: 220, easing: 'ease-out' })

  // The countdown only ticks while the panel is visible: a suspended window would keep
  // waking the renderer every second for nothing. Resuming refreshes it immediately.
  useEffect(() => {
    if (suspended) return
    const tick = () => setNow(Date.now())
    // Refresh as soon as the panel comes back, without waiting for the first interval.
    const first = setTimeout(tick, 0)
    const interval = setInterval(tick, 1000)
    return () => {
      clearTimeout(first)
      clearInterval(interval)
    }
  }, [suspended])

  const next = state?.nextTransition ?? null
  const cfg = state?.config ?? null
  const manualExpiresAt = cfg?.manualExpiresAt ?? null
  // A hold whose expiry just passed counts as schedule again even before the core's
  // next tick clears it; until then the countdown below would show a stale target.
  const manual =
    cfg?.manualPersona != null && (manualExpiresAt === null || manualExpiresAt > now)
  // While a manual hold runs, the countdown targets its expiry (which the core still
  // honours while paused); otherwise it targets the next scheduled change.
  const countdownTarget = manual
    ? manualExpiresAt
    : !state?.paused
      ? (next?.at ?? null)
      : null
  const countdownMs = countdownTarget !== null ? countdownTarget - now : null
  const { cardRef, contentRef } = useModeHeightTransition(manual, suspended)
  const orb = steamStatus(state)
  const label = statusText(state, t)
  // The label is composed here (not in the core) so it follows the UI language and
  // time format, and the "no schedule" case is a real state check, not a string match.
  const nextLabel = !state
    ? '—'
    : manual
      ? manualExpiresAt !== null
        ? t('manual.untilAt', { time: formatClockAt(manualExpiresAt, lang) })
        : t('manual.scheduleOnHold')
      : next
        ? t('status.nextAt', {
            state: t(next.to === 'online' ? 'common.online' : 'common.invisible'),
            time: formatClockAt(next.at, lang),
          })
        : state.inWindow
          ? t('status.noNextChange')
          : t('common.noSchedule')

  return (
    <Card ref={cardRef} className="relative shrink-0 overflow-hidden" data-status={orb}>
      <CardContent ref={contentRef} className="relative z-10 flex shrink-0 flex-col gap-5 p-6">
        <div className="flex flex-wrap items-center gap-5">
          <StatusOrb status={orb} />
          <div key={label} className="status-swap min-w-40">
            <div className="text-3xl font-semibold tracking-tight">{label}</div>
            <div className="text-sm text-muted-foreground">{statusSubtitle(state, t, lang)}</div>
          </div>
          <div key={manual ? 'manual' : 'schedule'} className="status-swap ml-auto text-right">
            <div className="text-xs uppercase tracking-wide text-muted-foreground">
              {t(manual ? 'status.scheduleLabel' : 'status.nextChange')}
            </div>
            <div className="text-sm font-medium">{nextLabel}</div>
            {countdownMs !== null && (
              <div className="flex items-baseline justify-end gap-1.5 text-2xl font-semibold tabular-nums text-muted-foreground">
                {countdownMs > 0 ? (
                  <>
                    <span className="text-sm font-medium text-muted-foreground/80">{t('status.in')}</span>
                    <Countdown ms={countdownMs} />
                  </>
                ) : (
                  t('status.now')
                )}
              </div>
            )}
          </div>
        </div>

        <div ref={badgesRef} className="flex flex-wrap items-center gap-2">
          {!manual && state?.paused && <Badge variant="secondary">{t('status.paused')}</Badge>}
          {!manual && !state?.paused && state?.inWindow && (
            <Badge variant="outline" className="border-status-online/40 text-status-online">
              {t('status.inWindow')}
            </Badge>
          )}
          {!manual && !state?.paused && state && !state.inWindow && (
            <Badge variant="outline" className="border-status-invisible/40 text-status-invisible">
              {t('status.outOfWindow')}
            </Badge>
          )}
          {state?.forced && (
            <Badge variant="outline" className="border-sky-500/40 text-sky-400">
              {t('status.forcedUntil', {
                state: t(state.forced.persona === 'online' ? 'common.online' : 'common.invisible'),
                time: formatClockAt(state.forced.until, lang),
              })}
            </Badge>
          )}
        </div>

        {cfg && (
          <section aria-labelledby="status-schedule-title" className="space-y-2.5 border-t border-border/60 pt-3">
            <h2 id="status-schedule-title" className="flex items-center gap-2 text-sm font-medium">
              <CalendarDays aria-hidden="true" className="size-4 text-muted-foreground" />
              {t('status.scheduleTitle')}
            </h2>
            {cfg.windows.length === 0 ? (
              <p className="text-xs text-muted-foreground">{t('common.noSchedule')}</p>
            ) : (
              <ul role="list" className="grid gap-1.5">
                {cfg.windows.map((window, index) => (
                  <li key={index}>
                    <Link
                      to={`/settings?schedule=${encodeURIComponent(scheduleTargetKey(window, index))}`}
                      className="group relative grid items-center gap-x-4 gap-y-2 rounded-lg bg-muted/65 py-2.5 pr-9 pl-3 outline-none transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring sm:grid-cols-[minmax(0,1fr)_auto]"
                    >
                      <div>
                        <p className="text-sm font-semibold">{formatDayRange(window.days, t)}</p>
                        <p className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground tabular-nums">
                          {window.allDay
                            ? t('schedule.allDay')
                            : t('status.scheduleTimeRange', {
                                from: formatClock(window.from, lang),
                                until: formatClock(window.until, lang),
                              })}
                          {!window.allDay && windowCrossesMidnight(window.from, window.until) && (
                            <span className="inline-flex items-center gap-1">
                              <Moon aria-hidden="true" className="size-3" />
                              {t('status.scheduleNextDay')}
                            </span>
                          )}
                        </p>
                      </div>
                      <div aria-hidden="true" className="grid grid-cols-7 gap-1 sm:w-60">
                        {DAY_ORDER.map((day) => (
                          <span
                            key={day}
                            className={cn(
                              'grid min-h-6 place-items-center rounded-sm text-[10px]',
                              window.days.includes(day)
                                ? 'bg-status-online/15 font-semibold text-status-online'
                                : 'bg-card text-muted-foreground',
                            )}
                          >
                            {t(`day.${day}`)}
                          </span>
                        ))}
                      </div>
                      <ChevronRight
                        aria-hidden="true"
                        className="absolute top-1/2 right-3 size-4 -translate-y-1/2 text-muted-foreground group-hover:text-foreground"
                      />
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}

        <div ref={alertsRef} className="grid gap-3 empty:hidden">
          {state && !state.steamRunning && (
            <Alert variant="destructive">
              <AlertTitle>{t('status.steamClosedTitle')}</AlertTitle>
              <AlertDescription className="flex flex-wrap items-center justify-between gap-3">
                <span>{t('status.steamClosedBody')}</span>
                <Button size="sm" variant="outline" onClick={() => void openSteam()}>
                  {t('steamClient.open')}
                </Button>
              </AlertDescription>
            </Alert>
          )}

          {state?.steamStarting && (
            <Alert>
              <AlertTitle>{t('steamClient.starting')}</AlertTitle>
              <AlertDescription>{t('status.steamStarting')}</AlertDescription>
            </Alert>
          )}

          {state?.lastApplyError && (
            <Alert variant="destructive">
              <AlertTitle>{t('status.applyError')}</AlertTitle>
              <AlertDescription className="flex flex-wrap items-center justify-between gap-3">
                <span>
                  {state.presenceDispatchStalled ? t('status.dispatchStalled') : state.lastApplyError}
                </span>
                <Button size="sm" variant="outline" onClick={() => void cmd('reapply')}>
                  {t('steamClient.reapply')}
                </Button>
              </AlertDescription>
            </Alert>
          )}
        </div>
      </CardContent>
    </Card>
  )
}
