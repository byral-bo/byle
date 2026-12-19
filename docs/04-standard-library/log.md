# log — registro sencillo

Importa la clase estática `Log` y las constantes de nivel. Cada llamada escribe
`[LEVEL] mensaje` seguido de newline; no añade fecha/hora ni campos
estructurados.

```by
use std.log.{Log, LOG_DEBUG, LOG_INFO, LOG_WARN, LOG_ERROR}

fn main():
    Log.set_level(LOG_WARN)
    Log.debug("oculto")
    Log.warn("visible")
    Log.set_console()
```

## API implementada

| Método/constante | Firma/valor | Comportamiento |
|---|---|---|
| `Log.debug(msg)` | `&str -> void` | Emite nivel `DEBUG` si pasa el filtro. |
| `Log.info(msg)` | `&str -> void` | Emite nivel `INFO` si pasa el filtro. |
| `Log.warn(msg)` | `&str -> void` | Emite nivel `WARN` si pasa el filtro. |
| `Log.error(msg)` | `&str -> void` | Emite nivel `ERROR` si pasa el filtro. |
| `Log.set_level(level)` | `i32 -> void` | Suprime mensajes cuyo nivel es menor que `level`. |
| `Log.set_output(path)` | `&str -> i32` | Abre/crea en append; devuelve `0` si funciona, `-1` si falla. |
| `Log.set_console()` | `void -> void` | Vuelve a escribir en stderr. |
| `LOG_DEBUG`, `LOG_INFO`, `LOG_WARN`, `LOG_ERROR` | `0`, `1`, `2`, `3` | Niveles mínimos y constantes top-level. |

Sin configurar archivo, los mensajes se escriben a stderr. El output de archivo
se mantiene abierto globalmente hasta `set_console()` o hasta reemplazarlo con
otro `set_output`; no hay una función separada para cerrar el logger. El estado
de nivel y salida es global al proceso y está protegido por mutex.

La prueba [`tests/std_log.by`](../../tests/std_log.by) comprueba el formato,
filtrado, append y los códigos de `set_output`. Esta API es un logger básico,
no un backend estructurado ni una fachada de `std.io`.
