# Despliegue en el VPS

Mismo servidor y esquema que `cnsv-kiosco`: Debian 12, systemd, Nginx y Cloudflare. No toca los otros sitios.

| | |
|---|---|
| Dirección | `https://cancha-fieles.fernandoyovera.com` |
| Programa | `/opt/cancha-fieles`, servicio `cancha-fieles`, usuario `canchas` |
| Puerto interno | `127.0.0.1:3300` |
| Datos y copias diarias | `/opt/cancha-fieles/datos` |

## Desplegar o actualizar

1. Solo la primera vez: en Cloudflare, crea el registro DNS `cancha-fieles` hacia la IP del VPS, con la nube naranja.
2. Desde esta computadora, sin cambios pendientes de commit:

   ```bash
   deploy/desplegar SERVIDOR
   ```

   Corre las pruebas, compila, sube e instala. Pide la clave de `sudo` si el servidor la usa. Si la versión nueva no responde, vuelve a la anterior; si Nginx rechaza el sitio, restaura su configuración.

3. Crea los usuarios en el servidor:

   ```bash
   sudo cancha-usuario guardar NOMBRE
   ```

La primera vez se sube una copia de `datos/canchas.db`. **Desde entonces la base real es la del servidor**: la local ya no se sincroniza y no conviene seguir usándola.

## Revisar

```bash
systemctl status cancha-fieles
journalctl -u cancha-fieles -n 50
curl -s https://cancha-fieles.fernandoyovera.com/salud   # ok
```

## Volver atrás

El programa previo queda en `/opt/cancha-fieles/cancha-fieles.anterior`. Si la versión nueva cambió la base, la anterior no la abre: detén el servicio y restaura también `datos/respaldos/antes-de-migrar-NNN.db`, como explica el README principal.

## Pendiente

Las copias quedan en el mismo VPS. Falta enviarlas fuera, como hace el kiosco con Google Drive.
