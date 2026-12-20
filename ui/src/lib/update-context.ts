import { createContext, useContext } from 'react'
import type { UpdateRelease } from '@/lib/tauri'

export type UpdateCheckStatus = 'idle' | 'checking' | 'current' | 'error'

interface UpdateContextValue {
  available: UpdateRelease | null
  checkStatus: UpdateCheckStatus
  check: () => Promise<void>
  showDetails: () => void
}

export const UpdateContext = createContext<UpdateContextValue>({
  available: null,
  checkStatus: 'idle',
  check: async () => {},
  showDetails: () => {},
})

export function useUpdates() {
  return useContext(UpdateContext)
}
