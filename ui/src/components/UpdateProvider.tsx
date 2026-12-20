import { lazy, Suspense, useEffect, useRef, useState, type ReactNode } from 'react'
import {
  checkForUpdates,
  dismissUpdate,
  getUpdateState,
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
  const checking = useRef(false)
  const latestSnapshot = useRef<UpdateSnapshot | null>(null)
  const available = snapshot?.available ?? null

  function receive(next: UpdateSnapshot) {
    // IPC command replies and events may be delivered in a different order.
    const previous = latestSnapshot.current
    if (previous && next.revision <= previous.revision) return
    latestSnapshot.current = next
    setSnapshot(next)
    if (next.available && next.available.version !== previous?.available?.version) {
      setCheckStatus((status) => status === 'error' ? 'idle' : status)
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

  function close(version: string) {
    setManualVersion((current) => current === version ? null : current)
    setClosedVersion(version)
    void dismissUpdate(version).then(receive).catch((error) => {
      console.error('Failed to dismiss update:', error)
    })
  }

  const open = available !== null && (
    manualVersion === available.version || (snapshot?.prompt && closedVersion !== available.version)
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
            onClose={() => close(available.version)}
          />
        </Suspense>
      )}
    </UpdateContext.Provider>
  )
}
