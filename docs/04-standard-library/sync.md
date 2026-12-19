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

- `Mutex.lock` devuelve un valor/handle pero el wrapper no ofrece una API
  explícita de unlock/guard; verificar si la operación bloquea y cómo se
  libera antes de usarla para proteger datos.
- Channels transportan `i64`, no valores Byle tipados de forma genérica.
- Definir resultado de `send` fallido, recepción tras close, capacidad cero,
  bloqueo, wakeups y cleanup.
- Atomic ordering no se configura desde este wrapper.
- No asumir `Drop` automática; liberar cada handle una vez.

`tests/std_sync.by` es una prueba de integración parcial. Antes de declarar
concurrencia estable, agregar escenarios multiproceso/hilo repetibles,
deadlock, close, panic, lifecycle y estrés.
