import { ManualPresenceCard } from '@/components/ManualPresenceCard'
import { StatusPanel } from '@/components/StatusPanel'
import { useAppContext } from '@/lib/app-context'

/** Dashboard module: current client status and schedule summary. */
export function Dashboard() {
  const { state } = useAppContext()

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-1 flex-col">
      <StatusPanel state={state} />
      <ManualPresenceCard state={state} />
    </div>
  )
}
