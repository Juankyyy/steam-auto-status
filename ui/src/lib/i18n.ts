import type { Language } from '@/lib/tauri'

/**
 * Lightweight i18n core, without runtime dependencies: a typed dictionary pair where `es`
 * is the source of truth for the key set — `en` must mirror it key by key or the build
 * fails. Values are templates with `{param}` placeholders, which keeps them plain and
 * readable for anyone translating or reviewing them.
 *
 * This module is pure (no React): the provider and the `useI18n` hook live in
 * `i18n-context.ts`.
 */
const es = {
  // ---------------------------------------------------------------- common
  'common.loading': 'Cargando…',
  'common.online': 'Conectado',
  'common.invisible': 'Invisible',
  'common.noSchedule': 'Sin programación',
  'common.cancel': 'Cancelar',
  'common.close': 'Cerrar',

  // ---------------------------------------------------------------- header
  'nav.dashboard': 'Panel de control',
  'nav.settings': 'Ajustes',
  'nav.dev': 'Desarrollador',
  'nav.label': 'Módulos',

  // ---------------------------------------------------------------- window controls
  'window.minimize': 'Minimizar',
  'window.maximize': 'Maximizar',
  'window.restore': 'Restaurar',
  'window.close': 'Cerrar',

  // ---------------------------------------------------------------- dashboard › status
  'status.scheduleLabel': 'Horario:',
  'status.scheduleTitle': 'Horario',
  'status.scheduleTimeRange': '{from} → {until}',
  'status.scheduleNextDay': 'Día siguiente',
  'status.noNextChange': 'Sin próximo cambio',
  'status.nextChange': 'Próximo cambio',
  'status.nextAt': '{state} a las {time}',
  'status.in': 'en',
  'status.now': 'ahora',
  'status.paused': 'Automatización en pausa',
  'status.inWindow': 'Dentro de la franja',
  'status.outOfWindow': 'Fuera de la franja',
  'status.forcedUntil': 'Forzado {state} hasta las {time}',
  'status.dispatchStalled': 'Windows sigue procesando un cambio anterior. Si no se resuelve, sal de Steam Auto Status desde la bandeja y vuelve a abrirlo.',
  'manual.title': 'Control manual',
  'manual.description': 'Cambia tu presencia en Steam al instante.',
  'manual.mode': 'Modo manual',
  'manual.auto': 'Automático',
  'manual.temporary': 'Temporal',
  'manual.afterTemporary': 'Al terminar el cambio temporal: {state}.',
  'manual.online': 'Ponerme online',
  'manual.invisible': 'Ponerme invisible',
  'manual.disabledBySchedule': 'El horario ya marca este estado, así que no hace falta cambiarlo.',
  'manual.disabledByScheduleManual':
    'El horario ya marca este estado. Usa «Volver al horario» para volver a él.',
  'manual.scheduleOnHold': 'Horario en espera',
  'manual.holdUntil': 'Tu elección se mantiene hasta las {time}; entonces vuelve el horario.',
  'manual.holdUntilPaused': 'Tu elección se mantiene hasta las {time}. La automatización seguirá en pausa.',
  'manual.untilAt': 'Manual hasta las {time}',
  'manual.return': 'Volver al horario',
  'manual.error': 'No se pudo cambiar el modo de presencia. Inténtalo de nuevo.',
  'status.waiting': 'Esperando a Steam',
  'status.pausedTitle': 'En pausa',
  'status.pausedBody': 'La app no cambiará tu estado mientras esté en pausa.',
  'status.steamClosedTitle': 'Steam no está abierto',
  'status.steamClosedBody': 'Abre Steam para que la app pueda cambiar tu estado.',
  'status.steamStarting': 'Steam está iniciando; el estado se aplicará en unos segundos.',
  'status.lastApplied': 'Último cambio: {state} a las {time}',
  'status.applyError': 'No se pudo cambiar el estado',

  // ---------------------------------------------------------------- schedule summaries (lib/schedule.ts)
  'schedule.noWindow': 'sin franja',
  'schedule.allDay': 'Todo el día',
  'schedule.hours': '{h} h',
  'schedule.hoursMinutes': '{h} h {m} min',
  'schedule.minutes': '{m} min',
  'schedule.noDays': 'Sin días',
  'schedule.dayRange': '{from}–{to}',
  'schedule.daySeparator': ', ',

  'day.mon': 'Lun',
  'day.tue': 'Mar',
  'day.wed': 'Mié',
  'day.thu': 'Jue',
  'day.fri': 'Vie',
  'day.sat': 'Sáb',
  'day.sun': 'Dom',

  // ---------------------------------------------------------------- developer › tests
  'dev.title': 'Pruebas y registro',
  'dev.description':
    'Fuerza un estado temporal para comprobar cómo te ven tus amigos; al terminar vuelve solo al horario.',
  'dev.forceOnline': 'Conectado {minutes} min',
  'dev.forceInvisible': 'Invisible {minutes} min',
  'dev.cancelForce': 'Cancelar forzado',
  'dev.reapply': 'Reaplicar ahora',
  'dev.noLogs': 'Sin registros todavía…',

  // ---------------------------------------------------------------- settings
  'settings.nav.label': 'Secciones de ajustes',

  // ---------------------------------------------------------------- settings › schedule
  'settings.schedule.title': 'Horario',
  'settings.schedule.description':
    'Añade uno o varios horarios con sus propios días y horas, o marca «Todo el día». Estarás Conectado mientras cualquiera de ellos esté activo; fuera de todos, Invisible.',
  'settings.schedule.from': 'Conectado desde',
  'settings.schedule.until': 'Hasta',
  'settings.schedule.hours': 'Horas',
  'settings.schedule.minutes': 'Minutos',
  'settings.schedule.timeHint': 'Escribe o usa ↑ ↓ para ajustar la hora',
  'settings.schedule.windowLabel': 'Ventana de conexión',
  'settings.schedule.windowStart': 'Inicio de la ventana',
  'settings.schedule.windowEnd': 'Fin de la ventana',
  'settings.schedule.windowHint': 'Arrastra los extremos o edita las horas',
  'settings.schedule.crossesMidnight': 'Cruza medianoche',
  'settings.schedule.onlineFor': '{duration} conectado',
  'settings.schedule.days': 'Días',
  'settings.schedule.daysHint':
    'Marca el día en que empieza cada franja; si termina al día siguiente, sigue activa. Cada día solo puede estar en un horario.',
  'settings.schedule.allDayHint':
    'Cubre desde las 00:00 hasta las 24:00 de los días marcados.',
  'settings.schedule.dayInUseTitle': 'Día ya en uso',
  'settings.schedule.dayInUse':
    '{day} ya está en el horario «{schedule}». Quítalo de ese horario para usarlo aquí.',
  'settings.schedule.dayInUseHint':
    '{day} ya está en «{schedule}»; no se puede añadir aquí.',
  'settings.schedule.toggle': 'Activar automatización',
  'settings.schedule.enabledHint':
    'Cuando está desactivado, la app deja de cambiar tu estado; el actual se mantiene.',
  'settings.schedule.noWindowWarning':
    'La hora de inicio y la de fin coinciden: este horario no tendría ninguna franja Conectado.',
  'settings.schedule.noDaysWarning':
    'Este horario no tiene días seleccionados, así que no se aplicará.',
  'settings.schedule.add': 'Añadir horario',
  'settings.schedule.remove': 'Quitar horario: {days}',
  'settings.schedule.empty':
    'No hay ningún horario. Añade uno para que la app sepa cuándo estar Conectado.',

  // ---------------------------------------------------------------- settings › steam client
  'steamClient.title': 'Cliente de Steam',
  'steamClient.description':
    'La app no inicia sesión: envía al cliente de Steam el mismo cambio que el menú Amigos → Estado.',
  'steamClient.requirement': 'Requiere Steam abierto y con sesión iniciada',
  'steamClient.running': 'Steam abierto',
  'steamClient.sessionDetected': 'Sesión detectada',
  'steamClient.sessionUnknown': 'Sesión sin confirmar',
  'steamClient.starting': 'Steam iniciando…',
  'steamClient.closed': 'Steam cerrado',
  'steamClient.open': 'Abrir Steam',
  'steamClient.reapply': 'Reaplicar ahora',
  'steamClient.lastApplied': 'Último estado aplicado',
  'steamClient.lastAppliedValue': '{state} a las {time}',
  'steamClient.never': 'Todavía no se ha aplicado',
  'steamClient.legacyTitle': 'Credenciales antiguas',
  'steamClient.legacyDescription':
    'La app ya no inicia sesión por su cuenta. Puedes borrar los datos de la sesión anterior.',
  'steamClient.legacyHint':
    'Borrar los archivos no invalida el token: revócalo también en Steam con «Gestionar dispositivos de Steam».',
  'steamClient.legacyDelete': 'Borrar datos antiguos',
  'steamClient.legacyConfirm':
    'Se borrarán auth.json, profile.json y steam-data. No se puede deshacer. ¿Continuar?',
  'steamClient.revoke': 'Gestionar dispositivos de Steam',

  // ---------------------------------------------------------------- settings › app
  'settings.app.title': 'Aplicación',
  'settings.app.description': 'Arranque con Windows, idioma, avisos y herramientas internas.',
  'settings.app.autostart': 'Iniciar con Windows',
  'settings.app.autostartHint': 'Arranca minimizada, solo en la bandeja.',
  'settings.app.autostartError': 'No se pudo cambiar el inicio con Windows.',
  'settings.app.notifications': 'Notificaciones',
  'settings.app.notificationsHint': 'Aviso de Windows al cambiar de estado.',
  'settings.app.devMode': 'Modo desarrollador',
  'settings.app.devModeHint':
    'Muestra una pestaña extra con herramientas internas (forzar estados, registro en vivo).',
  'settings.app.advanced': 'Avanzado',

  // ---------------------------------------------------------------- settings › appearance
  'settings.appearance.title': 'Apariencia',
  'settings.appearance.description': 'Cuenta atrás y fondo de la aplicación.',
  'settings.appearance.countdown': 'Cuenta atrás',
  'settings.appearance.countdownHint': 'Unidades que se muestran en el contador del panel.',
  'settings.appearance.countdownHours': 'Horas',
  'settings.appearance.countdownMinutes': 'Horas y minutos',
  'settings.appearance.countdownSeconds': 'Horas, minutos y segundos',
  'settings.appearance.background': 'Fondo de la aplicación',
  'settings.appearance.backgroundHint':
    'Rejilla de puntos en toda la app. Completo sigue al puntero; Estático la deja quieta; Apagado la quita.',
  'settings.appearance.backgroundFull': 'Completo',
  'settings.appearance.backgroundStatic': 'Estático',
  'settings.appearance.backgroundOff': 'Apagado',

  // ---------------------------------------------------------------- settings › language
  'settings.language.title': 'Idioma',
  'settings.language.description':
    'Idioma de la aplicación. Cambia al momento en toda la interfaz, la bandeja y las notificaciones.',

  // ---------------------------------------------------------------- settings › data
  'settings.data.title': 'Datos y registros',
  'settings.data.description': 'La configuración y el registro se guardan en local, en esta carpeta.',
  'settings.data.folder': 'Carpeta de datos',
  'settings.data.open': 'Abrir carpeta',
  'settings.data.copy': 'Copiar diagnóstico',
  'settings.data.copied': 'Copiado',
  'settings.data.clear': 'Vaciar registro',
  'settings.data.clearTitle': 'Registro',
  'settings.data.clearHint':
    'Borra las líneas actuales de status.log. No afecta a la configuración.',
  'settings.data.clearConfirm':
    '¿Vaciar el registro? Se borrarán las líneas actuales de status.log.',
  'settings.data.maintenance': 'Mantenimiento',
  'settings.data.hint':
    'El diagnóstico incluye la versión, el estado del cliente y las últimas líneas del registro: útil si abres un incidente en GitHub. Desinstalar la app no borra esta carpeta.',
  'settings.data.copyError': 'No se pudo copiar: {error}',

  // ---------------------------------------------------------------- settings › about
  'settings.about.title': 'Acerca de',
  'settings.about.blurb':
    'Cambia tu presencia de Steam según el horario configurado. La app no inicia sesión: controla el cliente que ya tienes abierto.',
  'settings.about.repo': 'Repositorio',
  'settings.about.latest': 'Última versión',
  'settings.about.report': 'Reportar un problema',
  'settings.about.fontLicense': 'Licencia de Space Grotesk (SIL OFL 1.1)',
  'settings.about.updates':
    'Instala la nueva versión sobre la actual para conservar tus datos.',
  'updates.section': 'Actualizaciones',
  'updates.check': 'Buscar actualizaciones',
  'updates.checking': 'Buscando actualizaciones…',
  'updates.current': 'Tienes la última versión.',
  'updates.availableVersion': 'Versión v{version} disponible.',
  'updates.checkError': 'No se pudo buscar actualizaciones. Inténtalo de nuevo.',
  'updates.showDetails': 'Ver actualización',
  'updates.title': 'Actualización disponible',
  'updates.installedVersion': 'Versión instalada: v{version}.',
  'updates.newVersion': 'Nueva versión: v{version}.',
  'updates.installHint': 'Descarga el instalador y ejecútalo para actualizar la aplicación.',
  'updates.restartHint': 'La aplicación se cerrará para instalar la actualización y se volverá a abrir al terminar.',
  'updates.installAndRestart': 'Instalar y reiniciar',
  'updates.retryInstall': 'Reintentar instalación',
  'updates.preparing': 'Comprobando la actualización v{version}…',
  'updates.downloading': 'Descargando la versión v{version}…',
  'updates.downloadProgress': 'Progreso de la descarga',
  'updates.installing': 'Iniciando el instalador de la versión v{version}…',
  'updates.installError': 'No se pudo iniciar la actualización. Reintenta o descarga el instalador.',
  'updates.versionChanged': 'Hay una versión distinta disponible. Revísala antes de instalar.',
  'updates.notes': 'Notas de la versión',
  'updates.noNotes': 'Esta versión no tiene notas de publicación.',
  'updates.viewOnGitHub': 'Ver en GitHub',
  'updates.later': 'Ahora no',
  'updates.download': 'Descargar instalador',
  'updates.linkError': 'No se pudo abrir el enlace en el navegador.',

  // ---------------------------------------------------------------- durations (formatDuration)
  'duration.days': '{d} d {h} h',
  'duration.hours': '{h} h {m} min',
  'duration.minutes': '{m} min {s} s',
  'duration.seconds': '{s} s',
  'duration.dayShort': 'd',
  'duration.hourShort': 'h',
  'duration.minuteShort': 'min',
  'duration.secondShort': 's',

  // ---------------------------------------------------------------- clipboard diagnostics
  'diag.title': '=== Steam Auto Status — diagnóstico ===',
  'diag.version': 'Versión: {value}',
  'diag.unknown': 'desconocida',
  'diag.dataDir': 'Carpeta de datos: {value}',
  'diag.steamClient': 'Cliente de Steam: {state}',
  'diag.presence':
    'Presencia: {persona} (deseada: {desired}) · en algún horario: {inWindow} · pausada: {paused}',
  'diag.lastApplied': 'Último estado aplicado: {value}',
  'diag.schedule': 'Horario: {value}',
  'diag.lastError': 'Último error: {value}',
  'diag.none': 'ninguno',
  'diag.noState': 'Estado: aún no recibido',
  'diag.logHeader': '--- Registro reciente ---',
}

/** The same key set as `es`, in English. A missing or unknown key fails the build. */
const en: Record<keyof typeof es, string> = {
  'common.loading': 'Loading…',
  'common.online': 'Online',
  'common.invisible': 'Invisible',
  'common.noSchedule': 'No schedule',
  'common.cancel': 'Cancel',
  'common.close': 'Close',

  'nav.dashboard': 'Dashboard',
  'nav.settings': 'Settings',
  'nav.dev': 'Developer',
  'nav.label': 'Modules',
  'window.minimize': 'Minimize',
  'window.maximize': 'Maximize',
  'window.restore': 'Restore',
  'window.close': 'Close',

  'status.scheduleLabel': 'Schedule:',
  'status.scheduleTitle': 'Schedule',
  'status.scheduleTimeRange': '{from} → {until}',
  'status.scheduleNextDay': 'Next day',
  'status.noNextChange': 'No upcoming change',
  'status.nextChange': 'Next change',
  'status.nextAt': '{state} at {time}',
  'status.in': 'in',
  'status.now': 'now',
  'status.paused': 'Automation paused',
  'status.inWindow': 'Within schedule',
  'status.outOfWindow': 'Outside schedule',
  'status.forcedUntil': 'Forced {state} until {time}',
  'status.dispatchStalled': 'Windows is still processing an earlier change. If it stays stuck, quit Steam Auto Status from the tray and reopen it.',
  'manual.title': 'Manual control',
  'manual.description': 'Change your Steam presence instantly.',
  'manual.mode': 'Manual mode',
  'manual.auto': 'Automatic',
  'manual.temporary': 'Temporary',
  'manual.afterTemporary': 'After the temporary override: {state}.',
  'manual.online': 'Set me online',
  'manual.invisible': 'Set me invisible',
  'manual.disabledBySchedule': 'The schedule already sets this state, so no change is needed.',
  'manual.disabledByScheduleManual':
    'The schedule already sets this state. Use “Return to schedule” to go back to it.',
  'manual.scheduleOnHold': 'Schedule on hold',
  'manual.holdUntil': 'Your choice stays active until {time}; then the schedule resumes.',
  'manual.holdUntilPaused': 'Your choice stays active until {time}. Automation will stay paused.',
  'manual.untilAt': 'Manual until {time}',
  'manual.return': 'Return to schedule',
  'manual.error': 'Could not change the presence mode. Try again.',
  'status.waiting': 'Waiting for Steam',
  'status.pausedTitle': 'Paused',
  'status.pausedBody': "The app won't change your status while paused.",
  'status.steamClosedTitle': 'Steam is not running',
  'status.steamClosedBody': 'Open Steam so the app can change your status.',
  'status.steamStarting': 'Steam is starting; the status will be applied in a few seconds.',
  'status.lastApplied': 'Last change: {state} at {time}',
  'status.applyError': 'Could not change the status',

  'schedule.noWindow': 'no window',
  'schedule.allDay': 'All day',
  'schedule.hours': '{h}h',
  'schedule.hoursMinutes': '{h}h {m}m',
  'schedule.minutes': '{m}m',
  'schedule.noDays': 'No days',
  'schedule.dayRange': '{from}–{to}',
  'schedule.daySeparator': ', ',

  'day.mon': 'Mon',
  'day.tue': 'Tue',
  'day.wed': 'Wed',
  'day.thu': 'Thu',
  'day.fri': 'Fri',
  'day.sat': 'Sat',
  'day.sun': 'Sun',

  'dev.title': 'Tests & log',
  'dev.description':
    'Force a temporary state to check how your friends see you; it returns to the schedule on its own when done.',
  'dev.forceOnline': 'Online {minutes} min',
  'dev.forceInvisible': 'Invisible {minutes} min',
  'dev.cancelForce': 'Cancel override',
  'dev.reapply': 'Reapply now',
  'dev.noLogs': 'No log entries yet…',

  'settings.nav.label': 'Settings sections',

  'settings.schedule.title': 'Schedule',
  'settings.schedule.description':
    'Add one or more schedules, each with its own days and times, or mark one "All day". You are Online while any of them is active; outside all of them, Invisible.',
  'settings.schedule.from': 'Online from',
  'settings.schedule.until': 'Until',
  'settings.schedule.hours': 'Hours',
  'settings.schedule.minutes': 'Minutes',
  'settings.schedule.timeHint': 'Type or use ↑ ↓ to adjust the time',
  'settings.schedule.windowLabel': 'Online window',
  'settings.schedule.windowStart': 'Window start',
  'settings.schedule.windowEnd': 'Window end',
  'settings.schedule.windowHint': 'Drag the ends or edit the times',
  'settings.schedule.crossesMidnight': 'Crosses midnight',
  'settings.schedule.onlineFor': '{duration} online',
  'settings.schedule.days': 'Days',
  'settings.schedule.daysHint':
    'Pick the day each window starts; a window that ends after midnight stays active. Each day can belong to only one schedule.',
  'settings.schedule.allDayHint': 'Covers 00:00–24:00 on the selected days.',
  'settings.schedule.dayInUseTitle': 'Day already in use',
  'settings.schedule.dayInUse':
    '{day} is already in the "{schedule}" schedule. Remove it there to use it here.',
  'settings.schedule.dayInUseHint':
    '{day} is already in "{schedule}"; it cannot be added here.',
  'settings.schedule.toggle': 'Enable automation',
  'settings.schedule.enabledHint':
    'When off, the app stops changing your status; it stays as it is.',
  'settings.schedule.noWindowWarning':
    'Start and end time are the same: this schedule would have no Online window.',
  'settings.schedule.noDaysWarning': 'This schedule has no days selected, so it will not apply.',
  'settings.schedule.add': 'Add schedule',
  'settings.schedule.remove': 'Remove schedule: {days}',
  'settings.schedule.empty':
    'No schedules yet. Add one so the app knows when to be Online.',

  'steamClient.title': 'Steam client',
  'steamClient.description':
    'The app does not sign in: it sends the Steam client the same change as the Friends → Status menu.',
  'steamClient.requirement': 'Requires Steam open and signed in',
  'steamClient.running': 'Steam open',
  'steamClient.sessionDetected': 'Steam session detected',
  'steamClient.sessionUnknown': 'Session unconfirmed',
  'steamClient.starting': 'Steam starting…',
  'steamClient.closed': 'Steam closed',
  'steamClient.open': 'Open Steam',
  'steamClient.reapply': 'Reapply now',
  'steamClient.lastApplied': 'Last applied state',
  'steamClient.lastAppliedValue': '{state} at {time}',
  'steamClient.never': 'Not applied yet',
  'steamClient.legacyTitle': 'Old credentials',
  'steamClient.legacyDescription':
    'The app no longer signs in on its own. You can delete the data from the previous session.',
  'steamClient.legacyHint':
    'Deleting the files does not invalidate the token: also revoke it in Steam with "Manage Steam devices".',
  'steamClient.legacyDelete': 'Delete old data',
  'steamClient.legacyConfirm':
    'auth.json, profile.json and steam-data will be deleted. This cannot be undone. Continue?',
  'steamClient.revoke': 'Manage Steam devices',

  'settings.app.title': 'Application',
  'settings.app.description': 'Windows startup, language, notifications and internal tools.',
  'settings.app.autostart': 'Start with Windows',
  'settings.app.autostartHint': 'Starts minimized, in the tray only.',
  'settings.app.autostartError': 'Could not change the Windows startup setting.',
  'settings.app.notifications': 'Notifications',
  'settings.app.notificationsHint': 'Windows notification when the status changes.',
  'settings.app.devMode': 'Developer mode',
  'settings.app.devModeHint':
    'Shows an extra tab with internal tools (force states, live log).',
  'settings.app.advanced': 'Advanced',

  'settings.appearance.title': 'Appearance',
  'settings.appearance.description': 'Countdown and app background.',
  'settings.appearance.countdown': 'Countdown',
  'settings.appearance.countdownHint': 'Units shown in the dashboard countdown.',
  'settings.appearance.countdownHours': 'Hours',
  'settings.appearance.countdownMinutes': 'Hours & minutes',
  'settings.appearance.countdownSeconds': 'Hours, minutes & seconds',
  'settings.appearance.background': 'App background',
  'settings.appearance.backgroundHint':
    'Dot grid across the app. Full follows the pointer; Static keeps it still; Off removes it.',
  'settings.appearance.backgroundFull': 'Full',
  'settings.appearance.backgroundStatic': 'Static',
  'settings.appearance.backgroundOff': 'Off',

  'settings.language.title': 'Language',
  'settings.language.description':
    'App language. Changes instantly across the interface, the tray and notifications.',

  'settings.data.title': 'Data & logs',
  'settings.data.description': 'Settings and log are stored locally, in this folder.',
  'settings.data.folder': 'Data folder',
  'settings.data.open': 'Open folder',
  'settings.data.copy': 'Copy diagnostics',
  'settings.data.copied': 'Copied',
  'settings.data.clear': 'Clear log',
  'settings.data.clearTitle': 'Log',
  'settings.data.clearHint': 'Deletes the current status.log lines. Settings are not affected.',
  'settings.data.clearConfirm': 'Clear the log? The current status.log lines will be deleted.',
  'settings.data.maintenance': 'Maintenance',
  'settings.data.hint':
    'The diagnostics include the version, the client state and the latest log lines: useful when you open a GitHub issue. Uninstalling the app does not delete this folder.',
  'settings.data.copyError': 'Could not copy: {error}',

  'settings.about.title': 'About',
  'settings.about.blurb':
    'Switches your Steam presence on the configured schedule. The app does not sign in: it controls the client you already have open.',
  'settings.about.repo': 'Repository',
  'settings.about.latest': 'Latest release',
  'settings.about.report': 'Report an issue',
  'settings.about.fontLicense': 'Space Grotesk license (SIL OFL 1.1)',
  'settings.about.updates':
    'Install the new version over the current one to keep your data.',
  'updates.section': 'Updates',
  'updates.check': 'Check for updates',
  'updates.checking': 'Checking for updates…',
  'updates.current': 'You have the latest version.',
  'updates.availableVersion': 'Version v{version} is available.',
  'updates.checkError': 'Could not check for updates. Try again.',
  'updates.showDetails': 'View update',
  'updates.title': 'Update available',
  'updates.installedVersion': 'Installed version: v{version}.',
  'updates.newVersion': 'New version: v{version}.',
  'updates.installHint': 'Download and run the installer to update the app.',
  'updates.restartHint': 'The app will close to install the update and reopen when it finishes.',
  'updates.installAndRestart': 'Install and restart',
  'updates.retryInstall': 'Retry installation',
  'updates.preparing': 'Checking update v{version}…',
  'updates.downloading': 'Downloading version v{version}…',
  'updates.downloadProgress': 'Download progress',
  'updates.installing': 'Starting the installer for version v{version}…',
  'updates.installError': 'Could not start the update. Try again or download the installer.',
  'updates.versionChanged': 'A different version is available. Review it before installing.',
  'updates.notes': 'Release notes',
  'updates.noNotes': 'This release has no notes.',
  'updates.viewOnGitHub': 'View on GitHub',
  'updates.later': 'Not now',
  'updates.download': 'Download installer',
  'updates.linkError': 'Could not open the link in your browser.',

  'duration.days': '{d}d {h}h',
  'duration.hours': '{h}h {m}m',
  'duration.minutes': '{m}m {s}s',
  'duration.seconds': '{s}s',
  'duration.dayShort': 'd',
  'duration.hourShort': 'h',
  'duration.minuteShort': 'm',
  'duration.secondShort': 's',

  'diag.title': '=== Steam Auto Status — diagnostics ===',
  'diag.version': 'Version: {value}',
  'diag.unknown': 'unknown',
  'diag.dataDir': 'Data folder: {value}',
  'diag.steamClient': 'Steam client: {state}',
  'diag.presence': 'Presence: {persona} (desired: {desired}) · in schedule: {inWindow} · paused: {paused}',
  'diag.lastApplied': 'Last applied state: {value}',
  'diag.schedule': 'Schedule: {value}',
  'diag.lastError': 'Last error: {value}',
  'diag.none': 'none',
  'diag.noState': 'State: not received yet',
  'diag.logHeader': '--- Recent log ---',
}

export type TranslationKey = keyof typeof es
export type Translate = (
  key: TranslationKey,
  params?: Record<string, string | number | boolean>,
) => string

/** Name of each language shown in Settings, always written in that language. */
export const LANGUAGE_NAMES: Record<Language, string> = { es: 'Español', en: 'English' }

/** BCP-47 locales used for Intl date/time formatting. */
export const LANGUAGE_LOCALES: Record<Language, string> = { es: 'es-ES', en: 'en-US' }

const twelveHourClocks = new Map<Language, boolean>()

/** Whether clocks in `lang` use AM/PM instead of a 24-hour cycle (English does). */
export function uses12HourClock(lang: Language): boolean {
  const cached = twelveHourClocks.get(lang)
  if (cached !== undefined) return cached
  const value = new Intl.DateTimeFormat(LANGUAGE_LOCALES[lang], { hour: 'numeric' })
    .resolvedOptions().hour12 === true
  twelveHourClocks.set(lang, value)
  return value
}

/** Looks up `key` in the given language and replaces its `{param}` placeholders. */
export function translate(
  lang: Language,
  key: TranslationKey,
  params?: Record<string, string | number | boolean>,
): string {
  let s: string = lang === 'en' ? en[key] : es[key]
  if (params) for (const [k, v] of Object.entries(params)) s = s.split(`{${k}}`).join(String(v))
  return s
}

/** Best-effort guess for the first frames, before the core reports the saved language. */
export function detectLanguage(): Language {
  if (typeof navigator === 'undefined') return 'es'
  return navigator.language.toLowerCase().startsWith('es') ? 'es' : 'en'
}

/** Timestamp rendered as a clock time in the app language (24h in Spanish, 12h in English). */
export function formatClockAt(ms: number, lang: Language): string {
  return new Intl.DateTimeFormat(LANGUAGE_LOCALES[lang], {
    // `numeric` keeps Spanish at "17:30" and reads naturally in English ("5:30 PM").
    hour: 'numeric',
    minute: '2-digit',
  }).format(new Date(ms))
}

/** Stored "HH:MM" value rendered per language (e.g. "17:30" → "5:30 PM" in English). */
export function formatClock(time: string, lang: Language): string {
  const [h, m] = time.split(':').map(Number)
  if (!Number.isFinite(h) || !Number.isFinite(m)) return time
  return formatClockAt(new Date(2000, 0, 1, h, m).getTime(), lang)
}

/** Human-readable countdown length: "2 h 14 min" (es) / "2h 14m" (en). */
export function formatDuration(ms: number, t: Translate): string {
  const s = Math.max(0, Math.floor(ms / 1000))
  const d = Math.floor(s / 86400)
  const h = Math.floor((s % 86400) / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  if (d > 0) return t('duration.days', { d, h })
  if (h > 0) return t('duration.hours', { h, m })
  if (m > 0) return t('duration.minutes', { m, s: sec })
  return t('duration.seconds', { s: sec })
}
