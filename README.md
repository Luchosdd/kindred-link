# kindred-link

Control remoto móvil liviano para el flujo previo a una partida de **League of Legends** en red local (LAN). Compuesto por **Lamb** (host nativo en Windows 10/11) y **Wolf** (cliente móvil web/PWA embebido dentro del mismo `lamb.exe`).

## Funcionalidades principales

- **Lobby:** crear salas (colas de LoL), ver los nombres del grupo, cancelar la búsqueda incluso sin ser líder, enviar y recibir invitaciones (con alerta sonora/háptica suave), botón **Jugar de nuevo** en post-partida, selector de roles en Draft/Ranked, configuración de slots en **Swiftplay** y avisos de penalización por *dodge* o baja prioridad.
- **Ready Check:** aceptación o rechazo manual con cuenta regresiva sincronizada y alertas sonoras/hápticas.
- **Champ Select completo:** *hover*, *ban* y *pick* con confirmación real por turno, aviso de turnos restantes (*«¡Siguiente turno sos vos!»* / *«Te toca en N turnos»*), campeones favoritos (*mains*), intercambios de orden/rol/campeón, intercambio rápido de hechizos (`⇄`), preferencia de **tecla de Flash (`Auto` / `D` / `F`)** sincronizada entre Lamb y Wolf, runas recomendadas + editor, skins/chromas con tarjeta **Aleatorio**, chat de equipo en solo lectura (con nombres reales en Lobby y anonimizado en Champ Select), soporte **ARAM** (*reroll* y banca) y **Arena** (Valentía y favoritos del público).
- **Resumen de partida (`InProgress` / `EndOfGame`):** campeón propio, rol, hechizos D/F, cola/mapa y cronómetro en vivo (o duración final en post-partida junto a **Jugar de nuevo**), sin exponer datos de terceros.
- **Reconexión silenciosa en segundo plano:** al volver desde otra app o desbloquear el celular, Wolf resincroniza estado vía HTTP + chequeo de WebSocket zombie, y mantiene la pantalla encendida (*Screen Wake Lock*) solo durante *Champ Select*.
- **Bandeja del sistema (Lamb):** vinculación por QR o PIN de un solo uso, selector directo de interfaz LAN y aviso de cambio de IP, ayuda de red y botón **Permitir en Firewall** (1 clic), gestión individual de dispositivos, registro desplegable de **Últimos movimientos**, y ventana de **Ajustes** en 2 pestañas (**General** / **LoL y Datos**) con *Iniciar con Windows*, comprobación manual de actualizaciones desde GitHub Releases, idioma regional de Data Dragon (**México / Argentina / España**), acceso rápido a la carpeta de datos y limpieza de caché.

## Decisiones clave

- **100 % *user-mode* (compatible con Riot Vanguard):** usa únicamente la LCU API local (`127.0.0.1`) y lectura pasiva del `lockfile` con permisos `asInvoker`, sin lectura de memoria, hooks ni inyección.
- **Sin automatizaciones ni ventajas injustas:** no incluye *auto-accept*, *auto-pick* ni *auto-ban*, y mantiene el anonimato estricto en *Champ Select*.
- **Rust nativo sin WebView ni Electron:** un único binario `lamb.exe` (~3,2 MB) con **~5,6 MB de RAM** (Working Set privado) y **~0,0 % de CPU** en segundo plano (medido con LoL abierto y conectado).
- **100 % LAN y cero telemetría:** diseñado exclusivamente para red local, sin analytics ni servidores externos; solo descarga y cachea localmente por parche los assets estáticos de Data Dragon.

## Requisitos y aclaraciones

- **Sistema operativo:** por ahora **Lamb** es solo para **Windows 10/11**. **Wolf** funciona en Android y iPhone desde el navegador.
- **Misma red local (LAN/Wi-Fi):** la PC y el celular deben estar en la misma red. La primera vez, permití el acceso de `lamb.exe` en el **Firewall de Windows** (podés usar el botón **Permitir en Firewall** desde Lamb).
- **Idioma:** la interfaz está en español y podés elegir la región de **Data Dragon** (**México** `es_MX`, **Argentina** `es_AR` o **España** `es_ES`) desde **Lamb → Ajustes → LoL y Datos** (o `locale` en `config.json`, ej. `en_US`).
- **Cliente live:** detecta `league_of_legends.live` automáticamente. Si usás PBE u otra ubicación, indicá `league_install_path` en `config.json`.
- **Windows SmartScreen:** al ser un `.exe` nuevo sin firma digital paga, Windows puede mostrar *"Windows protegió su PC"* la primera vez (se omite con *Más información → Ejecutar de todas formas*).

## Uso rápido

1. Descargá `lamb.exe` desde [GitHub Releases](https://github.com/Luchosdd/kindred-link/releases/latest) (o compilalo) y ejecutalo — aparecerá en la bandeja del sistema de Windows.
2. Permití el acceso en el Firewall de Windows (red Privada) si te lo solicita.
3. Escaneá el **QR** (o ingresá el **PIN**) desde el celular en la misma red Wi-Fi.
4. *(Opcional)* Agregá Wolf a la pantalla de inicio desde el menú del navegador móvil o desde el botón `ⓘ` de Wolf.

Los datos de configuración, dispositivos vinculados y caché se guardan en `%LOCALAPPDATA%\KindredLink` (para modo portable en `./data` junto a `lamb.exe`, creá un archivo vacío `portable.txt`).

## Compilación

Desde la raíz del repositorio en PowerShell:

```powershell
.\build-release.ps1
```

Ejecuta `typecheck`, tests y build de `wolf/`, tests y `clippy --all-targets -- -D warnings` de `lamb/`, y empaqueta `wolf/dist` dentro de `lamb/target/release/lamb.exe`.

## Aviso legal

kindred-link isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
