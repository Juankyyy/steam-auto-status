# SPEC — Steam Auto Status

> Documento de contexto y especificación del proyecto. Si estás retomando este proyecto
> (humano o agente), lee este archivo primero: contiene el objetivo, las decisiones ya
> tomadas, la arquitectura acordada y el plan de implementación.

## 1. Objetivo

Aplicación de escritorio para Windows que cambia automáticamente la presencia de Steam del
usuario entre **Invisible** y **Conectado** según horarios configurables, sin intervención
manual. Prioridad de diseño: **mínimo consumo de recursos** (pensada para estar abierta
24/7), interfaz moderna e integración con la bandeja del sistema.

- **Horario por defecto:** lunes a viernes, **17:30 → 01:00** (cruza medianoche; la del
  viernes termina el sábado a la 01:00 — confirmado).
- **Varios horarios independientes:** cada horario tiene sus propios días y horas. Por
  ejemplo, L–V 17:30 → 01:00 y S–D 10:00 → 23:00. Se está **Conectado mientras cualquier
  horario esté activo**; fuera de todos, Invisible.
- **Todo el día:** cada horario puede cubrir el día completo (00:00 → 24:00) de sus días
  marcados sin fijar horas. Todos los días en modo «Todo el día» equivale a estar siempre
  Conectado.
- **Personalizable desde la GUI:** horarios, días de la semana, pausar/activar la
  automatización, arranque con Windows, notificaciones, forzar estados y carpeta de datos.
  (Si se quiere cortar el viernes a medianoche, basta poner fin = 00:00 en ese horario.)

## 2. Por qué es posible (fundamento técnico)

1. **Steam no tiene programación nativa de estado.** No existe opción oficial en cliente,
   web ni móvil.
2. **El cliente oficial entiende comandos locales de estado.** Su propio menú Amigos →
   Estado usa `steam://friends/status/online`, `.../away`, `.../invisible` y `.../offline`.
   Son URLs del protocolo `steam://`, documentadas por Valve y atendidas por el cliente que
   ya está ejecutándose.
3. **La app no crea una sesión:** envía al cliente local el mismo cambio que haría el usuario
   con el menú. No hay login, token, QR ni segunda sesión. El panel puede identificar la
   cuenta local para mostrar su perfil; el control de presencia no necesita identificarla.
4. **Consecuencia práctica:** dentro de alguna ventana la app pide `Online`; fuera de todas,
   `Invisible`.
   Si Steam está cerrado, la cuenta ya está Offline y la app no puede hacer nada hasta que el
   cliente vuelva a abrirse y a iniciar sesión.
5. **Riesgo:** al no abrir sesiones adicionales se elimina el patrón de logons/reconexiones
   que Steam puede marcar como actividad sospechosa. Sigue siendo automatización de la
   propia cuenta (zona gris del ToS), pero mucho menos invasiva.

## 3. Decisiones tomadas

| Tema | Decisión |
|---|---|
| Núcleo | **Rust dentro de la app Tauri** (`src-tauri/src/`): horario, config, logs y control del cliente local; sin sidecar ni runtime de Node. Usa `chrono` y `windows-sys` (Toolhelp + ShellExecuteW) |
| Shell de escritorio | **Tauri v2 (Rust)**: bandeja nativa + ventana WebView2. Electron descartado por peso (~150–250 MB permanentes en reposo) |
| UI | **React + TypeScript + Tailwind CSS + shadcn/ui + lucide**; movimiento ligero con CSS (orbes, header frosted, entrada de módulo), fondo de puntos en canvas, **AutoAnimate** para altas/bajas y **NumberFlow** para la cuenta atrás; sin React Bits, GSAP ni Motion |
| Comunicación UI ↔ núcleo | **Comandos y eventos Tauri**; se conservan los nombres `sidecar_command` y `sidecar-message` por compatibilidad con la UI, pero ya no hay proceso ni stdin/stdout |
| Datos | **`Documents\steam-auto-status\`** (ruta resuelta con la API de carpetas conocidas de Windows; configurable en ajustes) |
| Distribución | `tauri build` → **instalador NSIS `.exe`** (~3 MiB; ejecutable ~12,6 MiB), sin firma de código |
| Arranque con Windows | Login item con `--hidden` (arranca solo en bandeja) |
| Horario | Varios bloques independientes (días de inicio + hora inicio/fin o «Todo el día»); por defecto L–V 17:30 → 01:00 |
| Zona horaria | Hora local de la máquina |
| Idioma de la UI | **Español/English** (`language` en `config.json`); primer arranque: idioma de Windows (es → Español, resto → English). Bandeja, tooltip y notificaciones siguen el mismo ajuste |
| Presencia | El cliente oficial debe estar **abierto y con sesión iniciada**; la app le pide `Online`/`Invisible`. Nunca usa `Offline` |
| Identidad visual | Isotipo propio en SVG (`assets/icon-source.svg`); iconos de app con `tauri icon` y **icono de bandeja distinto según el estado** (punto verde Conectado / gris Invisible o Steam cerrado) |

## 4. Arquitectura

### 4.1 Vista general

```
┌─ App Tauri (Rust) — ~35 MB en reposo ────────────────────────┐
│ · Bandeja: tooltip dinámico + menú (Inicio, Ajustes,         │
│   Conectado, Invisible, Volver al horario, Pausar/Reanudar   │
│   horario, Salir)                                            │
│ · Ventana (WebView2): UI React; se DESTRUYE al cerrar y se   │
│   recrea desde la bandeja (libera WebView2 → reposo ligero)  │
│ · Núcleo en proceso: horario, config, logs, pausa/force      │
│ · Consulta de actualizaciones en segundo plano             │
│ · Detecta steam.exe (Toolhelp) y envía la URL (ShellExecuteW)│
│ · Comando «Abrir Steam» (steam://open/main)                  │
│ · Datos: config.json · logs\  (Documents)                    │
│ · Plugins: single-instance, autostart, notification          │
└─────────────┬────────────────────────────────────────────────┘
              │ comando local (ShellExecuteW)
┌─────────────▼─ Cliente de Steam (ya abierto) ────────────────┐
│ · Sesión normal del usuario; cambia su propia presencia      │
└──────────────────────────────────────────────────────────────┘
```

### 4.2 Núcleo Rust — `src-tauri/src/`

El horario, la configuración, los logs y el control del cliente local viven dentro de la
app, en módulos Rust: `core.rs` (estado, temporizadores y comandos), `config.rs`,
`schedule.rs`, `logging.rs` y `steam.rs`. La UI no cambia: sigue invocando
`sidecar_command` y escuchando `sidecar-message`, pero ya no hay proceso ni IPC por
stdin/stdout.

1. Carga `config.json` de la carpeta de datos y lo mantiene en memoria.
2. Cada **30 s**: calcula el estado deseado (`Online` dentro de alguna ventana, `Invisible`
   fuera de todas). El cambio temporal tiene prioridad, seguido de la presencia manual
   guardada y luego del horario. Si difiere del último aplicado, lo envía al cliente.
3. **Control del cliente local** (`steam.rs`):
   - `is_running()` recorre la lista de procesos con **Toolhelp**
     (`CreateToolhelp32Snapshot`) y busca `steam.exe`, sin lanzar `tasklist`.
   - `send_persona()` envía `steam://friends/status/online|invisible` con
     **`ShellExecuteW`**, sin `cmd` ni ventana de consola. El envío corre en un hilo con
      límite de espera de 2 s para que un shell lento no congele el núcleo. Si vence ese
      límite, se informa del error y se espera a que termine el envío pendiente antes de
      reintentar el estado deseado más reciente. Si sigue bloqueado, el panel indica cómo
      salir desde la bandeja y reiniciar la app. Comprueba el proceso justo antes de enviar
      para no lanzar Steam sin querer.
4. **Detección de Steam cada 10 s.** Al arrancar el cliente se espera 10 s y se aplica el
   estado; se reintenta a los 40 s y 90 s por si el auto-login tarda. Al cerrarse Steam se
   limpia el estado aplicado (`persona = null`) y la UI muestra «Steam cerrado».
5. Al arrancar la app (PC encendido a mitad de ventana), al reanudar la app o al cambiar el
   horario: recalcular y aplicar de inmediato.
6. **Pausa:** deja de enviar cambios y conserva el estado actual; «Reaplicar» sigue
   funcionando porque es una acción manual. **Reanudar:** aplica el horario de inmediato.
    **Force:** se aplica aunque el horario esté pausado. Al expirar, vuelve a la presencia
    manual si está guardada, o al horario si está activo. **Control manual:** aplica la
    elección aunque el horario esté pausado, cancela cualquier cambio temporal y persiste
    tras reiniciar. Caduca en la primera transición del horario que llevaría al estado
    contrario (una transición de acuerdo no la cancela); si el horario no tiene tal
    transición, se mantiene hasta que el usuario vuelva. Editar los horarios recalcula
     la caducidad. Si está pausado al caducar, el horario sigue en pausa. «Volver al
     horario» elimina la elección manual y reactiva el horario.
7. Log con marca de hora en `logs/status.log`; rotación si crece demasiado.
8. **Limpieza de restos antiguos:** si existen `auth.json`, `profile.json` o `steam-data/`,
   el estado expone `legacyDataPresent`. El comando `deleteLegacyData` (solo con confirmación
   del usuario) borra esos restos, nunca `config.json` ni `logs/`.
9. **Idioma:** los pocos textos que produce el núcleo (tooltip de bandeja, notificaciones)
   siguen `config.language` (diccionario propio es/en); el resto del estado va sin texto
   pre-renderizado y la UI compone sus etiquetas. El log (`status.log`) es **siempre en
   inglés**: es diagnóstico técnico, no interfaz.

**Comportamiento ante errores:** el comando local no devuelve confirmación de que Steam lo
haya aplicado. La UI muestra el **último comando enviado** y el estado del proceso, no un
estado «real» garantizado. Si Steam está en modo Offline, en la pantalla de login o corriendo
como administrador, el comando puede ignorarse; el log lo registra y el botón «Reaplicar»
permite reintentar. La app tampoco lee la presencia real: si el usuario cambia el estado a
mano, no se corrige hasta la próxima transición, el siguiente arranque de la app o de Steam,
   o «Reaplicar»; un envío exitoso no se repite periódicamente para no pelearse con un
   cambio manual hecho directamente en Steam.

**Semántica de los horarios (ventanas que cruzan medianoche):** la configuración guarda
una lista de ventanas independientes; cada una se define por
`(días de inicio, hora inicio, hora fin)`. Si `hora fin <= hora inicio`, termina el día
siguiente. Duración = `(fin - inicio) mod 24h` (por defecto: 7,5 h). Cálculo de "¿estoy en
ventana ahora?": comprobar si `ahora` cae en alguna ventana iniciada **hoy** o en alguna
iniciada **ayer** (ayer solo importa si su hora fin salta a hoy). Se está Conectado si al
menos una ventana está activa; Invisible si ninguna lo está.

Una ventana con `allDay` ignora las horas guardadas y cubre el día completo:
`00:00 → 24:00` del día de inicio. Las horas se conservan en la configuración para
restaurarlas al desactivar la opción. Varios días consecutivos en modo «Todo el día» son una
cobertura continua; si están los siete días, no hay próximo cambio y la UI muestra «Sin
próximo cambio» en lugar de «Sin programación».

El **próximo cambio** es el próximo cambio real de presencia, no solo el próximo extremo
horario: si una ventana termina justo cuando otra empieza, el estado no cambia y no se
anuncia una transición falsa.

Ventana resultante por defecto (`windows: [{ days: [lun..vie], from: 17:30, until: 01:00 }]`):

- Lun 17:30 → Mar 01:00 · Mar → Mié · Mié → Jue · Jue → Vie · Vie 17:30 → Sáb 01:00

Añadir un segundo bloque (por ejemplo `days: [sáb, dom], from: 10:00, until: 23:00`)
mantiene la ventana de lunes a viernes y añade el fin de semana sin tocar el primer bloque.

**Contrato UI ↔ núcleo:** se conservan los nombres del sidecar para no tocar la UI.

- Comandos (`invoke('sidecar_command')`): `getState`, `getConfig`, `setConfig`,
  `setManualPresence`, `forceState`, `clearForce`, `pause`, `resume`, `reapply`, `deleteLegacyData`,
  `getLogTail`, `clearLog`.
- `setManualPresence` recibe `{ state: "online" | "invisible" | null }`; `null` vuelve al
  horario. El estado incluye `config.manualPersona` y `config.manualExpiresAt` (instante
  en ms de la caducidad o `null`) y emite `nextTransition: null` durante el control
  manual. El núcleo publica `manualControls` (`ready`, `scheduledPersona`, `canReturn`)
  para que la UI y la bandeja muestren las mismas opciones disponibles, y comprueba
  esas reglas al recibir el comando. Si falla, la invocación también devuelve el error.
- Respuestas: `{ "type":"res", "result":{} }` o `{ "type":"res", "error":"…" }` (evento
  `sidecar-message`).
- Eventos: `{ "type":"event", "event":"state|log|logsCleared|configChanged|notify",
  "data":{} }`.

### 4.3 Shell Tauri (Rust) — `src-tauri/`

- **Bandeja**: tooltip dinámico ("Steam Auto Status — Invisible (Conectado a las 17:30)",
  en el idioma configurado) y menú contextual: Inicio · Ajustes · Conectado · Invisible ·
  Volver al horario · Pausar horario / Reanudar horario · Salir. Inicio y Ajustes restauran
  la ventana en la pantalla indicada, incluso si estaba cerrada. Las opciones de presencia
  usan el mismo control manual que el panel y se deshabilitan con las mismas reglas;
  «Volver al horario» está disponible mientras haya una elección manual activa, incluso
  con Steam cerrado. Las etiquetas viven en el shell (`TrayLabels`, es/en) y el menú
  se reconstruye cuando cambia `config.language`, conservando la disponibilidad de sus
  acciones. El **icono de la bandeja refleja la
  presencia**: el punto superior derecho del isotipo es verde con Conectado y Steam abierto,
  y gris (slate) con Invisible o Steam cerrado; solo se reemplaza cuando el estado cambia,
  para evitar parpadeos.
- **Ventana**: sin marco nativo (`decorations: false`, tanto en `tauri.conf.json` como en
  el builder que la recrea). Barra superior propia (`ui/src/components/TitleBar.tsx`) con
  marca, versión y controles minimizar/maximizar-restaurar/cerrar; se arrastra desde la
  barra y el doble clic maximiza. Oculta por defecto (`--hidden`); se abre desde la
  bandeja; **se destruye al cerrar** (no solo se oculta) para liberar los procesos WebView2;
  se recrea al reabrir. Mientras está **minimizada u oculta**, el shell oculta el
  controlador WebView2 (`SetIsVisible(false)`) y la UI pausa temporizadores y animaciones:
  el grupo WebView2 deja de consumir CPU (al restaurar se reanuda sin perder el estado).
  Cerrar nunca debe terminar el proceso; "Salir" solo desde la bandeja. El tamaño inicial
  es de 1013×691 píxeles lógicos tanto al iniciar como al reabrir desde la bandeja, y se
  puede redimensionar hasta un mínimo de 720×520. La suspensión viaja por un canal propio
  del shell (`window_suspended` al cargar y evento `window-suspended` con un booleano),
  separado del contrato del núcleo.
- **Núcleo en proceso**: `main.rs` arranca el `Core` (hilos de detección cada 10 s,
  reevaluación cada 30 s y reintentos de arranque de Steam). No hay sidecar ni supervisor
  que reiniciar; un fallo del núcleo sería un fallo de la app.
- **Instancia única** (`tauri-plugin-single-instance`): abrir dos veces solo enfoca la
  existente (evita dos núcleos enviando comandos y temporizadores duplicados).
- **Autostart** (`tauri-plugin-autostart`): registro Run con `--hidden`. La preferencia
  vive en `config.json` (`startWithWindows`) y al arrancar (solo en builds release) el
  shell la reconcilia con el registro: si está activada y la entrada falta o apunta a
  otro ejecutable, la re-registra. Esto cubre las actualizaciones, donde el flujo de
  actualización de NSIS borra la entrada de Run al desinstalar la versión anterior
  mientras la preferencia sobrevive en Documentos; si la entrada existe y apunta al
  ejecutable actual, no se toca, y si el usuario desactivó el inicio desde el
  Administrador de tareas de Windows (queda registrado en `StartupApproved\Run`),
  tampoco se re-registra aunque una actualización haya borrado la entrada. La
  reconciliación lee la rama por usuario (HKCU), la misma que usa el arranque normal sin
  elevar (el instalador por usuario solo borra o preserva esa entrada al actualizar).
  El interruptor está en **Ajustes › Aplicación** y muestra la preferencia guardada. Si
  Windows rechaza un cambio desde la app, la preferencia anterior se conserva y se
  muestra un aviso. Una desactivación en el Administrador de tareas prevalece al iniciar
  sesión aunque la preferencia guardada siga activada.
- **Notificaciones** (`tauri-plugin-notification`): toast al cambiar de estado (toggle),
  salvo cuando el cambio viene del control manual (`setManualPresence`, incluido
  «Volver al horario»), que se aplica en silencio. Sus reintentos también son silenciosos
  mientras se siga intentando el mismo estado desde el mismo modo.
  En Windows el shell registra al arrancar su AppUserModelID en
  `HKCU\Software\Classes\AppUserModelId\<identifier>` (DisplayName/icono, icono incrustado
  en `app_local_data_dir`) y envía el toast con `notify-rust` pasando ese AUMID: el plugin
  omite `app_id` si el ejecutable está en `target\debug`/`target\release` y Windows
  atribuiría el aviso a PowerShell. La clave se deja tras salir (las notificaciones del
  Centro la necesitan para conservar nombre e icono).
- **Ajustes de sistema** (`tauri-plugin-opener` + `tauri-plugin-clipboard-manager`):
  comandos `open_data_folder` (abre la carpeta de datos en el Explorador), `open_steam`
  (`steam://open/main` con `ShellExecuteW`, abre o enfoca el cliente), `open_url` (enlaces
  externos en el navegador) y `copy_text` (copia el diagnóstico al portapapeles).
- **Actualizaciones** (`updates.rs`): el shell consulta la última release estable de
  GitHub al arrancar y cada seis horas, también cuando solo queda la bandeja. Se
  considera disponible si es posterior a la instalada (SemVer) y tiene el instalador
  oficial NSIS x64 publicado. La consulta tiene un timeout de 15 s y se comparte si
  coincide con una búsqueda manual. Si falla, se conserva el último resultado válido.
  El shell envía un aviso de Windows localizado por versión detectada, independiente
  del interruptor de notificaciones de presencia. Guarda la release conocida y el
  historial de avisos y descartes en `updates.json` en los datos locales de Tauri, fuera
  de la carpeta de configuración de horarios.
  Cuando una release incluye `latest.json`, una build de distribución Windows x64 puede
  instalarla con el plugin oficial de Tauri, invocado desde Rust solo tras confirmarla.
  El shell comprueba la última release estable, coteja la versión y URL del manifiesto
  con las del instalador confirmado y verifica su firma ligada a esa versión con la clave
  pública incorporada en `tauri.conf.json`. Vuelve a comprobar la release estable antes
  de instalar. Si cambió, el usuario debe confirmar la nueva versión. Solo se ejecuta
  una instalación a la vez. La descarga tiene un límite de tres minutos; un error de
  consulta, descarga, firma o lanzamiento deja la app disponible para reintentar.
- Resuelve la carpeta de Documentos del usuario (`BaseDirectory::Document`) y se la pasa al
  `Core` al construirlo; ya no hay argumentos de proceso para un sidecar.
- **Perfil local** (`get_steam_profile`, fuera del contrato del núcleo): comprueba que el
  PID y la cuenta activa de Steam (`HKCU\Software\Valve\Steam\ActiveProcess`) correspondan
  al proceso del cliente. Lee el nombre visible de `config/loginusers.vdf` y el PNG del
  avatar de `config/avatarcache`, solo para esa cuenta. Si Steam no señala una cuenta
  activa, no usa la última cuenta recordada. Esta lectura no guarda datos ni accede a la
  red; la señal local tampoco confirma la conexión a la red de Steam ni la recepción de
  comandos de presencia.

### 4.4 UI — `ui/`

Ventana de 1013×691 por defecto, tema oscuro, organizada en **módulos** navegables desde una
barra de navegación en la cabecera (React Router con `HashRouter`: funciona igual en el
webview de Tauri y en un futuro despliegue PWA servido como sitio estático). Objetivo a
medio plazo: que la interfaz sea instalable como **PWA**; el primer paso ha sido separar
el panel de control del módulo de ajustes. La cabecera muestra a la izquierda el isotipo
(SVG de `ui/src/assets/logo.svg`, fuente `assets/logo-glyph.svg`) junto al nombre de la app,
y a la derecha una ficha de Steam con avatar, nombre visible y «Sesión detectada».
Si falta el avatar se muestra un icono; si no se detecta la cuenta, la ficha distingue
«Sesión sin confirmar», Steam iniciando y Steam cerrado. Mientras el cliente está en marcha,
la ficha actualiza el perfil cada 10 s con la ventana visible y vuelve a consultarlo al
restaurarla. La ficha no es un control de presencia. Junto al nombre de la app hay un badge con la
versión (`vX.Y.Z`, inyectada en tiempo de build desde `tauri.conf.json`; es la misma
fuente que usa «Acerca de»).

La tipografía de la interfaz es **Space Grotesk Variable**, empaquetada con la UI para
funcionar sin conexión. Los registros, las rutas de datos y el indicador de versión de
la barra de título conservan la fuente monoespaciada.

**Movimiento:** la cabecera de navegación (bajo la barra de título) queda sticky dentro del
área desplazable y pasa a un fondo frosted (`backdrop-blur` + fondo semitransparente) al hacer
scroll; el contenido del módulo entra con una animación CSS breve
al cambiar de pestaña (envoltorio con `key` por ruta, sin mover la cabecera). En toda la app, el
fondo es una rejilla de puntos que se tiñe con el color del estado y se ilumina alrededor del
puntero. El texto del estado cambia con una animación breve. La cuenta atrás usa **NumberFlow**
para que los dígitos rueden y **AutoAnimate** suaviza la entrada/salida de avisos y badges. Son
dos dependencias pequeñas (~3,2 KB y ~6 KB gzip); no se usan React Bits, GSAP ni Motion. El fondo
combina una rejilla CSS con una capa de puntos activos en un canvas 2D de ventana que solo se
dibuja mientras el puntero se mueve; el bucle se apaga al asentarse. Con
`prefers-reduced-motion` el fondo queda estático; el orbe y el fondo son `aria-hidden` y el texto
sigue siendo la fuente de verdad accesible. NumberFlow y AutoAnimate respetan también esa
preferencia por su cuenta.

**Panel de control** (`/`): estado del cliente y resumen de los horarios. Las tarjetas
comparten un contenedor centrado con el mismo ancho máximo que el bloque completo de Ajustes
(`56rem`), y se adaptan al espacio disponible en ventanas más estrechas. Si el contenido
no cabe en la ventana, el panel se puede desplazar con la barra oculta.

1. **Estado**: "Conectado" / "Invisible" / "Steam cerrado" / "Esperando a Steam" + cuenta
   atrás a la próxima transición ("Online en 2 h 14 min 30 s" / "Invisible a la 01:00"),
   con el detalle configurable en Ajustes › Apariencia, el último cambio aplicado
    ("Último cambio: Invisible a la 01:00") y los badges de franja/pausa. El resumen tiene
    una fila por horario con sus horas o «Todo el día» y una tira semanal que resalta los
     días de inicio. Si la franja termina al día siguiente, se indica junto a la hora.
     Cada fila enlaza a su tarjeta en Ajustes › Horario, que se desplaza a la vista, recibe
     el foco y se resalta brevemente.
2. **Steam cerrado**: aviso con botón **Abrir Steam** cuando el proceso no está en marcha;
   mientras Steam inicia, un aviso informativo. Si el último comando falló, un aviso con
   botón **Reaplicar ahora**.
3. **Control manual**: tarjeta debajo del estado con **Ponerme online** y **Ponerme
   invisible**, deshabilitados si Steam está cerrado o iniciándose. Si la automatización
   no está pausada, Steam está en marcha y no hay un cambio temporal, el botón que
   coincide con el horario queda deshabilitado, incluso después de elegir el estado
   contrario. Al pasar el cursor sobre ese botón en ese caso (o enfocarlo con el
   teclado), un tooltip explica que el
   horario ya marca ese estado y, si hay control manual activo, indica usar
   **Volver al horario**. La elección caduca en la primera
   transición del horario que llevaría al estado contrario: si hay
   caducidad, el estado muestra «Manual hasta las …» y la cuenta atrás hasta ese
   instante (si no la hay, «Horario en espera») y aparece el botón flotante **Volver
   al horario** en la esquina inferior derecha del panel,
    incluso con Steam cerrado. Al confirmarse la vuelta al horario, el botón se
     desvanece y la información del horario reaparece. La tarjeta de estado y el
     espacio del botón cambian de altura suavemente en ambos sentidos, salvo si
     está activado el movimiento reducido.

**Ajustes** (`/settings`): configuración persistente y mantenimiento. Una barra lateral
muestra las secciones y solo se muestra una a la vez (**Horario** por defecto); en anchos muy
estrechos (por debajo del mínimo de la ventana) la barra pasa a una fila horizontal. La
 sección activa es estado local de la UI: no añade rutas ni cambia el contrato IPC. Los
 enlaces del panel indican la tarjeta de destino en la URL de Ajustes; si ya no coincide
 con un horario, se muestra la sección desde arriba.

- **Horario**: lista de horarios independientes. Cada tarjeta tiene sus días, un
  interruptor **«Todo el día»**, horas inicio/fin con campos segmentados (24 h, o 12 h con
  AM/PM en inglés), una franja visual de 24 h con extremos arrastrables en pasos de 5 min
  (los campos permiten ajuste al minuto) y un botón para quitarla. Con «Todo el día» activo
  se ocultan las horas y la franja, y el bloque cubre `00:00 → 24:00` de sus días. El título
  muestra el rango de días («Lun–Vie», «Sáb–Dom»). «Añadir horario» crea un bloque con los
  días que no usa ningún otro (con L–V existente, S–D) y copia las horas y el modo del
  último; si no queda ninguno, aparece un estado vacío con el botón de añadir. Un día solo
  puede pertenecer a un horario: si ya está en otro, el botón se marca con borde discontinuo
  y punto ámbar y, al pulsarlo, un toast warning (Base UI de shadcn) abajo a la derecha
  indica qué horario lo usa sin modificar la configuración. El interruptor de la cabecera activa o desactiva
  **toda** la automatización (equivale a pausar o reanudar); mientras está desactivado, los
  controles quedan bloqueados y atenuados.
- **Cliente de Steam**: estado del cliente, botones Abrir Steam y Reaplicar ahora, último
  estado aplicado, explicación de que la app no inicia sesión y, si hay restos de la versión
  antigua (`auth.json`, `profile.json`, `steam-data/`), un bloque de limpieza con
  confirmación y enlace a «Gestionar dispositivos de Steam».
- **Aplicación**: iniciar con Windows, notificaciones e idioma (conmutador Español | English,
  cada nombre en su idioma); el modo desarrollador queda al final, bajo un apartado
  «Avanzado». El idioma cambia al momento en interfaz, bandeja y notificaciones.
- **Apariencia**: detalle de la cuenta atrás del panel (solo horas, horas y minutos u horas,
  minutos y segundos) y **Fondo de la aplicación** (Completo: rejilla de puntos en todas las
  pestañas que sigue al puntero; Estático: solo rejilla; Apagado: sin fondo). Se aplican al
  momento y el fondo persiste al cambiar de pestaña.
- **Datos y registros**: ruta de datos, abrir la carpeta en el Explorador, copiar un
  diagnóstico (versión, estado y últimas líneas del registro) para reportar problemas y, en
  «Mantenimiento», vaciar `status.log`.
- **Acerca de**: versión instalada, enlaces al repositorio, última release e issues, y
  texto completo de la licencia SIL OFL 1.1 de Space Grotesk, disponible sin conexión.
  En **Actualizaciones** se indica la versión disponible y se permite volver a ver sus
  detalles aunque se haya descartado el aviso. **Buscar actualizaciones** abre el diálogo
  de inmediato si GitHub confirma una versión posterior; distingue estar al día de un
  error de consulta.

**Diálogo de actualización**: la búsqueda de inicio lo muestra en cuanto detecta una
versión nueva si la ventana ya está visible. Si se inició solo en bandeja, o la ventana
está minimizada o cerrada al terminar la búsqueda, se muestra al abrirla o restaurarla.
Las búsquedas periódicas dejan el diálogo pendiente hasta la siguiente apertura o
restauración. Se muestra sobre cualquier módulo, con el número
de versión instalado y el nuevo, notas desplazables en el idioma de publicación y acciones
para cerrar, abrir la release o descargar el instalador en el navegador. Si la release
admite actualización desde la app, **Instalar y reiniciar** comprueba y descarga el
instalador mostrando el progreso, y vuelve a abrir la app al terminar. Si falla, el
diálogo ofrece reintentar o descargar el instalador manualmente. Cerrar el diálogo
descarta el aviso automático de esa versión. La UI usa Dialog de shadcn (Base UI) y recibe
el estado del shell por `get_update_state` y `update-state`; la búsqueda y el descarte usan
`check_for_updates` y `dismiss_update`; `install_update` recibe la versión confirmada.
Estos comandos van fuera del contrato de presencia.

Los controles de configuración que antes vivían en el panel se han movido aquí; el panel
conserva el resumen de los horarios dentro de la tarjeta de estado y el interruptor para
activar o desactivar toda la automatización vive en Ajustes › Horario.

**Idioma (es/en):** los textos de la interfaz viven en un diccionario tipado
(`ui/src/lib/i18n.ts`): `es` es la fuente de los tipos y `en` debe completar exactamente las
mismas claves — si falta una traducción, falla el build. El contexto (`i18n-context.ts`)
expone el hook `useI18n()` con `t(clave, params)` (plantillas `{param}`) y el idioma activo
sale de `config.json › language`, así que la interfaz, la bandeja y las notificaciones
siguen un único ajuste. Formato con `Intl` por idioma (24 h en español, 12 h AM/PM en
inglés; duraciones «7 h 30 min» / «7h 30m»); los campos de hora son propios (dos segmentos
editables y AM/PM cuando corresponde) y guardan `HH:MM` en `config.json`. El `<html lang>`
se actualiza en vivo. Los logs del núcleo/shell y el diagnóstico técnico van siempre en
inglés.

**Desarrollador** (`/dev`): herramientas internas que no deben aparecer para el usuario
final (forzar Conectado/Invisible y visor del registro en vivo). La pestaña solo aparece
en la navegación — y la ruta solo es accesible — con el **modo desarrollador** activado en
Ajustes › Aplicación (`devMode` en `config.json`, por defecto `false`); con el modo
apagado, entrar en `/dev` redirige al panel.

Comunicación: `invoke` (Tauri commands) → `Core::handle_command`; el núcleo emite
`sidecar-message` → listener de la UI y del shell (bandeja/notificaciones). Todo ocurre
dentro del mismo proceso.

### 4.5 Estructura de archivos

```
steam-auto-status/
├─ src-tauri/            # app Rust (bandeja, ventana, núcleo, plugins, iconos)
│  ├─ tauri.conf.json
│  ├─ Cargo.toml
│  ├─ icons/             # iconos generados (icons/tray/ = iconos de bandeja por estado)
│  └─ src/
│     ├─ main.rs         # shell: bandeja, ventana, comandos y plugins
│     ├─ core.rs         # estado, temporizadores, aplicado de presencia y contrato UI
│     ├─ config.rs       # config.json: defaults, migración y sanitizado
│     ├─ schedule.rs     # ventana horaria y próxima transición
│     ├─ logging.rs      # status.log: rotación, cola y vaciado
│     ├─ steam.rs        # Toolhelp + ShellExecuteW
│     └─ updates.rs      # detección, caché y avisos de nuevas versiones
├─ ui/                   # React + TS + Tailwind + shadcn/ui (Vite)
│  ├─ components.json
│  └─ src/               # incluye assets/logo.svg (isotipo de la UI)
├─ assets/               # identidad visual y capturas del README (ver §4.9)
├─ package.json          # scripts raíz (dev, build)
├─ SPEC.md
└─ README.md
```

### 4.6 Datos y configuración

```
C:\Users\Juanky\Documents\steam-auto-status\
├─ config.json       ← editable a mano (horario, días, opciones)
├─ logs\
│  └─ status.log
└─ (restos opcionales de la versión antigua)
   ├─ auth.json       ← token viejo; la app no lo lee
   ├─ profile.json    ← avatar viejo; la app no lo lee
   └─ steam-data\     ← datos de sesión viejos; la app no los lee
```

- Ruta por defecto resuelta con la API de carpetas conocidas de Windows (no escrita a mano:
  funciona con Documents movida o redirigida a OneDrive). Configurable en ajustes.
- El **desinstalador no borra** esta carpeta: la configuración y los logs sobreviven a
  reinstalaciones.
- La app **no guarda credenciales ni tokens**. `auth.json`, `profile.json` y `steam-data/`
  son restos de versiones anteriores; el usuario puede borrarlos desde Ajustes › Cliente de
  Steam (con confirmación) y revocar el token en Steam.
- **Aviso OneDrive:** si Documents está sincronizada, esos restos antiguos pueden seguir en
  la nube hasta que se borren o se revoque el token.

Ejemplo de `config.json`:

```json
{
  "windows": [
    {
      "days": ["mon", "tue", "wed", "thu", "fri"],
      "allDay": false,
      "from": "17:30",
      "until": "01:00"
    }
  ],
  "paused": false,
  "manualPersona": null,
  "manualExpiresAt": null,
  "startWithWindows": false,
  "notifications": false,
  "devMode": false,
  "language": "es",
  "countdownPrecision": "seconds",
  "appBackground": "full"
}
```

`windows` es la lista de horarios. Cada entrada tiene `days` (días en que **empieza** la
franja), `allDay`, `from` y `until` en `HH:MM`; si `until <= from`, la franja termina al día
siguiente. Con `allDay: true` se ignoran `from`/`until` y la franja cubre `00:00 → 24:00`
del día de inicio; las horas se conservan para cuando se desactive. Una lista vacía equivale
a no tener programación: siempre Invisible. Las configuraciones antiguas con
`days`/`onlineFrom`/`onlineUntil` se migran al arrancar a un único bloque; los bloques sin
`allDay` reciben `false` y todo se reescribe con la forma nueva.

Los días no se repiten entre bloques. Al cargar una configuración con días duplicados se
reparan: un horario con horas concretas conserva el día frente a uno de «Todo el día»; si
ambos son del mismo tipo, lo conserva el primero.

`machineName` ya no existe: la app no reporta una máquina propia; usa la sesión normal del
cliente de Steam.

`language` (`"es"` | `"en"`) fija el idioma de la interfaz, la bandeja, el tooltip y las
notificaciones. Si falta (configs antiguas o primer arranque), se detecta del idioma de
Windows (es → Español, resto → English) y se persiste en el primer guardado.

`countdownPrecision` (`"hours"` | `"minutes"` | `"seconds"`, por defecto `"seconds"`) fija
el detalle de la cuenta atrás del panel: solo horas, horas y minutos, u horas, minutos y
segundos. El ajuste afecta solo a la UI (el núcleo sigue enviando `nextTransition`); las
configs antiguas reciben el valor por defecto y se reescriben al arrancar. Con más de 24 h
se mantienen los días por delante (`2 d 5 h 30 min 12 s`); si faltan menos unidades que la
precisión elegida, se muestra la unidad menor para no enseñar un cero.

`appBackground` (`"full"` | `"static"` | `"none"`, por defecto `"full"`) elige la rejilla de
puntos de toda la aplicación: **Completo** (los puntos activos siguen al puntero en cualquier
pestaña), **Estático** (solo la rejilla) o **Apagado** (sin fondo). Es un ajuste solo de UI: el
tinte sale de `data-status` y el movimiento, las pausas y el respeto a `prefers-reduced-motion`
viven en la interfaz. El núcleo lo valida, lo guarda y lo reemite en el estado; las configs
antiguas, con valores no válidos o sin el campo reciben `"full"` al arrancar (el antiguo
`cardBackground` se lee una vez para conservar el modo de la primera iteración).

`manualPersona` guarda `"online"`, `"invisible"` o `null`. Si falta o no es válido,
se usa `null` y el horario conserva su comportamiento habitual. `manualExpiresAt`
guarda el instante (ms epoch) en que caduca el control manual, o `null` si no hay
transición contraria calculable. Solo lo cambian el comando `setManualPresence`, la
edición de los horarios (que lo recalcula) y la propia caducidad; una caducidad ya
pasada al cargar se limpia al arrancar.

### 4.7 Empaquetado

- **Núcleo**: Rust compilado dentro del ejecutable (release optimizado). Ya no hay sidecar,
  `runtime/node.exe`, `bundle.resources` ni bundles intermedios.
- **Instalador**: `tauri build` con target **NSIS** (instalador `.exe`, instalación por
  usuario sin admin, idiomas español/inglés). `tauri.conf.json` no declara
   `bundle.resources`. Tamaño medido: **~3 MiB**; ejecutable de **~12,6 MiB** más
   desinstalador/atajos, sin contar WebView2, que es del sistema. Sin firma de
  código → Windows SmartScreen avisará en la primera ejecución ("Editor desconocido" → Más
   información → Ejecutar de todas formas). La firma de actualización de Tauri verifica el
   instalador descargado desde la app y es independiente de la firma de código de Windows.
   NSIS en modo pasivo de actualización usa la instalación existente, conserva la ruta,
   atajos y los datos de `Documents`, y vuelve a arrancar la app. Se conserva la entrada
   de inicio con Windows y su estado en el Administrador de tareas. La primera versión
   que incluye el updater se instala manualmente: en el instalador, elegir **No
   desinstalar** para actualizar sobre la anterior. La descarga manual sigue disponible.
- **WebView2**: ya viene preinstalado en Windows 10/11 (runtime de Edge); el instalador
  solo descarga el bootstrapper si faltara.
- **Releases**: tag `vX.Y.Z` → workflow `.github/workflows/release.yml` (GitHub Actions)
  compila en `windows-latest` e inyecta la versión del tag con `scripts/set-version.mjs`.
  Firma el instalador estable oficial (`steam-auto-status_X.Y.Z_x64-setup.exe`) después de
  renombrarlo. El workflow adjunta el ejecutable, su `.sig` y `latest.json` a un borrador,
  comprueba los digests subidos y solo entonces publica. Las prereleases conservan la
  descarga manual y quedan fuera del canal estable. `npm run build` y el disparo manual
  del workflow generan un instalador de comprobación sin necesitar la clave de producción.
  La clave privada vive fuera del repositorio, con copia de respaldo; Actions recibe
  `TAURI_SIGNING_PRIVATE_KEY` y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` como secretos.

### 4.8 Presupuesto de recursos

Mediciones y estimaciones durante el desarrollo (pueden variar):

| Estado | RAM | CPU |
|---|---|---|
| App Tauri (proceso principal, release) | ~34–35 MB (medido en bandeja y con ventana; ~6,5 MB privados) | bajo |
| Ventana abierta (procesos WebView2) | procesos temporales aparte, se liberan al destruirla | según la animación de la UI |
| Ventana minimizada u oculta | WebView2 suspendido: los procesos siguen reservados | ≈ 0 % (renderer y GPU) |

En reposo (ventana cerrada) queda solo el proceso principal ≈ **35 MB**. Ya no hay sidecar
Node (~51 MB), así que el total baja de ~85 MB a ~34 MB. En desarrollo hay procesos extra
(vite, wrappers de npm, CLI de Tauri) que no existen en la app instalada. Electron fue
descartado por mantener toda su pila (~150–250 MB) incluso minimizado. Instalador medido:
**~3 MiB**; ejecutable de **~12,6 MiB**, sin runtime de Node ni recursos extra.

Con la ventana minimizada u oculta, `main.rs` sincroniza el estado real de la ventana
(`is_minimized() || !is_visible()`) con el controlador WebView2 y emite `window-suspended`;
la UI detiene la cuenta atrás de 1 s y las animaciones CSS. WebView2 no detecta por sí solo
la minimización del host, así que sin esta sincronización Chromium seguía pintando (≈ 3,7 %
de CPU en el grupo WebView2 medido con la ventana minimizada). Con el cambio, la misma
medición con la ventana minimizada da ≈ 0,03 % en total (GPU 0 %).

### 4.9 Identidad visual (logo e iconos)

Isotipo propio: un anillo formado por dos arcos (azul `#64C4FD` arriba-izquierda, slate
`#6C819E` abajo-derecha), la persona en el centro y dos puntos en los huecos del anillo. El
punto superior derecho es el **indicador de estado**: verde `#4DD4A0` con Conectado, slate
con Invisible. Paleta: `#132337` (fondo), `#64C4FD`, `#4DD4A0`, `#6C819E`.

- **Fuente de verdad**: los SVG de `assets/` — `icon-source.svg` (icono de app, con
  recuadro redondeado), `icon-tray-online.svg` / `icon-tray-invisible.svg` (variantes de
  bandeja, sin recuadro y más gruesas, para que el estado se lea a 16 px) y
  `logo-glyph.svg` (isotipo sin recuadro, para superficies propias de la UI).
- **Generación**: `npm run tauri -- icon assets/icon-source.svg` rellena `src-tauri/icons/`
  (también crea `android/` e `ios/`, que no se usan en Windows y se pueden borrar). Los PNG
  de bandeja (32 px) salen de cada SVG con
  `npm run tauri -- icon <svg> -o <dir> --png 32`.
- **Iconos de bandeja incrustados**: `main.rs` los carga con `include_bytes!` desde
  `src-tauri/icons/tray/` (feature `image-png` de Tauri), así que no son `bundle.resources`.
- **Derivados versionados**: `assets/icon-source.png` (maestro 1024),
  `assets/logo-lockup.png` y `assets/logo-lockup-dark.png` (lockup horizontal con el nombre,
  tinta oscura/clara para fondos claros/oscuros), `assets/social-preview.png` (vista previa
  del repositorio, 1280×640; se sube a mano en los ajustes de GitHub) y
  `assets/screenshots/main-screenshot.png` (captura principal del README, 1440×1080, con el
  dashboard y los ajustes sobre un fondo degradado).
- **README**: abre con el lockup conmutado por tema con `<picture>` y
  `prefers-color-scheme` (así el nombre se lee en claro y en oscuro), el eslogan y los
  badges; debajo va `main-screenshot.png`, centrada y a todo el ancho.

## 5. Limitaciones conocidas

1. **PC apagado ⇒ sin cambio.** La app solo actúa si el PC está encendido con Steam
   ejecutándose en ese momento. Sin PC no hay cliente local que controlar.
2. **Steam tiene que estar abierto y con sesión iniciada.** Si está cerrado, el usuario ya
   está Offline y la app no puede cambiarlo; espera a que vuelva y aplica el horario.
3. **Solo controla el cliente local.** Si otra sesión o dispositivo (app móvil, Steam Deck,
   chat web) está `Online`, los amigos pueden verte Conectado aunque el PC esté Invisible o
   cerrado. La app no puede cambiar esas otras sesiones.
4. **El comando local no confirma el resultado.** Si Steam está en modo Offline, en la
   pantalla de inicio de sesión, sin foco o corriendo como administrador, puede ignorar la
   URL. La UI muestra el último comando enviado y el estado del proceso, no una garantía de
   la presencia real; «Reaplicar» permite reintentar. El envío usa `ShellExecuteW` en un hilo
   con timeout de 2 s: un shell lento no congela la app, pero tampoco confirma la entrega.
5. **Toolchain de desarrollo**: requiere Node (solo para la UI/Vite) y Rust (rustup) + MSVC
   Build Tools (~2–3 GB la primera vez), solo en la máquina de desarrollo. La máquina final
   no necesita Node: el ejecutable es Rust y WebView2 ya está en Windows 10/11.
6. **ToS:** automatizar la presencia de la propia cuenta es zona gris del Steam Subscriber
   Agreement (cláusula de automatización). Esta versión elimina el patrón de logons y
   reconexiones que podía resultar sospechoso, pero la decisión y responsabilidad siguen
   siendo del usuario.
7. **Los comandos `steam://friends/status/*` son una interfaz local de Steam**, usada por su
   propio menú pero no una API pública con garantía. Una actualización del cliente podría
   cambiarlos o dejar de atenderlos; en ese caso habría que ajustar `steam.rs`. El fallback
   sería automatización de UI/CEF o solo recordatorios, y no se usará salvo que haga falta.

## 7. Cómo verificar que funciona

1. `npm install` y `npm run dev`; abrir el panel desde la bandeja. Con sesión iniciada,
   verificar que la cabecera muestra el nombre y avatar disponibles y «Sesión detectada»
   en una sola línea, incluso con presencia Invisible. Cerrar sesión o cambiar de cuenta en
   Steam: el perfil anterior debe desaparecer o actualizarse en la siguiente consulta.
   Con Steam sin conexión, comprobar que la etiqueta describe la detección local y no
   promete conectividad. `cargo test` debe pasar.
2. En modo automático, comprobar que «Ponerme online» está deshabilitado dentro de una
   franja y «Ponerme invisible» fuera, y que el otro botón está disponible. En ambos
   casos, pulsar el botón disponible y comprobar que el botón del horario sigue
   deshabilitado y que su tooltip explica el motivo. Pedir a un amigo (o cuenta alt)
   que confirme el cambio en Steam.
   Reiniciar la app con la elección activa, comprobar que se
   conserva y pulsar «Volver al horario» para recuperar la cuenta atrás. Con una franja
   que cambie pronto, elegir el estado contrario al horario, comprobar que la tarjeta
   muestra «Manual hasta las …» con su cuenta atrás y que, al llegar esa transición,
   vuelve a Automático y manda el horario. Repetir con la automatización pausada:
   al caducar se mantiene la pausa y no se envía el horario. Si otra sesión
   está Online, ciérrala para aislar la prueba.
3. Cerrar Steam y comprobar que el panel pasa a «Steam cerrado» y que no se envía nada.
   Volver a abrirlo: tras unos segundos debe aplicar el estado deseado (reintentos a 10/40/90
   s mientras el cliente inicia sesión). «Reaplicar ahora» debe forzar un nuevo envío.
4. Dejar el modo automático y comprobar en el log/UI que los cambios ocurren a las 17:30
   y a la 01:00.
5. Comprobar que al cerrar la ventana los procesos WebView2 desaparecen y el consumo en
   reposo baja al rango esperado (~35 MB medido en release; puede variar en la app instalada).
6. Activar «Iniciar con Windows» en Ajustes › Aplicación, reiniciar el PC y comprobar que arranca minimizada en
   bandeja y aplica el estado correcto. Actualizar sobre la versión anterior con la
   opción activada: al abrir la app, la entrada debe haberse recreado y el siguiente
   inicio de sesión debe arrancar oculta en bandeja. Repetir con la app desactivada en
   el Administrador de tareas: la entrada no debe recrearse. Desactivar «Iniciar con
   Windows» en la app y reiniciar: tampoco debe recrearse.
7. Generar el instalador (`npm run build`), instalarlo y verificar que los datos de
   `Documents\steam-auto-status\` se conservan y todo sigue funcionando. No debe quedar ningún
   proceso `node.exe` ni carpeta `sidecar/` en la instalación. Si `config.json` no tenía
   `countdownPrecision` ni `appBackground`, deben aparecer con `"seconds"` y `"full"` al
   arrancar.
8. Si vienes de la versión antigua, comprobar que Ajustes › Cliente de Steam detecta los
   restos (`auth.json`, `profile.json`, `steam-data/`), que la confirmación los borra y que
   `config.json` y `logs/` se conservan. Revocar el token en Steam es un paso manual.
9. Cambiar el idioma en Ajustes › Aplicación y comprobar que interfaz, bandeja (menú y
   tooltip) y notificaciones cambian al momento, y que se mantiene tras reiniciar la app.
10. Comprobar la ventana sin marco: arrastrarla desde la barra superior, minimizarla,
    maximizarla y restaurarla (el icono cambia) y cerrarla. Al minimizarla, el grupo WebView2
    del Administrador de tareas debe bajar a ≈ 0 % de CPU; al restaurarla desde la barra de
    tareas o desde «Inicio» debe responder y la cuenta atrás actualizarse. Al cerrar,
    la ventana desaparece y la app sigue en la bandeja; al abrirla de nuevo se recrea sin
    marco. Probar «Ajustes» con la ventana abierta y cerrada. Probar el control manual
    desde la bandeja, incluidas las opciones deshabilitadas con Steam cerrado, el retorno
    al horario con una elección manual activa y el texto al pausar y reanudar el horario.
11. En Ajustes › Horario, apagar y encender el interruptor (los controles se bloquean),
    editar las horas con los campos segmentados (24 h en español, 12 h AM/PM en inglés),
    arrastrar los extremos de la franja en pasos de 5 min y probar una franja que cruce
    medianoche. Añadir un segundo horario (con L–V existente debe proponer S–D), cambiar sus
    horas y comprobar que el panel muestra ambos y que las transiciones respetan la unión;
    borrar un horario y comprobar que el primero sigue funcionando. Activar «Todo el día» en
    un bloque y comprobar que cubre el día completo, que al desactivarlo vuelven las horas
    anteriores y que con todos los días en «Todo el día» el panel muestra «Sin próximo
    cambio». Intentar añadir a un horario un día que ya está en otro: no debe cambiar la
    configuración y debe aparecer el toast warning abajo a la derecha; quitarlo del horario
    original debe dejarlo disponible. En Ajustes › Apariencia, cambiar la precisión de la
    cuenta atrás y comprobar que el panel la aplica al momento.
12. En Ajustes › Apariencia, probar el fondo de la aplicación en Panel, Ajustes y
    Desarrollador: **Completo** (los puntos siguen al puntero en toda la ventana, no se quedan
    en el centro al salir y desaparecen al abandonar la ventana), **Estático** (solo rejilla)
    y **Apagado** (sin fondo). Reiniciar y comprobar que se conserva; con «Efectos de
    animación» desactivados en Windows el fondo queda estático.
13. Con una versión instalada anterior a la última release estable, arrancar con la
    ventana visible. Confirmar que el diálogo aparece al terminar la búsqueda de inicio,
    sin cerrar ni volver a abrir la ventana. En una prueba sin avisos previos, arrancar
    solo en bandeja: debe llegar un único aviso de Windows con el nombre e icono de la
    app y aparecer el diálogo al abrir la interfaz. Descartarlo y reiniciar: la misma
    versión debe seguir disponible en **Ajustes › Acerca de** sin repetir los avisos.
    Buscar manualmente y comprobar que el diálogo vuelve a abrirse y que la descarga
    apunta al instalador de esa versión. Sin conexión, la consulta debe informar del
    error y conservar la actualización conocida.
14. Probar dos instaladores Windows x64 compatibles con versiones crecientes en una
    instalación de prueba. Antes de actualizar, usar una ruta de instalación personalizada
    y guardar un horario identificable. Desde **Instalar y reiniciar**, comprobar que NSIS
    no pregunta si se quiere desinstalar, que arranca la nueva versión automáticamente y
    que se mantienen ruta, atajos, horarios, configuración y registros. Repetir con inicio
    con Windows activo y con la entrada deshabilitada en el Administrador de tareas.
    Cortar la descarga o servir una firma inválida desde un canal de prueba con su propia
    clave: la versión anterior debe seguir utilizable y el diálogo debe ofrecer reintento
    y descarga manual. Una release distinta a la confirmada debe volver a pedir
    confirmación. No publicar un tag de producción solo para probar.
    Para montar la prueba, usar una copia aislada con identificador, nombre y datos
    distintos. Configurar una clave de prueba y redirigir la detección de releases, la
    URL validada del instalador y el endpoint de Tauri al mismo servidor de pruebas.
    Compilar las dos versiones con `npm run set:version -- X.Y.Z` y `npm run build`;
    firmar el instalador superior con `npm run tauri -- signer sign --app-version X.Y.Z <instalador>` y servir
    su firma en `latest.json` junto con su URL de pruebas.

## 8. Entorno

- Máquina: Windows (win32). Workspace: `C:\Users\Juanky\Documents\code\projects\steam-auto-status`
- Node.js v24.12.0 · npm 11.6.2 · Python 3.12.10 · git 2.52.0 (Node solo para UI/build;
  la app instalada no ejecuta Node)
- GitHub CLI (`gh`) para la gestión del repositorio
- Repositorio remoto: `steam-auto-status` (rama `main`); los datos de la app viven en
  `Documents` y **nunca** en el repo (`.gitignore` excluye datos y restos de credenciales)
- Toolchain de desarrollo instalada: rustup + MSVC Build Tools (ya operativos); la Tauri
  CLI llega con la devDependency `@tauri-apps/cli` (`npm run tauri`)

## 9. Flujo de trabajo (acordado con el usuario)

- Todo el trabajo nuevo se hace en la rama **`dev`**; `main` permanece estable.
- **Nada se commitea por iniciativa del agente**: propone el mensaje y espera el OK. «Haz
  los commits» significa commitear **y subir a `dev`** (el trabajo no se queda solo en
  local); el merge a `main` y los releases se hacen solo cuando el usuario lo pide, tras
  verificar el bloque en su máquina.
- **Paso a paso:** No generes toda la app de golpe. Espera a que el usuario pida módulos específicos
- **Comentarios:** Documenta las partes complejas
- **Releases:** el usuario decide la versión (major/minor/patch a su criterio) y se corta
  el tag `vX.Y.Z` desde `main`. GitHub Actions compila y publica la release con el
  instalador adjunto (`.github/workflows/release.yml`); el tag es la fuente de verdad de
  la versión. El workflow publica con notas autogeneradas desde los commits convencionales
  (`feat:`, `fix:`…) desde el tag anterior. **Las notas curadas no viven en el repo**:
  `release-notes/` está en `.gitignore` y solo existe en local; tras publicar CI, se
  aplican con `gh release edit vX.Y.Z --notes-file release-notes/vX.Y.Z.md`.
- **Idioma**: todo en **inglés** — código (incluidos comentarios), commits y release notes.
- **Título de la release**: `vX.Y.Z - The <Tema> Update`, donde `<Tema>` resume en inglés
  lo más importante de la release (Title Case; el título siempre termina en "Update"). La
  fuente es la primera línea de `release-notes/vX.Y.Z.md` (archivo local, fuera del repo),
  un comentario HTML oculto con el formato `<!-- title: vX.Y.Z - The <Tema> Update -->`.
  CI publica con el título por defecto `Steam Auto Status vX.Y.Z` y después se aplica el
  título curado con `gh release edit`.
- **Estilo de las release notes**: en inglés, con emojis **en los títulos de sección** y
  formato amigable. Estructura: (1) contexto breve de la actualización; (2) sección
  destacada `## <emoji> <título descriptivo>` con lo más importante, relacionada con el
  `<Tema>` del título pero sin repetirlo (p. ej. "The Settings Update" → "⚙️ Settings
  module"), seguida de un párrafo y bullets `- **Nombre**: descripción`; (3) `## ✨ What's
  new` con el resto de novedades. Instalación, datos, requisitos y actualización viven en
  el README, no en las notas. El cuerpo publicado en GitHub debe ser igual a
  `release-notes/vX.Y.Z.md`.
- **Aviso previo**: no se hacen commits ni pushes sin previo aviso al usuario.
