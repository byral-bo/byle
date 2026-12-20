# RFC-0006: bases genéricas para clases y contracts

**Estado:** bases de clase genéricas concretas y reenviadas implementadas en
los casos E2E documentados; contratos genéricos y cobertura amplia de layouts,
ownership y parámetros siguen pendientes.
**Actualizado:** 2026-12-20

Este RFC propone una extensión compatible con la sintaxis `::` ya definida en
la referencia. No cambia la cardinalidad ni el orden de las bases. Mientras la
implementación completa no pase las pruebas descritas aquí, el análisis
semántico puede aceptar una base de clase genérica cuando la aridad y
constraints se validan. La evidencia actual cubre argumentos concretos y
reenviados a través de MIR, codegen y ejecución en los fixtures indicados
abajo. Las formas sin evidencia equivalente siguen siendo limitaciones.

## Contexto

Byle declara clases genéricas y permite instanciarlas. El AST conserva ahora
argumentos de tipo en bases y parámetros de tipo en `ContractDecl`. Hay
soporte end-to-end para padres genéricos concretos y reenviados, incluido
dispatch heredado y un campo propietario `str` en una cadena multinivel. Los
contracts genéricos siguen pendientes.

La sintaxis `Parent<T>` en una base no funcionaba antes de los cambios
registrados en este RFC: el parser consumía identificadores simples y el AST
no conservaba los argumentos. El parser actual los preserva. La ruta concreta
`Parent<i32>`, `Parent<str>` y `Parent<[i32]>`, junto con `Parent<T>` y
`Parent<[T]>` reenviados, cruza semántica, MIR, codegen y ejecución en los
casos indicados. La medición de cleanup cubre las formas concretas y campos
reenviados `str` y `[i32]`; no prueba todas las combinaciones posibles.

## Sintaxis propuesta

```by
class Parent<T>:
    value: T

class Child<T> :: Parent<T>:
    pass

class FixedChild :: Parent<i32>:
    pass

contract Encodable<T>:
    fn encode(value: T) str

class StringEncoder :: Encodable<str>:
    fn encode(value: str) str:
        return value
```

La lista conserva la regla existente: cero o una clase padre como primer
elemento, seguida por contracts; si el primer elemento es un contract, todos
son contracts. Los argumentos de tipo se aplican al nombre base y no cambian
esta clasificación.

## Reglas semánticas propuestas

1. Cada base genérica debe aportar exactamente la aridad declarada. Una base
   no genérica no acepta argumentos.
2. Los argumentos pueden ser parámetros de la clase derivada, tipos concretos
   o tipos genéricos anidados. No hay inferencia ni aplicación parcial en una
   cláusula de bases.
3. Se verifican constraints del padre/contract en el entorno de parámetros de
   la clase derivada.
4. Los tipos de campos, propiedades, constructores y métodos heredados se
   sustituyen con los argumentos de la base antes de resolver usos y overrides.
   Una firma override debe coincidir después de esa sustitución.
5. Una implementación de contract genérico se valida contra sus firmas ya
   especializadas. Un método que declara sus propios parámetros genéricos
   sigue sujeto a la limitación independiente de monomorfización de métodos.
6. Se conserva como máximo una clase padre. Ciclos de herencia, bases repetidas
   o dos instanciaciones incompatibles del mismo contract se diagnostican.
7. `super(...)`, constructores sintetizados, layouts y drop glue usan la misma
   especialización que el resto de la clase. El ABI y las reglas de ownership
   de contracts no cambian por esta propuesta.

## Diagnósticos y compatibilidad

Los errores de aridad, constraints incumplidas, override incompatible, ciclo,
base final y contract no implementado deben apuntar a la cláusula `::` o a la
firma correspondiente con códigos estables. Las bases sin argumentos que ya
son válidas mantienen su comportamiento y orden.

Los cambios de representación en AST y Semantic Symbol pueden afectar crates
consumidores, formatter y expansión de imports. El formatter debe preservar
los argumentos y el orden escrito/canónico. Los imports privados siguen
rechazándose antes de especializar bases.

## Plan de implementación y evidencia requerida

- [x] AST tipado para cada base, parámetros genéricos en `ContractDecl`, parser
  y formatter con round-trip. `byc_frontend` y `byc_tools` tienen regresiones
  unitarias para preservar argumentos anidados y la sintaxis emitida.
- [x] Primitiva compartida `AstType::substitute_type_parameters` en `byc_core`,
  usada por MIR al especializar funciones. Pruebas cubren sustitución anidada,
  parámetros/retornos de tipos función, wrappers, tipos no ligados y tipos sin
  parámetros. También sustituye anotaciones locales en bloques anidados,
  incluidos `while-bind`; fixture 93 ejecuta un método genérico de clase con
  una variable local `T`. Esto prepara la sustitución común; por sí solo no
  habilita bases genéricas. `cargo test -p byc_core --locked` (16/16),
  `cargo test -p byc_mir --locked` (32/32), Clippy estricto de ambos crates y
  E2E nativo completo (314/314) pasan en ARM64 macOS.
- [x] El checker semántico propaga sustituciones al inspeccionar campos y
  métodos heredados, compara campos redeclarados tras aplicar los argumentos
  de la base y valida `super(...)` contra el tipo especializado del padre. La
  regresión unitaria comprueba esos casos para `Parent<i32>`. La semántica
  acepta argumentos concretos en una clase derivada no genérica, valida aridad
  y la constraint `Copy`, y valida el reenvío de parámetros de clase. La
  prueba semántica
  `inherited_generic_member_lookup_substitutes_concrete_parent_arguments` y
  `generic_class_bases_validate_arity_and_copy_constraints` cubren estas
  reglas. Falta resolver de forma integral nombres, otros tipos de argumentos,
  constraints genéricas y las interacciones de override/contratos.
- [ ] Completar diagnósticos y resolución para ciclos, instanciaciones
  incompatibles, overrides genéricos y contratos genéricos. Aridad, argumentos
  no resueltos, constraint `Copy`, sustitución de campos/métodos y reenvío
  genérico tienen pruebas para los casos enumerados.
- [x] MIR/codegen en los casos cubiertos: campos heredados, llamadas `super`, constructores, layout,
  métodos especializados y cleanup de campos propietarios.
  Como avance interno, el lowerer ya materializa el layout concreto de un padre
  genérico y especializa sus métodos para una clase derivada no genérica. La
  regresión `generic_parent_layout_and_methods_are_specialized_in_mir` en
  `byc_driver` comprueba `Parent<i32>` → `Parent__i32`, `value: i32` y
  `Parent__i32::get() -> i32`. También comprueba la firma e inicializador
  concretos del padre, el dispatch heredado y la llamada de `super(value)`;
  el backend produce LLVM IR y
  `tests/syntax/95_generic_class_base.by` compila y ejecuta el caso nativo.
  `tests/syntax/96_generic_class_base_owned_field.by` cubre un campo `str`
  heredado; fixture 97 cubre el argumento anidado `[i32]`; y
  `tests/allocator/generic_parent_cleanup.by` mide allocations y deallocations
  balanceadas para `str` y `[i32]`, además de una cadena con `ForwardText ::
  ForwardChild<str>` y `ForwardChild<T> :: ForwardParent<T>`. Fixtures 98–100
  verifican dispatch heredado, argumento anidado `Parent<[T]>` y campos
  concretos `str`/`[i32]`; una prueba MIR asegura que no se emita
  `Parent__T::__byle_init`. Esta evidencia no cubre todos los
  parámetros, layouts, overrides ni contratos. En macOS ARM64, el runner E2E
  pasó 329/329 después de añadir el fixture 100 y probar el paso explícito de
  ownership con `^value: T`/`super(value)`; el allocator instrumentado confirmó
  balance para los campos reenviados `str` y `[i32]`. El CI del commit
  `11aaa08` pasó todos sus jobs (run
  [`50652237460`](https://github.com/byral-bo/byle/actions/runs/50652237460)).
  El bundle ARM64 reconstruido desde `73a804d` también pasó 329/329 y el CI del
  commit `13afad0` pasó (run
  [`50658808884`](https://github.com/byral-bo/byle/actions/runs/50658808884)).
  El smoke WASM continúa pasando, pero no ejercita las nuevas bases genéricas.
- [x] E2E positivo en el subconjunto cubierto: `Parent<T>`, herencia
  multinivel, dispatch heredado y campo propietario `str`.
- [ ] E2E positivo: contract genérico, múltiples contracts con bases genéricas
  e imports combinados.
  El caso concreto `Parent<i32>` en una clase derivada no genérica está
  cubierto por fixtures 95–97 en macOS ARM64, incluidos `Parent<str>` y
  `Parent<[i32]>`.
- [ ] Negativos adicionales para ciclos, override genérico,
  instanciaciones incompatibles y contratos genéricos. La aridad y `Copy`
  tienen pruebas negativas existentes.
- [ ] Ejecutar los mismos casos en macOS ARM64 y WASM donde aplique; actualizar
  la referencia sintáctica y `tests/SYNTAX_CHECKLIST.md` solo tras completar
  implementación y evidencia.

La aceptación de bases de clase reenviadas está limitada por la cobertura
actual de pruebas. No se debe presentar como completa toda la herencia
genérica: contracts genéricos, interacciones más amplias de ownership/layout,
overrides genéricos y parámetros no cubiertos siguen abiertos. La evidencia de
este RFC documenta avance y alcance; no certifica que las brechas restantes
sean seguras para una preview sin revisar su impacto sobre las formas
soportadas.
