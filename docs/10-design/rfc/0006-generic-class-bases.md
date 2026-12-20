# RFC-0006: bases genéricas para clases y contracts

**Estado:** implementación parcial en AST/parser/formatter; semántica, MIR y
codegen siguen pendientes de validación end-to-end.
**Fecha:** 2026-12-18

Este RFC propone una extensión compatible con la sintaxis `::` ya definida en
la referencia. No cambia la cardinalidad ni el orden de las bases. Mientras la
implementación completa no pase las pruebas descritas aquí, el análisis
semántico debe rechazar argumentos genéricos en bases y contracts genéricos,
aunque el parser pueda preservarlos en el AST.

## Contexto

Byle ya declara clases genéricas y permite instanciarlas, pero las declaraciones
de clase guardaban el padre como un nombre simple y `ContractDecl` no tenía
parámetros de tipo. Por ello
no se pueden expresar ni especializar la relación de herencia ni los tipos que
un contract requiere.

La sintaxis `Parent<T>` en una base no funcionaba en el commit anterior a la
migración de esta revisión: el parser consumía identificadores simples y el AST
no podía conservar los argumentos. Ahora el parser los preserva, pero el
semántico aún los rechaza. La nueva capacidad debe atravesar AST/HIR,
resolución semántica, MIR, codegen, layout y limpieza de valores propietarios.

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
  regresión unitaria comprueba esos casos para `Parent<i32>`. El soporte sigue
  inaccesible desde un programa válido: `check_class` conserva el rechazo de
  bases genéricas hasta completar MIR. Evidencia focalizada: semántica 73/73 y
  Clippy estricto; tras el cambio, la suite nativa ARM64 volvió a pasar
  314/314. Esto no prueba ejecución de herencia genérica.
- [ ] Resolución completa de nombres, aridad, constraints, ciclos y bases
  duplicadas; sustitución y comprobación end-to-end de campos/métodos heredados,
  contratos y overrides. Los helpers semánticos actuales aún no aceptan estas
  bases y no sustituyen la validación integral.
- [ ] MIR/codegen: campos heredados, llamadas `super`, constructores, layout,
  métodos especializados y cleanup de campos propietarios.
  Como avance interno, el lowerer ya materializa el layout concreto de un padre
  genérico y especializa sus métodos para una clase derivada no genérica. La
  regresión `generic_parent_layout_and_methods_are_specialized_in_mir` en
  `byc_driver` comprueba `Parent<i32>` → `Parent__i32`, `value: i32` y
  `Parent__i32::get() -> i32`. También comprueba la firma e inicializador
  concretos del padre y que el MIR del hijo llama al inicializador
  especializado desde `super(value)`; confirma además que el checker sigue
  rechazando la base. Esto no valida todos los constructores, codegen,
  ownership/drop glue ni ejecución, por lo que la fase permanece incompleta.
- [ ] E2E positivo: `Parent<T>`, `Parent<i32>`, tipos anidados, herencia
  multinivel, contract genérico, múltiples contracts e imports.
- [ ] Negativos para aridad, base nongeneric con args, constraints, override,
  ciclos, final, duplicate instantiations e implementación incompleta.
- [ ] Ejecutar los mismos casos en macOS ARM64 y WASM donde aplique; actualizar
  la referencia sintáctica y `tests/SYNTAX_CHECKLIST.md` solo tras completar
  implementación y evidencia.

No se debe quitar el error de “genéricos no soportados” antes de completar las
fases que usan esos argumentos. La propuesta no afirma que los genéricos de
clase o contract estén ya implementados.
