# Arquitectura de `kindred-link` (Lamb & Wolf)

Este documento registra las decisiones técnicas vigentes de la beta (Fase 1, red local LAN) y las costuras de extensión para Fase 2 (datos móviles y notificaciones push).

## Decisiones Implementadas

### 1. Host de escritorio: **Lamb** (`lamb/`) en Rust nativo puro
- **Sin Electron ni WebView2:** binario único portable en Rust (`lamb.exe`, ~3,1 MB) con consumo mínimo en reposo (~5,6 MB de Working Set privado y ~0,0 % de CPU).
- **Instancia única y bandeja nativa Win32:** mutex `Local\KindredLinkLambSingleInstance` para traer al frente la instancia activa si se vuelve a ejecutar `lamb.exe`. Clic izquierdo en el tray abre la ventana (*Estado* o *Vincular Wolf*); clic derecho abre el menú contextual (incluyendo *Copiar diagnóstico* sanitizado, *Ajustes* e *Iniciar con Windows*).
- **Ventana nativa GDI+ con antialiasing y doble buffer:** tamaño fijo escalado por DPI (`380 × 520` px) para las vistas **Estado**, **Vincular Wolf** (QR/PIN) y **Ajustes**. Incluye una sección desplegable en memoria (**Últimos movimientos**, *ring buffer* de 20 eventos sin persistir en disco ni nombres ocultos de Ranked).
- **Assets de Wolf embebidos:** el build estático de `wolf/dist` (incluyendo `manifest.webmanifest` y `sw.js`) se incrusta dentro de `lamb.exe` con `rust-embed`.
- **Actualizador manual:** consulta `releases/latest` en GitHub únicamente cuando el usuario lo solicita desde *Ajustes*, verificando URL confiable y cabecera PE antes del reemplazo seguro del ejecutable.
- **TLS nativo en Windows:** `reqwest` y `tokio-tungstenite` usan `native-tls` (Schannel) sin dependencias C/asm externas.

### 2. Almacenamiento en `%LOCALAPPDATA%` con modo portable opcional
- Por defecto, `lamb` almacena `config.json`, `devices.json` y la caché de Data Dragon en `%LOCALAPPDATA%\KindredLink` para no ensuciar `Descargas` ni `Escritorio`.
- Si existe un archivo `portable.txt` o una carpeta `data/` junto a `lamb.exe`, activa modo portable usando `./data` (con fallback a `%LOCALAPPDATA%` si no hay permisos de escritura).
- `config.json` no almacena credenciales ni tokens de la LCU.

### 3. Descubrimiento pasivo de la LCU y fallback configurable
1. Campo opcional `league_install_path` en `config.json` (útil para instalaciones personalizadas o PBE).
2. Lectura de `C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml` (`product_install_full_path`).
3. Rutas estándar de respaldo (`C:\Riot Games\League of Legends`, `D:\Riot Games\League of Legends`).
4. Apertura del `lockfile` en modo compartido (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`), sin abrir *handles* de proceso ni leer memoria.
5. **Backoff pasivo y reescaneo manual:** sondeo cada `2 s` (sube a `5 s` tras varios intentos con LoL cerrado) y endpoint `POST /api/v1/lcu/rescan` para despertar al supervisor al instante desde Lamb o Wolf.

### 4. Suscripción WebSocket selectiva a la LCU
En lugar de suscribirse al evento global `OnJsonApiEvent`, Lamb se suscribe únicamente a los 14 eventos WAMP de los dominios necesarios (`MVP_LCU_EVENTS` en `lamb/src/lcu/client.rs`):
- `OnJsonApiEvent_lol-gameflow_v1_gameflow-phase`
- `OnJsonApiEvent_lol-gameflow_v1_availability`
- `OnJsonApiEvent_lol-gameflow_v1_session`
- `OnJsonApiEvent_lol-game-queues_v1_queues`
- `OnJsonApiEvent_lol-summoner_v1_current-summoner`
- `OnJsonApiEvent_lol-lobby_v2_lobby`
- `OnJsonApiEvent_lol-lobby_v1_parties`
- `OnJsonApiEvent_lol-lobby_v2_party`
- `OnJsonApiEvent_lol-lobby_v2_received-invitations`
- `OnJsonApiEvent_lol-matchmaking_v1_ready-check`
- `OnJsonApiEvent_lol-matchmaking_v1_search`
- `OnJsonApiEvent_lol-champ-select_v1_session`
- `OnJsonApiEvent_lol-perks_v1_currentpage`
- `OnJsonApiEvent_lol-perks_v1_pages`

### 5. Localización y caché de Data Dragon
- Localización por defecto: `es_MX` (configurable mediante `locale` en `config.json`).
- Wolf nunca realiza peticiones externas: Lamb descarga y cachea por parche los datos e íconos estáticos de Data Dragon en disco local y los sirve por LAN con validación estricta de rutas, extensiones de imagen permitidas y límite de tamaño (`2 MB` por asset).

### 6. Emparejamiento y transporte LAN seguro
- **Selección inteligente de IP LAN:** filtra adaptadores virtuales (WSL, Hyper-V, VPNs, loopback) priorizando la interfaz física con salida a la red local, con selector manual si hay varias interfaces activas.
- **Códigos de un solo uso y dispositivos:** QR o PIN de 6 dígitos (expiración 120 s, máximo 5 intentos), nombre legible derivado del *User-Agent*, deduplicación por `clientInstanceId` persistente y revocación individual (`DELETE /api/v1/devices/{id}`) o global.
- **Respaldo de invitaciones con Wolf abierto:** además de eventos WAMP y fallback a `/lol-lobby/v1/parties/player`, Lamb refresca invitaciones con *throttling* en `GET /api/v1/state` y cada `4 s` únicamente mientras haya un cliente Wolf conectado fuera de partida.

### 7. Desacoplamiento de transporte (Fase 2)
El motor central (`core::engine`) opera exclusivamente sobre un snapshot normalizado de estado (`KindredState`), comandos manuales explícitos y eventos de dominio. La capa de transporte LAN (`transport::lan`) es intercambiable o extensible en Fase 2 para habilitar acceso por datos móviles (túnel/relay HTTPS), instalación PWA nativa en Android y notificaciones push sin reescribir la lógica de la LCU ni la interfaz de Wolf.

## Identidad Visual (Dualidad Kindred)
- **Wolf (`wolf/`):** tema oscuro minimalista — fondo obsidiana `#120A19`, superficies `#1C1126`, texto y CTAs en marfil `#F4F1FA`.
- **Lamb (`lamb/`):** tema claro invertido — fondo marfil suave `#F6F5FA`, tarjetas `#FFFFFF`, acento ciruela oscuro `#2E1545`.
- **Idioma de UI:** español (`lang: "es"` en `manifest.webmanifest`).
- **Íconos integrados** en `lamb/assets/icons/`, `wolf/public/icons/` y `assets/brand/`.
