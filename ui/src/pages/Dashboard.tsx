import { ManualPresenceCard } from '@/components/ManualPresenceCard'
import { StatusPanel } from '@/components/StatusPanel'
import { useAppContext } from '@/lib/app-context'

/** Dashboard module: current client status and schedule summary. */
export function Dashboard() {
  const { state } = useAppContext()

  return (
    <div className="flex flex-1 flex-col gap-3">
      <StatusPanel state={state} />
      <ManualPresenceCard state={state} />
    </div>
  )
}
