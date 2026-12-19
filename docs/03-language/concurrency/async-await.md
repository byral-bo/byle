# Async y await

El lexer/parser reconoce `async fn`, bloques async, `await` y expresiones
async. El lowering/runtime ejecuta tasks en un pool de threads, pero esto no
es un runtime async completo con cancelación, backpressure, executor
configurable o garantías de scheduling. La feature sigue experimental.

Actualmente, una función async admite cero o un parámetro. Más de uno se
rechaza durante el análisis semántico (`E0021`); el runtime anterior los
aceptaba pero perdía sus valores. La prueba positiva
[`tests/syntax/18_async_single_parameter.by`](../../../tests/syntax/18_async_single_parameter.by)
y la negativa
[`tests/negative/11_async_multiple_parameters.by`](../../../tests/negative/11_async_multiple_parameters.by)
fijan ese límite; [`tests/std_task.by`](../../../tests/std_task.by) ejecuta
await directo de funciones async con cero y un argumento entero. Esto no
certifica otros tipos de argumento/retorno ni la seguridad de transferir
valores con ownership o referencias entre threads. El lowerer también rechaza
defensivamente más de un parámetro en caso de que se invoque sin el diagnóstico
semántico previo.

```by
async fn fetch() str:
    return "response"

async fn work():
    response = await fetch()
    print(response)
```

Este fragmento ilustra la forma gramatical; las pruebas ejecutables cubren
funciones sin argumentos y con un argumento entero, no el retorno `str` del
ejemplo. Tampoco certifican el manejo de errores dentro de tasks ni el modelo
de ownership concurrente.

Los awaits directos liberan su handle temporal. Los handles guardados o
detached deben liberarse explícitamente con [`Task.release`](../../04-standard-library/task.md);
el lenguaje aún no implementa un tipo lineal `Task<T>` ni cleanup automático
al salir de scope, por lo que olvidar esa liberación conserva el handle en el
registro. El ciclo de vida y sus límites están descritos en el
[scheduler del runtime](../../05-runtime/scheduler.md).

## Threads, canales y sincronización

El runtime nativo expone funciones para threads, mutexes, atomics y channels;
los wrappers están en `std/thread.by` y `std/sync.by`. La cobertura dedicada
actual incluye `tests/std_sync.by`; no cubre todas las combinaciones de
concurrencia.

Antes de tratar estas APIs como estables, probar lifecycle/close, deadlocks,
panics en worker, transferencia de ownership, límites de buffer, orden,
atomics bajo carga, cleanup y ejecución repetida en macOS ARM. No copiar
ejemplos históricos de `lock:`, `iterator`, `parallel.for` o tipos de wrapper
sin comprobar que existen en `std/`.
