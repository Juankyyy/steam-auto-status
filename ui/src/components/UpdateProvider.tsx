import { lazy, Suspense, useEffect, useRef, useState, type ReactNode } from 'react'
import {
  checkForUpdates,
  dismissUpdate,
  getUpdateState,
  installUpdate,
  isTauri,
  onUpdateState,
  type UpdateSnapshot,
} from '@/lib/tauri'
import { UpdateContext, type UpdateCheckStatus } from '@/lib/update-context'

const UpdateDialog = lazy(() => import('@/components/UpdateDialog'))

export function UpdateProvider({ children }: { children: ReactNode }) {
  return isTauri ? <DesktopUpdates>{children}</DesktopUpdates> : children
}

function DesktopUpdates({ children }: { children: ReactNode }) {
  const [snapshot, setSnapshot] = useState<UpdateSnapshot | null>(null)
  const [manualVersion, setManualVersion] = useState<string | null>(null)
  const [closedVersion, setClosedVersion] = useState<string | null>(null)
  const [checkStatus, setCheckStatus] = useState<UpdateCheckStatus>('idle')
  const [startingVersion, setStartingVersion] = useState<string | null>(null)
  const [installErrorVersion, setInstallErrorVersion] = useState<string | null>(null)
  const [changedVersion, setChangedVersion] = useState<string | null>(null)
  const checking = useRef(false)
  const installing = useRef(false)
  const latestSnapshot = useRef<UpdateSnapshot | null>(null)
  const available = snapshot?.available ?? null
  const installation = snapshot?.installation
  const activeInstallation = installation?.phase !== 'failed' ? installation : null
  const progress = activeInstallation ?? (startingVersion
    ? { version: startingVersion, phase: 'checking' as const, percent: null }
    : null)

  function receive(next: UpdateSnapshot) {
    // IPC command replies and events may be delivered in a different order.
    const previous = latestSnapshot.current
    if (previous && next.revision <= previous.revision) return
    latestSnapshot.current = next
    setSnapshot(next)
    if (next.available && next.available.version !== previous?.available?.version) {
      setCheckStatus((status) => status === 'error' ? 'idle' : status)
    }
    const attempted = previous?.installation
    if (attempted && attempted.phase !== 'failed' && !next.installation &&
      next.available && next.available.version !== attempted.version) {
      setManualVersion(next.available.version)
      setChangedVersion(next.available.version)
    }
  }

  useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined
    void (async () => {
      try {
        unlisten = await onUpdateState((next) => {
          if (!disposed) receive(next)
        })
        if (disposed) {
          unlisten()
          return
        }
        const initial = await getUpdateState()
        if (!disposed) receive(initial)
      } catch (error) {
        console.error('Failed to read update state:', error)
      }
    })()
    return () => {
      disposed = true
      unlisten?.()
    }
  }, [])

  async function check() {
    if (checking.current) return
    checking.current = true
    setCheckStatus('checking')
    try {
      const result = await checkForUpdates()
      receive(result)
      const release = latestSnapshot.current?.available
      setCheckStatus(release ? 'idle' : 'current')
      setManualVersion(release?.version ?? null)
    } catch (error) {
      console.error('Update check failed:', error)
      setCheckStatus('error')
    } finally {
      checking.current = false
    }
  }

  async function install(version: string) {
    if (installing.current) return
    installing.current = true
    setStartingVersion(version)
    setInstallErrorVersion(null)
    setChangedVersion(null)
    setManualVersion(version)
    try {
      receive(await installUpdate(version))
      const latestVersion = latestSnapshot.current?.available?.version ?? null
      if (latestVersion !== version) {
        setManualVersion(latestVersion)
        setChangedVersion(latestVersion)
      }
    } catch (error) {
      console.error('Update installation failed:', error)
      setInstallErrorVersion(version)
    } finally {
      installing.current = false
      setStartingVersion(null)
    }
  }

  function close(version: string) {
    setManualVersion((current) => current === version ? null : current)
    setClosedVersion(version)
    setChangedVersion(null)
    void dismissUpdate(version).then(receive).catch((error) => {
      console.error('Failed to dismiss update:', error)
    })
  }

  const failedVersion = installation?.phase === 'failed' ? installation.version : null
  const open = available !== null && (
    progress !== null || manualVersion === available.version ||
    ((snapshot?.prompt || failedVersion === available.version) && closedVersion !== available.version)
  )

  return (
    <UpdateContext.Provider value={{
      available,
      checkStatus,
      check,
      showDetails: () => setManualVersion(available?.version ?? null),
    }}>
      {children}
      {available && (
        <Suspense fallback={null}>
          <UpdateDialog
            key={available.version}
            release={available}
            open={Boolean(open)}
            progress={progress}
            installError={installErrorVersion === available.version || failedVersion === available.version}
            versionChanged={changedVersion === available.version}
            onInstall={() => void install(available.version)}
            onClose={() => close(available.version)}
          />
        </Suspense>
      )}
    </UpdateContext.Provider>
  )
}
