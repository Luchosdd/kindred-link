# Arquitectura de `kindred-link` (Lamb & Wolf)

Este documento registra las decisiones técnicas aprobadas para el MVP (Fase 1, solo LAN) y las costuras de extensión para Fase 2 (datos móviles y notificaciones push).

## Decisiones Aprobadas

### 1. Host de escritorio: **Lamb** (`lamb/`) en Rust nativo puro
- **Sin Electron ni WebView2:** binario único portable en Rust (`lamb.exe`) con mínimo consumo de RAM y CPU en reposo.
- **Bandeja del sistema nativa Win32** (Hito 3) con íconos activo/inactivo (`tray-active-*.png`, `tray-idle-32.png`).
- **Micro-ventana nativa GDI para emparejamiento** (Hito 3): muestra el código QR, el código manual y el selector de IP LAN; al cerrarla, Lamb permanece únicamente en la bandeja del sistema con consumo mínimo.
- **Assets de Wolf embebidos:** el build estático de `wolf/` se incrusta dentro de `lamb.exe` (Hito 5), evitando archivos sueltos en tiempo de ejecución.
- **TLS nativo en Windows:** `reqwest` y `tokio-tungstenite` usan `native-tls` (Schannel) para evitar dependencias C/asm externas y compilar limpiamente en `x86_64-pc-windows-gnullvm`.

### 2. Almacenamiento portable con fallback seguro
- Por defecto, `lamb` almacena `config.json` y la caché de Data Dragon en `./data` junto al ejecutable (`current_exe()`).
- Si ese directorio no tiene permisos de escritura (verificado mediante un archivo temporal `.write_test`), hace fallback automático a `%LOCALAPPDATA%\KindredLink`.
- `config.json` no almacena credenciales ni tokens de la LCU.

### 3. Descubrimiento pasivo de la LCU y fallback configurable
1. Campo opcional `league_install_path` en `config.json` (útil cuando la instalación no figura en metadatos estándar).
2. Lectura de `C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml` (`product_install_full_path`).
3. Rutas estándar de respaldo (`C:\Riot Games\League of Legends`, `D:\Riot Games\League of Legends`).
4. Apertura del `lockfile` en modo compartido (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`), sin abrir *handles* de proceso ni leer memoria.

### 4. Suscripción WebSocket selectiva a la LCU
En lugar de suscribirse al evento global `OnJsonApiEvent`, Lamb se suscribe únicamente a los eventos WAMP de los dominios del MVP para minimizar CPU y ruido:
- `OnJsonApiEvent_lol-gameflow_v1_gameflow-phase`
- `OnJsonApiEvent_lol-gameflow_v1_session`
- `OnJsonApiEvent_lol-lobby_v2_lobby`
- `OnJsonApiEvent_lol-lobby_v2_lobby_members`
- `OnJsonApiEvent_lol-matchmaking_v1_ready-check`
- `OnJsonApiEvent_lol-matchmaking_v1_search`
- `OnJsonApiEvent_lol-champ-select_v1_session`
- `OnJsonApiEvent_lol-perks_v1_currentpage`
- `OnJsonApiEvent_lol-perks_v1_pages`

### 5. Localización y caché de Data Dragon
- Localización por defecto: `es_MX` (configurable en `config.json`).
- Wolf nunca realiza peticiones externas: Lamb descarga y cachea por parche los datos e íconos estáticos de Data Dragon en disco local y los sirve a través de la LAN.

### 6. Selección inteligente de IP LAN para el QR (Hito 2–3)
- Al generar la URL de emparejamiento, Lamb filtrará adaptadores virtuales (WSL, Hyper-V, VPNs, loopback) priorizando la interfaz física con ruta real hacia la red local.
- Si existen varias interfaces válidas, la micro-ventana GDI del QR permitirá alternar entre ellas (y persistir `preferred_lan_ip` en `config.json` si el usuario lo elige).

### 7. Desacoplamiento de transporte (Fase 2)
El motor central (`core::engine`, Hito 2) opera exclusivamente sobre un snapshot normalizado de estado (`KindredState`), comandos manuales explícitos y eventos de dominio. La capa de transporte LAN (`transport::lan`) será intercambiable o extensible en Fase 2 para habilitar acceso por datos móviles (túnel/relay) y notificaciones push sin reescribir la lógica de la LCU ni la interfaz de Wolf.

## Identidad Visual
- Fondo principal: `#170920`
- Idioma de UI: español (`lang: "es"` en `manifest.webmanifest`)
- Íconos integrados en `lamb/assets/icons/`, `wolf/public/icons/` y `assets/brand/`.
