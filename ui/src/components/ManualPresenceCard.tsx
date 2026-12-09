import { Check, Eye, EyeOff, RotateCcw } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip'
import { useAppSuspended } from '@/lib/app-suspended'
import { formatClockAt } from '@/lib/i18n'
import { useI18n } from '@/lib/i18n-context'
import { cmd, type AppState, type Persona } from '@/lib/tauri'

const options = [
  {
    persona: 'online',
    label: 'manual.online',
    Icon: Eye,
    tone: 'text-status-online bg-status-online/12',
    selected: 'aria-pressed:border-status-online/60 aria-pressed:bg-status-online/10',
  },
  {
    persona: 'invisible',
    label: 'manual.invisible',
    Icon: EyeOff,
    tone: 'text-status-invisible bg-status-invisible/12',
    selected: 'aria-pressed:border-status-invisible/60 aria-pressed:bg-status-invisible/10',
  },
] as const

export function ManualPresenceCard({ state }: { state: AppState | null }) {
  const { t, lang } = useI18n()
  const suspended = useAppSuspended()
  const heading = useRef<HTMLHeadingElement>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<'presence' | 'schedule' | null>(null)
  const [now, setNow] = useState(() => Date.now())
  const manualExpiresAt = state?.config.manualExpiresAt ?? null
  // Tick only while a hold with expiry is running, so this card drops the manual mode
  // when it expires instead of waiting for the core's next state push (the status card
  // already follows the same local clock). A suspended window keeps the timer off.
  useEffect(() => {
    if (suspended || manualExpiresAt === null) return
    const tick = () => setNow(Date.now())
    tick()
    const interval = setInterval(tick, 1000)
    return () => clearInterval(interval)
  }, [suspended, manualExpiresAt])
  const manualPersona = state?.config.manualPersona ?? null
  const manual =
    manualPersona !== null && (manualExpiresAt === null || manualExpiresAt > now)
      ? manualPersona
      : null
  const ready = state?.steamRunning && !state.steamStarting
  const mode = state?.forced
    ? 'manual.temporary'
    : manual
      ? 'manual.mode'
      : state?.paused
        ? 'status.paused'
        : 'manual.auto'
  const scheduledPersona =
    state && !state.paused && !state.forced ? (state.inWindow ? 'online' : 'invisible') : null

  async function changePresence(persona: Persona | null) {
    if (pending) return
    setPending(true)
    setError(null)
    try {
      await cmd('setManualPresence', { state: persona })
      if (persona === null) heading.current?.focus()
    } catch {
      setError(persona === null ? 'schedule' : 'presence')
    } finally {
      setPending(false)
    }
  }

  return (
    <>
      <Card className="mt-3 shrink-0 gap-3 px-1">
        <CardHeader className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h2
              ref={heading}
              tabIndex={-1}
              className="rounded-sm font-heading text-base font-medium focus-visible:outline-ring"
              id="manual-presence-title"
            >
              {t('manual.title')}
            </h2>
            <CardDescription>{t('manual.description')}</CardDescription>
          </div>
          {state && (
            <Badge
              variant="outline"
              className={manual ? 'border-ring/40 bg-muted text-foreground' : 'text-muted-foreground'}
              role="status"
            >
              <span aria-hidden="true" className="size-1.5 rounded-full bg-current" />
              {t(mode)}
              {manual && state.forced && (
                <span className="sr-only">
                  {t('manual.afterTemporary', {
                    state: t(manual === 'online' ? 'common.online' : 'common.invisible'),
                  })}
                </span>
              )}
            </Badge>
          )}
        </CardHeader>
        <CardContent>
          <div
            role="group"
            aria-labelledby="manual-presence-title"
            className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,12rem),1fr))] gap-2"
          >
            {options.map(({ persona, label, Icon, tone, selected }) => {
              const active = manual === persona && !state?.forced
              const scheduleBlocked = Boolean(ready && persona === scheduledPersona)
              const button = (
                <Button
                  key={persona}
                  type="button"
                  variant="outline"
                  className={`h-auto min-h-12 scroll-mb-16 justify-start gap-2.5 px-2.5 py-2 text-left whitespace-normal enabled:not-aria-disabled:cursor-pointer motion-reduce:transition-none ${selected} ${scheduleBlocked ? 'w-full' : ''}`}
                  aria-pressed={active}
                  aria-disabled={pending || undefined}
                  disabled={!ready || persona === scheduledPersona}
                  onClick={() => void changePresence(persona)}
                >
                  <span aria-hidden="true" className={`grid size-7 shrink-0 place-items-center rounded-md ${tone}`}>
                    <Icon />
                  </span>
                  <span className="flex-1">{t(label)}</span>
                  <Check aria-hidden="true" className={active ? 'visible' : 'invisible'} />
                </Button>
              )

              // A native disabled button receives neither hover nor focus, so the tooltip
              // trigger is a focusable wrapper around it. The button stays disabled.
              if (!scheduleBlocked) return button

              // skipDelayDuration is provider-level: this local provider disables Radix's
              // 300 ms grace period so every re-entry waits the full 600 ms delay.
              const disabledReason = t(
                manual ? 'manual.disabledByScheduleManual' : 'manual.disabledBySchedule',
              )
              return (
                <TooltipProvider key={persona} skipDelayDuration={0}>
                  <Tooltip delayDuration={600}>
                    <TooltipTrigger asChild>
                      <span
                        tabIndex={0}
                        aria-label={`${t(label)}: ${disabledReason}`}
                        className="min-w-0 rounded-lg outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                      >
                        {button}
                      </span>
                    </TooltipTrigger>
                    <TooltipContent side="top" sideOffset={8}>
                      {disabledReason}
                    </TooltipContent>
                  </Tooltip>
                </TooltipProvider>
              )
            })}
          </div>
          {manual && !state?.forced && manualExpiresAt !== null && (
            <p className="mt-2 text-xs text-muted-foreground">
              {t(state?.paused ? 'manual.holdUntilPaused' : 'manual.holdUntil', {
                time: formatClockAt(manualExpiresAt, lang),
              })}
            </p>
          )}
          {error === 'presence' && (
            <p role="alert" className="mt-2 text-sm text-destructive">
              {t('manual.error')}
            </p>
          )}
        </CardContent>
      </Card>
      <div
        data-active={manual !== null}
        inert={manual === null}
        className="return-to-schedule pointer-events-none sticky bottom-3 z-20 mt-auto grid shrink-0"
      >
        <div className="min-h-0 overflow-clip [overflow-clip-margin:8px]">
          <div className="flex flex-wrap items-center justify-end gap-2 pt-3">
            {error === 'schedule' && (
              <p role="alert" className="rounded-lg bg-card px-3 py-2 text-sm text-destructive shadow-md">
                {t('manual.error')}
              </p>
            )}
            <Button
              type="button"
              variant="outline"
              className="pointer-events-auto h-auto min-h-11 max-w-full gap-2 rounded-full border-ring/50 bg-card py-1.5 pr-4 pl-1.5 text-start whitespace-normal shadow-md hover:border-ring hover:bg-muted enabled:not-aria-disabled:cursor-pointer aria-disabled:opacity-70 motion-reduce:transition-none dark:border-ring/50 dark:bg-card dark:hover:border-ring dark:hover:bg-muted"
              aria-disabled={pending || undefined}
              onClick={() => void changePresence(null)}
            >
              <span className="grid size-7 shrink-0 place-items-center rounded-full bg-primary text-primary-foreground">
                <RotateCcw aria-hidden="true" />
              </span>
              {t('manual.return')}
            </Button>
          </div>
        </div>
      </div>
    </>
  )
}
