import { useEffect, useState } from 'react'
import { Gamepad2, UserRound } from 'lucide-react'
import { useAppSuspended } from '@/lib/app-suspended'
import { useI18n } from '@/lib/i18n-context'
import { getSteamProfile, type AppState, type SteamProfile } from '@/lib/tauri'
import { cn } from '@/lib/utils'

type SessionStatus = 'loading' | 'closed' | 'starting' | 'open' | 'detected'

const statusColors: Record<SessionStatus, string> = {
  loading: 'text-muted-foreground',
  closed: 'text-status-closed',
  starting: 'text-status-starting',
  open: 'text-muted-foreground',
  detected: 'text-status-online',
}

function ProfileAvatar({ src, sessionDetected }: { src: string | null; sessionDetected: boolean }) {
  const [failedSrc, setFailedSrc] = useState<string | null>(null)
  const Icon = sessionDetected ? UserRound : Gamepad2

  return (
    <div className="grid size-9 shrink-0 place-items-center overflow-hidden rounded-full bg-muted text-muted-foreground">
      {src && src !== failedSrc ? (
        <img alt="" src={src} onError={() => setFailedSrc(src)} className="size-full object-cover" />
      ) : (
        <Icon className="size-4" aria-hidden="true" />
      )}
    </div>
  )
}

export function SteamProfileCard({ state }: { state: AppState | null }) {
  const suspended = useAppSuspended()

  if (!state) return <ProfileCard status="loading" />
  if (!state.steamRunning) return <ProfileCard status="closed" />
  if (state.steamStarting) return <ProfileCard status="starting" />
  return suspended ? <ProfileCard status="open" /> : <ActiveClientCard />
}

function ActiveClientCard() {
  const [profile, setProfile] = useState<SteamProfile | null>(null)

  useEffect(() => {
    let disposed = false
    let timer: number | undefined

    async function refresh() {
      const next = await getSteamProfile().catch(() => null)
      if (disposed) return
      setProfile((previous) =>
        previous?.name === next?.name && previous?.avatarUrl === next?.avatarUrl ? previous : next,
      )
      timer = window.setTimeout(() => void refresh(), 10_000)
    }

    void refresh()
    return () => {
      disposed = true
      window.clearTimeout(timer)
    }
  }, [])

  return <ProfileCard status={profile ? 'detected' : 'open'} profile={profile} />
}

function ProfileCard({
  status,
  profile,
}: {
  status: SessionStatus
  profile?: SteamProfile | null
}) {
  const { t } = useI18n()
  const labels: Record<SessionStatus, string> = {
    loading: t('common.loading'),
    closed: t('steamClient.closed'),
    starting: t('steamClient.starting'),
    open: t('steamClient.sessionUnknown'),
    detected: t('steamClient.sessionDetected'),
  }
  const name = profile?.name ?? (status === 'open' ? t('steamClient.running') : 'Steam')
  const avatar = profile?.avatarUrl ?? null

  return (
    <div
      className="flex w-56 max-w-full items-center gap-2.5 rounded-xl border border-border/70 bg-card/80 py-1.5 pr-3 pl-1.5 shadow-sm"
      aria-live="polite"
    >
      <ProfileAvatar src={avatar} sessionDetected={status === 'detected'} />
      <div className="min-w-0">
        <bdi className="block truncate text-sm leading-tight font-semibold" title={name}>
          {name}
        </bdi>
        <div className={cn('flex items-center gap-1.5 text-xs leading-tight', statusColors[status])}>
          <span className="size-1.5 shrink-0 rounded-full bg-current" aria-hidden="true" />
          <span className="truncate" title={labels[status]}>
            {labels[status]}
          </span>
        </div>
      </div>
    </div>
  )
}
