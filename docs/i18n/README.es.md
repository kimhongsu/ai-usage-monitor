<!-- LANGUAGE_SWITCHER -->
[English](../../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | **Español** | [हिन्दी](README.hi.md)
<!-- /LANGUAGE_SWITCHER -->

# AI Usage Monitor para KDE Plasma 6

Un widget de panel de KDE Plasma 6 que muestra los límites de uso de las herramientas de programación con IA: cuánto has consumido de la ventana de sesión de 5 horas y de la ventana semanal de 7 días, y cuánto falta para que cada una se restablezca.

Este proyecto es un port a KDE Plasma de [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) de Code Zeno, un widget para la barra de tareas de Windows. El aspecto del widget original (su tema clásico por defecto) y sus reglas de consulta del uso se han adaptado al entorno de KDE Plasma 6.

| Panel oscuro | Panel claro |
|---|---|
| ![Widget en un panel oscuro](../images/panel-dark.png) | ![Widget en un panel claro](../images/panel-light.png) |

- Compatible: **Claude Code** y **Codex**. Cada uno se activa o desactiva en los ajustes; con los dos activos se muestran uno al lado del otro.

## Características

- **Panel:** para cada proveedor activado, dos filas (`5h`, `7d`) de barras de 10 segmentos con el porcentaje de uso y el tiempo hasta el restablecimiento junto a cada barra (`40% 2h`, `6% 3d`), además de una insignia numérica como la del icono de bandeja original. Una línea vertical punteada en cada barra marca cuánto podrías haber usado hasta ahora si repartieras el límite de forma uniforme en su periodo: si el uso queda a la izquierda vas con margen, y si queda a la derecha lo estás usando más rápido. Para Claude Code, el límite semanal de Fable tiene su propia columna pequeña. El color de la insignia pasa de naranja a ámbar y a rojo cuando el uso alcanza el 50%, 70%, 85% y 95%.
- **Varios proveedores:** como en el original, cada proveedor tiene su propio bloque, colocados uno junto a otro, y las barras se reducen a `ceil(10 / número de proveedores)` segmentos.
- **Tooltip (información emergente):** una línea de resumen por proveedor, por ejemplo `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`.
- Codex indica la duración de cada ventana; una ventana que no es de 7 días (por ejemplo, la de 30 días del plan gratuito) se etiqueta con su duración, como `30d`.
- **Popup (clic izquierdo):** detalles por proveedor: límites de sesión, semanales y por modelo, créditos extra, horas de restablecimiento, hora de la última actualización, errores y avisos de espera, y un botón que abre la página de uso del proveedor.
- **Menú contextual (clic derecho):** actualizar ahora, abrir la página de uso de un proveedor, actualizar cada 1/5/15/60 minutos y mostrar el uso restante en lugar del uso consumido.
- Funciona en paneles horizontales y verticales, sigue los temas claro y oscuro de Plasma y no tiene telemetría.

## Cómo funciona

| Parte | Ubicación | Función |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | Lee la sesión local de cada proveedor, llama a su API de uso e imprime una línea de JSON |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | Ejecuta el backend con un temporizador y dibuja el widget del panel |

El código específico de cada proveedor vive solo en los adaptadores de proveedor (`backend/src/providers/<id>/` y la tabla `PROVIDERS` de `package/contents/code/format.js`). Las reglas de diseño y de nomenclatura están en [`docs/DESIGN.md`](../DESIGN.md).

## Requisitos

- KDE Plasma 6.0 o posterior (Wayland o X11) con `kpackagetool6`
- Una toolchain de Rust (`cargo`); se recomienda [rustup](https://rustup.rs). `install.sh` busca primero `~/.cargo/bin/cargo`.
- Para Claude Code: haber iniciado sesión en Claude Code (`~/.claude/.credentials.json`, o el directorio indicado en `CLAUDE_CONFIG_DIR`). Cuando el token ha caducado, el backend ejecuta `claude -p .` para que Claude Code renueve su propio token, igual que hace la aplicación original, por lo que `claude` debe estar en tu `PATH`.
- Para Codex: haber iniciado sesión en la CLI de Codex con una cuenta de ChatGPT (`~/.codex/auth.json`, o el directorio indicado en `CODEX_HOME`). Un inicio de sesión con clave de API no tiene límites de uso que mostrar. El backend solo lee este archivo; cuando la sesión caduca, ejecuta `codex` una vez para que la renueve por sí mismo.

## Instalación

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh` hace lo siguiente:

1. Compila el backend con `cargo build --release`.
2. Lo instala como `~/.local/bin/ai-usage-backend`.
3. Instala el applet con `kpackagetool6 --type Plasma/Applet`, o lo actualiza si ya está instalado.

Usa `scripts/install.sh --no-build` para actualizar solo el applet sin recompilar el backend. Si el panel no toma el nuevo QML después de una actualización, reinicia Plasma:

```bash
systemctl --user restart plasma-plasmashell
```

### Desde una release (sin Rust)

Descarga `ai-usage-backend-x86_64-linux` e `io.github.kimhongsu.aiusagemonitor.plasmoid` desde la página de [Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) y ejecuta:

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

El binario del backend está enlazado estáticamente y funciona en cualquier Linux x86_64. Para actualizar un applet ya instalado, usa `--upgrade` en lugar de `--install`.

## Añadir el widget a un panel

1. Haz clic derecho en el panel y elige **Add or Manage Widgets…** (Añadir o gestionar widgets)
2. Busca `AI Usage Monitor` y arrástralo al panel.

## Ajustes

Haz clic derecho en el widget y elige **Configure AI Usage Monitor…**

| Ajuste | Valor por defecto | Descripción |
|---|---|---|
| Providers | Claude Code | Proveedores que se muestran (Claude Code, Codex), en el orden en que se activaron. Al menos uno debe quedar activo: la última casilla marcada no se puede desmarcar |
| Update frequency | 15 minutos | De 1 a 60 minutos, en pasos de 1 minuto (igual que el original) |
| Usage direction | Used | `Used` muestra lo consumido; `Remaining` muestra lo que queda |
| Show usage badge | On | Muestra la insignia numérica |
| Show divider | On | Muestra el divisor a la izquierda del widget |
| Show Claude Fable usage separately | On | Muestra el límite semanal de Claude Fable como una columna propia en el panel |
| Backend path | Vacío | Vacío significa `$HOME/.local/bin/ai-usage-backend`. También funcionan las rutas que empiezan por `~/` |

## Intervalos de actualización cortos y Retry-After

Puedes actualizar tan a menudo como cada minuto. El backend sigue las reglas de la aplicación original para no saturar la API de uso:

- Cuando la API de uso responde `429`, el backend deja de enviar solicitudes a ese proveedor durante el tiempo indicado en `Retry-After` (como máximo 15 minutos, y 60 segundos si falta la cabecera). Una respuesta `5xx` pausa las solicitudes solo si incluye una cabecera `Retry-After`. Una respuesta correcta termina la pausa.
- Durante la pausa el backend no envía solicitudes y devuelve los últimos datos válidos marcados como obsoletos. El popup muestra el tiempo que falta para la próxima solicitud.
- **Refresh now** (Actualizar ahora) lo intenta como máximo una vez por minuto durante una pausa. Un intento fallido no cambia el final de la pausa.
- El estado se guarda por proveedor en `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/`, así que la pausa sobrevive a un reinicio de Plasma.

La API de uso limita las solicitudes por cuenta. Si otras herramientas o widgets consultan la misma cuenta, comparten ese límite y las respuestas `429` se vuelven más probables.

## Solución de problemas

Si el widget muestra un error, ejecuta el backend en una terminal. Los registros de diagnóstico van a stderr y los tokens nunca se imprimen.

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| Síntoma | Qué comprobar |
|---|---|
| `Backend not found` | Ejecuta `scripts/install.sh`, o revisa la ruta del backend en los ajustes |
| `Claude Code credentials not found` o un error de autenticación | Ejecuta `claude` en una terminal e inicia sesión con `/login` |
| `No Codex ChatGPT login found` o `Codex login expired` | Ejecuta `codex` en una terminal (o `codex login` para volver a iniciar sesión) |
| `Usage API rate limited` | Hay una pausa de Retry-After activa. El widget lo intenta de nuevo por sí solo cuando termina |
| `Network error` | Comprueba tu conexión. Los últimos datos siguen visibles, marcados como obsoletos |
| Los cambios no aparecen | `systemctl --user restart plasma-plasmashell` |

Registro propio de Plasma: `journalctl --user -f -t plasmashell`.

## Desinstalación

```bash
scripts/install.sh --uninstall
```

Esto elimina el applet y `~/.local/bin/ai-usage-backend`. El estado en caché de `~/.local/state/ai-usage-monitor/` se conserva; bórralo tú mismo si ya no lo necesitas.

## Desarrollo

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Para añadir un proveedor, agrega un adaptador en `backend/src/providers/<id>/`, regístralo en `backend/src/providers/mod.rs` y añade una entrada a la tabla `PROVIDERS` de `package/contents/code/format.js`. Consulta [`docs/DESIGN.md`](../DESIGN.md).

### Publicar una release

`scripts/release.sh` compila y publica una release de GitHub desde `main`:

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

Cambia la versión en `backend/Cargo.toml`, `backend/Cargo.lock` y `package/metadata.json`, ejecuta las pruebas del backend, compila un backend enlazado estáticamente para `x86_64-unknown-linux-musl` (el código C de ring se compila con `clang`) y deja el backend, el paquete `.plasmoid`, `SHA256SUMS` y las notas de la release en `dist/v<version>/`. Tras tu confirmación, hace el commit `release: <version>`, sube `main` y la etiqueta `v<version>`, crea la release con esos archivos y comprueba los archivos subidos con `SHA256SUMS`.

- Solo continúa si el árbol de trabajo está limpio, `main` coincide con `origin/main`, la etiqueta aún no existe y `gh` tiene la sesión iniciada.
- Si algo falla antes del commit, o respondes que no, los archivos de versión se restauran.
- Las notas enumeran los asuntos de los commits desde la etiqueta anterior. Usa `--notes FILE` para tus propias notas y `--yes` para omitir la pregunta.

## Créditos y licencia

- Proyecto original: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor), Copyright (C) 2026 Code Zeno Pty Ltd, licencia MIT.
- Este port también se publica bajo la licencia MIT. Consulta [`LICENSE`](../../LICENSE) para ver el texto completo, incluido el aviso de copyright original.
- Este es un port no oficial. No está afiliado a Code Zeno ni a Anthropic, ni cuenta con su respaldo.
