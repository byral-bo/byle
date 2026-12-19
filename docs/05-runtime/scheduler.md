# Runtime de tareas async

Implementación: `crates/byc_runtime/src/async_.rs`. Byle ofrece una capa
experimental de tareas sobre un pool global de threads; no es un executor de
`Future` ni una máquina de estados async.

## Pool de workers

El executor se inicializa de forma diferida en la primera llamada a
`by_spawn_task`. Usa `std::sync::mpsc`, un receptor compartido protegido por
`Mutex` y `available_parallelism()` workers por defecto. `BYLE_WORKERS` permite
configurar el número; los valores no numéricos usan el default y cero se
normaliza a un worker.

Cada worker ejecuta closures `FnOnce + Send`. No hay API pública para apagar el
pool, cancelar tareas, propagar errores/panics como valores ni configurar
prioridades o backpressure.

## ABI del runtime

```rust
extern "C" fn by_spawn_task(
    func: Option<unsafe extern "C" fn(i64) -> i64>,
    arg: i64,
) -> i64;

extern "C" fn by_await_task(handle: i64) -> i64;
extern "C" fn by_task_release(handle: i64) -> i64;
extern "C" fn by_yield();
```

`by_spawn_task` agenda `func(arg)` y devuelve un handle opaco. El compilador
solo admite funciones async con cero o un parámetro explícito: el caso sin
argumentos transmite `0`; el caso con uno transmite el valor ensanchado a
`i64`. Un argumento de tipo handle se transporta como su representación
numérica; esto no demuestra que transferir ownership de valores heap entre
threads sea seguro.

`by_await_task` espera ocupando el thread llamador y devuelve el resultado como
`i64`. El registro de runtime conserva el resultado hasta liberar el handle,
así que puede aguardarse varias veces. Un handle desconocido o liberado produce
`0`.

`by_task_release` quita el handle del registro y devuelve `1` si estaba vivo o
`0` si era inválido/ya liberado. Es seguro liberar mientras el worker corre:
este retiene su estado hasta terminar, pero el resultado ya no podrá
recuperarse. Los awaits directos de llamadas async, expresiones y bloques
liberan automáticamente el handle temporal después de leer el resultado. Para
handles almacenados o detached, usar `Task.release` de `std.task`. El lenguaje
aún no tiene un tipo lineal `Task<T>` ni cleanup automático de handles al salir
de scope, así que omitir `await` y `Task.release` conserva una entrada en el
registro; el ownership concurrente continúa sin verificarse.

`by_yield` llama a `std::thread::yield_now`; no garantiza que otra tarea
específica avance.

## Alcance y pruebas

La prueba positiva
[`tests/syntax/18_async_single_parameter.by`](../../tests/syntax/18_async_single_parameter.by)
verifica una función de un argumento `i64`, `await` y su resultado. La prueba
negativa
[`tests/negative/11_async_multiple_parameters.by`](../../tests/negative/11_async_multiple_parameters.by)
confirma que varios parámetros se rechazan para evitar perder argumentos.
`tests/std_task.by` cubre liberación explícita idempotente y await directo.
Estas pruebas no certifican ownership concurrente, cancelación, recuperación
de panic ni scheduling.

Ver también [async/await del lenguaje](../03-language/concurrency/async-await.md)
y el [checklist de conformidad](../../tests/SYNTAX_CHECKLIST.md).
