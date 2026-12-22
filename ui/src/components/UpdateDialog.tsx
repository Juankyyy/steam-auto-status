import { useRef, useState } from 'react'
import { ArrowDownToLine, ArrowRight, CloudDownload, ExternalLink, RotateCw } from 'lucide-react'
import Markdown from 'react-markdown'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { useI18n } from '@/lib/i18n-context'
import { openUrl, REPO_URL, type UpdateInstallation, type UpdateRelease } from '@/lib/tauri'

interface UpdateDialogProps {
  release: UpdateRelease
  open: boolean
  progress: UpdateInstallation | null
  installError: boolean
  versionChanged: boolean
  onInstall: () => void
  onClose: () => void
}

const noteElements = ['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'ul', 'ol', 'li', 'strong', 'em', 'code', 'pre', 'blockquote', 'hr', 'br']

export default function UpdateDialog({
  release, open, progress, installError, versionChanged, onInstall, onClose,
}: UpdateDialogProps) {
  const { t } = useI18n()
  const titleRef = useRef<HTMLHeadingElement>(null)
  const [linkError, setLinkError] = useState(false)
  const { version, title, notes, canInstall } = release
  const busy = progress !== null
  const downloadPercent = progress?.phase === 'downloading' ? progress.percent : null
  const progressText = progress && t(
    progress.phase === 'installing' ? 'updates.installing' :
      progress.phase === 'downloading' ? 'updates.downloading' : 'updates.preparing',
    { version: progress.version },
  )
  const releaseUrl = `${REPO_URL}/releases/tag/v${version}`
  const downloadUrl = `${REPO_URL}/releases/download/v${version}/steam-auto-status_${version}_x64-setup.exe`

  async function openLink(url: string, closeAfterOpen = false) {
    setLinkError(false)
    try {
      await openUrl(url)
      if (closeAfterOpen) onClose()
    } catch (error) {
      console.error('Failed to open the update link:', error)
      setLinkError(true)
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => {
      if (!next && !busy) {
        setLinkError(false)
        onClose()
      }
    }}>
      <DialogContent
        closeLabel={t('common.close')}
        showClose={!busy}
        className="max-h-[calc(100dvh-5rem)] grid-rows-[auto_minmax(0,1fr)_auto] gap-4 p-5 sm:max-w-2xl"
        initialFocus={titleRef}
      >
        <DialogHeader className="pr-8">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
            <DialogTitle ref={titleRef} tabIndex={-1} className="flex items-center gap-2.5 text-lg outline-none">
              <CloudDownload className="size-5 text-primary" aria-hidden />
              {t('updates.title')}
            </DialogTitle>
            <span className="flex items-center gap-2 whitespace-nowrap font-mono text-sm">
              <span className="sr-only">{t('updates.installedVersion', { version: __APP_VERSION__ })}</span>
              <span className="text-muted-foreground" aria-hidden>v{__APP_VERSION__}</span>
              <ArrowRight className="size-3.5 text-muted-foreground" aria-hidden />
              <span className="sr-only">{t('updates.newVersion', { version })}</span>
              <span className="font-medium text-primary" aria-hidden>v{version}</span>
            </span>
          </div>
          <DialogDescription>
            {t(canInstall ? 'updates.restartHint' : 'updates.installHint')}
          </DialogDescription>
        </DialogHeader>

        <section
          aria-label={t('updates.notes')}
          tabIndex={0}
          className="max-h-[400px] overflow-y-auto overscroll-contain rounded-lg border border-border bg-muted/30 px-4 py-3 focus-visible:ring-2 focus-visible:ring-ring/50"
        >
          <h2 className="text-sm font-semibold wrap-anywhere">{title.trim() || t('updates.notes')}</h2>
          {notes.trim() ? (
            <div className="mt-2 space-y-2 text-sm leading-relaxed wrap-anywhere [&_blockquote]:border-l-2 [&_blockquote]:border-border [&_blockquote]:pl-3 [&_code]:font-mono [&_li+li]:mt-1 [&_ol]:list-decimal [&_ol]:pl-5 [&_pre]:overflow-x-auto [&_ul]:list-disc [&_ul]:pl-5 [&_:is(h1,h2,h3,h4,h5,h6)]:mt-3 [&_:is(h1,h2,h3,h4,h5,h6)]:text-xs [&_:is(h1,h2,h3,h4,h5,h6)]:font-medium [&_:is(h1,h2,h3,h4,h5,h6)]:text-muted-foreground">
              <Markdown skipHtml allowedElements={noteElements} unwrapDisallowed>{notes}</Markdown>
            </div>
          ) : <p className="mt-2 text-muted-foreground">{t('updates.noNotes')}</p>}
        </section>

        <DialogFooter className="justify-between">
          {progress && (
            <div className="w-full space-y-1.5 text-sm">
              <p role="status">{progressText}</p>
              {progress.phase === 'downloading' && (
                <progress
                  aria-label={t('updates.downloadProgress')}
                  className="block h-2 w-full accent-primary"
                  max={100}
                  value={downloadPercent ?? undefined}
                />
              )}
            </div>
          )}
          {!busy && installError && <p role="alert" className="w-full text-sm text-destructive">{t('updates.installError')}</p>}
          {versionChanged && <p role="status" className="w-full text-sm">{t('updates.versionChanged')}</p>}
          {!busy && linkError && <p role="alert" className="w-full text-sm text-destructive">{t('updates.linkError')}</p>}
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => void openLink(releaseUrl)}>
            <ExternalLink />
            {t('updates.viewOnGitHub')}
          </Button>
          <div className="ml-auto flex flex-wrap justify-end gap-2">
            <DialogClose render={<Button variant="outline" size="sm" disabled={busy} />}>
              {t('updates.later')}
            </DialogClose>
            <Button variant={canInstall ? 'outline' : 'default'} size="sm" disabled={busy} onClick={() => void openLink(downloadUrl, true)}>
              <ArrowDownToLine />
              {t('updates.download')}
            </Button>
            {canInstall && (
              <Button size="sm" disabled={busy} onClick={onInstall}>
                <RotateCw />
                {t(installError && !busy ? 'updates.retryInstall' : 'updates.installAndRestart')}
              </Button>
            )}
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
