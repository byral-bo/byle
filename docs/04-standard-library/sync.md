# `std.sync`

Wrapper de mutex, atomics y channels nativos. La API actual usa handles `i64`
y funciones estáticas; no declara los tipos genéricos de alto nivel
`mutex<T>`, `atomic_i64` o `chan<T>` que aparecían en ejemplos antiguos.

## API declarada

| Tipo auxiliar | Operaciones |
|---|---|
| `Mutex` | `create(i64)`, `lock(handle)`, `store(handle, i64)`, `free(handle)` |
| `AtomicI64` | `create(i64)`, `load(handle)`, `store(handle, i64)`, `add(handle, i64)`, `free(handle)` |
| `AtomicBool` | `create(bool)`, `load(handle)`, `store(handle, bool)`, `free(handle)` |
| `Channel` | `create(capacity)`, `send(handle, i64)`, `recv(handle)`, `close(handle)`, `len(handle)`, `free(handle)` |

Ejemplo de forma:

```by
counter = AtomicI64.create(0)
AtomicI64.add(counter, 1)
value = AtomicI64.load(counter)
AtomicI64.free(counter)
```

## Límites

- `Mutex.lock` obtiene el lock, copia el valor y lo libera al retornar;
  `Mutex.store` actualiza el valor bajo el mismo lock. No hay guard que permita
  proteger una secuencia compuesta de operaciones, así que no sirve como lock
  general de datos compartidos.
- Channels transportan `i64`, no valores Byle tipados de forma genérica.
- `Channel.send` devuelve `false` si el channel está cerrado; `close` rechaza
  envíos posteriores incluso si hay espacio, y la recepción de un channel
  cerrado/vacío devuelve `0`, indistinguible de un `0` enviado. Capacidad cero
  se normaliza a uno; envío lleno y recepción vacía pueden bloquear.
- Atomic ordering no se configura desde este wrapper.
- No asumir `Drop` automática; liberar cada handle una vez.

`tests/std_sync.by` cubre stores de Mutex/atomics, canal normal y rechazo de
envío tras cierre; pruebas runtime verifican también capacidad inválida. Esto
no cubre todavía escenarios concurrentes repetibles, deadlocks, panic o
lifecycle bajo estrés; la API no debe considerarse una abstracción completa
de concurrencia.
