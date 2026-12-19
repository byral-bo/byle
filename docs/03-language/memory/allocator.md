# Allocator del runtime

El runtime nativo implementa `by_alloc` sobre `std::alloc::alloc`. La
asignación antepone un header privado con contador de referencias y tamaño;
`by_free` recupera el layout usando ese header. Los tamaños no positivos,
overflow de tamaño y errores al construir el layout producen un puntero nulo.
Un puntero inválido o liberado dos veces no es seguro.

`by_release` decrementa el contador y libera al llegar a cero. No debe
confundirse con `by_free`: este último libera directamente y no decrementa el
contador. `by_retain`/`by_release` son operaciones de bajo nivel y requieren
balance correcto de referencias.

## Colecciones y buffers

La lista nativa reserva su handle y su buffer mediante `by_alloc`; comienza
con capacidad 4 y duplica la capacidad al crecer. Sus elementos se almacenan
como slots de 64 bits, por lo que esta implementación no demuestra soporte
genérico ni destrucción recursiva para cualquier elemento.

El string builder usa `std::alloc` directamente para su buffer de datos y
`by_alloc` para el handle. Otros caminos de string y colecciones pueden tener
contratos de asignación propios. Usa siempre la función de liberación indicada
por la API concreta; no aplicar `by_free` a cualquier puntero obtenido del
runtime.

## Límites

- No hay garantía normativa de SSO, pools, arenas o latencia de asignación.
- Un puntero raw (`ptr`) no registra allocator, tamaño ni ownership.
- Los contratos FFI son específicos de cada función y están documentados junto
  al runtime; la cobertura no es uniforme para todas las APIs.
- La implementación WASM tiene un allocator separado; no se debe inferir
  paridad total con el runtime nativo.

Ver [destrucción](drop.md), [stack y heap](stack-heap.md) y
[ownership](../types/ownership.md).
