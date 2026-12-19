# Contracts

Byle usa `contract` para describir un conjunto de métodos requerido. No es
idéntico a traits de Rust ni a interfaces dinámicas de otros lenguajes. La
implementación actual es parcial.

## Declaración

```by
contract Drawable:
    fn draw()
    fn width() i32
```

Los métodos de un contract son firmas sin cuerpo. El parser registra nombre,
parámetros y retorno.

## Implementación actual de contracts

Una clase declara sus bases con `::`. Si el primer nombre es una clase, se
interpreta como la clase padre y los nombres siguientes son contracts. Si el
primer nombre es un contract, toda la lista declara contracts y la clase no
tiene padre.

```by
class BaseShape:
    fn perimeter() i32:
        return 0

contract Drawable:
    fn draw()

class Circle :: BaseShape, Drawable:
    fn draw():
        print("circle")
```

Una clase sin padre puede implementar múltiples contracts:

```by
contract Measurable:
    fn measure() i32

contract Labelled:
    fn label() str

class Measurement :: Measurable, Labelled:
    fn measure() i32:
        return 42

    fn label() str:
        return "answer"
```

El verificador compara existencia del método, cantidad y tipos de parámetros,
y retorno. El método implementador debe ser público; una implementación
privada o protegida se rechaza con `BYLE-E0022`. También busca implementaciones heredadas, y procesa clases
abstractas y múltiples contracts. El E2E
[`tests/syntax/19_imported_contracts.by`](../../../tests/syntax/19_imported_contracts.by)
importa dos contracts y su implementación desde otro módulo y ejecuta ambos
métodos. El negativo
[`tests/negative/12_imported_contract_mismatch.by`](../../../tests/negative/12_imported_contract_mismatch.by)
comprueba el rechazo de una implementación incompleta importada.

## Límites frente a interfaces/traits completos

- El dispatch dinámico funciona para parámetros contract en llamadas síncronas
  no escapantes: el lowerer construye un wrapper temporal con receptor y slots
  de métodos; `tests/syntax/24_contract_dispatch.by` ejecuta dos métodos (con
  argumentos y retornos `i32`/`str`) sobre dos clases concretas.
  `tests/syntax/90_inherited_contract_dispatch.by` comprueba tanto una clase
  que satisface el contract con una implementación heredada como una subclase
  que hereda la conformidad y sobrescribe el método. La corrección del backend
  distingue `Ptr<Struct>` de un struct pasado indirectamente para evitar
  interpretar el primer campo del receptor como otro puntero.
- Esta cobertura no demuestra que los valores contract puedan almacenarse,
  devolverse, capturarse por callbacks o sobrevivir a una llamada; async,
  ownership/lifetime y combinaciones con clases abstractas o múltiples
  contracts siguen sin garantía y requieren especificación y E2E propios.
- No se documentan métodos default, tipos asociados ni herencia de contracts.
- Las restricciones genéricas no deben confundirse con conformidad dinámica.
- Falta decidir si structs/enums pueden implementar contracts.

## Criterios para considerar completa esta función

Además de ampliar la cobertura de contracts no implementados, firmas/retornos
equivocados, visibilidad insuficiente, herencia abstracta y múltiples
contracts, repetición y nombres inexistentes, faltan pruebas del ABI ante
ownership/lifetime, almacenamiento/devolución del valor contractual, async y
errores de runtime. El dispatch síncrono actualmente cubierto debe seguir
ejecutándose en el gate (`tests/syntax/24_contract_dispatch.by`). Cada programa
inválido debe fallar con diagnóstico estable y cada válido debe compilar y
ejecutarse.
