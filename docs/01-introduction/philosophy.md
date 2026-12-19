# Filosofía del lenguaje

Byle busca combinar una sintaxis legible por indentación con compilación nativa,
tipado estático y acceso explícito a recursos de bajo nivel. Estos son
objetivos de diseño, no una afirmación de que cada API o garantía esté
completa. El estado comprobado está en la
[referencia de sintaxis](../15-byle-syntax-reference.md) y la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## Legibilidad

Los bloques usan indentación y las declaraciones ordinarias evitan palabras
clave de binding. La mutabilidad se marca con `^T`; opcionales y errores usan
`T?` y `T!`.

```by
fn greet(name: str):
    print("Hola, " + name)

count: ^i32 = 0
count += 1
```

## Control y compilación

Byle compila a código nativo con LLVM, ofrece `ptr` y FFI para interoperar con
interfaces de bajo nivel, e incluye análisis de ownership/borrowing. Ese
análisis es parcial: no afirmamos ausencia general de comportamiento
indefinido, data races o dangling pointers. Los programas que usan `unsafe`,
FFI, recursos manuales o combinaciones no verificadas deben respetar los
contratos específicos de esas APIs.

## Evolución verificable

Las decisiones del lenguaje deben respaldarse con pruebas positivas y
negativas de parser y semántica, además de E2E cuando corresponda. La
documentación distingue entre sintaxis aceptada, comportamiento probado y
brechas conocidas; la presencia de un tipo o función en el repositorio no se
considera prueba suficiente de que esté listo para producción.
