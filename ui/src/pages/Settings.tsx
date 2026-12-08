import { useEffect, useState } from 'react'
import { useLocation } from 'react-router'
import { AboutSettings } from '@/components/settings/AboutSettings'
import { AppearanceSettings } from '@/components/settings/AppearanceSettings'
import { AppSettings } from '@/components/settings/AppSettings'
import { DataSettings } from '@/components/settings/DataSettings'
import { ScheduleSettings } from '@/components/settings/ScheduleSettings'
import { SettingsNav, type SettingsSectionId } from '@/components/settings/SettingsNav'
import { SteamClientSettings } from '@/components/settings/SteamClientSettings'
import { useAppContext } from '@/lib/app-context'

/**
 * Settings module: one section at a time.
 *
 * The active section is local state. A dashboard schedule link starts a fresh
 * visit so it can reveal its card even when Settings is already open.
 */
export function Settings() {
  const location = useLocation()
  const targetSchedule = new URLSearchParams(location.search).get('schedule')

  return (
    <SettingsSections
      key={targetSchedule === null ? 'settings' : location.key}
      targetSchedule={targetSchedule}
    />
  )
}

function SettingsSections({ targetSchedule }: { targetSchedule: string | null }) {
  const { state } = useAppContext()
  const [selectedSection, setSection] = useState<SettingsSectionId | null>(null)
  const section = selectedSection ?? 'schedule'
  const activeTarget = selectedSection === null ? targetSchedule : null

  // Reset the scroll on section changes, including when leaving a targeted schedule.
  useEffect(() => {
    document.querySelector('main')?.scrollTo({ top: 0 })
  }, [section, activeTarget])

  return (
    <div className="mx-auto grid w-full max-w-4xl gap-5 min-[700px]:grid-cols-[180px_minmax(0,1fr)] min-[700px]:items-start min-[700px]:gap-6">
      <aside>
        <SettingsNav active={section} onChange={setSection} />
      </aside>

      <div className="min-w-0 max-w-2xl">
        <div key={section} className="page-enter">
          {section === 'schedule' && (
            <ScheduleSettings state={state} targetSchedule={activeTarget} />
          )}
          {section === 'steam' && <SteamClientSettings state={state} />}
          {section === 'app' && <AppSettings state={state} />}
          {section === 'appearance' && <AppearanceSettings state={state} />}
          {section === 'data' && <DataSettings state={state} />}
          {section === 'about' && <AboutSettings />}
        </div>
      </div>
    </div>
  )
}
