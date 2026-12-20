import { Bug, Download, ExternalLink, RefreshCw } from 'lucide-react'
import logoUrl from '@/assets/logo.svg'
import spaceGroteskLicense from '@/assets/space-grotesk-OFL.txt?raw'
import { SettingsSection } from '@/components/settings/SettingsSection'
import { Button } from '@/components/ui/button'
import { useI18n } from '@/lib/i18n-context'
import { isTauri, openUrl, REPO_URL } from '@/lib/tauri'
import { useUpdates } from '@/lib/update-context'

/** Settings › About: version and links to the project. */
export function AboutSettings() {
  const { t } = useI18n()
  const { available, checkStatus, check, showDetails } = useUpdates()
  const checking = checkStatus === 'checking'

  return (
    <SettingsSection
      title={t('settings.about.title')}
      description={`Steam Auto Status v${__APP_VERSION__}`}
    >
      <div className="flex items-start gap-3">
        <img src={logoUrl} alt="" aria-hidden className="size-10 shrink-0" />
        <p className="text-xs leading-relaxed text-muted-foreground">{t('settings.about.blurb')}</p>
      </div>

      <div className="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" onClick={() => void openUrl(REPO_URL)}>
          <ExternalLink />
          {t('settings.about.repo')}
        </Button>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void openUrl(`${REPO_URL}/releases/latest`)}
        >
          <Download />
          {t('settings.about.latest')}
        </Button>
        <Button variant="outline" size="sm" onClick={() => void openUrl(`${REPO_URL}/issues`)}>
          <Bug />
          {t('settings.about.report')}
        </Button>
      </div>

      {isTauri ? (
        <section aria-labelledby="about-updates" className="space-y-3 rounded-lg border border-border/60 bg-muted/30 p-3">
          <div>
            <h2 id="about-updates" className="text-sm font-medium">{t('updates.section')}</h2>
            <p className="text-xs leading-relaxed text-muted-foreground">{t('settings.about.updates')}</p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" disabled={checking} onClick={() => void check()}>
              <RefreshCw className={checking ? 'motion-safe:animate-spin' : undefined} />
              {t(checking ? 'updates.checking' : 'updates.check')}
            </Button>
            {available && (
              <Button variant="ghost" size="sm" disabled={checking} onClick={showDetails}>
                {t('updates.showDetails')}
              </Button>
            )}
          </div>
          <div role="status" className="space-y-1 text-xs">
            {available && (
              <p className="font-medium text-primary">{t('updates.availableVersion', { version: available.version })}</p>
            )}
            {checkStatus === 'error' && <p className="text-destructive">{t('updates.checkError')}</p>}
            {checkStatus === 'current' && !available && <p className="text-muted-foreground">{t('updates.current')}</p>}
          </div>
        </section>
      ) : (
        <p className="text-xs leading-relaxed text-muted-foreground">{t('settings.about.updates')}</p>
      )}

      <details className="rounded-md border border-border/60 bg-muted/30 px-3 py-2 text-xs">
        <summary className="cursor-pointer font-medium">{t('settings.about.fontLicense')}</summary>
        <pre className="mt-3 whitespace-pre-wrap wrap-anywhere font-mono leading-relaxed text-muted-foreground" lang="en">
          {spaceGroteskLicense}
        </pre>
      </details>
    </SettingsSection>
  )
}
