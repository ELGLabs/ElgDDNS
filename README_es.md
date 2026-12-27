# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

**Español** · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Mantén tu registro DNS de Cloudflare apuntando a tu IP pública aunque tu proveedor de internet la cambie.** ElgDDNS es un cliente ligero de DNS dinámico (DDNS) escrito en Rust. Puedes ejecutarlo en un ordenador, un NAS o un router de tu red. Al activar las actualizaciones en segundo plano, comprueba la IP cada minuto de forma predeterminada, incluso si cierras el terminal. Solo modifica los registros cuando hace falta.

[Descargar una versión](https://github.com/ELGLabs/ElgDDNS/releases) · [Elegir entre las versiones dinámica, estática y Lite (en inglés)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Configurar o sincronizar desde la línea de comandos
./elgddns tui   # Abrir el panel interactivo de Ratatui
```

![Pantalla de ElgDDNS para introducir el nombre de host en un terminal de 112×32, con una línea animada entre los dos logotipos](docs/tui.gif)

## Compilar desde el código fuente

Necesitas la versión estable de Rust y un compilador de C. El proyecto se ha probado con Rust 1.95 en Linux. En Debian o Ubuntu, instala `build-essential`, `pkg-config` y `cmake`. Si compilas con la versión de libcurl del sistema, instala también `libcurl4-openssl-dev` y `ca-certificates`. En macOS, instala Xcode Command Line Tools.

Ejecuta estos comandos desde la raíz del repositorio. Si vas a programar las actualizaciones, mueve el ejecutable a su ubicación definitiva antes de iniciarlo por primera vez.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

En Windows, después de compilar, ejecuta `.\target\release\elgddns.exe tui` desde la raíz del repositorio. Para crear una versión más pequeña con solo la CLI y las actualizaciones en segundo plano, usa `cargo build --locked --release --no-default-features`.

[Plataformas, OpenWrt y Docker (en inglés)](docs/en/platforms.md)

## Conectar con Cloudflare

1. Elige un nombre de host exclusivo para DDNS, como `home.example.com`, dentro de una zona activa en Cloudflare. Introduce los nombres de dominio internacionalizados en formato Punycode.
2. Crea un [token de API de Cloudflare](https://dash.cloudflare.com/profile/api-tokens) exclusivo para este dispositivo. Concede los permisos **Zone Read** y **DNS Write** (**DNS Edit** en algunos paneles). Limita el acceso a las zonas que necesitas actualizar. No uses la Global API Key.
3. Ejecuta uno de los comandos anteriores. Introduce un nombre o varios separados por comas, por ejemplo `example.com, home.example.com, nas.example.net`. Pega el token en el campo oculto. ElgDDNS busca los identificadores de la zona y los registros de cada nombre.
4. Revisa las direcciones IP detectadas y los cambios de DNS propuestos. Pulsa `Y` solo si el dispositivo, el nombre de host y los tipos de registro son correctos. Si el sistema no dispone de un almacén de claves, elige una frase de contraseña única de al menos 12 caracteres para cifrar el token.
5. Para seguir sincronizando al cerrar el terminal, pulsa `Y` cuando aparezca **Enable background updates?** Pulsa `Enter` para usar el intervalo predeterminado de 1 minuto o introduce un número entero de **1 a 1440** minutos, como `7` o `90`. Espera a que aparezca **You can close the terminal** antes de salir.

**Hasta 16 dominios y subdominios** pueden compartir la IP pública del dispositivo y una misma programación. Cada nombre admite como máximo un registro A y uno AAAA. Revisa cada nombre. Solo la última confirmación aplica los cambios de DNS. Si usas varios tokens, añade cada grupo por separado.

Pulsa `E` en el panel para abrir **Settings → Hostnames & tokens** o usa el menú de la CLI tras sincronizar. Pulsa `A` para añadir, `E` para editar un nombre o token y `R` para dejar de gestionar un nombre en este dispositivo. Los registros se conservan en Cloudflare. Pulsa `Enter` en el campo del token para reutilizar el del nombre indicado.

**¿Vienes de `v0.0.1`?** Antes de añadir un segundo nombre, actualiza el ejecutable de la tarea programada y reinicia cualquier proceso o servicio anterior. La nueva versión abre la bóveda de un solo nombre automáticamente. Las anteriores no leen bóvedas con varios nombres.

## Cambiar o detener las actualizaciones en segundo plano

Abre `./elgddns tui`, pulsa `S` (Settings) → `Enter` (Timer) y después `Y`. Introduce otro intervalo, pulsa `Enter` para mantener el valor actual o escribe `0` y confirma para detener las actualizaciones. En la CLI, elige `T` después de sincronizar. Elige `N` para mantener la configuración. En un script no interactivo, la CLI sincroniza una sola vez de forma predeterminada.

**Consulta la línea `Timer` antes de cerrar sesión o reiniciar.** Las tareas de usuario pueden requerir que vuelvas a iniciar sesión. Si aparece `Background / … min`, vuelve a iniciar el proceso en segundo plano después de reiniciar el equipo. Para servidores que deben funcionar de forma continua, consulta el [inicio automático](docs/en/services.md) y la [programación por sistema operativo](docs/en/operations.md#background-updates) en inglés.

## Controles del panel

Pulsa `S` para abrir **Settings**. Desplázate con `↑` / `↓` o `Tab` y pulsa `Enter` para abrir una opción o cambiar su estado. También puedes hacer clic en una fila. Vuelve con `Esc`. Los ajustes de pantalla y ratón duran una sesión. En la vista general, **Q Close UI** cierra el panel sin alterar la programación.

Si el terminal admite el ratón, puedes pulsar los botones. Arrastrar el puntero sobre un botón cancela el clic. Para copiar texto, pulsa `F2`, selecciona el texto como de costumbre y vuelve a pulsar `F2` para recuperar el control del ratón. Algunos terminales también permiten seleccionar texto manteniendo pulsada la tecla `Shift`.

| Tecla | Acción |
| --- | --- |
| `F2` | Alternar entre el control con el ratón y la selección de texto |
| `F3` | Pausar o reanudar la animación |
| `F4` | Alternar entre píxeles detallados y bloques ASCII si los caracteres se ven mal |
| `↑` / `↓` o rueda del ratón | Desplazarse si el contenido no cabe en la ventana |
| `U` | Comprobar todos los nombres ahora, aunque la IP esté en caché |
| `E` | Abrir la lista de nombres |
| `←` / `→` | Cambiar de nombre en la vista general |
| `S` | Abrir `Settings` para gestionar el horario, el nombre de host, el token, la pantalla y el ratón |
| `T` | Activar, reprogramar o detener las actualizaciones en segundo plano |
| `F` | Alternar entre color y monocromo en la vista general |
| `Q` / `Esc` | Salir del panel o cancelar la acción actual |

**Tamaño de la ventana.** Un terminal en color de 80×24 con UTF-8 muestra los dos logotipos y el título en negrita. A partir de 92 columnas, si hay suficiente altura, aparece el nombre ElgDDNS en grande. En ventanas pequeñas, el título ocupa una sola línea para dejar sitio al formulario. El tamaño mínimo es de 40×14. Si no ves todos los cambios de DNS, amplía la ventana antes de confirmar.

**Pantalla y animación.** ElgDDNS detecta el tipo de terminal y la compatibilidad con el color y UTF-8. No puede comprobar cada glifo de la fuente. Pulsa `F4` si ves cuadrados o líneas interrumpidas. Usa `NO_MOTION=1` para iniciar sin animaciones o `NO_COLOR=1` para usar el modo monocromo. Con `TERM=dumb`, la aplicación usa preguntas de texto sencillo.

La animación se limita a 8 fotogramas por segundo, 4 por SSH y 2,5 en MIPS. Se detiene al seleccionar texto o cuando el terminal informa de que ha perdido el foco. La CLI y las comprobaciones programadas no dibujan el panel.

## ¿Qué cambia en el DNS?

- **Registros existentes.** ElgDDNS usa [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) para cambiar solo la IP y conserva el TTL y la configuración del proxy. En la configuración inicial solo se gestionan las familias de direcciones ya presentes que el equipo puede detectar.
- **Nombres de host nuevos.** Según la conectividad, ElgDDNS propone crear un registro A, uno AAAA o ambos. **Los registros nuevos usan DNS only y exponen la IP pública.** El TTL se establece en Auto.
- **Conflictos.** Un CNAME, varios registros del mismo tipo o un cambio de identificador bloquean la actualización afectada. Si una familia de direcciones pierde la conexión, la otra puede seguir sincronizándose. ElgDDNS nunca elimina registros.
- **IP sin cambios.** Cada comprobación programada consulta el DNS de Cloudflare. Una consulta por nombre cubre A y AAAA. Si falla un nombre, los demás se siguen sincronizando. Solo se modifican los registros que no coinciden. **Last auto sync** indica la última sincronización automática correcta y **DNS verified** la última verificación correcta de cada registro.
- **Detección de IP.** En OpenWrt, ElgDDNS da prioridad a la IPv4 pública de la WAN si solo hay una. En los demás casos consulta el servicio de diagnóstico [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) por HTTPS. Si no obtiene una IP válida, conserva los registros de esa familia.

El DDNS no abre puertos del router ni permite evitar el CGNAT. Si usas una VPN o varias conexiones a internet, comprueba la IP detectada antes de confirmar.

## Datos locales y seguridad

ElgDDNS guarda sus archivos en `~/.elglabs/elgddns/`. El archivo cifrado `vault.bin` contiene los tokens y la configuración. `state.json` almacena en caché las IP, los hashes de los identificadores, los indicadores de error y las horas de verificación. `schedule.json` guarda la programación. Los archivos de bloqueo evitan actualizaciones simultáneas. El token solo se envía a `api.cloudflare.com` por HTTPS. ELGLabs no opera ningún servidor intermediario.

Consulta la [guía de protección de credenciales, cambio de token y eliminación de tareas (en inglés)](docs/en/operations.md). Si sospechas que se ha filtrado el token, [renuévalo en Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) de inmediato.

## Licencia

ElgDDNS se distribuye con la [GNU GPL versión 3](LICENSE) (`GPL-3.0-only`). Si distribuyes una versión modificada cubierta por la GPL, conserva la licencia y proporciona el código fuente correspondiente según sus condiciones. Las [preguntas frecuentes de GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) explican el uso privado y la redistribución.
